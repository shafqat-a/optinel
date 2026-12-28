use super::*;
use one_core::gpui_tokio::Tokio;
use optinel_mikrotik::{Error, Result};
use optinel_vpn::{Route, Status};
use zeroize::Zeroizing;

const LIVE_INTERVAL: Duration = Duration::from_secs(5);

struct Update {
    title: Option<(Row, String)>,
    rows: Vec<Row>,
}

async fn load(client: &Client, section: Section) -> Result<Update> {
    let title = if section == Resources {
        let resource = client.read(Resources).await?.remove(0);
        let name = client
            .read(Identity)
            .await?
            .remove(0)
            .get("name")
            .to_owned();
        Some((resource, name))
    } else {
        None
    };
    let rows = client
        .read(if section == Resources {
            Interfaces
        } else {
            section
        })
        .await?;
    Ok(Update { title, rows })
}

fn authorize(p: &Profile) -> Result<Route> {
    let Some(id) = p.vpn else {
        return Ok(Route::System);
    };
    let manager = connection_form::vpn::manager();
    let Status::Connected(tunnel) = manager.snapshot().state(id) else {
        return Err(Error::Route);
    };
    manager
        .authorize(Route::Require(id), &tunnel, None, &p.name, &p.host, p.port)
        .map_err(|_| Error::Route)
}

impl RouterTab {
    pub(super) fn watch(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |s, cx| s.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.login.unlocked != one_core::crypto::has_master_key() {
            self.refresh_saved(cx);
            if !self.login.unlocked {
                self.login.current = None;
                self.login.remember = false;
            }
            cx.notify();
        }
        let Some(client) = &self.client else {
            if self.visible && !self.tour {
                self.watch_vpn(cx);
            }
            return;
        };
        if self.busy {
            return;
        }
        if !client.valid_route() {
            self.disconnect(cx);
            self.error(Error::Route, cx);
            return;
        }
        if self.visible
            && self.automatic
            && !self.failed
            && self.selected.is_none()
            && self.editor.is_none()
            && self.choosing.is_none()
            && self.updated.elapsed() >= LIVE_INTERVAL
        {
            self.fetch(cx);
        }
    }

    pub(super) fn start(
        &mut self,
        profile: Profile,
        password: Zeroizing<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy || self.client.is_some() || self.tour {
            return;
        }
        let route = match authorize(&profile) {
            Ok(route) => route,
            Err(e) => {
                self.error(e, cx);
                return;
            }
        };
        self.busy = true;
        self.message = None;
        self.failed = false;
        let connection = Client::new(profile, password, route);
        let task = Tokio::spawn(cx, async move {
            let client = Arc::new(connection.await?);
            let update = load(&client, Resources).await?;
            Ok::<_, Error>((client, update))
        });
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = task.await.unwrap_or(Err(Error::Closed));
            let _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                match result {
                    Err(err) => s.error(err, cx),
                    Ok((client, update)) => {
                        let route = client.route();
                        s.route =
                            (!route.is_system()).then(|| connection_form::vpn::tab_route(route));
                        s.client = Some(client);
                        cx.emit(TabContentEvent::StateChanged);
                        s.section = Resources;
                        s.top();
                        s.sort = None;
                        s.page = 0;
                        set(&s.search, "", w, cx);
                        set(&s.login.password, "", w, cx);
                        s.received(update, cx);
                    }
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn fetch(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        if self.busy || self.editor.is_some() {
            return;
        }
        self.busy = true;
        self.selected = None;
        let page = self.section;
        let task = Tokio::spawn(cx, async move { load(&client, page).await });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = task.await.unwrap_or(Err(Error::Closed));
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(update) => s.received(update, cx),
                    Err(err) => s.error(err, cx),
                }
            });
        }));
        cx.notify();
    }

    fn received(&mut self, update: Update, cx: &mut Context<Self>) {
        if let Some((row, name)) = update.title {
            self.resources = row;
            self.identity = name;
        }
        if self.section == Identity {
            self.identity = update.rows[0].get("name").into();
        }
        self.rows = update.rows;
        self.updated = Instant::now();
        if self.table_section() == Interfaces {
            self.traffic.update(&self.rows, self.updated);
        }
        if self.failed {
            self.message = None;
        }
        self.failed = false;
        cx.notify();
    }

    pub(super) fn error(&mut self, err: Error, cx: &mut Context<Self>) {
        self.failed = true;
        self.message = Some(RouterMessage::Failure(err));
        self.top();
        cx.notify();
    }

    pub(super) fn apply(&mut self, change: Change, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.editor.is_none() || self.table_section() != change.section() {
            return;
        }
        if self.tour {
            self.apply_sample(change, cx);
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        self.busy = true;
        let task = Tokio::spawn(cx, async move { client.apply(&change).await });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = task.await.unwrap_or(Err(Error::Unconfirmed));
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Err(e) => {
                        if matches!(e, Error::Stale | Error::Unconfirmed) {
                            s.editor = None;
                            s.selected = None;
                        }
                        s.error(e, cx);
                    }
                    Ok(()) => {
                        s.after_change("Change applied to the router.", cx);
                        s.fetch(cx);
                    }
                }
            });
        }));
        cx.notify();
    }

    fn apply_sample(&mut self, change: Change, cx: &mut Context<Self>) {
        let Some((_, data)) = self
            .sample
            .iter_mut()
            .find(|(section, _)| *section == change.section())
        else {
            return;
        };
        if let Err(e) = change.preview(data) {
            self.error(e, cx);
            return;
        }
        self.rows = data.clone();
        if change.section() == Identity {
            self.identity = self.rows[0].get("name").into();
        }
        self.after_change("Preview updated. No changes were sent to a router.", cx);
    }

    fn after_change(&mut self, text: &str, cx: &mut Context<Self>) {
        self.selected = None;
        self.editor = None;
        self.failed = false;
        self.message = Some(text.into());
        self.top();
        cx.notify();
    }

    pub(super) fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.task = None;
        self.client = None;
        self.route = None;
        cx.emit(TabContentEvent::StateChanged);
        self.tour = false;
        self.busy = false;
        self.sample.clear();
        self.rows.clear();
        self.selected = None;
        self.choosing = None;
        self.resources = Row::default();
        self.identity.clear();
        self.editor = None;
        self.message = None;
        self.failed = false;
        self.traffic = Traffic::default();
        self.top();
        cx.notify();
    }
}
