use super::*;

pub(super) fn bytes(n: u64) -> String {
    let mut n = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        if n < 1024.0 {
            return if unit == "B" || n >= 100.0 {
                format!("{n:.0} {unit}")
            } else {
                format!("{n:.1} {unit}")
            };
        }
        n /= 1024.0;
    }
    "—".into()
}

fn usage(r: &Row, key: &str) -> Option<(u64, u64)> {
    let total = r.number(&format!("total-{key}"))?;
    let free = r.number(&format!("free-{key}"))?;
    Some((total.checked_sub(free)?, total))
}

fn metric(title: &str, data: Option<(u64, u64)>, accent: Hsla, cx: &App) -> Div {
    let ratio = data
        .filter(|(_, t)| *t > 0)
        .map(|(n, t)| (n as f32 / t as f32).clamp(0., 1.));
    let label = ratio
        .map(|p| format!("{:.0}%", p * 100.))
        .unwrap_or_else(|| "—".into());
    v_flex()
        .gap_2()
        .flex_1()
        .min_w_0()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(title.to_owned()),
        )
        .child(div().page_title().child(label))
        .child(
            div()
                .w_full()
                .rounded_full()
                .bg(accent.opacity(0.12))
                .h(px(5.))
                .child(
                    div()
                        .rounded_full()
                        .bg(accent)
                        .h_full()
                        .w(relative(ratio.unwrap_or(0.))),
                ),
        )
}

impl RouterTab {
    pub(super) fn overview(&self, cx: &mut Context<Self>) -> Div {
        let r = &self.resources;
        let muted = cx.theme().muted_foreground;
        let active = self.rows.iter().filter(|r| r.flag("running")).count();
        let status = format!("{} of {} interfaces up", active, self.rows.len());
        v_flex()
            .gap_3()
            .flex_shrink_0()
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .justify_between()
                    .child(div().page_title().child("Overview"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(format!("Uptime   {}", r.get("uptime"))),
                    ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(metric(
                        "CPU load",
                        r.number("cpu-load").map(|x| (x, 100)),
                        cx.theme().primary,
                        cx,
                    ))
                    .child(metric("Memory", usage(r, "memory"), cx.theme().success, cx))
                    .child(metric(
                        "Storage",
                        usage(r, "hdd-space"),
                        cx.theme().warning,
                        cx,
                    )),
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(muted)
                    .child(IconName::Network.mono().with_size(px(16.)))
                    .child(status)
                    .child(div().flex_1())
                    .child(div().truncate().child(format!(
                        "{} cores   ·   {} MHz   ·   {}",
                        r.get("cpu-count"),
                        r.get("cpu-frequency"),
                        r.get("architecture-name")
                    ))),
            )
    }
}
