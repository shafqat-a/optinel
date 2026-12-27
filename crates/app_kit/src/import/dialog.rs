//! 「导入连接」弹窗：从全量产品迁移，或导入迁移包（文件 / 粘贴 JSON）。
//!
//! 自动探测只是便利：全量产品可能装在便携目录、被换过 `--data-dir`、或干脆已
//! 卸载，因此两个页签都提供「选择文件…」原生选择器，输入框也允许手写路径
//! （`~` 与 `%VAR%` 会被展开）。

use std::path::PathBuf;

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, PathPromptOptions,
    Render, SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::WindowExt as _;
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use gpui_component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    notification::Notification,
    scroll::ScrollableElement as _,
    v_flex,
};
use one_core::popup_window::{PopupWindowOptions, open_reusable_popup_window};

use super::{
    detect_full_product, expand_source_path, import_bundle, import_from_database,
    import_from_full_product, import_from_source_file, is_sqlite_database,
};

const DIALOG_WIDTH: f32 = 760.0;
/// 迁移包页包含路径、密码、JSON 输入框和两个导入按钮。
/// 高度按内容给足；小屏被压缩时正文自己滚动，状态行始终留在可见处。
const DIALOG_HEIGHT: f32 = 680.0;
const DIALOG_REUSE_KEY: &str = "app-kit-import";
const DB_PICKER_PROMPT: &str = "Select one-hub.db from the full edition of Optinel";
const BUNDLE_PICKER_PROMPT: &str = "Select a migration file (.json or one-hub.db)";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImportTab {
    FullProduct,
    Bundle,
}

/// 打开「导入连接」弹窗；重复打开会复用同一个窗口（每次都会重新探测源库）。
pub fn open_import_dialog(window: &mut Window, cx: &mut App) {
    open_reusable_popup_window(
        PopupWindowOptions::new("Import connections").size(DIALOG_WIDTH, DIALOG_HEIGHT),
        DIALOG_REUSE_KEY,
        |window, cx| cx.new(|cx| ImportDialog::new(window, cx)),
        Some(window),
        cx,
    );
}

/// 导入弹窗视图。
pub struct ImportDialog {
    focus_handle: FocusHandle,
    tab: ImportTab,
    detected: Option<PathBuf>,
    /// 全量产品数据库路径：探测成功时预填，也可以由用户选择或手写。
    db_input: Entity<InputState>,
    /// 源环境主密钥：源库的密码/密钥不是用本机主密钥加密时需要（换机迁移）。
    source_key_input: Entity<InputState>,
    /// 用户点过「换一个文件…」（便携版/多套数据目录）后展开手动路径输入框。
    manual_db: bool,
    /// 迁移包文件路径（也接受直接选 `one-hub.db`，按文件头判定）。
    path_input: Entity<InputState>,
    json_input: Entity<TextareaState>,
    /// 迁移包导出时设置的密码；v3 包用它解开加密凭据。
    password_input: Entity<InputState>,
    status: Option<SharedString>,
    status_ok: bool,
}

