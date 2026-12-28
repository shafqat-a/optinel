use super::*;
use optinel_mikrotik::{Change, Action};

pub(super) struct Editor {
    action: Action,
    section: Section,
    old: Option<Row>,
    inputs: Vec<(&'static str, Field)>,
    review: Option<Change>,
    error: Option<String>,
}

impl Editor {
    fn prepare(&mut self, cx: &App) {
        let values: Vec<_> = self
            .inputs
            .iter()
            .map(|(k, f)| (*k, input_value(f, cx)))
            .collect();
        let changes: Vec<_> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        match Change::new(self.section, self.action, self.old.as_ref(), &changes) {
            Ok(change) => {
                self.review = Some(change);
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

fn initial(key: &str, section: Section) -> &'static str {
    match (section, key) {
        (Routes, "distance") => "1",
        (Dhcp, "server") => "all",
        (Dns, "ttl") => "1d",
        (Queues, "max-limit") => "0/0",
        _ => "",
    }
}

fn hint(key: &str, section: Section) -> &'static str {
    match (section, key) {
        (Addresses, "address") | (_, "dst-address") => "192.0.2.1/24",
        (_, "comment") => "Optional",
        (_, "interface") => "ether2",
        (_, "mac-address") => "00:00:00:00:00:00",
        (_, "max-limit") => "Upload / download  ·  10M/50M",
        _ => "",
    }
}

impl RouterTab {
    pub(super) fn edit(
        &mut self,
        action: Action,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let section = self.table_section();
        let row = index.and_then(|i| self.rows.get(i)).cloned();
        if !section.can_change(action, row.as_ref()) || self.busy || self.failed {
            return;
        }
        self.top();
        self.message = None;
        self.choosing = None;
        let mut editor = Editor {
            action,
            section,
            old: row,
            inputs: Vec::new(),
            review: None,
            error: None,
        };
        if matches!(action, Action::Edit | Action::Add) {
            for key in section.editable() {
                let value = editor
                    .old
                    .as_ref()
                    .map_or_else(|| initial(key, section), |r| r.get(key));
                let input = field(hint(key, section), value, false, window, cx);
                editor.inputs.push((key, input));
            }
            if let Some((_, f)) = editor.inputs.first() {
                window.focus(&f.focus_handle(cx), cx);
            }
        } else {
            editor.prepare(cx);
        }
        self.selected = index;
        self.editor = Some(editor);
        cx.notify();
    }

    fn review(&mut self, cx: &mut Context<Self>) {
        if let Some(e) = self.editor.as_mut() {
            e.prepare(cx);
        }
        cx.notify();
    }

    pub(super) fn render_editor(&self, cx: &mut Context<Self>) -> Div {
        let Some(e) = &self.editor else {
            return div();
        };
        let busy = self.busy;
        let title = if e.review.is_some() {
            "Review change"
        } else {
            e.action.title()
        };
        let name = e
            .old
            .as_ref()
            .map(|r| target(e.section, r))
            .unwrap_or_default();
        let mut form = panel(cx).child(
            h_flex()
                .gap_3()
                .child(
                    div()
                        .section_title()
                        .child(format!("{title} · {}", e.section.title())),
                )
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(name),
                ),
        );
        if let Some(change) = &e.review {
            form = form.child(self.review_details(change, cx));
        } else {
            for pair in e.inputs.chunks(2) {
                form = form.child(h_flex().gap_3().children(pair.iter().map(|(key, f)| {
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(div().text_sm().child(table::label(key)))
                        .child(Input::new(f).w_full().disabled(busy))
                })));
            }
        }
        if let Some(error) = &e.error {
            form = form.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.clone()),
            );
        }
        form.child(self.editor_actions(e, cx))
    }

    fn editor_actions(&self, e: &Editor, cx: &mut Context<Self>) -> Div {
        let busy = self.busy;
        let mut controls = h_flex().gap_2().justify_end().child(
            Button::new("mt-edit-cancel")
                .small()
                .label("Cancel")
                .disabled(busy)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.editor = None;
                    s.selected = None;
                    cx.notify();
                })),
        );
        if let Some(change) = &e.review {
            if !e.inputs.is_empty() {
                controls = controls.child(
                    Button::new("mt-edit-back")
                        .small()
                        .label("Back")
                        .disabled(busy)
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(e) = &mut s.editor {
                                e.review = None;
                            }
                            cx.notify();
                        })),
                );
            }
            let change = change.clone();
            let removing = !self.tour && change.action() == Action::Remove;
            let label = if busy {
                "Applying…"
            } else if self.tour {
                "Apply to preview"
            } else if removing {
                "Remove from router"
            } else {
                "Apply to router"
            };
            controls.child(
                Button::new("mt-edit-apply")
                    .small()
                    .when(removing, |b| b.danger())
                    .when(!removing, |b| b.primary())
                    .label(label)
                    .disabled(busy)
                    .on_click(cx.listener(move |s, _, w, cx| s.apply(change.clone(), w, cx))),
            )
        } else {
            controls.child(
                Button::new("mt-edit-review")
                    .small()
                    .primary()
                    .label("Review change")
                    .on_click(cx.listener(|s, _, _, cx| s.review(cx))),
            )
        }
    }

    fn review_details(&self, change: &Change, cx: &App) -> Div {
        let target = match &self.client {
            Some(client) => format!("{} · {}", self.identity, client.profile().authority()),
            None => "Offline preview".to_owned(),
        };
        let mut details = v_flex().gap_2().text_sm().child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{} on {target}", change.action().title())),
        );
        for (key, value) in change.values() {
            let old = change.original().map(|r| r.get(key)).unwrap_or_default();
            let shown = if value.is_empty() { "(clear)" } else { value };
            let text = if old.is_empty() {
                shown.into()
            } else {
                format!("{old}  →  {shown}")
            };
            details = details.child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .w(rems(9.))
                            .text_color(cx.theme().muted_foreground)
                            .child(table::label(key)),
                    )
                    .child(div().flex_1().min_w_0().child(text)),
            );
        }
        let message = if self.tour {
            "Only the sample data in this tab will change."
        } else {
            "Changes take effect immediately and can interrupt access. Verify the router and keep a recovery path available."
        };
        details.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(message),
        )
    }
}
fn target(section: Section, r: &Row) -> String {
    let fields = section
        .columns()
        .take(2)
        .map(|k| r.get(k))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    format!("{}  {}", r.get(".id"), fields.join(" · "))
}
