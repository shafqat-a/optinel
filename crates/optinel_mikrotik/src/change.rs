mod validate;
use validate::validate;
use crate::{Command, Error, Result, Row, Section};
use Section::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Add,
    Edit,
    Enable,
    Disable,
    Remove,
}

impl Action {
    pub fn title(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Edit => "Edit",
            Self::Enable => "Enable",
            Self::Disable => "Disable",
            Self::Remove => "Remove",
        }
    }
}

impl Section {
    pub fn editable(self) -> &'static [&'static str] {
        match self {
            Identity => &["name"],
            Addresses => &["address", "interface", "comment"],
            Routes => &["dst-address", "gateway", "distance", "comment"],
            Dhcp => &["address", "mac-address", "server", "comment"],
            Lists => &["list", "address", "comment"],
            Queues => &["name", "target", "max-limit", "comment"],
            Interfaces => &["name", "mtu", "comment"],
            Vlans => &["name", "vlan-id", "interface", "comment"],
            Bridges => &["name", "comment"],
            Firewall => &[
                "src-address",
                "dst-address",
                "protocol",
                "dst-port",
                "comment",
            ],
            Nat => &[
                "src-address",
                "dst-address",
                "protocol",
                "dst-port",
                "to-addresses",
                "to-ports",
                "comment",
            ],
            Dns => &["name", "address", "ttl", "comment"],
            Arp => &["address", "mac-address", "interface", "comment"],
            _ => &[],
        }
    }

    pub fn can_add(self) -> bool {
        matches!(
            self,
            Addresses | Routes | Dhcp | Lists | Queues | Vlans | Dns | Arp
        )
    }

    pub fn can_change(self, action: Action, row: Option<&Row>) -> bool {
        if action == Action::Add {
            return row.is_none() && self.can_add();
        }
        let Some(r) = row else {
            return false;
        };
        if self == Identity {
            return action == Action::Edit && !r.get("name").is_empty();
        }
        if self.editable().is_empty() || !valid_id(r.get(".id")) || r.flag("dynamic") {
            return false;
        }
        if self == Dns && !matches!(r.get("type"), "" | "A" | "AAAA") {
            return false;
        }
        match action {
            Action::Edit => true,
            Action::Enable => r.flag("disabled"),
            Action::Disable => !r.flag("disabled"),
            Action::Remove => self.can_add(),
            Action::Add => false,
        }
    }
}

/// A validated, immutable change with its precondition. The client checks this
/// again immediately before sending. RouterOS has no compare-and-swap here.
#[derive(Clone)]
pub struct Change {
    command: Command,
    original: Option<Row>,
}

impl Change {
    pub fn new(
        section: Section,
        action: Action,
        row: Option<&Row>,
        values: &[(&str, &str)],
    ) -> Result<Self> {
        if !section.can_change(action, row) {
            return Err(Error::Invalid("This record cannot be changed here."));
        }
        let mut cmd = Command::list(section);
        cmd.action = Some(action);
        cmd.id = row
            .filter(|_| section != Identity)
            .map(|r| r.get(".id").to_owned());
        match action {
            Action::Add | Action::Edit => {
                cmd.values = validate(section, row, values)?;
            }
            _ if !values.is_empty() => return Err(Error::Protocol),
            Action::Disable | Action::Enable => {
                cmd.values
                    .insert("disabled", (action == Action::Disable).to_string());
            }
            Action::Remove => {}
        }
        Ok(Self {
            command: cmd,
            original: row.cloned(),
        })
    }

    pub fn section(&self) -> Section {
        self.command.section
    }
    pub fn action(&self) -> Action {
        self.command.action.expect("validated change")
    }
    pub fn original(&self) -> Option<&Row> {
        self.original.as_ref()
    }
    pub fn values(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.command.values.iter().map(|(k, v)| (*k, v.as_str()))
    }
    pub(crate) fn command(&self) -> &Command {
        &self.command
    }

    pub(crate) fn matches(&self, current: &[Row]) -> bool {
        let Some(old) = self.original() else {
            return true;
        };
        let mut found = current
            .iter()
            .filter(|row| row.get(".id") == old.get(".id"));
        let Some(new) = found.next() else {
            return false;
        };
        found.next().is_none()
            && self.section().can_change(self.action(), Some(new))
            && self
                .section()
                .columns()
                .filter(|k| !volatile(k))
                .all(|key| old.get(key) == new.get(key))
    }
}

fn volatile(key: &str) -> bool {
    matches!(
        key,
        "running"
            | "active"
            | "last-seen"
            | "expires-after"
            | "active-address"
            | "status"
            | "host-name"
            | "bytes"
            | "packets"
            | "rx-byte"
            | "tx-byte"
            | "rx-packet"
            | "tx-packet"
            | "rx-error"
            | "tx-error"
            | "rx-drop"
            | "tx-drop"
    )
}

fn valid_id(id: &str) -> bool {
    id.strip_prefix('*')
        .is_some_and(|s| !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Change {
    /// The desktop tour operates on its own snapshot, without a client.
    pub fn preview(&self, rows: &mut Vec<Row>) -> Result<()> {
        if !self.matches(rows) {
            return Err(Error::Stale);
        }
        let index = if let Some(old) = self.original() {
            rows.iter()
                .position(|r| r.get(".id") == old.get(".id"))
                .ok_or(Error::Stale)?
        } else {
            let mut new = Row::default();
            let next = rows
                .iter()
                .filter_map(|r| u64::from_str_radix(r.get(".id").strip_prefix('*')?, 16).ok())
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(Error::Limit)?;
            new.insert(self.section(), ".id", format!("*{next:X}"));
            rows.push(new);
            rows.len() - 1
        };
        if self.action() == Action::Remove {
            rows.remove(index);
            return Ok(());
        }
        for (key, v) in self.values() {
            rows[index].insert(self.section(), key, v.into());
        }
        if self.section() == Interfaces && rows[index].flag("disabled") {
            rows[index].insert(Interfaces, "running", "false".into());
        }
        Ok(())
    }
}
