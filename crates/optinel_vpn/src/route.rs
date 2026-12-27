use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A ticket is an opaque reference to one authorization in this process.
/// Only the saved rule may be written to the connection database or exported.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    #[default]
    System,
    Ask,
    Require(Uuid),
    Session {
        required: Option<Uuid>,
        ticket: Uuid,
    },
}

impl Route {
    pub fn is_system(&self) -> bool {
        *self == Self::System
    }

    pub fn saved(self) -> Self {
        match self {
            Self::Session { required, .. } => required.map_or(Self::Ask, Self::Require),
            rule => rule,
        }
    }

    /// A new transport always needs its own ticket. An open tab cannot be
    /// silently moved onto a different saved rule by an edit or sync.
    pub fn for_reopen(self, latest: Self) -> Result<Self> {
        ensure!(
            self.saved() == latest.saved(),
            "The saved network route changed. Reopen this connection to use its new route."
        );
        Ok(latest.saved())
    }

    pub fn required(self) -> Option<Uuid> {
        match self.saved() {
            Self::Require(id) => Some(id),
            _ => None,
        }
    }

    pub fn ticket(self) -> Option<Uuid> {
        match self {
            Self::Session { ticket, .. } => Some(ticket),
            _ => None,
        }
    }

    pub(crate) fn select(self, profile: Uuid, ticket: Uuid) -> Result<Self> {
        ensure!(
            self == Self::Ask || self == Self::Require(profile),
            "This VPN does not match the saved network route."
        );
        Ok(Self::Session {
            required: self.required(),
            ticket,
        })
    }
}
