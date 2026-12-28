mod details;
use super::*;
use optinel_mikrotik::{Action, compare};

pub(super) fn label(key: &str) -> String {
    match key {
        "rx-byte" => "Received".into(),
        "tx-byte" => "Sent".into(),
        "rx-bps" => "Rx rate".into(),
        "tx-bps" => "Tx rate".into(),
        "running" => "Status".into(),
        "mac-address" => "MAC address".into(),
        "dst-address" => "Destination".into(),
        "src-address" => "Source".into(),
        "vlan-id" => "VLAN ID".into(),
        "host-name" => "Host name".into(),
        "mtu" | "pvid" | "ssid" | "ttl" => key.to_uppercase(),
        _ => {
            let mut s = key.replace('-', " ");
            if let Some(first) = s.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            s
        }
    }
}

fn speed(bps: u64) -> String {
    for (factor, unit) in [
        (1_000_000_000, "Gb/s"),
        (1_000_000, "Mb/s"),
        (1_000, "kb/s"),
    ] {
        if bps >= factor {
            return format!("{:.1} {unit}", bps as f64 / factor as f64);
        }
    }
    format!("{bps} b/s")
}

fn width(key: &str) -> f32 {
    match key {
        "host-name" | "name" | "interface" | "mac-address" | "address" | "dst-address"
        | "src-address" | "gateway" => 10.,
        "mtu" | "pvid" | "vlan-id" | "type" | "active" | "dynamic" | "distance" => 5.,
        "message" | "comment" => 19.,
        _ => 7.5,
    }
}
const PAGE: usize = 64;

impl RouterTab {
    pub(super) fn table_section(&self) -> Section {
        if self.section == Resources {
            Interfaces
        } else {
            self.section
        }
    }

    fn rate(&self, row: &Row, key: &str) -> Option<u64> {
        let (rx, tx) = self.traffic.rate(row.get(".id"))?;
        Some(if key == "rx-bps" { rx } else { tx })
    }

    fn value(&self, r: &Row, key: &str) -> String {
        match (key, r.get(key)) {
            ("rx-bps" | "tx-bps", _) => self.rate(r, key).map(speed).unwrap_or_else(|| "—".into()),
            (_, "") => "—".into(),
            ("tx-byte" | "rx-byte" | "bytes", s) => r
                .number(key)
                .map(overview::bytes)
                .unwrap_or_else(|| s.into()),
            (_, "true") => "Yes".into(),
            (_, "false") => "No".into(),
            (_, s) => s.into(),
        }
    }

    fn cell(&self, key: &str, r: &Row, cx: &App) -> Div {
        let col = div()
            .flex_1()
            .flex_basis(rems(width(key)))
            .min_w_0()
            .truncate();
        if key == "running" {
            let (label, color) = if r.flag("disabled") {
                ("Disabled", cx.theme().muted_foreground)
            } else if r.flag("running") {
                ("Up", cx.theme().success)
            } else {
                ("Down", cx.theme().muted_foreground)
            };
            col.flex().items_center().child(badge(label, color))
        } else {
            col.child(self.value(r, key))
        }
    }

