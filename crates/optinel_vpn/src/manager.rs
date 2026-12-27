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

fn offline(p: &Profile, report: &Report) -> Status {
    let message = if p.external.is_some() {
        if report.existing.iter().any(|e| Some(e.uuid) == p.external) {
            "Start the linked VPN in your network settings. Optinel will detect it automatically."
                .to_owned()
        } else {
            "Linked VPN missing. Edit this profile to link it again.".into()
        }
    } else if p.kind.managed() {
        "This provider manages membership separately. No verified session route is available."
            .into()
    } else if !report.available.iter().any(|s| s == p.kind.provider()) {
        format!(
            "Install the NetworkManager {} provider to start this VPN.",
            p.kind.provider()
        )
    } else if p.kind == Kind::Ikev2 {
        "The strongSwan provider can install global routes. Link an active system IKEv2 VPN to use its verified tunnel.".into()
    } else if p.kind == Kind::Fortinet || p.kind == Kind::Sstp {
        "Connect this provider in NetworkManager and link its active VPN to verify the tunnel."
            .into()
    } else {
        return Status::Offline;
    };
    Status::Unavailable(message)
}

fn observe(p: &Profile, report: &Report) -> Status {
    let Some(row) = report.rows.get(&p.id) else {
        return offline(p, report);
    };
    match row.state.as_str() {
        "starting" => Status::Starting,
        "stopping" => Status::Stopping,
        "up" => row
            .tunnel(p)
            .map_or_else(|e| Status::Unusable(e.to_string()), Status::Connected),
        _ => Status::Unusable(row.reason.clone()),
    }
}

struct Inner {
    store: Store,
    cache: Mutex<Cache>,
    refresh: Mutex<()>,
    wake: mpsc::SyncSender<()>,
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
            wake: tx,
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
        for (id, error) in &cache.errors {
            if let Some(value @ Status::Offline) = next.status.get_mut(id) {
                *value = Status::Failed(error.clone());
            }
        }
        cache.snapshot = next;
    }

    pub fn save(&self, profile: Profile) -> Result<Profile> {
        let state = self.snapshot().state(profile.id);
        let profile = self.0.store.save(profile, state.busy())?;
        self.changed(profile.id);
        Ok(profile)
    }

    pub fn remove(&self, id: Uuid, dependencies: &[String]) -> Result<()> {
        self.0
            .store
            .remove(id, self.snapshot().state(id).busy(), dependencies)?;
        self.changed(id);
        Ok(())
    }

    fn changed(&self, id: Uuid) {
        let mut cache = self.0.cache.lock().unwrap();
        cache.errors.remove(&id);
        if let Ok(items) = self.0.store.list() {
            cache.snapshot.profiles = items;
        }
        self.request_refresh();
    }

    pub fn connect(&self, id: Uuid, secrets: Secrets) -> Result<()> {
        self.operation(id, Some(secrets))
    }
    pub fn disconnect(&self, id: Uuid) -> Result<()> {
        self.operation(id, None)
    }

    fn operation(&self, id: Uuid, secrets: Option<Secrets>) -> Result<()> {
        let mut cache = self.0.cache.lock().unwrap();
        let Some(p) = cache.snapshot.find(id).cloned() else {
            bail!("VPN profile missing. Choose another profile.")
        };
        let start = secrets.is_some();
        let state = cache
            .operations
            .get(&id)
            .cloned()
            .unwrap_or_else(|| cache.snapshot.state(id));
        if start {
            match state {
                Status::Connected(_) | Status::Starting => return Ok(()),
                Status::Offline | Status::Failed(_) => {}
                _ => bail!(
                    "{}",
                    state
                        .reason()
                        .unwrap_or("Wait for the provider check to finish.")
                ),
            }
        } else {
            ensure!(
                p.external.is_none(),
                "This VPN is managed in the system network settings."
            );
            if state == Status::Stopping {
                return Ok(());
            }
            reconcile(id, None);
            if cache.operations.get(&id) == Some(&Status::Starting) {
                // Keep the operation reserved until both workers return. A late
                // cancellation must never disconnect the user's next attempt.
                cache.operations.insert(id, Status::Stopping);
                let stop = thread::spawn(move || provider::stop(&p));
                cache.cancellations.insert(id, stop);
                return Ok(());
            }
        }
        cache.errors.remove(&id);
        cache.operations.insert(
            id,
            if start {
                Status::Starting
            } else {
                Status::Stopping
            },
        );
        drop(cache);
        let this = self.clone();
        thread::spawn(move || {
            let result = if let Some(secrets) = secrets {
                provider::start(&p, &secrets)
            } else {
                provider::stop(&p)
            };
            this.refresh();
            let mut cache = this.0.cache.lock().unwrap();
            let expected = if start {
                Status::Starting
            } else {
                Status::Stopping
            };
            if cache.operations.get(&id) != Some(&expected) {
                let stop = cache.cancellations.remove(&id);
                drop(cache);
                if let Some(stop) = stop {
                    let _ = stop.join();
                }
                let final_stop = provider::stop(&p);
                this.refresh();
                let mut cache = this.0.cache.lock().unwrap();
                cache.operations.remove(&id);
                if let Err(error) = final_stop {
                    cache.snapshot.error = Some(error.to_string());
                }
            } else {
                cache.operations.remove(&id);
                if let Err(e) = result {
                    cache.errors.insert(id, e.to_string());
                    if !cache.snapshot.state(id).busy() {
                        cache
                            .snapshot
                            .status
                            .insert(id, Status::Failed(e.to_string()));
                    } else {
                        cache.snapshot.error = Some(e.to_string());
                    }
                }
            }
            this.request_refresh();
        });
        Ok(())
    }
}
