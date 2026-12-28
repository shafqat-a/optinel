//! RouterOS lives in a normal Optinel tab. The tour has no transport.
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla,
    SharedString, Window, div, prelude::*, px, relative, rems,
};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Sizable,
    scroll::ScrollableElement,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    h_flex, v_flex,
};
use one_assets::IconName;
use one_core::tab_container::{TabContent, TabContentEvent, TabItem, TabOpenMode, TabRoute};
use one_ui::fonts::InterfaceText;
use optinel_mikrotik::{Change, Client, Columns, Profile, Protocol, Row, Section, Traffic};
use std::{
    sync::Arc,
    time::{Instant, Duration},
};
use Section::*;

mod workspace;
mod columns;
mod editor;
mod session;
mod demo;
mod overview;
mod table;
mod login;
mod saved;
mod external;

type Unlock = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

type Field = Entity<InputState>;

enum RouterMessage {
    Info(String),
    Failure(optinel_mikrotik::Error),
}

impl From<&str> for RouterMessage {
    fn from(value: &str) -> Self {
        Self::Info(value.into())
    }
}

impl RouterMessage {
    fn text(&self) -> String {
        match self {
            Self::Info(text) => text.clone(),
            Self::Failure(error) => error.to_string(),
        }
    }
}

pub(crate) struct RouterTab {
    focus: FocusHandle,
    search: Field,
    section: Section,
    rows: Vec<Row>,
    resources: Row,
    identity: String,
    selected: Option<usize>,
    tour: bool,
    login: login::Login,
    unlock: Unlock,
    profile_task: Option<gpui::Task<()>>,
    columns: Columns,
    choosing: Option<Vec<&'static str>>,
    editor: Option<editor::Editor>,
    message: Option<RouterMessage>,
    sort: Option<(&'static str, bool)>,
    page: usize,
    traffic: Traffic,
    sample: Vec<(Section, Vec<Row>)>,
    scroll: gpui::ScrollHandle,
    client: Option<Arc<Client>>,
    route: Option<TabRoute>,
    task: Option<gpui::Task<()>>,
    busy: bool,
    visible: bool,
    automatic: bool,
    updated: Instant,
    failed: bool,
}

fn field(hint: &str, value: &str, masked: bool, window: &mut Window, cx: &mut App) -> Field {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(hint.to_owned())
            .default_value(value.to_owned())
            .masked(masked)
    })
}

fn input_value(input: &Field, cx: &App) -> String {
    input.read(cx).value().to_string()
}

fn set(input: &Field, value: &str, window: &mut Window, cx: &mut App) {
    input.update(cx, |input, cx| {
        input.set_value(value.to_owned(), window, cx)
    });
}

impl RouterTab {
    pub(crate) fn new(unlock: Unlock, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = field("Filter rows", "", false, window, cx);
        cx.subscribe(&search, |s, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                s.page = 0;
                s.selected = None;
                cx.notify();
            }
        })
        .detach();
        let mut tab = Self {
            focus: cx.focus_handle(),
            search,
            section: Resources,
            rows: vec![],
            resources: Row::default(),
            identity: String::new(),
            selected: None,
            tour: false,
            login: login::Login::new(window, cx),
            unlock,
            profile_task: None,
            columns: columns::load(),
            choosing: None,
            editor: None,
            message: None,
            sort: None,
            page: 0,
            traffic: Traffic::default(),
            sample: Vec::new(),
            scroll: gpui::ScrollHandle::new(),
            client: None,
            route: None,
            task: None,
            busy: false,
            visible: true,
            automatic: true,
            updated: Instant::now(),
            failed: false,
        };
        static PREVIEW_OPENED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        if std::env::var_os("OPTINEL_OPEN_MIKROTIK").as_deref()
            == Some(std::ffi::OsStr::new("preview"))
            && PREVIEW_OPENED.set(()).is_ok()
        {
            tab.show_tour(window, cx);
        }
        cx.subscribe_in(
            &tab.login.password,
            window,
            |s, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    s.connect_now(w, cx);
                }
            },
        )
        .detach();
        tab.refresh_saved(cx);
        Self::watch(cx);
        tab
    }

    fn show_tour(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tour = true;
        self.sample = Section::ALL.iter().map(|&s| (s, demo::rows(s))).collect();
        self.failed = false;
        self.identity = demo::rows(Identity)[0].get("name").into();
        self.resources = demo::rows(Resources).remove(0);
        self.open(Resources, window, cx);
    }

    fn open(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.editor.is_some() {
            return;
        }
        self.top();
        self.section = section;
        self.page = 0;
        self.sort = None;
        self.choosing = None;
        self.message = None;
        self.selected = None;
        set(&self.search, "", window, cx);
        self.rows.clear();
        if self.tour {
            self.rows = self
                .sample
                .iter()
                .find(|(s, _)| *s == self.table_section())
                .map(|(_, rows)| rows.clone())
                .unwrap_or_default();
        } else {
            self.fetch(cx);
        }
        cx.notify();
    }

    fn top(&self) {
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
    }
}

fn panel(cx: &App) -> Div {
    v_flex()
        .w_full()
        .flex_shrink_0()
        .gap_3()
        .p_4()
        .border_1()
        .border_color(cx.theme().border)
        .rounded_lg()
}

fn badge(label: &str, color: Hsla) -> Div {
    h_flex()
        .flex_shrink_0()
        .rounded_md()
        .bg(color.opacity(0.10))
        .px_2()
        .py_1()
        .gap_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(div().rounded_full().size(px(6.)).bg(color))
        .child(label.to_owned())
}

impl EventEmitter<TabContentEvent> for RouterTab {}
impl Focusable for RouterTab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl TabContent for RouterTab {
    fn on_activate(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.visible = true;
    }
    fn on_deactivate(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.visible = false;
    }
    fn content_key(&self) -> &'static str {
        "MikroTik"
    }
    fn title(&self, _: &App) -> SharedString {
        self.client
            .as_ref()
            .map_or_else(|| "MikroTik".into(), |c| c.profile().name.clone().into())
    }
    fn title_tooltip(&self, _: &App) -> Option<SharedString> {
        let p = self.client.as_ref()?.profile();
        Some(format!("{} · {} · {}", p.name, p.authority(), p.protocol.label()).into())
    }
    fn can_disconnect(&self, _: &App) -> bool {
        self.client.is_some() && !(self.busy && self.editor.is_some())
    }
    fn disconnect(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_disconnect(cx) {
            return false;
        }
        RouterTab::disconnect(self, cx);
        true
    }
    fn try_close(&mut self, _: &str, _: &mut Window, _: &mut Context<Self>) -> gpui::Task<bool> {
        gpui::Task::ready(!self.login.persisting && !(self.busy && self.editor.is_some()))
    }
    fn tab_route(&self, _: &App) -> Option<TabRoute> {
        self.route.clone()
    }
    fn icon(&self, _: &App) -> Option<Icon> {
        Some(IconName::MikrotikColor.into())
    }
}
impl Render for RouterTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = if self.tour || self.client.is_some() {
            self.workspace(cx).into_any_element()
        } else {
            self.sign_in(window, cx).into_any_element()
        };
        v_flex()
            .id("mt-root")
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(view)
    }
}
