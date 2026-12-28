use super::*;
use optinel_mikrotik::Columns;
use std::path::PathBuf;

fn file() -> Option<PathBuf> {
    Some(one_core::app_dirs::data_dir()?.join("mikrotik/columns.json"))
}

pub(super) fn load() -> Columns {
    file()
        .and_then(|p| Columns::load(&p).ok())
        .unwrap_or_default()
}

impl RouterTab {
    pub(super) fn choose_columns(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        self.choosing = if self.choosing.is_some() {
            None
        } else {
            Some(self.columns.get(self.table_section()))
        };
        cx.notify();
    }

    fn toggle_column(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let Some(list) = &mut self.choosing else {
            return;
        };
        if list.contains(&key) {
            if list.len() > 1 {
                list.retain(|c| *c != key);
            }
        } else {
            list.push(key);
        }
        cx.notify();
    }

    fn move_column(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(list) = &mut self.choosing
            && from < list.len()
            && to < list.len()
        {
            list.swap(from, to);
            cx.notify();
        }
    }

    fn apply_columns(&mut self, cx: &mut Context<Self>) {
        let section = self.table_section();
        let Some(list) = self.choosing.take() else {
            return;
        };
        if self.sort.is_some_and(|(key, _)| !list.contains(&key)) {
            self.sort = None;
        }
        // Merge the current menu into preferences saved by other router tabs.
        if let Some(latest) = file().and_then(|p| Columns::load(&p).ok()) {
            self.columns = latest;
        }
        self.columns.set(section, &list);
        if file().and_then(|p| self.columns.save(&p).ok()).is_none() && !self.failed {
            self.message =
                Some("Columns changed for this window. Could not save preferences.".into());
        }
        cx.notify();
    }

    pub(super) fn picker(&self, cx: &mut Context<Self>) -> Div {
        let section = self.table_section();
        let Some(list) = &self.choosing else {
            return div();
        };
        let muted = cx.theme().muted_foreground;
        let mut choices = h_flex().w_full().flex_wrap().gap_1();
        for (i, key) in section.available().enumerate() {
            let active = list.contains(&key);
            choices = choices.child(
                Button::new(("mt-col", i))
                    .small()
                    .label(table::label(key))
                    .when(active, |b| b.icon(IconName::Check).primary())
                    .disabled(active && list.len() == 1)
                    .on_click(cx.listener(move |s, _, _, cx| s.toggle_column(key, cx))),
            );
        }
        let mut order = h_flex().flex_wrap().gap_2();
        for (i, &key) in list.iter().enumerate() {
            order = order.child(
                h_flex()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new(("mt-left", i))
                            .xsmall()
                            .ghost()
                            .icon(IconName::ChevronLeft)
                            .tooltip("Move left")
                            .disabled(i == 0)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.move_column(i, i.saturating_sub(1), cx)
                            })),
                    )
                    .child(div().text_xs().child(table::label(key)))
                    .child(
                        Button::new(("mt-right", i))
                            .xsmall()
                            .ghost()
                            .icon(IconName::ChevronRight)
                            .tooltip("Move right")
                            .disabled(i + 1 == list.len())
                            .on_click(cx.listener(move |s, _, _, cx| s.move_column(i, i + 1, cx))),
                    ),
            );
        }
        panel(cx)
            .child(
                div()
                    .section_title()
                    .child(format!("{} columns", section.title())),
            )
            .child(choices)
            .child(div().text_xs().text_color(muted).child("Column order"))
            .child(order)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("mt-cols-reset")
                            .small()
                            .ghost()
                            .label("Reset to defaults")
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.choosing = Some(Columns::default().get(section));
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("mt-cols-cancel")
                            .small()
                            .label("Cancel")
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.choosing = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("mt-cols-save")
                            .small()
                            .primary()
                            .label("Apply columns")
                            .on_click(cx.listener(|s, _, _, cx| s.apply_columns(cx))),
                    ),
            )
    }
}
