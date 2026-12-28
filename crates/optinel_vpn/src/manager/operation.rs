use super::*;

enum Action {
    Connect(Secrets),
    Disconnect(Option<String>),
}

impl Action {
    fn pending(&self) -> Status {
        match self {
            Self::Connect(_) => Status::Starting,
            Self::Disconnect(_) => Status::Stopping,
        }
    }

    fn run(self, profile: &Profile) -> Result<()> {
        match self {
            Self::Connect(secrets) => provider::start(profile, &secrets),
            Self::Disconnect(activation) => provider::stop(profile, activation.as_deref()),
        }
    }

    fn check(&self, profile: &Profile, cache: &Cache) -> Result<bool> {
        ensure!(
            !profile.kind.managed(),
            "Use the network’s own client to connect or disconnect."
        );
        let id = profile.id;
        let current = cache
            .operations
            .get(&id)
            .cloned()
            .unwrap_or_else(|| cache.snapshot.state(id));
        match self {
            Self::Connect(_) => match current {
                Status::Connected(_) | Status::Starting => Ok(false),
                Status::Offline | Status::Failed(_) => Ok(true),
                _ => bail!(
                    "{}",
                    current
                        .reason()
                        .unwrap_or("Wait for the provider check to finish.")
                ),
            },
            Self::Disconnect(activation) => {
                if current == Status::Stopping {
                    return Ok(false);
                }
                if profile.external.is_some() {
                    ensure!(
                        activation.is_some()
                            && activation.as_ref() == cache.snapshot.activations.get(&id),
                        "The system VPN changed. Refresh and review the current connection."
                    );
                }
                Ok(true)
            }
        }
    }
}

impl Manager {
    pub fn connect(&self, id: Uuid, secrets: Secrets) -> Result<()> {
        self.operation(id, Action::Connect(secrets), None)
    }

    /// Bind approval to the profile the user saw before the external prompt.
    pub fn connect_selected(&self, selected: &Profile, secrets: Secrets) -> Result<()> {
        self.operation(selected.id, Action::Connect(secrets), Some(selected))
    }

    pub fn disconnect(&self, id: Uuid) -> Result<()> {
        let snapshot = self.snapshot();
        self.operation(
            id,
            Action::Disconnect(snapshot.activations.get(&id).cloned()),
            snapshot.find(id),
        )
    }

    /// Only stop the activation shown when the user opened the confirmation.
    pub fn disconnect_selected(
        &self,
        selected: &Profile,
        activation: Option<String>,
    ) -> Result<()> {
        self.operation(selected.id, Action::Disconnect(activation), Some(selected))
    }

    fn operation(&self, id: Uuid, action: Action, selected: Option<&Profile>) -> Result<()> {
        let mut cache = self.0.cache.lock().unwrap();
        let Some(p) = cache.snapshot.find(id).cloned() else {
            bail!("VPN profile missing. Choose another profile.")
        };
        ensure!(
            selected.is_none_or(|expected| expected == &p),
            "The VPN changed during approval. Select the profile again."
        );
        if !action.check(&p, &cache)? {
            return Ok(());
        }
        let pending = action.pending();
        if pending == Status::Stopping {
            reconcile(id, None);
            if cache.operations.get(&id) == Some(&Status::Starting) {
                cache.operations.insert(id, Status::Stopping);
                let stop = thread::spawn(move || action.run(&p));
                cache.cancellations.insert(id, stop);
                return Ok(());
            }
        }
        cache.errors.remove(&id);
        cache.operations.insert(id, pending.clone());
        drop(cache);
        self.request_refresh();
        let this = self.clone();
        thread::spawn(move || {
            let result = action.run(&p);
            this.refresh();
            let mut cache = this.0.cache.lock().unwrap();
            if cache.operations.get(&id) != Some(&pending) {
                let stop = cache.cancellations.remove(&id);
                drop(cache);
                this.finish_cancel(&p, stop);
            } else {
                cache.operations.remove(&id);
                if let Err(e) = result {
                    cache.record_error(id, e.to_string());
                }
            }
            this.request_refresh();
        });
        Ok(())
    }

    fn finish_cancel(&self, p: &Profile, stop: Option<thread::JoinHandle<Result<()>>>) {
        // Reserve the slot until both workers finish. Only our volatile profiles
        // may need a second stop if cancellation preceded their creation.
        let result = stop.map(|job| {
            job.join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("VPN cancellation failed.")))
        });
        let result = if p.external.is_none() {
            provider::stop(p, None)
        } else {
            result.unwrap_or(Ok(()))
        };
        self.refresh();
        let mut cache = self.0.cache.lock().unwrap();
        cache.operations.remove(&p.id);
        if let Err(error) = result {
            cache.record_error(p.id, error.to_string());
        }
    }
}

impl Cache {
    fn record_error(&mut self, id: Uuid, message: String) {
        if self.snapshot.state(id).busy() {
            let name = self.snapshot.find(id).map_or("VPN", |p| &p.name);
            let error = format!("{name} · {message}");
            self.errors.insert(id, error.clone());
            self.snapshot.error = Some(error);
        } else {
            self.errors.insert(id, message.clone());
            self.snapshot.status.insert(id, Status::Failed(message));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> (Profile, Cache) {
        let profile = Profile {
            name: "Office".into(),
            external: Some(Uuid::new_v4()),
            ..Profile::default()
        };
        let snapshot = Snapshot {
            profiles: vec![profile.clone()],
            status: HashMap::from([(profile.id, Status::Unusable("No verified route".into()))]),
            activations: HashMap::from([(profile.id, "active1".into())]),
            ready: true,
            ..Snapshot::default()
        };
        (
            profile,
            Cache {
                snapshot,
                operations: HashMap::new(),
                cancellations: HashMap::new(),
                errors: HashMap::new(),
                touched: Instant::now(),
            },
        )
    }

    #[test]
    fn blocked_system_vpn_disconnect_is_bound_to_the_approved_activation() {
        let (profile, mut cache) = link();
        let confirmed = Action::Disconnect(Some("active1".into()));
        assert!(confirmed.check(&profile, &cache).unwrap());
        assert!(Action::Disconnect(None).check(&profile, &cache).is_err());
        cache
            .snapshot
            .activations
            .insert(profile.id, "active2".into());
        assert!(confirmed.check(&profile, &cache).is_err());
    }

    #[test]
    fn disconnect_error_survives_polling_only_for_the_failed_activation() {
        let (profile, mut cache) = link();
        let mut fresh = cache.snapshot.clone();
        cache.record_error(profile.id, "Permission needed".into());
        cache.update_status(fresh.clone());
        assert!(
            cache
                .snapshot
                .error
                .as_deref()
                .is_some_and(|e| e.contains("Permission needed"))
        );
        fresh.activations.insert(profile.id, "active2".into());
        cache.update_status(fresh);
        assert!(cache.snapshot.error.is_none());
    }

    #[test]
    fn retry_does_not_leave_a_stale_error_after_external_reconnect() {
        let (profile, mut cache) = link();
        let online = cache.snapshot.clone();
        let mut offline = online.clone();
        offline.status.insert(profile.id, Status::Offline);
        offline.activations.clear();
        cache.update_status(offline.clone());
        cache.record_error(profile.id, "Login refused".into());
        cache.update_status(offline.clone());
        assert!(matches!(
            cache.snapshot.state(profile.id),
            Status::Failed(_)
        ));
        cache.update_status(online);
        cache.update_status(offline);
        assert_eq!(cache.snapshot.state(profile.id), Status::Offline);
    }
}
