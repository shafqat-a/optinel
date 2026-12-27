//! 用真实 GPUI 窗口和鼠标事件验证外壳，而不是匹配实现字符串。
//!
//! 这是完整 OptinelApp 的集成测试，默认不注册：HomePage::new 会恢复主密钥并加载业务状态，
//! 不能把跨 crate 的 cfg(test) 当成真实用户数据隔离保证。需要专门的隔离运行环境后，
//! 再显式启用 `full-shell-layout-tests` 编译运行（Linux 可用 scripts/test-apple-ui.sh）。
#![cfg(feature = "full-shell-layout-tests")]

use crate::optinel_app::OptinelApp;
use gpui::{
    AppContext, Bounds, Entity, MouseButton, Size, TestAppContext, VisualTestContext, WindowBounds,
    WindowOptions, px,
};
use gpui_component::{Root, WindowExt};
use one_core::app_paths::{AppPathOverrides, initialize_app_paths, process_context};
use one_core::settings::{AppLayout, AppSettings};
use one_core::storage::{
    ConnectionRepository, GlobalStorageState, StorageManager, WorkspaceRepository,
    connection::SqliteConnection, migration::run_migrations,
};

fn open_shell(
    cx: &mut TestAppContext,
    size: Size<gpui::Pixels>,
) -> (VisualTestContext, Entity<OptinelApp>) {
    // 侧栏开关会保存设置，路径在进程中只初始化一次，不能落到用户配置目录。
    static PROFILE: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    PROFILE.get_or_init(|| {
        let dir = tempfile::tempdir().expect("临时设置目录");
        let context = process_context().expect("测试环境");
        initialize_app_paths(&AppPathOverrides::with_data_dir(dir.path()), &context)
            .expect("隔离测试设置");
        dir
    });
    let temp = tempfile::tempdir().expect("临时测试数据库目录");
    let connection = SqliteConnection::open(temp.path().join("layout.db")).expect("打开测试数据库");
    connection
        .with_connection(|connection| run_migrations(connection))
        .expect("初始化测试数据库");
    let storage = StorageManager::new_with_connection(connection.clone());
    storage.register(ConnectionRepository::new(connection.clone()));
    storage.register(WorkspaceRepository::new(connection));

    cx.update(|cx| {
        gpui_component::init(cx);
        cx.set_global(GlobalStorageState {
            storage: storage.clone(),
        });
        one_core::llm::init(cx);
        one_core::themes::init(cx);
        one_core::tab_container::init(cx);
        one_core::gpui_tokio::init(cx);
        one_ui::init(cx, Default::default());
        crate::auth::init(cx);
        cx.set_global(GlobalStorageState {
            storage: storage.clone(),
        });
        let settings = AppSettings {
            app_layout: AppLayout::GlobalNavigation,
            connection_sidebar_expanded: true,
            ..AppSettings::default()
        };
        settings.apply_font_size(cx);
        cx.set_global(settings);
    });

    let (window, app) = cx.update(|cx| {
        let window_bounds = Bounds::centered(None, size, cx);
        let mut app = None;
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    let entity = cx.new(|cx| {
                        cx.set_global(GlobalStorageState {
                            storage: storage.clone(),
                        });
                        OptinelApp::new(window, cx)
                    });
                    app = Some(entity.clone());
                    cx.new(|cx| Root::new(entity, window, cx))
                },
            )
            .expect("打开真实 Optinel 外壳");
        (window, app.expect("外壳 Entity"))
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, _| window.refresh());
    visual.run_until_parked();
    (visual, app)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} 必须在真实窗口中渲染"));
    assert!(
        bounds.size.width > px(0.) && bounds.size.height > px(0.),
        "{selector} 必须可点击: {bounds:?}"
    );
    let point = bounds.center();
    cx.simulate_mouse_down(point, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(point, MouseButton::Left, Default::default());
    cx.run_until_parked();
}

