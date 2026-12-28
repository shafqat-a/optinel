# Optinel vault security

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

**New local secrets and password-protected connection exports use Cascade v1.** Existing AES-GCM records remain readable. Unlocking the vault does not bulk-convert its records. Older versions cannot open new records or new protected exports.

## Upgrade a vault

1. Keep your master key somewhere safe. A remembered unlock file alone cannot recover a vault on another device.
2. Close Optinel and keep a protected backup of the entire profile, including the database, settings and verification file. For a portable installation, copy the whole `data/` directory while the app is closed. Keep backups offline and private. Old profiles can include plain-text tokens and an unlock file protected by an application-wide key.
3. Reopen this version, unlock the vault, and select **Keychain → Security**. Enter your current master key and choose **Upgrade and verify**. You can cancel before confirming.
4. Check the result. Optinel reports how many database rows it examined and changed. A repeat check authenticates existing Cascade records and skips rewriting them. Your master key stays the same.

The upgrade includes [MikroTik profiles and their optional passwords](mikrotik.md), saved connection passwords, embedded private keys, passphrases, one-time password seeds, sign-in scripts, extension secrets, Keychain fields, external-manager references, cached team keys, saved sync conflicts, and AI provider keys, headers and proxy URLs. It also checks local WebDAV and proxy credentials, the master key verifier, remembered unlock and account session. It never fetches passwords from 1Password or LastPass.

### Recovery

A wrong password stops the operation. If a database record cannot be verified or written, the SQLite transaction rolls back. A missing or damaged secret must be corrected from a known-good copy. Never turn an invalid ciphertext into a new password. Settings, the verifier and the device files are separate from the database transaction. The existing password works throughout a same-key upgrade. If one of the file updates is pending, fix file permissions or unlock the system credential store and retry.

To revert to an older app, exit Optinel and restore the complete matching backup. Restoring it replaces changes made since the backup. Conversion does not erase old backup files, SQLite free pages, journal files, operating-system snapshots or other existing copies.

## Protection boundaries

- **Local records** use Argon2id version 19 with a 16-byte salt, 64 MiB of memory, three iterations, one lane and 32 bytes of output. Each sealed message uses a fresh random 32-byte salt, 24-byte XChaCha20 nonce and 16-byte AES counter. KMAC256 derives separate keys for XChaCha20, AES-256-CTR and authentication. The 32-byte KMAC tag is verified before either cipher runs.
- **Formats** use `ENC:C1:` for local records, `ENC:CX1:` for exports and `OPTINELKDF3:` for verification. The base64 body holds a role byte, the Argon2id salt and the binary Cascade record. The authenticated data binds the domain, prefix, role and salt. Roles distinguish Keychain fields and other uses. This does not prevent replay of an older valid value or substitution within one role. Treat database integrity and backups separately.
- **Automatic unlock** on Linux requires an unlocked Secret Service. A new unlock file uses an independent random 256-bit OS-held key. The account session uses another key and a separate domain because login can precede vault unlock. If secure persistence is unavailable, enter credentials manually. The desktop never writes a new fixed-key copy. Enable **Require master key on startup** to keep the unlock secret out of persistent storage.
- **Other systems** retain their own security models. Shared sync and team protocols keep their compatible AES-GCM formats. External password managers, VPN providers, original key files, router configuration, metadata and transport protocols remain separate. Protection at rest cannot protect a compromised, unlocked desktop.

This is a custom symmetric construction. It has no independent audit of the complete composition or application integration. Neither a 512-bit security claim nor a 100-year post-quantum guarantee follows from using two ciphers. Cascade v1 does not implement post-quantum key exchange.

See the [implementation and wire specification](https://github.com/shafqat-a/optinel/tree/optinel/crates/optinel_cascade) for test vectors, precise key derivation and library details.
