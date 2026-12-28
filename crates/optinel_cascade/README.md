# Optinel cascade-v1

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

This Rust module implements the Encrypt-then-MAC record format used in new Optinel vault writes. It also builds independently. See the [desktop guide](../../docs/vault-security.md) for compatibility, migration and recovery. The comparison harness uses synthetic inputs only.

## Security scope

**The complete composition and desktop integration have not received an independent audit.** Authentication covers the header, AAD length, AAD and final ciphertext. The reader checks the entire tag before running either cipher. Both ciphers and the MAC ultimately rely on one master key. Exposure of that key affects every layer. Adding two 256-bit ciphers does not establish 512-bit security or guarantee a lifetime.

This is a symmetric record format. Device enrollment, post-quantum key delivery, password hardening, revocation and backup recovery are separate concerns. A valid old record can be replayed unless the caller independently enforces freshness. Treat the record length as public. The caller should encode the intended vault, entry, field, revision and context unambiguously in AAD, then reconstruct that expected AAD from trusted state.

### Library boundary

* OpenSSL 3 implements [KMAC256](https://docs.openssl.org/3.5/man7/EVP_MAC-KMAC/), AES-256-CTR and [constant-time comparison](https://docs.openssl.org/3.5/man3/CRYPTO_memcmp/). The small C adapter invokes EVP and releases its contexts. The binding validates lengths before crossing the native boundary.
* [RustCrypto ChaCha20](https://docs.rs/chacha20/0.10.2/chacha20/) implements XChaCha20. Its core and buffered keystream have zeroization enabled. The benchmark uses RustCrypto `aes-gcm` 0.10.3, the same release used by Optinel.
* The [OpenSSL review](https://openssl-library.org/post/2024-05-02-ostif/) and [RustCrypto review](https://www.nccgroup.com/research/public-report-rustcrypto-aesgcm-and-chacha20pluspoly1305-implementation-review/) document independent work on those libraries. Their scope is limited. They do not certify every current version, this binding or the combined protocol.
* `getrandom` obtains 72 fresh bytes from the OS per encryption. The public API never accepts caller-chosen randomness. The module uses fixed-size zeroizing subkey buffers and wipes the intermediate C1 on both paths. Decryption returns a `Zeroizing<Vec<u8>>` and wipes its temporary buffers even on error. The caller owns the master key, input plaintext and any copies. Wiping cannot guarantee removal from registers, crash dumps, swap or a compromised process.

## Wire format

Version 1 fixes every parameter. Multi-byte lengths and the full AES counter are big-endian. AAD stays outside the record. There is no text encoding or padding. A plaintext of `n` bytes produces `n + 105` bytes.

| Byte range (end excluded) | Bytes | Field |
| --- | ---: | --- |
| 0..1 | 1 | Version `0x01` |
| 1..33 | 32 | Salt |
| 33..57 | 24 | XChaCha20 nonce |
| 57..73 | 16 | AES-256-CTR initial counter |
| 73..73+n | n | Outer ciphertext C2 |
| 73+n..105+n | 32 | KMAC256 tag |

For each 32-byte subkey, use [NIST SP 800-185](https://csrc.nist.gov/pubs/sp/800/185/final) KMAC256 with the master key as K, salt as X, 256 output bits as L and the exact ASCII label as the customization string S. Labels have no terminating NUL. The authentication tag uses an empty customization string. KMAC uses fixed output mode throughout.

```text
K_inner = KMAC256(master_key, salt, 256, "cascade-v1-xchacha20")
K_outer = KMAC256(master_key, salt, 256, "cascade-v1-aes256ctr")
K_mac   = KMAC256(master_key, salt, 256, "cascade-v1-mac")
C1      = XChaCha20(K_inner, nonce_inner, plaintext)  [initial counter 0]
C2      = AES-256-CTR(K_outer, iv_outer, C1)
M       = version || u64be(AAD byte count) || AAD || salt || nonce_inner || iv_outer || C2
tag     = KMAC256(K_mac, M, 256, "")
```

The reader rejects short input, unsupported versions, invalid lengths, wrong keys, modified data and mismatched AAD. It never retries a different algorithm. An empty message still has an authenticated 105-byte record. Apply an application-specific size limit before reading an untrusted record into memory.

## Build and verify

Use Rust 2024, a C compiler, pkg-config and OpenSSL 3 development headers. Tested on Ubuntu amd64 with Rust 1.97.0. From the module directory run the following commands.

```sh
cargo test --locked --all-targets
cargo test --locked --release --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --release --example compare > timings.csv
python3 examples/summarize.py timings.csv
```

The byte-for-byte fixture in `src/tests.rs` comes from an independent PyCryptodome 3.20.0 calculation with public synthetic inputs. Tests cover empty payloads, binary AAD, block boundaries, independent salt, nonce and IV generation, every truncation of a valid example, every single-bit change to sample records and AAD, and authentication before decryption.

## API

Use `seal(&key, plaintext, aad)` and `open(&key, &record, aad)`. Pass a high-entropy 32-byte key. A human password needs a separate password KDF and key management design. The example uses disposable data.

```rust
use optinel_cascade::{Error, seal, open};
use zeroize::Zeroizing;

fn example() -> Result<(), Error> {
    let mut key = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *key).map_err(|_| Error::Randomness)?;
    let aad = b"example/vault/entry/field/revision-1";
    let record = seal(&key, b"synthetic message", aad)?;
    let clear = open(&key, &record, aad)?;
    assert_eq!(clear.as_slice(), b"synthetic message");
    Ok(())
}
```

## Benchmark method

The single-threaded release example measures 100 encryptions and 100 authenticated decryptions for **each** scheme at **each** of 32 B, 1 KiB, 4 KiB and 1 MiB. It discards 20 warm-up pairs per size and alternates which scheme runs first. Every decrypted result is checked. The output contains only timing and size data.

Both implementations use fresh OS randomness, separate random 256-bit master keys, identical plaintext and identical 32-byte AAD. Timed work includes record construction, allocation, key setup, per-record KMAC derivation where specified, authentication and internal cleanup. Random input generation, password KDFs, database work, external encoding, final comparison and dropping the returned plaintext are outside the timer. GCM stores a 12-byte nonce and 16-byte tag. This compares binary record operations and does not predict full application latency or measure cryptographic strength.

## Native build

Use a C compiler, pkg-config and OpenSSL 3 development headers. Ubuntu packages include **build-essential**, **pkg-config** and **libssl-dev**. If libcrypto has no pkg-config entry, set OPENSSL_DIR to the prefix containing include and lib, or set OPENSSL_INCLUDE_DIR and OPENSSL_LIB_DIR separately. The OpenSSL 3 runtime and its KMAC provider must be available on the target machine.