impl ImportDialog {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let detected = detect_full_product();
        let db_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder("Full edition database path, e.g. ~/.config/optinel/one-hub.db");
            if let Some(path) = detected.as_ref() {
                state.set_value(path.to_string_lossy().to_string(), window, cx);
            }
            state
        });
        let source_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Source master key for encrypted passwords. Leave blank to try the current key.")
                .masked(true)
        });
        let path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Path to a migration JSON file or one-hub.db")
        });
        let json_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Paste the migration JSON here")
                .rows(10)
        });
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Password set when exporting the migration package")
                .masked(true)
        });
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        Self {
            focus_handle,
            // 迁移包是所有产品共用的导入方式，默认落在这一页；需要直接读取
            // 全量产品数据库时再切到另一个页签。
            tab: ImportTab::Bundle,
            detected,
            db_input,
            source_key_input,
            manual_db: false,
            path_input,
            json_input,
            password_input,
            status: None,
            status_ok: true,
        }
    }

    fn switch_tab(&mut self, tab: ImportTab, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        cx.notify();
    }

    /// 从全量产品数据库导入：优先用输入框（探测结果已预填），清空时重新探测。
    fn import_full_product(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.db_input.read(cx).value().trim().to_string();
        if typed.is_empty() {
            // 输入框被清空 = 想重新探测一次（探测结果是打开弹窗时抓的快照）。
            let source_key = self.source_master_key(cx);
            return match import_from_full_product(cx, source_key.as_deref()) {
                Ok(report) => self.finish("Imported from the full edition", &report, window, cx),
                Err(error) => self.fail(error.to_string(), window, cx),
            };
        }
        let path = expand_source_path(&typed);
        if !is_sqlite_database(&path) {
            self.fail(
                format!(
                    "“{}” is not a SQLite database. Import JSON on the Migration package tab.",
                    path.display()
                ),
                window,
                cx,
            );
            return;
        }
        let source_key = self.source_master_key(cx);
        match import_from_database(&path, source_key.as_deref(), cx) {
            Ok(report) => self.finish("Imported from the full edition", &report, window, cx),
            Err(error) => self.fail(error.to_string(), window, cx),
        }
    }

    /// 读取源环境主密钥；空输入视为「未提供」，由读取端决定是否退回当前主密钥。
    fn source_master_key(&self, cx: &App) -> Option<String> {
        let key = self.source_key_input.read(cx).value().trim().to_string();
        (!key.is_empty()).then_some(key)
    }

    /// 读取用户输入的迁移包密码；空输入视为「没有密码」。
    fn bundle_password(&self, cx: &App) -> Option<String> {
        let password = self.password_input.read(cx).value().trim().to_string();
        (!password.is_empty()).then_some(password)
    }

    /// 从文件导入：SQLite 库走全量产品迁移，其它按迁移包 JSON 解析。
    fn import_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.path_input.read(cx).value().trim().to_string();
        if typed.is_empty() {
            self.fail("Select a migration file or enter its path first".to_string(), window, cx);
            return;
        }
        let path = expand_source_path(&typed);
        let sqlite_source = is_sqlite_database(&path);
        let password = self.bundle_password(cx);
        let source_key = self.source_master_key(cx);
        match import_from_source_file(&path, password.as_deref(), source_key.as_deref(), cx) {
            Ok(report) => {
                let prefix = if sqlite_source {
                    "Imported from the full edition database"
                } else {
                    "Imported from the migration package"
                };
                self.finish(prefix, &report, window, cx);
            }
            Err(error) => self.fail(error.to_string(), window, cx),
        }
    }

    fn import_json(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.json_input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.fail("Paste the migration JSON first".to_string(), window, cx);
            return;
        }
        let password = self.bundle_password(cx);
        if password.is_none() && super::bundle_requires_password(&text) {
            // v3 包的凭据是加密的：没填密码跑下去只会得到一句「请输入密码」，
            // 用户只当是「选了 JSON 不行」。这里直接把密码框聚焦、把要求说清。
            let password_input = self.password_input.clone();
            password_input.update(cx, |input, cx| input.focus(window, cx));
            self.fail(
                "This package contains encrypted credentials. Enter the migration password you chose during export, then click Import JSON."
                    .to_string(),
                window,
                cx,
            );
            return;
        }
        match import_bundle(&text, password.as_deref(), cx) {
            Ok(report) => self.finish("Imported from the migration package", &report, window, cx),
            Err(error) => self.fail(error.to_string(), window, cx),
        }
    }

    /// 原生文件选择器；选中后把路径回填到对应输入框并提示识别结果。
    ///
    /// `reveal_db_input` 为真时（全量产品源库的「换一个文件…」）顺带把手动路径
    /// 输入框展开，让用户看到选中的是哪个文件。
    fn choose_file(
        input: Entity<InputState>,
        prompt: &'static str,
        reveal_db_input: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target_window = window.window_handle();
        let dialog = cx.entity().downgrade();
        let future = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        window
            .spawn(cx, async move |cx| {
                if let Ok(Ok(Some(paths))) = future.await
                    && let Some(path) = paths.into_iter().next()
                {
                    let value = path.to_string_lossy().to_string();
                    let note = if is_sqlite_database(&path) {
                        format!("Selected database: {value}")
                    } else {
                        format!("Selected file: {value}")
                    };
                    let _ = cx.update(|_view, cx: &mut App| {
                        let _ = cx.update_window(target_window, |_, window, cx| {
                            input.update(cx, |state, cx| {
                                state.set_value(value.clone(), window, cx);
                            });
                            window.refresh();
                        });
                        let _ = dialog.update(cx, |this, cx| {
                            if reveal_db_input {
                                this.manual_db = true;
                            }
                            this.status = Some(SharedString::from(note));
                            this.status_ok = true;
                            cx.notify();
                        });
                    });
                }
                Ok::<(), anyhow::Error>(())
            })
            .detach();
    }

    fn finish(
        &mut self,
        prefix: &str,
        report: &super::ImportReport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = format!("{prefix}. {}", report.summary());
        tracing::info!("导入连接完成：{message}");
        self.status = Some(SharedString::from(message.clone()));
        self.status_ok = true;
        window.push_notification(Notification::success(message), cx);
        cx.notify();
    }

    fn fail(&mut self, message: String, window: &mut Window, cx: &mut Context<Self>) {
        // 结果只在这行状态和一次性 toast 里出现，落一行日志才能事后判断用户
        // 到底卡在哪一步（解析、密码、主密钥还是落库）。
        tracing::warn!("导入连接失败：{message}");
        self.status = Some(SharedString::from(message.clone()));
        self.status_ok = false;
        window.push_notification(Notification::error(message), cx);
        cx.notify();
    }

    fn render_tab(
        &self,
        tab: ImportTab,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.tab == tab;
        div()
            .id(SharedString::from(format!("import-tab-{label}")))
            .h(px(30.0))
            .px_3()
            .flex()
            .items_center()
            .rounded_md()
            .text_sm()
            .when(active, |tab| tab.bg(cx.theme().muted))
            .hover(|tab| tab.bg(cx.theme().muted))
            .on_click(cx.listener(move |this, _, _, cx| this.switch_tab(tab, cx)))
            .child(label)
    }

    fn render_full_product(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // 默认和全量产品自己一样：直接用自动探测到的库，不要求用户选路径。
        // 只有便携版（数据在安装目录 data/config 下）或有多套数据目录时才手选。
        let detected = self.detected.clone();
        let manual = self.manual_db || detected.is_none();
        let (hint, secondary) = match (&detected, self.manual_db) {
            (Some(path), false) => (
                format!("Found the full edition database: {}", path.display()),
                "Click Import from full edition below. For portable installations or multiple data folders, click Choose another file… to select a different database.".to_string(),
            ),
            (_, true) => (
                "Source database selected.".to_string(),
                "For a portable installation, select data/config/one-hub.db in the full edition installation folder.".to_string(),
            ),
            (None, false) => (
                "Could not find one-hub.db in the standard full edition location.".to_string(),
                "The usual location is ~/.config/optinel/one-hub.db (%APPDATA%\\optinel\\one-hub.db on Windows). For portable installations, click Choose file… and select data/config/one-hub.db in the installation folder.".to_string(),
            ),
        };
        v_flex()
            .gap_3()
            .child(div().text_sm().child(hint))
            .when(!manual, |el| {
                el.child(
                    Button::new("import-choose-db-another")
                        .label("Choose another file…")
                        .on_click(cx.listener(|this, _, window, cx| {
                            Self::choose_file(
                                this.db_input.clone(),
                                DB_PICKER_PROMPT,
                                true,
                                window,
                                cx,
                            );
                        })),
                )
            })
            .when(manual, |el| {
                el.child(div().text_sm().child("Full edition database path"))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().min_w_0().child(Input::new(&self.db_input)))
                            .child(
                                Button::new("import-choose-db-file")
                                    .label("Choose file…")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        Self::choose_file(
                                            this.db_input.clone(),
                                            DB_PICKER_PROMPT,
                                            true,
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
            })
            .child(div().mt_2().text_sm().child("Source master key (optional)"))
            .child(Input::new(&self.source_key_input).mask_toggle())
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("If the source passwords or keys use a different master key, enter it here. Leave blank to try the currently unlocked key."),
            )
            .child(
                Button::new("import-full-product")
                    .primary()
                    .label("Import from full edition")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.import_full_product(window, cx);
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(secondary),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Reads connections and workspaces without modifying the original database. Duplicate connection names receive a suffix."),
            )
    }

    fn render_bundle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(div().text_sm().child("Migration file path"))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.path_input)))
                    .child(
                        Button::new("import-choose-bundle-file")
                            .label("Choose file…")
                            .on_click(cx.listener(|this, _, window, cx| {
                                Self::choose_file(
                                    this.path_input.clone(),
                                    BUNDLE_PICKER_PROMPT,
                                    false,
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("import-from-file")
                            .label("Import from file")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.import_file(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Choose a JSON export or the full edition’s one-hub.db file."),
            )
            .child(div().text_sm().child("Source master key (one-hub.db only)"))
            .child(Input::new(&self.source_key_input).mask_toggle())
            .child(div().text_sm().child("Migration password"))
            .child(Input::new(&self.password_input).mask_toggle())
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Enter the export password for encrypted credentials. Otherwise, leave this blank."),
            )
            .child(div().text_sm().child("Or paste migration JSON"))
            .child(Textarea::new(&self.json_input).h(px(108.0)))
            .child(
                div()
                    .debug_selector(|| "import-dialog-json-action".to_owned())
                    .w_full()
                    .child(
                        Button::new("import-from-json")
                            .w_full()
                            .label("Import JSON")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.import_json(window, cx);
                            })),
                    ),
            )
    }
}

