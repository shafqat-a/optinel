use optinel_cascade::{Error, OVERHEAD, open, seal};

const MASTER: [u8; 32] = [0x4a; 32];
const AAD: &[u8] = b"vault\0account/1";
const MESSAGE: &[u8] = b"\x00test secret\xff\0";

#[test]
fn round_trip_empty_and_block_boundaries_with_and_without_aad() {
    for size in [0, 1, 15, 16, 17, 31, 32, 63, 64, 65, 1024, 65537] {
        let bytes: Vec<_> = (0..size).map(|i| (i % 251) as u8).collect();
        for aad in [&[][..], AAD] {
            let record = seal(&MASTER, &bytes, aad).unwrap();
            assert_eq!(record[0], 1);
            assert_eq!(record.len(), size + 105);
            let clear = open(&MASTER, &record, aad).unwrap();
            assert_eq!(clear.as_slice(), bytes);
        }
    }
}

#[test]
fn each_seal_refreshes_salt_nonce_iv_and_ciphertext() {
    let a = seal(&MASTER, MESSAGE, AAD).unwrap();
    let b = seal(&MASTER, MESSAGE, AAD).unwrap();
    for range in [
        1..33,
        33..57,
        57..73,
        73..a.len() - 32,
        a.len() - 32..a.len(),
    ] {
        assert_ne!(&a[range.clone()], &b[range]);
    }
}

fn reject(key: &[u8; 32], record: &[u8], aad: &[u8]) {
    assert_eq!(open(key, record, aad).err(), Some(Error::Authentication));
}

#[test]
fn rejects_wrong_key_missing_aad_added_bytes_and_every_truncation() {
    let mut record = seal(&MASTER, MESSAGE, AAD).unwrap();
    reject(&[0x11; 32], &record, AAD);
    reject(&MASTER, &record, &[]);
    reject(&MASTER, &record, &AAD[..AAD.len() - 1]);
    for end in 0..record.len() {
        reject(&MASTER, &record[..end], AAD);
    }
    record.push(0);
    reject(&MASTER, &record, AAD);
    for len in 0..=OVERHEAD {
        reject(&MASTER, &vec![0u8; len], &[]);
    }
}

#[test]
fn every_single_bit_in_version_salt_nonce_iv_ciphertext_tag_and_aad_is_authenticated() {
    for message in [MESSAGE, &[][..]] {
        let mut record = seal(&MASTER, message, AAD).unwrap();
        for i in 0..record.len() {
            for bit in 0..8 {
                record[i] ^= 1 << bit;
                reject(&MASTER, &record, AAD);
                record[i] ^= 1 << bit;
            }
        }
        let mut aad = AAD.to_vec();
        for i in 0..aad.len() {
            for bit in 0..8 {
                aad[i] ^= 1 << bit;
                reject(&MASTER, &record, &aad);
                aad[i] ^= 1 << bit;
            }
        }
        assert_eq!(open(&MASTER, &record, AAD).unwrap().as_slice(), message);
    }
}
