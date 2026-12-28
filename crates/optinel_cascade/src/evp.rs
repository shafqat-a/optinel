//! The complete native boundary. All keys, IVs and outputs are size checked.
use crate::{Error, Key, TAG_LEN, Tag};
use std::ffi::{c_int, c_void};

#[repr(C)]
struct Part {
    bytes: *const u8,
    len: usize,
}

unsafe extern "C" {
    fn optinel_kmac256(
        key: *const u8,
        custom: *const u8,
        custom_len: usize,
        parts: *const Part,
        count: usize,
        out: *mut u8,
    ) -> c_int;
    fn optinel_aes256ctr(
        key: *const u8,
        iv: *const u8,
        input: *const u8,
        output: *mut u8,
        len: usize,
    ) -> c_int;
    fn CRYPTO_memcmp(a: *const c_void, b: *const c_void, len: usize) -> c_int;
}

pub(super) fn kmac<const N: usize>(
    key: &Key,
    custom: &[u8],
    chunks: [&[u8]; N],
    out: &mut Tag,
) -> Result<(), Error> {
    let parts = chunks.map(|slice| Part {
        bytes: slice.as_ptr(),
        len: slice.len(),
    });
    // SAFETY: key and output are 32 bytes each. All slice lengths come directly
    // from live borrows. EVP reads the inputs synchronously and retains none.
    let ok = unsafe {
        optinel_kmac256(
            key.as_ptr(),
            custom.as_ptr(),
            custom.len(),
            parts.as_ptr(),
            N,
            out.as_mut_ptr(),
        )
    };
    status(ok)
}

pub(super) fn ctr(key: &Key, iv: &[u8; 16], input: &[u8], out: &mut [u8]) -> Result<(), Error> {
    if input.len() != out.len() {
        return Err(Error::Backend);
    }
    // SAFETY: key and IV have the required sizes. Disjoint slices are valid
    // for the same byte count. The C wrapper uses CTR with no buffering.
    let ok = unsafe {
        optinel_aes256ctr(
            key.as_ptr(),
            iv.as_ptr(),
            input.as_ptr(),
            out.as_mut_ptr(),
            input.len(),
        )
    };
    status(ok)
}

pub(super) fn tags_equal(a: &Tag, b: &Tag) -> bool {
    // SAFETY: both pointers refer to exactly TAG_LEN initialized bytes.
    unsafe { CRYPTO_memcmp(a.as_ptr().cast(), b.as_ptr().cast(), TAG_LEN) == 0 }
}

fn status(result: c_int) -> Result<(), Error> {
    match result {
        1 => Ok(()),
        _ => Err(Error::Backend),
    }
}
