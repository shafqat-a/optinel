use super::*;

impl RouterTab {
    fn saved_row(
        &self,
        index: usize,
        row: &SavedRouter,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = &row.profile;
        let active = self
            .login
            .current
            .as_ref()
            .is_some_and(|r| r.profile.id == p.id);
        let bg = cx.theme().muted;
        let saved = row.clone();
        let subtitle = format!("{} · {}", p.authority(), p.protocol.label());
        v_flex()
            .id(("mt-saved", index))
            .flex_shrink_0()
            .w_full()
            .px_2()
            .py_2()
            .gap_1()
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(bg))
            .when(active, |s| s.bg(cx.theme().primary.opacity(0.12)))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(p.name.clone()),
                    )
                    .when(p.vpn.is_some(), |s| {
                        s.child(IconName::VpnShield.mono().with_size(px(15.)))
                    })
                    .when(row.has_password, |s| {
                        s.child(IconName::Key.mono().with_size(px(15.)))
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(subtitle),
            )
            .on_click(cx.listener(move |s, _, w, cx| {
                if s.busy {
                    return;
                }
                s.login.fill(Some(saved.clone()), w, cx);
                s.message = None;
                s.failed = false;
                cx.notify();
            }))
    }

    pub(in super::super) fn saved_panel(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let mut body = panel(cx).bg(cx.theme().background).child(
            h_flex()
                .gap_1()
                .child(div().flex_1().section_title().child("Saved routers"))
                .child(
                    Button::new("mt-reload")
                        .small()
                        .ghost()
                        .icon(IconName::Refresh)
                        .tooltip("Reload saved routers")
                        .disabled(self.busy)
                        .on_click(cx.listener(|s, _, _, cx| s.refresh_saved(cx))),
                )
                .child(
                    Button::new("mt-new")
                        .small()
                        .icon(IconName::Plus)
                        .label("New")
                        .disabled(self.busy)
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.login.fill(None, w, cx);
                            s.message = None;
                            s.failed = false;
                            cx.notify();
                        })),
                ),
        );
        if !self.login.unlocked {
            body = body
                .child(div().text_sm().text_color(muted).child(
                    "Unlock the vault to save routers. You can also connect without saving.",
                ))
                .child(
                    Button::new("mt-unlock")
                        .small()
                        .label("Open vault")
                        .disabled(self.busy)
                        .on_click(cx.listener(|s, _, w, cx| (s.unlock)(w, cx))),
                );
        } else if self.login.saved.is_empty() {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child("Use Save router to keep connection settings in your local vault."),
            );
        } else {
            body = body.child(
                v_flex()
                    .id("mt-saved-list")
                    .max_h(rems(22.))
                    .children(
                        self.login
                            .saved
                            .iter()
                            .enumerate()
                            .map(|(i, r)| self.saved_row(i, r, cx)),
                    )
                    .overflow_y_scrollbar(),
            );
        }
        if let Some(saved) = &self.login.current {
            if self.login.removing {
                body = body
                    .child(div().text_sm().child(format!(
                        "Remove {} and its local saved login?",
                        saved.profile.name
                    )))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("mt-keep")
                                    .small()
                                    .label("Cancel")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.login.removing = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("mt-remove")
                                    .small()
                                    .danger()
                                    .label("Remove")
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|s, _, w, cx| s.remove(w, cx))),
                            ),
                    );
            } else {
                body = body.child(
                    Button::new("mt-remove-prompt")
                        .small()
                        .ghost()
                        .label("Remove profile…")
                        .disabled(self.busy)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.login.removing = true;
                            cx.notify();
                        })),
                );
            }
        }
        body
    }
}
