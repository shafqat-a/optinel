//! Built-in, opt-in credential providers for Optinel. Only a user gesture can
//! initiate a request. No account tokens or user-provided programs are accepted.
mod link;
mod lastpass;
pub use lastpass::lastpass_items;
mod provider;
pub use provider::{Item, Resolved, Vault, items, password, resolve, valid_label, vaults};
mod process;
pub use process::{Cancel, installed};
pub use link::{Link, Mode, Provider, valid_reference};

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
    #[error("The request was cancelled.")]
    Cancelled,
    #[error("The password manager returned invalid or oversized data.")]
    Invalid,
    #[error("No usable username was found. For a manual username link the password only.")]
    Username,
    #[error("The selected field is empty or unusable as a password.")]
    Password,
    #[error(
        "Select the private key field of a 1Password SSH Key item. The key must be usable without a separate passphrase."
    )]
    PrivateKey,
    #[error("Enter a LastPass account email, or choose Browse to use your CLI account.")]
    LastPassAccount,
    #[error("Use the numeric LastPass item ID. Choose a Login or Password only link.")]
    LastPassId,
    #[error("Install LastPass CLI 1.6.2 or later to use this plugin.")]
    LastPassMissing,
    #[error("Sign in with lpass login in a terminal, then try again.")]
    LastPassLocked,
    #[error("The active LastPass account does not match this link. Check your CLI login.")]
    LastPassMismatch,
    #[error(
        "LastPass could not read this item. Check the item ID, CLI session, network and reprompt settings."
    )]
    LastPassUnavailable,
    #[error("Could not list LastPass items. Check your CLI session and network.")]
    LastPassList,
    #[error("LastPass did not respond in time. Check the network and try again.")]
    LastPassTimeout,
}

#[cfg(test)]
mod tests;