fn set_layout(cx: &mut VisualTestContext, app: &Entity<OptinelApp>, layout: AppLayout) {
    cx.update(|_, cx| {
        AppSettings::global_mut(cx).app_layout = layout;
        app.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
}

#[gpui::test]
fn switching_layout_preserves_connection_tree_and_home_navigation(cx: &mut TestAppContext) {
    let (mut cx, app) = open_shell(cx, gpui::size(px(1440.), px(900.)));
    let sidebar_id = cx.update(|_, cx| app.read(cx).connection_sidebar.entity_id());
    assert_eq!(
        cx.debug_bounds("persistent-connection-resource")
            .expect("全局连接树")
            .size
            .width,
        px(260.)
    );
    let rail = cx
        .debug_bounds("application-navigation")
        .expect("全局图标导航");
    assert_eq!(rail.size.width, px(52.));
    #[cfg(target_os = "linux")]
    {
        let bar = cx.debug_bounds("application-tab-bar").expect("title bar");
        assert_eq!(bar.origin, rail.origin);
        assert_eq!(bar.size.width, px(1440.));
        assert!(cx.debug_bounds("close").expect("close").right() < rail.right());
    }
    let rail_content = cx
        .debug_bounds("application-navigation-content")
        .expect("全局图标导航内容");
    let inset = cx
        .debug_bounds("macos-navigation-traffic-light-inset")
        .expect("macOS 红绿灯避让区");
    assert_eq!(inset.origin.x, rail.origin.x);
    assert_eq!(inset.origin.y, rail.origin.y);
    assert_eq!(inset.size.width, px(52.));
    assert_eq!(rail_content.origin.y, inset.bottom());
    assert_eq!(rail_content.bottom(), rail.bottom());

    set_layout(&mut cx, &app, AppLayout::HomeNavigation);
    let menu = cx
        .debug_bounds("application-navigation")
        .expect("主页应用菜单");
    assert_eq!(menu.size.width, px(184.));
    assert!(
        cx.debug_bounds("persistent-connection-resource").is_none(),
        "普通主页不能重复画外壳连接树"
    );

    set_layout(&mut cx, &app, AppLayout::GlobalNavigation);
    assert_eq!(
        cx.update(|_, cx| app.read(cx).connection_sidebar.entity_id()),
        sidebar_id
    );
    assert!(cx.debug_bounds("persistent-connection-resource").is_some());
}

#[gpui::test]
fn collapsed_connection_sidebar_can_be_reopened_with_the_mouse(cx: &mut TestAppContext) {
    let (mut cx, app) = open_shell(cx, gpui::size(px(1440.), px(900.)));
    click(&mut cx, "navigation-sidebar-toggle");
    assert!(
        cx.debug_bounds("persistent-connection-resource").is_none(),
        "收起后连接树应隐藏"
    );
    assert!(
        cx.debug_bounds("navigation-sidebar-toggle").is_some(),
        "收起后按钮必须保留"
    );
    assert!(!cx.update(|_, cx| app.read(cx).connection_sidebar.read(cx).is_expanded()));
    check_connection_manager(&mut cx, &app, false);

    click(&mut cx, "navigation-sidebar-toggle");
    assert!(
        cx.debug_bounds("persistent-connection-resource").is_some(),
        "同一按钮必须能重新展开连接树"
    );
    assert!(cx.update(|_, cx| app.read(cx).connection_sidebar.read(cx).is_expanded()));
}

#[gpui::test]
fn global_home_and_connection_management_do_not_render_two_connection_trees(
    cx: &mut TestAppContext,
) {
    let (mut cx, app) = open_shell(cx, gpui::size(px(1440.), px(900.)));
    check_connection_manager(&mut cx, &app, true);
}

fn check_connection_manager(cx: &mut VisualTestContext, app: &Entity<OptinelApp>, expanded: bool) {
    const TREE: &str = "persistent-connection-resource";
    assert_eq!(cx.debug_bounds(TREE).is_some(), expanded);
    click(cx, "home-manage-all-connections");
    let manager = cx.debug_bounds("home-navigation-connection-manager");
    assert!(manager.is_some(), "点击管理按钮应打开管理页");
    assert!(cx.debug_bounds(TREE).is_none(), "管理页不重复显示连接树");
    // 管理页暂时卸载连接树，不能覆盖原先的展开偏好。
    cx.update(|_, cx| {
        let sidebar = app.read(cx).connection_sidebar.read(cx);
        assert!(
            sidebar
                .home_page
                .read(cx)
                .navigation_connection_manager_open
        );
        assert_eq!(sidebar.is_expanded(), expanded);
        assert_eq!(
            AppSettings::global(cx).connection_sidebar_expanded,
            expanded
        );
    });
    click(cx, "home-navigation-manager-back");
    assert!(
        cx.debug_bounds("home-navigation-connection-manager")
            .is_none()
    );
    let restored = cx.debug_bounds(TREE).map(|b| b.size.width);
    assert_eq!(restored, expanded.then_some(px(260.)));
}

#[gpui::test]
fn narrow_global_navigation_keeps_a_positive_workspace(cx: &mut TestAppContext) {
    let (mut cx, _app) = open_shell(cx, gpui::size(px(800.), px(600.)));
    let content = cx
        .debug_bounds("home-navigation-content")
        .expect("主页内容");
    assert!(
        content.size.width > px(0.) && content.size.height > px(0.),
        "窄窗口内容必须有实际尺寸: {content:?}"
    );
    let rail = cx.debug_bounds("application-navigation").expect("rail");
    let footer = cx
        .debug_bounds("application-navigation-footer")
        .expect("account and settings");
    assert!(footer.size.height > px(0.));
    assert_eq!(footer.bottom(), rail.bottom());
}

fn quick_action_bounds(cx: &mut VisualTestContext) -> [Bounds<gpui::Pixels>; 4] {
    let canvas = cx.debug_bounds("home-navigation-content").expect("home");
    [
        "home-quick-new-connection",
        "home-quick-ssh",
        "home-quick-notes",
        "home-quick-ai-workbench",
    ]
    .map(|id| {
        let tile = cx.debug_bounds(id).expect("quick action");
        assert!(
            tile.left() >= canvas.left() && tile.right() <= canvas.right(),
            "{id}"
        );
        assert!(
            tile.size.width > px(0.) && tile.size.height > px(0.),
            "{id}"
        );
        tile
    })
}

#[gpui::test]
fn home_header_alignment_and_sidebar_survive_resizing(cx: &mut TestAppContext) {
    let (mut cx, _app) = open_shell(cx, gpui::size(px(1152.), px(648.)));
    for width in [1152., 740., 1366.] {
        cx.simulate_resize(gpui::size(px(width), px(648.)));
        cx.run_until_parked();
        let header = cx.debug_bounds("persistent-connection-header");
        if width < 800. {
            assert!(header.is_none());
        } else {
            let toolbar = cx.debug_bounds("home-toolbar").expect("toolbar");
            let header = header.expect("expanded connection tree");
            assert_eq!(header.bottom(), toolbar.bottom());
            let shortcuts = quick_action_bounds(&mut cx);
            assert_eq!(shortcuts[0].top(), shortcuts[3].top());
        }
        let rail = cx.debug_bounds("application-navigation").expect("rail");
        let footer = cx
            .debug_bounds("application-navigation-footer")
            .expect("footer");
        assert_eq!(footer.bottom(), rail.bottom());
    }
}

#[gpui::test]
fn wide_workspace_keeps_all_four_shortcuts_on_one_row(cx: &mut TestAppContext) {
    let (mut cx, _app) = open_shell(cx, gpui::size(px(1280.), px(800.)));
    let actions = quick_action_bounds(&mut cx);
    for pair in actions.windows(2) {
        assert_eq!(pair[0].top(), pair[1].top());
        assert!(pair[0].right() < pair[1].left());
    }
}

#[gpui::test]
fn compact_workspace_wraps_actions_in_matching_pairs(cx: &mut TestAppContext) {
    let (mut cx, _app) = open_shell(cx, gpui::size(px(880.), px(640.)));
    let [new, ssh, notes, ai] = quick_action_bounds(&mut cx);
    assert_eq!(new.top(), ssh.top());
    assert_eq!(notes.top(), ai.top());
    assert_eq!(new.left(), notes.left());
    assert_eq!(ssh.left(), ai.left());
    assert!(new.right() < ssh.left());
    assert!(new.bottom() < notes.top());
}

#[gpui::test]
fn compact_home_sidebar_is_temporary_and_does_not_cover_the_first_action(cx: &mut TestAppContext) {
    let (mut cx, app) = open_shell(cx, gpui::size(px(740.), px(540.)));
    assert!(cx.debug_bounds("persistent-connection-resource").is_none());
    click(&mut cx, "navigation-sidebar-toggle");
    let drawer = cx
        .debug_bounds("persistent-connection-resource")
        .expect("connection drawer");
    let bar = cx.debug_bounds("application-tab-bar").expect("tab bar");
    let rail = cx.debug_bounds("application-navigation").expect("rail");
    assert_eq!(drawer.top(), bar.bottom());
    assert_eq!(drawer.left(), rail.right());
    click(&mut cx, "navigation-sidebar-toggle");
    assert!(cx.debug_bounds("persistent-connection-resource").is_none());
    assert!(cx.update(|_, cx| app.read(cx).connection_sidebar.read(cx).is_expanded()));
}

#[gpui::test]
fn escape_dismisses_the_dialog_before_the_connection_drawer(cx: &mut TestAppContext) {
    let (mut cx, _app) = open_shell(cx, gpui::size(px(740.), px(540.)));
    click(&mut cx, "navigation-sidebar-toggle");
    cx.update(|window, cx| {
        window.open_dialog(cx, |dialog, _, _| dialog.title("Example"));
    });
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(cx.debug_bounds("dialog-0").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(cx.debug_bounds("persistent-connection-resource").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("persistent-connection-resource").is_none());
    assert!(cx.update(|_, cx| AppSettings::global(cx).connection_sidebar_expanded));
}