    pub(super) fn table_header(&self, cx: &mut Context<Self>) -> Div {
        let section = self.table_section();
        let overview = self.section == Resources;
        let active = self.editor.is_none() && !self.busy;
        h_flex()
            .w_full()
            .flex_shrink_0()
            .gap_2()
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(rems(7.))
                    .truncate()
                    .when(overview, |s| s.section_title())
                    .when(!overview, |s| s.page_title())
                    .child(section.title()),
            )
            .child(
                div()
                    .w(rems(11.))
                    .child(Input::new(&self.search).small().w_full()),
            )
            .child(
                Button::new("mt-columns")
                    .label("Columns")
                    .icon(IconName::ListChecks)
                    .small()
                    .disabled(!active)
                    .on_click(cx.listener(|s, _, _, cx| s.choose_columns(cx))),
            )
            .when(section.can_add(), |s| {
                s.child(
                    Button::new("mt-add")
                        .label("Add")
                        .icon(IconName::Plus)
                        .small()
                        .disabled(!active || self.failed)
                        .primary()
                        .on_click(cx.listener(|s, _, w, cx| s.edit(Action::Add, None, w, cx))),
                )
            })
            .when(overview, |s| {
                s.child(
                    Button::new("mt-open-if")
                        .label("View all")
                        .small()
                        .disabled(!active)
                        .on_click(cx.listener(|s, _, w, cx| s.open(Interfaces, w, cx))),
                )
            })
    }

    fn heading(&self, props: &[&'static str], editing: bool, cx: &mut Context<Self>) -> Div {
        let mut header = h_flex()
            .gap_2()
            .px_3()
            .h(rems(2.25))
            .bg(cx.theme().muted.opacity(0.5))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground);
        for (i, &key) in props.iter().enumerate() {
            let sorted = self.sort.filter(|(k, _)| *k == key);
            let mark = match sorted {
                None => "",
                Some((_, false)) => " ↑",
                Some(_) => " ↓",
            };
            header = header.child(
                div()
                    .id(("mt-sort", i))
                    .flex_1()
                    .flex_basis(rems(width(key)))
                    .min_w_0()
                    .truncate()
                    .cursor_pointer()
                    .child(format!("{}{mark}", label(key)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.sort = match sorted {
                            None => Some((key, false)),
                            Some((_, false)) => Some((key, true)),
                            Some(_) => None,
                        };
                        s.page = 0;
                        cx.notify();
                    })),
            );
        }
        header.when(editing, |s| s.child(div().w(rems(4.)).child("Action")))
    }

    fn filtered(&self, cx: &App) -> Vec<usize> {
        let filter = input_value(&self.search, cx).trim().to_lowercase();
        let mut ids: Vec<_> = (0..self.rows.len())
            .filter(|i| filter.is_empty() || self.rows[*i].contains(&filter))
            .collect();
        if let Some((key, descending)) = self.sort {
            ids.sort_by(|&a, &b| {
                let (a, b) = (&self.rows[a], &self.rows[b]);
                let order = if matches!(key, "rx-bps" | "tx-bps") {
                    self.rate(a, key).cmp(&self.rate(b, key))
                } else {
                    compare(a.get(key), b.get(key))
                };
                if descending { order.reverse() } else { order }
            });
        }
        ids
    }

    pub(super) fn table(&self, cx: &mut Context<Self>) -> Div {
        let section = self.table_section();
        let editing = !section.editable().is_empty();
        let props = self.columns.get(section);
        let ids = self.filtered(cx);
        let total = ids.len();
        let page = self.page.min(total.saturating_sub(1) / PAGE);
        let min = props.iter().map(|k| width(k) + 0.5).sum::<f32>() + if editing { 6. } else { 2. };
        let mut list = v_flex()
            .flex_shrink_0()
            .w_full()
            .min_w(rems(min))
            .child(self.heading(&props, editing, cx));
        for &i in ids.iter().skip(page * PAGE).take(PAGE) {
            list = list.child(self.table_row(i, &props, cx));
        }
        let panel = div()
            .id("mt-wide-table")
            .w_full()
            .child(list)
            .overflow_x_scrollbar();
        v_flex()
            .w_full()
            .flex_shrink_0()
            .gap_2()
            .child(
                div()
                    .w_full()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_lg()
                    .overflow_hidden()
                    .child(panel),
            )
            .child(self.pages(page, total, cx))
    }

    fn table_row(
        &self,
        i: usize,
        props: &[&str],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let row = &self.rows[i];
        let section = self.table_section();
        let can_edit = section.can_change(Action::Edit, Some(row));
        let active = self.selected == Some(i);
        let hover = cx.theme().muted.opacity(0.44);
        let mut line = h_flex()
            .id(("mt-row", i))
            .w_full()
            .gap_2()
            .px_3()
            .h(rems(2.6))
            .cursor_pointer()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_sm()
            .hover(|s| s.bg(hover))
            .when(active, |s| s.bg(cx.theme().primary.opacity(0.10)))
            .children(props.iter().map(|p| self.cell(p, row, cx)));
        if !section.editable().is_empty() {
            line = line.child(div().w(rems(4.)).when(can_edit, |s| {
                s.child(
                    Button::new(("mt-edit", i))
                        .xsmall()
                        .label("Edit")
                        .disabled(self.busy || self.failed)
                        .on_click(cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            s.edit(Action::Edit, Some(i), w, cx);
                        })),
                )
            }));
        }
        line.on_click(cx.listener(move |s, e: &gpui::ClickEvent, w, cx| {
            if s.busy {
                return;
            }
            if can_edit && e.click_count() > 1 {
                s.edit(Action::Edit, Some(i), w, cx);
                return;
            }
            s.selected = (!active).then_some(i);
            s.choosing = None;
            s.top();
            cx.notify();
        }))
    }
}
