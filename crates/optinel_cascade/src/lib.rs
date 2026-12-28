//! Optinel Cascade v1. Authenticated record encryption for the desktop vault.
//!
//! Use a high-entropy 32-byte master key. The caller owns the original key,
//! plaintext and AAD. Keep secret caller buffers in zeroizing storage too.
//! See the README for the exact interoperable byte layout and limitations.
#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod evp;
#[cfg(test)]
mod tests;

use chacha20::XChaCha20;
use cipher::{KeyIvInit, StreamCipher};
use std::fmt;
use zeroize::Zeroizing;

pub type Key = [u8; 32];
pub const VERSION: u8 = 1;
const SALT_LEN: usize = 32;
const NONCE_LEN: usize = 24;
const IV_LEN: usize = 16;
const TAG_LEN: usize = 32;
const MATERIAL_LEN: usize = SALT_LEN + NONCE_LEN + IV_LEN;
const HEADER_LEN: usize = 1 + MATERIAL_LEN;
/// Wire bytes in addition to the plaintext. AAD is supplied separately.
pub const OVERHEAD: usize = HEADER_LEN + TAG_LEN;

type Tag = [u8; TAG_LEN];
type Material = [u8; MATERIAL_LEN];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Authentication,
    Randomness,
    Size,
    Backend,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Authentication => "record authentication failed",
            Self::Randomness => "OS randomness unavailable",
            Self::Size => "message too large or memory unavailable",
            Self::Backend => "cryptographic operation failed",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Default)]
struct Keys {
    inner: Zeroizing<Key>,
    outer: Zeroizing<Key>,
    mac: Zeroizing<Key>,
}

impl Keys {
    // Fill the final zeroizing buffers directly, including on partial failure.
    fn derive(&mut self, master: &Key, salt: &[u8; SALT_LEN]) -> Result<(), Error> {
        evp::kmac(master, b"cascade-v1-xchacha20", [salt], &mut self.inner)?;
        evp::kmac(master, b"cascade-v1-aes256ctr", [salt], &mut self.outer)?;
        evp::kmac(master, b"cascade-v1-mac", [salt], &mut self.mac)
    }

    fn tag(&self, body: &[u8], aad: &[u8], out: &mut Tag) -> Result<(), Error> {
        let len = u64::try_from(aad.len())
            .map_err(|_| Error::Size)?
            .to_be_bytes();
        let (version, fields) = body.split_at_checked(1).ok_or(Error::Authentication)?;
        // 'fields' is salt || XChaCha nonce || CTR IV || ciphertext.
        evp::kmac(&self.mac, b"", [version, &len, aad, fields], out)
    }
}

struct Header<'a> {
    salt: &'a [u8; SALT_LEN],
    nonce: &'a [u8; NONCE_LEN],
    iv: &'a [u8; IV_LEN],
}

impl<'a> Header<'a> {
    fn parse(material: &'a [u8]) -> Result<Self, Error> {
        let (salt, rest) = material.split_first_chunk().ok_or(Error::Authentication)?;
        let (nonce, rest) = rest.split_first_chunk().ok_or(Error::Authentication)?;
        let iv = rest.try_into().map_err(|_| Error::Authentication)?;
        Ok(Self { salt, nonce, iv })
    }
}

fn buffer(len: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    out.try_reserve_exact(len).map_err(|_| Error::Size)?;
    out.resize(len, 0);
    Ok(out)
}

fn record_len(len: usize) -> Result<usize, Error> {
    // XChaCha20's IETF counter limit. Reject oversized input before allocation.
    const MAX_BYTES: u64 = (u32::MAX as u64) * 64;
    if u64::try_from(len).map_err(|_| Error::Size)? > MAX_BYTES {
        return Err(Error::Size);
    }
    len.checked_add(OVERHEAD).ok_or(Error::Size)
}

fn xchacha(
    key: &Key,
    nonce: &[u8; NONCE_LEN],
    input: &[u8],
    output: &mut [u8],
) -> Result<(), Error> {
    XChaCha20::new(key.into(), nonce.into())
        .try_apply_keystream_b2b(input, output)
        .map_err(|_| Error::Size)
}

/// Seal one message with fresh OS-generated salt, nonce and IV.
/// The same AAD bytes must be provided to [open].
pub fn seal(master: &Key, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
    // One OS draw of 72 independent random bytes, partitioned as 32, 24, 16.
    let mut material = [0u8; MATERIAL_LEN];
    getrandom::fill(&mut material).map_err(|_| Error::Randomness)?;
    seal_with_material(master, plaintext, aad, &material)
}

// Private to prevent callers from selecting or replaying encryption randomness.
fn seal_with_material(
    master: &Key,
    plaintext: &[u8],
    aad: &[u8],
    material: &Material,
) -> Result<Vec<u8>, Error> {
    let len = record_len(plaintext.len())?;
    let header = Header::parse(material)?;
    let mut keys = Keys::default();
    keys.derive(master, header.salt)?;
    let mut out = buffer(len)?;
    let (body, tag) = out.split_at_mut(len - TAG_LEN);
    body[0] = VERSION;
    body[1..HEADER_LEN].copy_from_slice(material);
    {
        let mut c1 = Zeroizing::new(buffer(plaintext.len())?);
        xchacha(&keys.inner, header.nonce, plaintext, &mut c1)?;
        evp::ctr(&keys.outer, header.iv, &c1, &mut body[HEADER_LEN..])?;
    }
    keys.tag(body, aad, tag.try_into().map_err(|_| Error::Backend)?)?;
    Ok(out)
}

/// Authenticate before allocating any decryption buffers or invoking a cipher.
/// Wrong keys, bad tags, unsupported versions and malformed records share one error.
/// The returned plaintext is wiped on drop. Avoid making unprotected copies.
pub fn open(master: &Key, record: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let len = record
        .len()
        .checked_sub(OVERHEAD)
        .ok_or(Error::Authentication)?;
    if record[0] != VERSION || record_len(len).is_err() {
        return Err(Error::Authentication);
    }
    let (body, tag) = record.split_at(record.len() - TAG_LEN);
    let supplied: &Tag = tag.try_into().map_err(|_| Error::Authentication)?;
    let header = Header::parse(&body[1..HEADER_LEN])?;
    let mut keys = Keys::default();
    keys.derive(master, header.salt)?;
    let mut expected = Zeroizing::new([0u8; TAG_LEN]);
    keys.tag(body, aad, &mut expected)?;
    if !evp::tags_equal(&expected, supplied) {
        return Err(Error::Authentication);
    }
    decrypt_authenticated(&keys, header, &body[HEADER_LEN..])
}

fn decrypt_authenticated(
    keys: &Keys,
    header: Header<'_>,
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>, Error> {
    #[cfg(test)]
    tests::DECRYPTIONS.with(|n| n.set(n.get() + 1));
    let mut c1 = Zeroizing::new(buffer(ciphertext.len())?);
    evp::ctr(&keys.outer, header.iv, ciphertext, &mut c1)?;
    let mut plaintext = Zeroizing::new(buffer(ciphertext.len())?);
    xchacha(&keys.inner, header.nonce, &c1, &mut plaintext)?;
    Ok(plaintext)
}
