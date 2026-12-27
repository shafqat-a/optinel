//! Linux draws its own title bar. macOS and Windows keep their native controls.
use super::*;
use gpui_component::button::ButtonCustomVariant;

const GROUP: &str = "linux-window-controls";

impl TabContainer {
    pub(super) fn render_traffic_lights(&self, window: &Window, cx: &App) -> impl IntoElement {
        let on_close = self.on_close_window.clone();
        let [red, yellow, green] = crate::themes::caption_colors();
        let (zoom_id, zoom_icon, zoom_label) = if window.is_maximized() {
            ("restore", IconName::WindowRestore, t!("Window.restore"))
        } else {
            ("maximize", IconName::WindowMaximize, t!("Window.maximize"))
        };

        h_flex()
            .id(GROUP)
            .group(GROUP)
            .h_full()
            .flex_shrink_0()
            .items_center()
            .child(
                caption_button(
                    "close",
                    t!("Window.close").to_string(),
                    red,
                    IconName::WindowClose,
                    cx,
                )
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(close) = &on_close {
                        close(window, cx);
                    } else {
                        window.remove_window();
                    }
                }),
            )
            .child(
                caption_button(
                    "minimize",
                    t!("Window.minimize").to_string(),
                    yellow,
                    IconName::WindowMinimize,
                    cx,
                )
                .on_click(|_, window, cx| {
                    cx.stop_propagation();
                    window.minimize_window();
                }),
            )
            .child(
                caption_button(zoom_id, zoom_label.to_string(), green, zoom_icon, cx).on_click(
                    |_, window, cx| {
                        cx.stop_propagation();
                        window.zoom_window();
                    },
                ),
            )
    }
}

fn caption_button(
    id: &'static str,
    label: String,
    fill: gpui::Hsla,
    icon: IconName,
    cx: &App,
) -> Button {
    // A larger, contiguous hit area keeps the group legible while crossing the gaps.
    Button::new(id)
        .custom(ButtonCustomVariant::new(cx))
        .accessibility_label(label.clone())
        .tooltip(label)
        .tab_stop(false)
        .w(gpui::rems(1.5))
        .h_full()
        .p_0()
        .border_0()
        .child(
            h_flex()
                .debug_selector(move || id.to_owned())
                .flex_shrink_0()
                .size(gpui::rems(0.92))
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(fill)
                .border_1()
                .border_color(gpui::black().opacity(0.12))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(0.0)
                        .group_hover(GROUP, |style| style.opacity(1.0))
                        .text_color(gpui::black().opacity(0.72))
                        .child(Icon::new(icon).mono().with_size(Size::XSmall)),
                ),
        )
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext, WindowOptions};
    use gpui_component::{Root, Theme};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[gpui::test]
    fn caption_buttons_precede_navigation_and_delegate_close(cx: &mut TestAppContext) {
        let closed = Arc::new(AtomicUsize::new(0));
        let on_close = closed.clone();
        let window = cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_global(Theme::default());
            cx.open_window(WindowOptions::default(), |window, cx| {
                let tabs = cx.new(|cx| {
                    TabContainer::new(window, cx)
                        .with_tab_bar_when_empty(true)
                        .with_navigation_sidebar_toggle(true)
                        .with_window_controls(true)
                        .with_window_close_action(Arc::new(move |_, _| {
                            on_close.fetch_add(1, Ordering::SeqCst);
                        }))
                });
                cx.new(|cx| Root::new(tabs, window, cx))
            })
            .expect("open test window")
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let close = cx.debug_bounds("close").expect("close button");
        let minimize = cx.debug_bounds("minimize").expect("minimize button");
        let zoom = cx.debug_bounds("maximize").expect("maximize button");
        let toggle = cx
            .debug_bounds("navigation-sidebar-toggle")
            .expect("sidebar control");
        assert!(close.right() < minimize.left());
        assert!(minimize.right() < zoom.left());
        assert!(zoom.right() < toggle.left());
        assert_eq!(close.size, zoom.size);
        cx.simulate_mouse_down(close.center(), MouseButton::Left, Default::default());
        cx.simulate_mouse_up(close.center(), MouseButton::Left, Default::default());
        cx.run_until_parked();
        assert_eq!(closed.load(Ordering::SeqCst), 1);
    }
}
