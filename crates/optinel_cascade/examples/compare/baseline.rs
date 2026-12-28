//! Benchmark-only AES-256-GCM baseline using Optinel's aes-gcm release.
//! The delivery format here is nonce || ciphertext || tag, without text encoding.
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, Tag, aead::AeadInPlace};
use optinel_cascade::{Error, Key};
use zeroize::Zeroizing;

const NONCE: usize = 12;
const TAG: usize = 16;
pub const OVERHEAD: usize = NONCE + TAG;

pub fn seal(key: &Key, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut nonce).map_err(|_| Error::Randomness)?;
    let cipher = Aes256Gcm::new(key.into());
    let len = plaintext.len().checked_add(OVERHEAD).ok_or(Error::Size)?;
    let mut record = Zeroizing::new(Vec::with_capacity(len));
    record.extend_from_slice(&nonce);
    record.extend_from_slice(plaintext);
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&nonce), aad, &mut record[NONCE..])
        .map_err(|_| Error::Backend)?;
    record.extend_from_slice(&tag);
    Ok(std::mem::take(&mut record))
}

pub fn open(key: &Key, record: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    if record.len() < OVERHEAD {
        return Err(Error::Authentication);
    }
    let (body, tag) = record.split_at(record.len() - TAG);
    let (nonce, input) = body.split_at(NONCE);
    let mut clear = Zeroizing::new(input.to_vec());
    Aes256Gcm::new(key.into())
        .decrypt_in_place_detached(
            Nonce::from_slice(nonce),
            aad,
            &mut clear,
            Tag::from_slice(tag),
        )
        .map_err(|_| Error::Authentication)?;
    Ok(clear)
}

#[test]
fn baseline_checks_nonce_ciphertext_tag_and_aad() {
    let key = [0x81; 32];
    let msg = b"example";
    let aad = b"record";
    let mut record = seal(&key, msg, aad).unwrap();
    assert_eq!(open(&key, &record, aad).unwrap().as_slice(), msg);
    assert!(open(&key, &record, b"wrong").is_err());
    for i in 0..record.len() {
        for bit in 0..8 {
            record[i] ^= 1 << bit;
            assert!(open(&key, &record, aad).is_err());
            record[i] ^= 1 << bit;
        }
    }
}
