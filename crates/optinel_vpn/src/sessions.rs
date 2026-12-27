use anyhow::{Result, bail, ensure};
use ipnet::IpNet;
use std::{
    collections::HashMap,
    net::{IpAddr, Shutdown, TcpStream},
    sync::{Arc, LazyLock, Mutex, MutexGuard, Weak, mpsc::SyncSender},
    time::{Duration, Instant},
};
use uuid::Uuid;

use crate::Route;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tunnel {
    pub profile: Uuid,
    pub activation: String,
    pub interface: String,
    pub index: u32,
    pub networks: Vec<IpNet>,
    pub dns: Vec<IpAddr>,
}

impl Tunnel {
    pub fn permits(&self, ip: IpAddr) -> bool {
        !ip.is_unspecified()
            && !ip.is_loopback()
            && !ip.is_multicast()
            && !matches!(ip, IpAddr::V4(addr) if addr.is_broadcast())
            && !matches!(ip, IpAddr::V6(addr) if addr.to_ipv4_mapped().is_some())
            && self.networks.iter().any(|net| net.contains(&ip))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum State {
    Starting,
    Connected,
    Ended,
    Blocked(String),
}

#[derive(Clone, Debug)]
pub struct Session {
    pub ticket: Uuid,
    pub connection: Option<i64>,
    pub name: String,
    pub profile: Uuid,
    pub state: State,
}

struct Grant {
    session: Session,
    tunnel: Tunnel,
    host: String,
    port: u16,
    sockets: HashMap<Uuid, TcpStream>,
    monitor: Weak<SyncSender<()>>,
    updated: Instant,
}

impl Grant {
    fn block(&mut self, message: String) {
        for (_, socket) in self.sockets.drain() {
            let _ = socket.shutdown(Shutdown::Both);
        }
        self.session.state = State::Blocked(message);
        self.updated = Instant::now();
    }

    fn valid(&self) -> bool {
        match self.session.state {
            State::Connected => true,
            State::Starting => self.updated.elapsed() < Duration::from_secs(300),
            State::Ended => self.updated.elapsed() < Duration::from_secs(60),
            State::Blocked(_) => false,
        }
    }
}

static GRANTS: LazyLock<Mutex<HashMap<Uuid, Grant>>> = LazyLock::new(Default::default);

fn grants() -> MutexGuard<'static, HashMap<Uuid, Grant>> {
    GRANTS.lock().expect("VPN session store poisoned")
}

fn normalize(host: &str) -> String {
    host.trim()
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

/// The grant covers exactly the first hop. Jump hosts and proxies cannot be
/// substituted by a background reconnect or by another saved connection.
pub fn authorize(
    rule: Route,
    tunnel: &Tunnel,
    connection: Option<i64>,
    name: &str,
    host: &str,
    port: u16,
) -> Result<Route> {
    ensure!(
        !host.trim().is_empty() && port != 0,
        "Check the destination and port."
    );
    ensure!(
        !tunnel.activation.is_empty() && tunnel.index != 0 && !tunnel.networks.is_empty(),
        "The VPN has no usable route."
    );
    if let Ok(ip) = normalize(host).parse() {
        ensure!(
            tunnel.permits(ip),
            "The destination is outside this VPN’s allowed networks."
        );
    } else {
        ensure!(
            tunnel.dns.iter().any(|ip| tunnel.permits(*ip)),
            "Add a DNS server inside this VPN’s allowed networks or use a numeric address."
        );
    }
    let ticket = Uuid::new_v4();
    let route = rule.select(tunnel.profile, ticket)?;
    let mut map = grants();
    map.retain(|_, grant| {
        grant.valid()
            || (matches!(grant.session.state, State::Blocked(_))
                && grant.updated.elapsed() < Duration::from_secs(900)
                && (connection.is_none() || connection != grant.session.connection))
    });
    map.insert(
        ticket,
        Grant {
            session: Session {
                ticket,
                connection,
                name: name.into(),
                profile: tunnel.profile,
                state: State::Starting,
            },
            tunnel: tunnel.clone(),
            host: normalize(host),
            port,
            sockets: HashMap::new(),
            monitor: Weak::new(),
            updated: Instant::now(),
        },
    );
    Ok(route)
}

pub fn sessions() -> Vec<Session> {
    let map = grants();
    let mut rows = map.values().collect::<Vec<_>>();
    rows.sort_unstable_by_key(|g| std::cmp::Reverse(g.updated));
    rows.into_iter()
        .filter(|g| match g.session.state {
            State::Starting | State::Connected => g.valid(),
            State::Blocked(_) => g.updated.elapsed() < Duration::from_secs(900),
            State::Ended => false,
        })
        .map(|g| g.session.clone())
        .collect()
}

pub fn stop_session(ticket: Uuid) {
    if let Some(mut grant) = grants().remove(&ticket) {
        grant.block("Session ended.".into());
    }
}

pub fn reconcile(profile: Uuid, observed: Option<&Tunnel>) {
    grants().retain(|_, grant| {
        if grant.tunnel.profile == profile && Some(&grant.tunnel) != observed && grant.valid() {
            if grant.session.state == State::Ended {
                return false;
            }
            grant.block("VPN disconnected or changed. Reconnect to start a new session.".into());
        }
        true
    });
}

impl Route {
    /// Read the state of this exact transport. A replacement session for the
    /// same connection or profile must never light up an old tab.
    pub fn session_state(self) -> Option<State> {
        let ticket = self.ticket()?;
        let map = grants();
        let grant = map.get(&ticket)?;
        if grant.session.state == State::Starting && !grant.valid() {
            return Some(State::Ended);
        }
        Some(grant.session.state.clone())
    }

    pub fn context(self) -> Option<Uuid> {
        self.required()
            .or_else(|| grants().get(&self.ticket()?).map(|g| g.tunnel.profile))
    }

    pub fn check_target(self, host: &str, port: u16) -> Result<Tunnel> {
        let map = grants();
        let Some(grant) = self.ticket().and_then(|ticket| map.get(&ticket)) else {
            bail!("Choose a VPN from Connections before starting this session.");
        };
        ensure!(
            grant.valid(),
            "VPN session expired or stopped. Reconnect from Connections."
        );
        ensure!(
            grant.host == normalize(host)
                && grant.port == port
                && self.required().is_none_or(|id| id == grant.tunnel.profile),
            "The VPN approval does not cover this destination."
        );
        Ok(grant.tunnel.clone())
    }

    pub(crate) fn blocked(self, reason: String) {
        if let Some(ticket) = self.ticket()
            && let Some(grant) = grants().get_mut(&ticket)
        {
            grant.block(reason);
        }
    }

    pub(crate) fn watch(self, wake: &Arc<SyncSender<()>>) -> Result<()> {
        let mut map = grants();
        let Some(grant) = self.ticket().and_then(|ticket| map.get_mut(&ticket)) else {
            bail!("VPN session expired. Reopen this connection.");
        };
        grant.monitor = Arc::downgrade(wake);
        let _ = wake.try_send(());
        Ok(())
    }

    pub(crate) fn register(self, socket: TcpStream) -> Result<Guard> {
        let ticket = self
            .ticket()
            .ok_or_else(|| anyhow::anyhow!("VPN route was not approved."))?;
        let mut map = grants();
        let Some(grant) = map.get_mut(&ticket).filter(|g| g.valid()) else {
            bail!("VPN session was stopped while connecting.");
        };
        // SSH can close its probe while waiting for host-key approval. The
        // manager may have gone idle before the real login reuses this ticket.
        if grant.session.state == State::Ended
            && let Some(monitor) = grant.monitor.upgrade()
        {
            let _ = monitor.try_send(());
        }
        let id = Uuid::new_v4();
        grant.sockets.insert(id, socket);
        grant.session.state = State::Connected;
        grant.updated = Instant::now();
        Ok(Guard { ticket, id })
    }
}

/// Only retain a shutdown handle for as long as the actual transport lives.
pub(crate) struct Guard {
    ticket: Uuid,
    id: Uuid,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let mut map = grants();
        if let Some(grant) = map.get_mut(&self.ticket) {
            grant.sockets.remove(&self.id);
            if grant.sockets.is_empty() && grant.session.state == State::Connected {
                grant.session.state = State::Ended;
                grant.updated = Instant::now();
            }
        }
    }
}
