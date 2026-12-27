//! Built-in, opt-in credential provider for Optinel. Only a user gesture can
//! initiate a request. No account tokens or user-provided programs are accepted.
mod link;
mod provider;
pub use provider::{Item, Resolved, Vault, items, password, resolve, valid_label, vaults};
mod process;
pub use process::{Cancel, installed};
pub use link::{Link, Mode, valid_reference};

/// Always safe for notices and logs. Never forward an argument, CLI output or
/// serde error, all of which could contain credentials.
#[derive(Copy, Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error(
        "Enter a field reference such as op://vault/item/password. For special characters use IDs."
    )]
    Reference,
    #[error("Enter a 1Password account ID or sign-in address, or leave it blank.")]
    Account,
    #[error(
        "Install 1Password CLI 2 and turn on CLI integration in 1Password → Settings → Developer."
    )]
    Missing,
    #[error(
        "1Password could not complete the request. Unlock the app and check CLI integration, the account and the selected field."
    )]
    Unavailable,
    #[error("1Password did not respond in time. Try again when the app is unlocked.")]
    Timeout,
    #[error("The 1Password request was cancelled.")]
    Cancelled,
    #[error("1Password returned invalid or oversized data.")]
    Invalid,
    #[error("No usable username was found. For a manual username link the password only.")]
    Username,
    #[error("The selected field is empty or unusable as a password.")]
    Password,
    #[error(
        "Select the private key field of a 1Password SSH Key item. The key must be usable without a separate passphrase."
    )]
    PrivateKey,
}

#[cfg(test)]
mod tests;
