use super::*;
use super::tasks::Task;

fn caption(label: &'static str) -> gpui::Div {
    div()
        .text_sm()
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(label)
}

fn field(label: &'static str, input: &Field, busy: bool) -> gpui::Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(caption(label))
        .child(Input::new(input).disabled(busy).w_full())
}

fn purpose(mode: Mode) -> &'static str {
    match mode {
        Mode::Login => "The username comes from the same item as the password.",
        Mode::Password => "Enter the username in the connection. VPNs use only this field.",
        Mode::SshKey => "Choose the private key field and set your SSH username in the connection.",
    }
}

impl Panel {
    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let guide = match self.provider {
            Provider::OnePassword => "https://www.1password.dev/cli/app-integration",
            Provider::LastPass => "https://github.com/lastpass/lastpass-cli#readme",
        };
        let (label, color) = if self.paused {
            ("Paused", cx.theme().warning)
        } else if !self.installed {
            ("CLI missing", cx.theme().warning)
        } else {
            ("CLI installed", cx.theme().success)
        };
        h_flex()
            .w_full()
            .gap_2()
            .child(IconName::Key.mono().with_size(px(16.)).text_color(color))
            .child(div().text_sm().text_color(color).child(label))
            .child(div().flex_1())
            .child(
                Button::new("manager-setup")
                    .small()
                    .ghost()
                    .label("Setup guide")
                    .on_click(move |_, _, cx| cx.open_url(guide)),
            )
            .child(
                Button::new("manager-pause")
                    .small()
                    .label(if self.paused {
                        "Resume plugin"
                    } else {
                        "Pause plugin"
                    })
                    .disabled(self.pending.is_some() || !vault_unlocked())
                    .on_click(cx.listener(|s, _, _, cx| s.toggle(cx))),
            )
    }

    fn method(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut buttons = h_flex()
            .gap_1()
            .w_full()
            .p_1()
            .rounded_lg()
            .bg(cx.theme().muted);
        for (mode, label) in [
            (Mode::Login, "Login"),
            (Mode::Password, "Password only"),
            (Mode::SshKey, "SSH key"),
        ] {
            if self.provider == Provider::LastPass && mode == Mode::SshKey {
                continue;
            }
            let selected = self.mode == mode;
            buttons = buttons.child(
                Button::new(label)
                    .small()
                    .flex_1()
                    .label(label)
                    .when(!selected, |button| button.ghost())
                    .when(selected, |button| button.primary())
                    .disabled(self.pending.is_some() || self.original.is_some() && !selected)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.mode = mode;
                        s.problem = None;
                        s.checked = false;
                        cx.notify();
                    })),
            );
        }
        v_flex()
            .gap_1()
            .child(caption(match self.provider {
                Provider::OnePassword => "Use from 1Password",
                Provider::LastPass => "Use from LastPass",
            }))
            .child(buttons)
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(purpose(self.mode)),
            )
    }

    fn editor(&self, cx: &mut Context<Self>) -> gpui::Div {
        let busy = self.pending.is_some();
        let reference = Input::new(&self.reference).w_full().disabled(busy);
        let browse = Button::new("manager-browse")
            .label("Browse")
            .icon(IconName::Folder)
            .disabled(busy || !self.installed)
            .on_click(cx.listener(|s, _, w, cx| s.run(Task::Browse, w, cx)));
        let (info, account_label, reference_label, missing) = match self.provider {
            Provider::OnePassword => (
                "Optinel keeps the name and an encrypted link on this device. It asks before reading a secret.",
                "Account (optional)",
                "Field reference",
                providers::Error::Missing,
            ),
            Provider::LastPass => (
                "In a terminal, run lpass login followed by your email. Browse to link an item. Optinel asks before reading its password.",
                "LastPass account",
                "Item ID",
                providers::Error::LastPassMissing,
            ),
        };
        v_flex()
            .w_full()
            .gap_3()
            .pr_1()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(info),
            )
            .when(!self.installed, |panel| {
                panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().warning)
                        .child(missing.to_string()),
                )
            })
            .child(
                h_flex()
                    .gap_3()
                    .child(field("Keychain name", &self.name, busy))
                    .child(field(account_label, &self.account, busy)),
            )
            .child(
                v_flex().gap_1().child(caption(reference_label)).child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(reference))
                        .child(browse),
                ),
            )
            .child(self.method(cx))
    }

    fn footer(&self, cx: &mut Context<Self>) -> gpui::Div {
        let editor = matches!(self.page, Page::Editor) && !self.paused && vault_unlocked();
        let busy = self.pending.is_some();
        h_flex()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .when(editor, |row| {
                row.child(
                    Button::new("manager-test")
                        .label("Test link")
                        .ghost()
                        .disabled(busy || !self.installed)
                        .tooltip(format!(
                            "Ask {} for the selected fields and discard the result",
                            self.provider.name()
                        ))
                        .on_click(cx.listener(|s, _, w, cx| s.run(Task::Test, w, cx))),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("manager-cancel")
                    .ghost()
                    .label(if self.paused || !vault_unlocked() {
                        "Close"
                    } else {
                        "Cancel"
                    })
                    .on_click(cx.listener(|s, _, window, cx| {
                        if let Some(job) = s.pending.take() {
                            job.cancel();
                        }
                        window.close_dialog(cx);
                    })),
            )
            .when(editor, |row| {
                row.child(
                    Button::new("manager-save")
                        .label(if self.original.is_some() {
                            "Save changes"
                        } else {
                            "Add link"
                        })
                        .primary()
                        .disabled(busy)
                        .on_click(cx.listener(|s, _, w, cx| s.save(w, cx))),
                )
            })
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = (window.viewport_size().height - px(295.)).max(px(155.));
        let content = if !vault_unlocked() {
            div().text_sm().child(format!(
                "Unlock Optinel’s Keychain to use {}.",
                self.provider.name()
            ))
        } else if self.paused {
            div()
                .text_sm()
                .child("New requests are paused. Saved links and open sessions are unchanged.")
        } else if matches!(self.page, Page::Editor) {
            div().child(
                div()
                    .id("manager-editor")
                    .w_full()
                    .max_h(height)
                    .overflow_y_scrollbar()
                    .child(self.editor(cx)),
            )
        } else {
            self.browser(height, cx)
        };
        v_flex()
            .gap_3()
            .w_full()
            .child(self.header(cx))
            .child(content)
            .when(self.pending.is_some(), |v| {
                v.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.provider.waiting_message()),
                )
            })
            .when(self.checked, |v| {
                v.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().success)
                        .child("Link verified. The test value was discarded."),
                )
            })
            .when_some(self.problem.clone(), |v, message| {
                v.child(div().text_sm().text_color(cx.theme().danger).child(message))
            })
            .child(self.footer(cx))
    }
}
