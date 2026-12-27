use super::*;
use gpui::PathPromptOptions;
use gpui_component::notification::Notification;

mod auth;
mod options;
mod view;
use options::{protocols, sources};

pub fn open_editor(
    profile: Option<Profile>,
    saved: Option<Saved>,
    window: &mut Window,
    cx: &mut App,
) {
    let title = if profile.is_some() {
        "Edit VPN"
    } else {
        "New VPN"
    };
    manager().request_refresh();
    let editor = cx.new(|cx| Editor::new(profile.unwrap_or_default(), saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .title(title)
            .w(window.rem_size() * 39.0)
            .overlay_closable(false)
            .child(editor.clone())
    });
}

struct Editor {
    draft: Profile,
    saved: Option<Saved>,
    name: Text,
    kind: Choices,
    source: Choices,
    gateway: Text,
    identity: Text,
    address: Text,
    username: Text,
    ca: Text,
    networks: Text,
    dns: Text,
    protocol: Choices,
    auth: Choices,
    key: Choices,
    extra: Choices,
    has_keys: bool,
    issue: Option<String>,
    busy: bool,
    checked: bool,
}

impl Editor {
    fn new(
        draft: Profile,
        saved: Option<Saved>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let kinds = Kind::ALL
            .iter()
            .map(|kind| Item::new(kind.label(), kind.label()))
            .collect();
        let kind = choices(kinds, draft.kind.label(), window, cx);
        let loading = !manager().snapshot().ready;
        let (items, current) = sources(draft.kind, draft.external);
        let source = choices(items, &current, window, cx);
        if loading {
            cx.spawn_in(window, async move |this, cx| {
                for _ in 0..50 {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await;
                    if manager().snapshot().ready {
                        let _ = this.update_in(cx, |view, window, cx| {
                            let p = view.profile(cx);
                            let (items, key) = sources(p.kind, p.external);
                            view.source.update(cx, |state, cx| {
                                state.set_items(MenuItems::new(items), window, cx);
                                state.set_selected_value(&key, window, cx);
                            });
                            cx.notify();
                        });
                        break;
                    }
                }
            })
            .detach();
        }
        let mut methods = vec![
            Item::new("Ask when connecting", "ask"),
            Item::new("Keychain", "vault"),
        ];
        if draft.kind.enterprise() {
            methods.push(Item::new("Desktop sign-in", "provider"));
        }
        let auth = choices(methods, auth::selected_auth(&draft), window, cx);
        let keys = options::passwords(cx);
        let has_keys = !keys.is_empty();
        let key = choices(
            keys.clone(),
            &draft.credential.unwrap_or(0).to_string(),
            window,
            cx,
        );
        let extra = choices(keys, &draft.secondary.unwrap_or(0).to_string(), window, cx);
        cx.subscribe_in(
            &kind,
            window,
            |this, _, event: &SelectEvent<MenuItems>, window, cx| {
                let SelectEvent::Confirm(Some(label)) = event else {
                    return;
                };
                let Some(&kind) = Kind::ALL.iter().find(|k| k.label() == label) else {
                    return;
                };
                if kind == this.draft.kind {
                    return;
                }
                let mut profile = Profile {
                    kind,
                    name: this.name.read(cx).value().to_string(),
                    id: this.draft.id,
                    revision: this.draft.revision,
                    ..Profile::default()
                };
                profile.networks = this.networks.read(cx).value().to_string();
                *this = Self::new(profile, this.saved.clone(), window, cx);
                cx.notify();
            },
        )
        .detach();
        let protocol = protocols(draft.kind, &draft.protocol, window, cx);
        for select in [&auth, &source, &key, &extra, &protocol] {
            cx.subscribe(select, |this, _, _: &SelectEvent<MenuItems>, cx| {
                this.issue = None;
                this.checked = false;
                cx.notify();
            })
            .detach();
        }
        let editor = Self {
            name: input(&draft.name, "Office", false, window, cx),
            gateway: input(
                &draft.gateway,
                match draft.kind {
                    Kind::WireGuard => "vpn.example.org:51820",
                    Kind::Fortinet => "vpn.example.org:10443",
                    Kind::ZeroTier => "16 hexadecimal digits",
                    Kind::Tailscale => "example.ts.net",
                    _ => "vpn.example.org",
                },
                false,
                window,
                cx,
            ),
            identity: input(
                &draft.identity,
                match draft.kind {
                    Kind::WireGuard => "Peer public key",
                    Kind::ZeroTier => "10 hexadecimal digits",
                    _ => "Optional",
                },
                false,
                window,
                cx,
            ),
            username: input(&draft.username, "VPN account", false, window, cx),
            address: input(&draft.address, "10.8.0.2/32", false, window, cx),
            ca: input(&draft.ca, "Path to a CA certificate", false, window, cx),
            networks: input(
                &draft.networks,
                "10.20.0.0/16, fd42::/64",
                false,
                window,
                cx,
            ),
            dns: input(&draft.dns, "10.20.0.53", false, window, cx),
            protocol,
            kind,
            source,
            auth,
            key,
            extra,
            has_keys,
            draft,
            saved,
            issue: None,
            busy: false,
            checked: false,
        };
        editor.watch_fields(cx);
        editor
    }

