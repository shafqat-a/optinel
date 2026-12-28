//! A bounded RouterOS client. Commands, properties and writable operations
//! are defined here. UI text and server responses never become commands.
mod api;
mod client;
pub use client::Client;
mod change;
mod columns;
mod traffic;
pub use columns::{Columns, compare};
pub use traffic::Traffic;
mod command;
mod menu;
mod rest;

pub use change::{Action, Change};
use command::Command;

const MAX_REPLY: usize = 4 * 1024 * 1024;
const MAX_ROWS: usize = 8192;
const MAX_WORD: usize = 32 * 1024;
mod profile;
pub use menu::{Row, Section};
pub use profile::{Profile, Protocol, WINBOX_PORT};

#[derive(Debug, Clone, Copy, Eq, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("Enter a router IP address or DNS name without a scheme, path or port.")]
    Address,
    #[error("Use a port between 1 and 65535.")]
    Port,
    #[error("Enter a username without a colon or control characters.")]
    Username,
    #[error("Check the router name. Use up to 96 characters.")]
    Name,
    #[error("Check the password length and remove control characters.")]
    Password,
    #[error("The VPN route changed or is unavailable. Check Network and reconnect to the router.")]
    Route,
    #[error("WinBox cannot enforce this VPN. Use the built-in client.")]
    ExternalRoute,
    #[error("Select a readable PEM file containing the trusted router CA certificate.")]
    Ca,
    #[error("TLS verification failed. Check the hostname, certificate, CA and service port.")]
    Tls,
    #[error("The router did not answer. Check the address, service and port.")]
    Connect,
    #[error("The router stopped responding. Check the connection and refresh.")]
    Timeout,
    #[error("The connection closed. Refresh or reconnect to the router.")]
    Closed,
    #[error("Login failed. Check the account, password and RouterOS service permissions.")]
    Login,
    #[error("The router rejected this operation. Check permissions and field values.")]
    Rejected,
    #[error("No such RouterOS menu or record. Check the service, version and installed packages.")]
    Unavailable,
    #[error("Unexpected router reply. Check the service and port.")]
    Protocol,
    #[error("The reply is too large for this view.")]
    Limit,
    #[error("The router changed since this view was loaded. Refresh and review the change.")]
    Stale,
    #[error("The connection was interrupted. Refresh to verify the change before trying again.")]
    Unconfirmed,
    #[error("{0}")]
    Invalid(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_tests;
#[cfg(all(test, target_os = "linux"))]
mod tls_tests;
