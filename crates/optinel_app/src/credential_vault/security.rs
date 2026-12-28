//! Upgrade existing local secrets only after a deliberate, authenticated action.
use super::{CredentialVaultView, vault_unlocked};
use gpui::{App, Context, Entity, FontWeight, WeakEntity, Window, div, prelude::*};
use gpui_component::{
    ActiveTheme, Disableable, Icon, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use one_assets::IconName;
use one_core::{
    master_key_meta,
    settings::AppSettings,
    storage::{VaultUpgrade, connection::SqliteConnection, upgrade_local_vault},
};
use zeroize::Zeroizing;

struct SecurityPanel {
    parent: WeakEntity<CredentialVaultView>,
    db: SqliteConnection,
    input: Entity<InputState>,
    state: State,
}

enum State {
    Ready,
    Busy,
    Problem(String),
    Done(String),
}

impl CredentialVaultView {
    pub(super) fn open_vault_security(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !vault_unlocked() {
            let parent = cx.weak_entity();
            app_kit::vault::unlock::show_master_key_dialog_then(window, cx, move |window, cx| {
                if vault_unlocked() {
                    let _ = parent.update(cx, |view, cx| {
                        view.reload(cx);
                        view.open_vault_security(window, cx);
                    });
                }
            });
            return;
        }
        let parent = cx.weak_entity();
        let db = self.storage_manager.connection();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Current master key")
        });
        let panel = cx.new(|cx: &mut Context<SecurityPanel>| {
            cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            SecurityPanel {
                parent,
                db,
                input: input.clone(),
                state: State::Ready,
            }
        });
        window.open_dialog(cx, move |dialog, window, cx| {
            let busy = matches!(panel.read(cx).state, State::Busy);
            dialog
                .title("Vault security")
                .w(window.rem_size() * 33.0)
                .overlay_closable(false)
                .close_button(!busy)
                .keyboard(!busy)
                .on_ok(|_, _, _| false)
                .child(panel.clone())
        });
        input.update(cx, |input, cx| input.focus(window, cx));
    }
}

impl SecurityPanel {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Busy | State::Done(_)) {
            return;
        }
        let master = Zeroizing::new(self.input.read(cx).value().to_string());
        if master.is_empty() {
            return;
        }
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.state = State::Busy;
        cx.notify();
        let db = self.db.clone();
        let original = Zeroizing::new(
            AppSettings::global(cx)
                .personal_sync
                .webdav
                .password
                .clone(),
        );
        let proxy = Zeroizing::new(AppSettings::global(cx).global_proxy.password.clone());
        cx.spawn(async move |this, cx| {
            let (result, previous, proxy) = cx
                .background_executor()
                .spawn(async move {
                    let result = upgrade_local_vault(&db, &master, &original, &proxy);
                    (result, original, proxy)
                })
                .await;
            // Finish independent settings writes even if the tab has closed.
            let next = match result {
                Ok(outcome) => cx.update(|cx| finish(outcome, &previous, &proxy, cx)),
                Err(message) => State::Problem(message),
            };
            let _ = this.update(cx, |view, cx| {
                view.state = next;
                let _ = view.parent.update(cx, |parent, cx| parent.reload(cx));
                cx.notify();
            });
        })
        .detach();
    }
}

fn finish(outcome: VaultUpgrade, previous: &str, proxy: &str, cx: &mut App) -> State {
    let mut pending = Vec::new();
    let stats = outcome.stats;
    if !outcome.verifier_saved {
        pending.push("master key verification file");
    }
    if !outcome.session_protected {
        pending.push("local login session");
    }
    if !outcome.unlock_protected {
        pending.push("remembered unlock key");
    }
    if previous != outcome.webdav || proxy != outcome.proxy {
        let current = AppSettings::global(cx);
        if current.personal_sync.webdav.password != previous
            || current.global_proxy.password != proxy
            || AppSettings::try_update_and_save(cx, |settings| {
                settings.personal_sync.webdav.password = outcome.webdav;
                settings.global_proxy.password = outcome.proxy;
            })
            .is_err()
        {
            pending.push("WebDAV and proxy settings");
        }
    }
    if !pending.is_empty() {
        return State::Problem(format!(
            "Local database verified. Still pending · {}. Check file access and unlock the system credential store, then retry.",
            pending.join(", ")
        ));
    }
    if master_key_meta::pending_kdf_upgrade() {
        master_key_meta::set_pending_kdf_upgrade(false);
    }
    let checked = stats.connections
        + stats.credentials
        + stats.team_key_caches
        + stats.personal_conflicts
        + stats.providers
        + stats.routers;
    let noun = if checked == 1 { "record" } else { "records" };
    State::Done(format!(
        "Verified {checked} local {noun}. Upgraded {}. Your master key is unchanged.",
        stats.changed
    ))
}

impl Render for SecurityPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = matches!(self.state, State::Busy);
        let done = matches!(self.state, State::Done(_));
        let disabled = busy || self.input.read(cx).value().is_empty() || !vault_unlocked();
        let muted = cx.theme().muted_foreground;
        let message = match &self.state {
            State::Ready => None,
            State::Busy => Some(("Verifying local records…".to_owned(), muted)),
            State::Problem(s) => Some((s.clone(), cx.theme().danger)),
            State::Done(s) => Some((s.clone(), cx.theme().success)),
        };
        v_flex().w_full().min_w_0().gap_4()
            .child(h_flex().gap_3().items_center().child(
                div().rounded_lg().p_3().bg(cx.theme().muted)
                    .child(Icon::new(IconName::VpnShield).size_6().text_color(cx.theme().primary))
            ).child(v_flex().flex_1().min_w_0().gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Cascade v1"))
                .child(div().text_sm().text_color(muted)
                    .child("Active for new local secrets and password-protected exports."))))
            .child(v_flex().gap_2().w_full().rounded_lg().p_3().bg(cx.theme().muted)
                .child(detail("Key derivation", "Argon2id + KMAC256", cx))
                .child(detail("Encryption", "XChaCha20 → AES-256-CTR", cx))
                .child(detail("Authentication", "KMAC256 · 256-bit tag", cx)))
            .when(!done, |panel| panel.child(v_flex().gap_2()
                .child(div().font_weight(FontWeight::MEDIUM).child("Upgrade existing secrets"))
                .child(div().text_sm().text_color(muted).child(
                    "Checks connections, Keychain, AI provider keys, proxies, WebDAV, local sessions and sync records. Cloud data and external password managers stay unchanged."
                ))
                .child(div().text_sm().child("Older versions cannot open converted records. Keep a protected backup before upgrading."))
                .child(Input::new(&self.input).w_full().disabled(busy))))
            .when_some(message, |panel, (text, color)| panel.child(div().text_sm().text_color(color).child(text)))
            .child(h_flex().w_full().justify_end().gap_2()
                .child(Button::new("close-security").label(if done { "Done" } else { "Cancel" })
                    .ghost().disabled(busy)
                    .on_click(|_,window,cx| window.close_dialog(cx)))
                .when(!done, |footer| footer.child(
                    Button::new("upgrade-security").primary()
                        .label(if busy { "Verifying…" } else { "Upgrade and verify" })
                        .disabled(disabled)
                        .on_click(cx.listener(|panel, _, window, cx| panel.submit(window,cx))))))
    }
}

fn detail(name: &'static str, value: &'static str, cx: &App) -> gpui::Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_2()
        .flex_wrap()
        .text_sm()
        .child(div().text_color(cx.theme().muted_foreground).child(name))
        .child(div().font_weight(FontWeight::MEDIUM).child(value))
}
