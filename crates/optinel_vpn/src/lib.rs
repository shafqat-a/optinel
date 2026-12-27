//! VPN policy, profile management and device-bound transport for Optinel.
mod dns;
mod manager;
mod profile;
mod provider;
pub use manager::{Manager, Snapshot, Status};
pub use provider::{Link, Secrets, import_profile};
mod store;
pub use profile::{Auth, Import, Kind, Profile};
pub use store::Store;
mod route;
mod sessions;
mod transport;

pub use sessions::{Session, State, Tunnel, authorize, reconcile, sessions, stop_session};
pub use transport::{Stream, connect};

pub use route::Route;
pub use uuid::Uuid;

#[cfg(test)]
mod tests;
