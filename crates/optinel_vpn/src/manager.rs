use crate::{
    Kind, Link, Profile, Secrets, State, Store, Tunnel,
    provider::{self, Report},
    reconcile, sessions,
};
use anyhow::{Result, bail, ensure};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Status {
    Checking,
    Offline,
    Starting,
    Connected(Tunnel),
    Stopping,
    Unavailable(String),
    Failed(String),
    Unusable(String),
}

impl Status {
    pub fn busy(&self) -> bool {
        matches!(
            self,
            Self::Starting | Self::Stopping | Self::Connected(_) | Self::Unusable(_)
        )
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Unavailable(s) | Self::Failed(s) | Self::Unusable(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub profiles: Vec<Profile>,
    pub status: HashMap<Uuid, Status>,
    /// Identifies the exact NetworkManager activation, even while starting or blocked.
    pub activations: HashMap<Uuid, String>,
    pub existing: Vec<Link>,
    pub available: Vec<String>,
    pub error: Option<String>,
    pub ready: bool,
}

impl Snapshot {
    pub fn find(&self, id: Uuid) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
    pub fn state(&self, id: Uuid) -> Status {
        self.status.get(&id).cloned().unwrap_or(Status::Checking)
    }
}

mod availability;
mod operation;
use availability::observe;

struct Inner {
    store: Store,
    cache: Mutex<Cache>,
    refresh: Mutex<()>,
    wake: Arc<mpsc::SyncSender<()>>,
}
struct Cache {
    snapshot: Snapshot,
    operations: HashMap<Uuid, Status>,
    cancellations: HashMap<Uuid, thread::JoinHandle<Result<()>>>,
    errors: HashMap<Uuid, String>,
    touched: Instant,
}

/// One coordinator for every window and transport. The monitor stays alive
/// while sessions use a VPN, even when the VPN tab has been closed.
#[derive(Clone)]
pub struct Manager(Arc<Inner>);

impl Manager {
    pub fn new(store: Store) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let snapshot = Snapshot {
            profiles: store.list().unwrap_or_default(),
            ..Default::default()
        };
        let manager = Self(Arc::new(Inner {
            store,
            wake: Arc::new(tx),
            refresh: Mutex::new(()),
            cache: Mutex::new(Cache {
                snapshot,
                operations: HashMap::new(),
                cancellations: HashMap::new(),
                errors: HashMap::new(),
                touched: Instant::now(),
            }),
        }));
        let weak = Arc::downgrade(&manager.0);
        thread::spawn(move || {
            while let Some(inner) = weak.upgrade() {
                let manager = Self(inner);
                manager.refresh();
                let interval = manager.interval();
                drop(manager);
                let result = if let Some(delay) = interval {
                    rx.recv_timeout(delay)
                } else {
                    rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                };
                if matches!(result, Err(mpsc::RecvTimeoutError::Disconnected)) {
                    break;
                }
            }
        });
        manager
    }

    fn interval(&self) -> Option<Duration> {
        if sessions()
            .iter()
            .any(|s| matches!(s.state, State::Starting | State::Connected))
        {
            return Some(Duration::from_millis(850));
        }
        let cache = self.0.cache.lock().unwrap();
        if !cache.operations.is_empty() {
            return Some(Duration::from_secs(1));
        }
        (cache.touched.elapsed() < Duration::from_secs(6)).then_some(Duration::from_secs(3))
    }

    /// Issue a ticket that keeps its monitor informed across SSH probes and login retries.
    pub fn authorize(
        &self,
        rule: crate::Route,
        tunnel: &Tunnel,
        connection: Option<i64>,
        name: &str,
        host: &str,
        port: u16,
    ) -> Result<crate::Route> {
        let route = crate::authorize(rule, tunnel, connection, name, host, port)?;
        route.watch(&self.0.wake)?;
        Ok(route)
    }

    pub fn request_refresh(&self) {
        let _ = self.0.wake.try_send(());
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut cache = self.0.cache.lock().unwrap();
        if cache.touched.elapsed() >= Duration::from_secs(5) {
            self.request_refresh();
        }
        cache.touched = Instant::now();
        let mut snapshot = cache.snapshot.clone();
        for (id, state) in &cache.operations {
            snapshot.status.insert(*id, state.clone());
        }
        snapshot
    }

    pub fn refresh(&self) {
        let _lock = self.0.refresh.lock().unwrap();
        let profiles = self.0.store.list();
        let mut next = Snapshot {
            ready: true,
            ..Default::default()
        };
        let report = profiles.and_then(|profiles| {
            next.profiles = profiles;
            provider::status(&next.profiles)
        });
        match report {
            Ok(report) => {
                for p in &next.profiles {
                    next.status.insert(p.id, observe(p, &report));
                    if p.external.is_some()
                        && let Some(row) = report.rows.get(&p.id)
                        && !row.activation.is_empty()
                    {
                        next.activations.insert(p.id, row.activation.clone());
                    }
                }
                next.available = report.available;
                next.existing = report.existing;
            }
            Err(error) => {
                next.error = Some(error.to_string());
                for p in &next.profiles {
                    next.status
                        .insert(p.id, Status::Unavailable(error.to_string()));
                }
            }
        }
        let mut cache = self.0.cache.lock().unwrap();
        for p in cache.snapshot.profiles.iter().chain(next.profiles.iter()) {
            let tunnel = match next.status.get(&p.id) {
                Some(Status::Connected(t)) => Some(t),
                _ => None,
            };
            reconcile(p.id, tunnel);
        }
        cache.update_status(next);
    }

    pub fn save(&self, profile: Profile) -> Result<Profile> {
        let busy = self.profile_in_use(profile.id);
        let profile = self.0.store.save(profile, busy)?;
        self.changed(profile.id);
        Ok(profile)
    }

    fn profile_in_use(&self, id: Uuid) -> bool {
        let snapshot = self.snapshot();
        if matches!(snapshot.state(id), Status::Starting | Status::Stopping) {
            return true;
        }
        if snapshot
            .find(id)
            .is_some_and(Profile::externally_configured)
        {
            return sessions()
                .iter()
                .any(|s| s.profile == id && matches!(s.state, State::Starting | State::Connected));
        }
        snapshot.state(id).busy()
    }

    pub fn remove(&self, id: Uuid, dependencies: &[String]) -> Result<()> {
        self.0
            .store
            .remove(id, self.profile_in_use(id), dependencies)?;
        self.changed(id);
        Ok(())
    }

    fn changed(&self, id: Uuid) {
        let mut cache = self.0.cache.lock().unwrap();
        cache.errors.remove(&id);
        cache.snapshot.activations.remove(&id);
        cache.snapshot.status.remove(&id);
        if let Ok(items) = self.0.store.list() {
            cache.snapshot.profiles = items;
        }
        self.request_refresh();
    }
}

impl Cache {
    fn update_status(&mut self, mut next: Snapshot) {
        self.errors.retain(|id, error| {
            // Tie feedback to the failed activation. An external reconnect
            // clears a previous failure even if that VPN goes offline later.
            if self.snapshot.activations.get(id) != next.activations.get(id) {
                return false;
            }
            match next.status.get_mut(id) {
                Some(value @ Status::Offline) => *value = Status::Failed(error.clone()),
                Some(value) if value.busy() => {
                    next.error.get_or_insert_with(|| error.clone());
                }
                _ => return false,
            }
            true
        });
        self.snapshot = next;
    }
}
