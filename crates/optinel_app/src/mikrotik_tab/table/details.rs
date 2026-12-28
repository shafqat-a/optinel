use super::*;

impl RouterTab {
    pub(super) fn pages(&self, page: usize, total: usize, cx: &mut Context<Self>) -> Div {
        let count = if total == 0 {
            if self.rows.is_empty() {
                "No records in this menu.".into()
            } else {
                "No matching rows.".into()
            }
        } else {
            format!(
                "{}–{} of {total}",
                page * PAGE + 1,
                ((page + 1) * PAGE).min(total)
            )
        };
        h_flex()
            .gap_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(count)
            .child(div().flex_1())
            .when(total > PAGE, |s| {
                s.child(
                    Button::new("mt-prev")
                        .small()
                        .label("Previous")
                        .disabled(page == 0)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.page = page.saturating_sub(1);
                            s.top();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("mt-next")
                        .small()
                        .label("Next")
                        .disabled((page + 1) * PAGE >= total)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.page = page + 1;
                            s.top();
                            cx.notify();
                        })),
                )
            })
    }

    pub(in super::super) fn detail(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let Some(row) = self.rows.get(i) else {
            return div();
        };
        let section = self.table_section();
        let fields = section.available().filter(|k| {
            !row.get(k).is_empty() || self.rate(row, k).is_some() && k.ends_with("-bps")
        });
        let mut buttons = h_flex()
            .gap_2()
            .flex_wrap()
            .child(div().section_title().child("Details"))
            .child(div().flex_1());
        for (idx, action) in [
            Action::Edit,
            Action::Enable,
            Action::Disable,
            Action::Remove,
        ]
        .into_iter()
        .enumerate()
        {
            if section.can_change(action, Some(row)) {
                buttons = buttons.child(
                    Button::new(("mt-change", idx))
                        .small()
                        .label(action.title())
                        .disabled(self.busy || self.failed)
                        .on_click(cx.listener(move |s, _, w, cx| s.edit(action, Some(i), w, cx))),
                );
            }
        }
        panel(cx)
            .child(
                buttons.child(
                    Button::new("mt-back")
                        .small()
                        .ghost()
                        .label("Close")
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.selected = None;
                            cx.notify();
                        })),
                ),
            )
            .when(row.flag("dynamic"), |s| {
                s.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Dynamic record · managed by RouterOS"),
                )
            })
            .children(fields.map(|key| {
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(
                        div()
                            .w(rems(9.))
                            .text_color(cx.theme().muted_foreground)
                            .child(label(key)),
                    )
                    .child(div().flex_1().min_w_0().child(self.value(row, key)))
            }))
    }
}
