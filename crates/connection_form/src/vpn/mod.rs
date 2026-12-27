//! Shared VPN controls for connection forms and the workspace manager.
use std::{rc::Rc, sync::OnceLock};

use gpui::{App, Context, Entity, SharedString, Window, div, prelude::*, px, rems};
use gpui_component::{
    ActiveTheme, Disableable, IndexPath, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputState},
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    v_flex,
};
use one_assets::IconName;
use one_core::storage::{CredentialRepository, GlobalStorageState, StoredConnection};
use optinel_vpn::{Auth, Kind, Manager, Profile, Route, Snapshot, Status, Store, Uuid};

mod changes;
pub use changes::{end_sessions, has_sessions, matches_tab};
mod editor;
mod field;
mod launch;
mod reopen;
pub use reopen::{latest_connection, validate_selection};
pub use editor::open_editor;
pub use field::{RouteField, route_label};
pub use launch::{connect_profile, launch};

pub type Saved = Rc<dyn Fn(Uuid, &mut Window, &mut App)>;
pub type Open = Rc<dyn Fn(StoredConnection, &mut Window, &mut App)>;

pub fn manager() -> &'static Manager {
    static MANAGER: OnceLock<Manager> = OnceLock::new();
    MANAGER.get_or_init(|| {
        let dir = one_core::app_dirs::data_dir()
            .or_else(|| one_core::app_dirs::config_dir().ok())
            .unwrap_or_else(|| std::path::PathBuf::from("/dev/null"));
        Manager::new(Store::new(dir))
    })
}

/// Resolve the selected name once, outside of the tab bar's render path.
pub fn tab_route(route: Route) -> one_core::tab_container::TabRoute {
    use one_core::tab_container::TabRoute;
    let Some(profile) = route.context() else {
        return TabRoute::new(route, None);
    };
    TabRoute::new(route, manager().snapshot().find(profile))
}

/// End just the transport for this connection, including its attached tools.
pub fn end_session_for(connection: &StoredConnection) {
    if let Ok(route) = connection.network_route() {
        end_route(route);
    }
}

pub fn end_route(route: Route) {
    if let Some(ticket) = route.ticket() {
        optinel_vpn::stop_session(ticket);
    }
}

pub fn status_label(state: &Status) -> &'static str {
    match state {
        Status::Checking => "Checking…",
        Status::Offline => "Offline",
        Status::Starting => "Connecting…",
        Status::Connected(_) => "Connected",
        Status::Stopping => "Disconnecting…",
        Status::Unavailable(_) => "Unavailable",
        Status::Failed(_) => "Failed",
        Status::Unusable(_) => "Blocked",
    }
}

#[derive(Clone)]
struct Item(SharedString, String);
impl Item {
    fn new(label: impl Into<SharedString>, value: impl ToString) -> Self {
        Self(label.into(), value.to_string())
    }
}
impl SelectItem for Item {
    type Value = String;
    fn title(&self) -> SharedString {
        self.0.clone()
    }
    fn value(&self) -> &String {
        &self.1
    }
}
type MenuItems = SearchableVec<Item>;
type Choices = Entity<SelectState<MenuItems>>;
type Text = Entity<InputState>;

fn choices(items: Vec<Item>, selected: &str, window: &mut Window, cx: &mut App) -> Choices {
    let index = items
        .iter()
        .position(|i| i.1 == selected)
        .map(IndexPath::new);
    let search = items.len() > 8;
    cx.new(|cx| SelectState::new(MenuItems::new(items), index, window, cx).searchable(search))
}

fn selection(input: &Choices, cx: &App) -> String {
    input.read(cx).selected_value().cloned().unwrap_or_default()
}

fn input(value: &str, hint: &str, masked: bool, window: &mut Window, cx: &mut App) -> Text {
    cx.new(|cx| {
        let mut state = InputState::new(window, cx)
            .placeholder(hint.to_owned())
            .masked(masked);
        if !value.is_empty() {
            state.set_value(value, window, cx);
        }
        state
    })
}

fn labeled(title: impl Into<SharedString>, child: impl IntoElement) -> gpui::Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title.into()),
        )
        .child(child)
}

fn note(message: impl Into<SharedString>, cx: &App) -> gpui::Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(message.into())
}

fn error(message: impl Into<SharedString>, cx: &App) -> gpui::Div {
    div()
        .text_sm()
        .text_color(cx.theme().danger)
        .child(message.into())
}

fn cancel() -> Button {
    Button::new("vpn-cancel")
        .label("Cancel")
        .on_click(|_, window, cx| window.close_dialog(cx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_component::select::SelectDelegate;

    #[gpui::test]
    fn vpn_type_search_narrows_results_and_restores_the_list(cx: &mut gpui::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            let mut items: MenuItems = Kind::ALL
                .iter()
                .map(|k| Item::new(k.label(), k.label()))
                .collect::<Vec<_>>()
                .into();
            items.perform_search("fOrTi", window, cx).detach();
            assert_eq!(items.items_count(0), 1);
            assert_eq!(
                items.item(IndexPath::new(0)).unwrap().1,
                Kind::Fortinet.label()
            );
            items.perform_search("", window, cx).detach();
            assert_eq!(items.items_count(0), Kind::ALL.len());
        });
    }
}