    fn watch_fields(&self, cx: &mut Context<Self>) {
        use gpui_component::input::InputEvent;
        for field in [
            &self.name,
            &self.gateway,
            &self.identity,
            &self.address,
            &self.username,
            &self.ca,
            &self.networks,
            &self.dns,
        ] {
            cx.subscribe(field, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.checked = false;
                    this.issue = None;
                    cx.notify();
                }
            })
            .detach();
        }
    }

    fn profile(&self, cx: &App) -> Profile {
        let val = |field: &Text| field.read(cx).value().trim().to_owned();
        let mut p = self.draft.clone();
        p.name = val(&self.name);
        p.gateway = val(&self.gateway);
        p.identity = val(&self.identity);
        p.username = val(&self.username);
        p.address = val(&self.address);
        p.ca = val(&self.ca);
        p.networks = val(&self.networks);
        p.dns = val(&self.dns);
        p.protocol = selection(&self.protocol, cx);
        p.external = selection(&self.source, cx).parse().ok();
        if p.external.is_some() {
            p.imported = None;
            p.gateway.clear();
            p.identity.clear();
            p.username.clear();
            p.address.clear();
            p.ca.clear();
        }
        let keys = (
            selection(&self.key, cx).parse().ok(),
            selection(&self.extra, cx).parse().ok(),
        );
        auth::set_auth(&mut p, &selection(&self.auth, cx), keys);
        p
    }

    fn submit(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        let profile = self.profile(cx);
        self.issue = profile.validate().err().map(|e| e.to_string());
        self.checked = self.issue.is_none();
        if self.checked && save {
            match manager().save(profile) {
                Ok(saved) => {
                    window.close_dialog(cx);
                    if let Some(callback) = &self.saved {
                        callback(saved.id, window, cx);
                    }
                    window.push_notification(
                        Notification::success(format!("{} saved", saved.name)),
                        cx,
                    );
                }
                Err(e) => self.issue = Some(e.to_string()),
            }
        }
        cx.notify();
    }

    fn browse(&mut self, ca: bool, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = if ca {
            "Select CA certificate"
        } else {
            "Import VPN configuration"
        };
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let profile = self.profile(cx);
        self.busy = true;
        self.issue = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = files.await else {
                let _ = this.update(cx, |s, cx| {
                    s.busy = false;
                    cx.notify();
                });
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            if ca {
                let _ = this.update_in(cx, |s, window, cx| {
                    s.ca.update(cx, |state, cx| {
                        state.set_value(path.to_string_lossy().into_owned(), window, cx)
                    });
                    s.busy = false;
                    cx.notify();
                });
                return;
            }
            let result = cx
                .background_spawn(async move { optinel_vpn::import_profile(&path, profile) })
                .await;
            let _ = this.update_in(cx, |s, window, cx| {
                s.busy = false;
                match result {
                    Ok(p) => *s = Self::new(p, s.saved.clone(), window, cx),
                    Err(e) => s.issue = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