impl Focusable for ImportDialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ImportDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = h_flex()
            .h(px(44.0))
            .px_3()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Import connections"),
            )
            .child(
                Button::new("import-dialog-close")
                    .small()
                    .label("Close")
                    .on_click(cx.listener(|_, _, window, cx| {
                        let _ = one_core::window_close::close_window_for_reuse(window, cx);
                    })),
            );
        let tabs = h_flex()
            .gap_1()
            .child(self.render_tab(ImportTab::Bundle, "Migration package", cx))
            .child(self.render_tab(ImportTab::FullProduct, "Migrate from full edition", cx));
        let body = match self.tab {
            ImportTab::FullProduct => self.render_full_product(cx).into_any_element(),
            ImportTab::Bundle => self.render_bundle(cx).into_any_element(),
        };
        let status = match &self.status {
            Some(status) => div()
                .text_xs()
                .text_color(if self.status_ok {
                    cx.theme().foreground
                } else {
                    cx.theme().danger
                })
                .child(status.clone()),
            None => div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Import a migration package from any edition or migrate directly from the full Optinel database."),
        };
        // 页签内容固定，正文单独滚动，状态行固定在窗口底部。
        //
        // 迁移包页内容（路径 + 密码 + 10 行 JSON 输入框 + 两个导入按钮）在
        // 760x600 的弹窗里本来就放不下：此前正文与状态行同在一个不可滚动的
        // 纵向布局里，多出来的部分由弹窗边界裁掉，于是「从 JSON 导入」按钮被
        // 压到窗口下沿之下、状态行（导入结果 / 失败原因）整条不可见。用户点完
        // 导入只看到一闪而过的 toast，很容易判断成「点了没反应」。正文改为
        // 滚动区、状态行挪到滚动区之外后，任何一次点击的结果都会留在可见处。
        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .bg(cx.theme().background)
            .child(header)
            .child(v_flex().px_3().pt_3().child(tabs))
            .child(
                div()
                    .id("import-dialog-body")
                    .debug_selector(|| "import-dialog-body".to_owned())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(v_flex().p_3().gap_3().child(body)),
            )
            .child(
                div()
                    .debug_selector(|| "import-dialog-status".to_owned())
                    .w_full()
                    .px_3()
                    .py_2()
                    .child(status)
                    .border_t_1()
                    .border_color(cx.theme().border),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{
        AppContext as _, Bounds, Focusable as _, TestAppContext, VisualTestContext, WindowBounds,
        WindowOptions, size,
    };
    use gpui_component::{Root, Theme};

    use super::{DIALOG_HEIGHT, DIALOG_WIDTH, ImportDialog};

    /// 迁移包页真实布局高度 = 弹窗高度 - 原生标题栏。
    const CONTENT_HEIGHT: f32 = DIALOG_HEIGHT - 34.0;

    struct Harness {
        cx: VisualTestContext,
        dialog: gpui::Entity<ImportDialog>,
    }

    fn open_dialog(cx: &mut TestAppContext, width: f32, height: f32) -> Harness {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_global(Theme::default());
        });
        let slot: Rc<RefCell<Option<gpui::Entity<ImportDialog>>>> = Rc::new(RefCell::new(None));
        let slot_in_window = slot.clone();
        let window = cx.update(|cx| {
            let bounds = Bounds::centered(None, size(gpui::px(width), gpui::px(height)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |window, cx| {
                    let dialog = cx.new(|cx| ImportDialog::new(window, cx));
                    *slot_in_window.borrow_mut() = Some(dialog.clone());
                    cx.new(|cx| Root::new(dialog, window, cx))
                },
            )
            .expect("「导入连接」测试窗口")
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        Harness {
            cx,
            dialog: slot.borrow_mut().take().expect("弹窗视图实体"),
        }
    }

    fn paste_json(harness: &mut Harness, json: &str) {
        let dialog = harness.dialog.clone();
        harness.cx.update(|window, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog
                    .json_input
                    .update(cx, |input, cx| input.set_value(json, window, cx));
            });
        });
        harness.cx.update(|window, _| window.refresh());
        harness.cx.run_until_parked();
    }

    fn click_json_import(harness: &mut Harness) {
        let dialog = harness.dialog.clone();
        harness.cx.update(|window, cx| {
            dialog.update(cx, |dialog, cx| dialog.import_json(window, cx));
        });
        harness.cx.update(|window, _| window.refresh());
        harness.cx.run_until_parked();
    }

    fn status_text(harness: &mut Harness) -> String {
        let dialog = harness.dialog.clone();
        harness.cx.update(|_, cx| {
            dialog
                .read(cx)
                .status
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default()
        })
    }

    /// v3 迁移包：可见参数已脱敏，连接凭据放在 encrypted_credentials 里。
    fn v3_bundle_json() -> String {
        r#"{"version":3,"exported_at":0,"workspaces":[],"connections":[{"name":"主库","connection_type":"Database","params":"{\"host\":\"db.internal\",\"password\":\"\",\"private_key\":\"\"}","sync_enabled":true}],"encrypted_credentials":{"format":"optinel-credentials-v1","ciphertext":"bm90LWEtcmVhbC1jaXBoZXJ0ZXh0"}}"#.to_string()
    }

    #[gpui::test]
    fn import_feedback_stays_visible_inside_the_popup(cx: &mut TestAppContext) {
        let mut harness = open_dialog(cx, DIALOG_WIDTH, CONTENT_HEIGHT);
        let viewport = harness.cx.update(|window, _| window.viewport_size());

        let status = harness
            .cx
            .debug_bounds("import-dialog-status")
            .expect("状态行必须渲染出来");
        assert!(
            status.size.height > gpui::px(0.0),
            "状态行不能是 0 高: {status:?}"
        );
        assert!(
            status.bottom() <= viewport.height,
            "状态行（导入成功/失败原因）必须在窗口内可见，否则用户点完只会觉得「没反应」: status={status:?}, viewport={viewport:?}"
        );

        let action = harness
            .cx
            .debug_bounds("import-dialog-json-action")
            .expect("「从 JSON 导入」按钮必须渲染出来");
        assert!(
            action.bottom() <= status.origin.y,
            "「从 JSON 导入」按钮不能被状态行遮住: action={action:?}, status={status:?}"
        );

        let body = harness
            .cx
            .debug_bounds("import-dialog-body")
            .expect("正文滚动区必须渲染出来");
        assert!(
            body.origin.y < body.bottom() && body.bottom() <= status.origin.y,
            "正文（可滚动）不能溢出到状态行下面: body={body:?}, status={status:?}"
        );

        // 点一次，确认结果落在可见的状态行里而不是只闪一下 toast。
        click_json_import(&mut harness);
        assert_eq!(status_text(&mut harness), "Paste the migration JSON first");
    }

    #[gpui::test]
    fn tiny_popup_still_keeps_the_status_line_visible(cx: &mut TestAppContext) {
        // 用户把弹窗拉小、或屏幕更矮时，正文自己滚动，但结果必须还看得见。
        let mut harness = open_dialog(cx, DIALOG_WIDTH, 520.0);
        let viewport = harness.cx.update(|window, _| window.viewport_size());
        let status = harness
            .cx
            .debug_bounds("import-dialog-status")
            .expect("状态行必须渲染出来");
        assert!(
            status.bottom() <= viewport.height,
            "窗口被压矮时状态行仍在窗口内: status={status:?}, viewport={viewport:?}"
        );
        click_json_import(&mut harness);
        assert_eq!(status_text(&mut harness), "Paste the migration JSON first");
    }

    #[gpui::test]
    fn v3_bundle_without_password_asks_for_it_before_importing(cx: &mut TestAppContext) {
        let mut harness = open_dialog(cx, DIALOG_WIDTH, CONTENT_HEIGHT);
        paste_json(&mut harness, &v3_bundle_json());
        click_json_import(&mut harness);

        let message = status_text(&mut harness);
        assert!(
            message.contains("migration password"),
            "带加密凭据的 v3 包必须直接点名缺的是「迁移包密码」: {message}"
        );

        let focused = harness.cx.update(|window, cx| {
            let dialog = harness.dialog.read(cx);
            dialog
                .password_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        });
        assert!(focused, "密码框必须自动聚焦，用户才知道要填哪里");
    }
}
