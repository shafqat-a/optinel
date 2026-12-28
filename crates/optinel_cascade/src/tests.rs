use super::*;
use hex_literal::hex;
use std::cell::Cell;

thread_local! {
    pub(super) static DECRYPTIONS: Cell<usize> = const { Cell::new(0) };
}

// Independent fixture generated using PyCryptodome 3.20.0. XChaCha20 begins
// at counter zero. AES-CTR takes the full initial IV as a big-endian counter.
const EXPECTED: [u8; 202] = hex!(
    "01202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e"
    "3f404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e"
    "5f60616263646566671b692a1b7dd7643e9aba334303e2b98f875745e723343f"
    "78a4a910c28aa4408997c15ce20d5ee6f0d426c3ed6b4b413d75d7ba13557b67"
    "5c7c9590ae19686300e846d3ed83b749f39f99d8e5a7659ee782720c0f028ca3"
    "744745ed5355341d3498eb9ef71a2bed5bd4ab37636c7f00f8200bfb734e9465"
    "e4ceaa6b0929e2c501bb"
);
const AAD: &[u8] = b"Optinel\0vault/v1\0";

#[test]
fn independent_wire_vector_matches_in_both_directions() {
    let key = std::array::from_fn(|i| i as u8);
    let material = std::array::from_fn(|i| (i + 32) as u8);
    let clear: Vec<u8> = (0..97).collect();
    let wire = seal_with_material(&key, &clear, AAD, &material).unwrap();
    assert_eq!(wire, EXPECTED);
    assert_eq!(open(&key, &EXPECTED, AAD).unwrap().as_slice(), clear);
}

#[test]
fn invalid_records_never_enter_the_decryption_path() {
    DECRYPTIONS.set(0);
    let key = std::array::from_fn(|i| i as u8);
    let mut wire = EXPECTED;
    for i in 0..wire.len() {
        for bit in 0..8 {
            wire[i] ^= 1 << bit;
            assert_eq!(open(&key, &wire, AAD).err(), Some(Error::Authentication));
            wire[i] ^= 1 << bit;
        }
        assert!(open(&key, &wire[..i], AAD).is_err());
    }
    assert!(open(&key, &wire, b"changed").is_err());
    assert!(open(&[0; 32], &wire, AAD).is_err());
    assert_eq!(DECRYPTIONS.get(), 0);
    drop(open(&key, &wire, AAD).unwrap());
    assert_eq!(DECRYPTIONS.get(), 1);
}

#[test]
fn arithmetic_limits_are_checked_before_allocating() {
    assert_eq!(record_len(0), Ok(OVERHEAD));
    assert_eq!(record_len(usize::MAX), Err(Error::Size));
    if let Ok(too_long) = usize::try_from(1u64 << 38) {
        assert_eq!(record_len(too_long), Err(Error::Size));
    }
}

#[test]
fn drop_wipes_both_the_chacha_core_and_buffered_keystream() {
    fn requires_wipe<T: zeroize::ZeroizeOnDrop>() {}
    requires_wipe::<XChaCha20>();
    requires_wipe::<Zeroizing<Key>>();
    requires_wipe::<Zeroizing<Vec<u8>>>();
}
