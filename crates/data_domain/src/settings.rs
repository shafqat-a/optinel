//! 数据领域的设置分区：数据库设置页。
//!
//! 独立产品没有 `optinel_app` 的设置系统，本模块自建一页数据库设置，直接读写
//! `one_core::settings::AppSettings`；文案使用英文（`data_domain` 不依赖 rust-i18n）。

use domain_api::SettingsSectionProvider;

mod sql_format;
use gpui::{App, SharedString};
use gpui_component::setting::{
    NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage,
};
use one_core::settings::{
    AppSettings, DatabaseOpenMode, LargeTextCellEditorOpenMode, TableViewMode,
    monospace_font_options,
};
use one_ui::{
    MIN_FONT_SIZE, available_monospace_fonts, set_table_column_comment_in_header,
    set_table_row_height,
};

/// 数据设置页在设置列表中的排序（排在通用页之后）。
const DATABASE_SETTINGS_ORDER: i32 = 10;

/// 数据领域的设置分区提供方。
pub struct DataSettingsProvider;

impl SettingsSectionProvider for DataSettingsProvider {
    fn pages(&self, cx: &mut App) -> Vec<(i32, SettingPage)> {
        vec![(DATABASE_SETTINGS_ORDER, database_settings_page(cx))]
    }
}

/// 数据库设置页：连接与表格、SQL 编辑器，以及原先独立的「SQL 格式化」。
///
/// 格式化是写 SQL 时顺手调的，独立成页反而要找；合并后一页里从表格展示排到
/// SQL 排版。
fn database_settings_page(cx: &mut App) -> SettingPage {
    SettingPage::new("Database").resettable(true).groups([
        database_setting_group(),
        editor_font_setting_group(cx),
        sql_format::sql_format_setting_group(),
    ])
}

/// SQL 编辑器与表格预览的字体设置。
///
/// SQL 编辑器字号上限比终端宽（72 对 32）：看长 SQL 时会临时放大。
fn editor_font_setting_group(cx: &mut App) -> SettingGroup {
    let defaults = AppSettings::default();
    SettingGroup::new()
        .title("SQL editor and table fonts")
        .items(vec![
            sql_editor_font_family_item(cx, &defaults),
            sql_editor_font_size_item(&defaults),
            sql_editor_hover_item(&defaults),
            sql_editor_statement_frame_item(&defaults),
            table_preview_font_family_item(cx, &defaults),
        ])
}

/// 等宽字体选项；与终端字体共用 `one_core` 的合并规则，避免两边列出的字体不一致。
fn grid_monospace_options(cx: &App) -> Vec<(SharedString, SharedString)> {
    let installed_font_names = cx.text_system().all_font_names();
    let custom_font_families = AppSettings::global(cx)
        .custom_fonts
        .iter()
        .flat_map(|font| font.monospace_families.iter().cloned())
        .collect::<Vec<_>>();

    monospace_font_options(
        &available_monospace_fonts(),
        &installed_font_names,
        &custom_font_families,
    )
    .into_iter()
    .map(|(family, installed)| {
        let label = if installed {
            SharedString::from(family.clone())
        } else {
            format!("{family} (not installed)").into()
        };
        (SharedString::from(family), label)
    })
    .collect()
}

fn sql_editor_font_family_item(cx: &App, defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "SQL editor font",
        SettingField::scrollable_dropdown(
            grid_monospace_options(cx),
            |cx: &App| SharedString::from(AppSettings::global(cx).sql_editor_font_family.clone()),
            |val: SharedString, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_editor_font_family = val.to_string();
                });
            },
        )
        .default_value(SharedString::from(defaults.sql_editor_font_family.clone())),
    )
    .description("Monospace font for the SQL editor.")
}

fn sql_editor_font_size_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "SQL editor font size",
        SettingField::number_input(
            NumberFieldOptions {
                min: MIN_FONT_SIZE as f64,
                max: 72.0,
                ..Default::default()
            },
            |cx: &App| AppSettings::global(cx).sql_editor_font_size,
            |val: f64, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_editor_font_size = val;
                });
                cx.refresh_windows();
            },
        )
        .default_value(defaults.sql_editor_font_size),
    )
    .description("Text size in the SQL editor.")
}

fn sql_editor_hover_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Hover details",
        SettingField::switch(
            |cx: &App| AppSettings::global(cx).sql_editor_hover_enabled,
            |val: bool, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_editor_hover_enabled = val;
                });
                cx.refresh_windows();
            },
        )
        .default_value(defaults.sql_editor_hover_enabled),
    )
    .description("Show details when you hover over a table or column name.")
}

fn sql_editor_statement_frame_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Outline the current statement",
        SettingField::switch(
            |cx: &App| AppSettings::global(cx).sql_editor_statement_frame_enabled,
            |val: bool, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_editor_statement_frame_enabled = val;
                });
                cx.refresh_windows();
            },
        )
        .default_value(defaults.sql_editor_statement_frame_enabled),
    )
    .description("Draw a 1 px border around the current statement. On multiple lines, the outline follows the text and may obscure the cursor.")
}

fn table_preview_font_family_item(cx: &App, defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Table preview font",
        SettingField::scrollable_dropdown(
            grid_monospace_options(cx),
            |cx: &App| {
                SharedString::from(AppSettings::global(cx).table_preview_font_family.clone())
            },
            |val: SharedString, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.table_preview_font_family = val.to_string();
                });
            },
        )
        .default_value(SharedString::from(
            defaults.table_preview_font_family.clone(),
        )),
    )
    .description("Monospace font for previewing large text cells.")
}

/// 数据库设置分组：打开方式、大文本编辑器、自动保存、查询上限与表格展示。
fn database_setting_group() -> SettingGroup {
    let defaults = AppSettings::default();
    SettingGroup::new().title("Database connections and tables").items(vec![
        database_open_mode_item(&defaults),
        large_text_editor_item(&defaults),
        auto_save_switch_item(&defaults),
        auto_save_interval_item(&defaults),
        sql_query_max_rows_item(&defaults),
        sql_queries_dir_item(&defaults),
        table_row_height_item(&defaults),
        table_column_comment_item(&defaults),
        table_view_mode_item(&defaults),
    ])
}

/// 连接打开方式：单库 / 工作区分组。
fn database_open_mode_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Open connections by",
        SettingField::dropdown(
            vec![
                ("single".into(), "Database".into()),
                ("workspace".into(), "Workspace".into()),
            ],
            |cx: &App| SharedString::from(AppSettings::global(cx).database_open_mode.as_str()),
            |val: SharedString, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.database_open_mode = DatabaseOpenMode::from_str(&val);
                });
            },
        )
        .default_value(SharedString::from(defaults.database_open_mode.as_str())),
    )
    .description("Open each database in its own tab or group databases from the same workspace in one tab.")
}

/// 大文本单元格的打开方式：侧栏预览 / 弹窗。
fn large_text_editor_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Open large text cells in",
        SettingField::dropdown(
            vec![
                ("sidebar_preview".into(), "Sidebar".into()),
                ("dialog".into(), "Dialog".into()),
            ],
            |cx: &App| {
                SharedString::from(
                    AppSettings::global(cx)
                        .large_text_cell_editor_open_mode
                        .as_str(),
                )
            },
            |val: SharedString, cx: &mut App| {
                let mode = LargeTextCellEditorOpenMode::from_str(val.as_ref());
                AppSettings::update_and_save(cx, |settings| {
                    settings.large_text_cell_editor_open_mode = mode;
                });
            },
        )
        .default_value(SharedString::from(
            defaults.large_text_cell_editor_open_mode.as_str(),
        )),
    )
    .description("Choose where to display a large text cell when you double-click it.")
}

/// SQL 自动保存开关。
fn auto_save_switch_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Autosave SQL",
        SettingField::switch(
            |cx: &App| AppSettings::global(cx).enable_sql_auto_save,
            |val: bool, cx: &mut App| {
                let interval = AppSettings::global(cx).sql_auto_save_interval;
                AppSettings::update_and_save(cx, |settings| {
                    settings.enable_sql_auto_save = val;
                });
                AppSettings::update_auto_save_config(val, interval, cx);
            },
        )
        .default_value(defaults.enable_sql_auto_save),
    )
    .description("Save drafts at regular intervals while you edit SQL.")
}

/// 自动保存间隔（秒）。
fn auto_save_interval_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Autosave interval (seconds)",
        SettingField::number_input(
            NumberFieldOptions {
                min: 1.0,
                max: 60.0,
                step: 1.0,
            },
            |cx: &App| AppSettings::global(cx).sql_auto_save_interval,
            |val: f64, cx: &mut App| {
                let enabled = AppSettings::global(cx).enable_sql_auto_save;
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_auto_save_interval = val;
                });
                AppSettings::update_auto_save_config(enabled, val, cx);
            },
        )
        .default_value(defaults.sql_auto_save_interval),
    )
    .description("Choose 1–60 seconds. Applies when autosave is on.")
}

/// 单次查询的最大返回行数。
fn sql_query_max_rows_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Maximum rows per query",
        SettingField::number_input(
            NumberFieldOptions {
                min: 0.0,
                max: 1_000_000.0,
                step: 100.0,
            },
            |cx: &App| AppSettings::global(cx).sql_query_max_rows as f64,
            |val: f64, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_query_max_rows = val as u32;
                });
            },
        )
        .default_value(defaults.sql_query_max_rows as f64),
    )
    .description("Results are truncated at this limit.")
}

/// SQL 查询目录：保存的查询放在哪个目录下（issue #112 第 3 点）。
fn sql_queries_dir_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "SQL query folder",
        SettingField::input(
            |cx: &App| SharedString::from(AppSettings::global(cx).sql_queries_dir.clone()),
            |val: SharedString, cx: &mut App| {
                let directory = val.trim().to_string();
                AppSettings::update_and_save(cx, |settings| {
                    settings.sql_queries_dir = directory;
                });
            },
        )
        .default_value(SharedString::from(defaults.sql_queries_dir.clone())),
    )
    .description("Save queries here for backup or sharing. Leave blank to use the queries folder in the configuration directory. Reopen the query library to apply changes.")
}

/// 数据表格行高。
fn table_row_height_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Row height",
        SettingField::number_input(
            NumberFieldOptions {
                min: 24.0,
                max: 100.0,
                step: 2.0,
            },
            |cx: &App| AppSettings::global(cx).table_row_height as f64,
            |val: f64, cx: &mut App| {
                let height = val as u32;
                AppSettings::update_and_save(cx, |settings| {
                    settings.table_row_height = height;
                });
                set_table_row_height(height, cx);
            },
        )
        .default_value(defaults.table_row_height as f64),
    )
    .description("Height of each result row in pixels (24–100).")
}

/// 表头是否展示列注释。
fn table_column_comment_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Show column comments",
        SettingField::switch(
            |cx: &App| AppSettings::global(cx).table_show_column_comment,
            |val: bool, cx: &mut App| {
                AppSettings::update_and_save(cx, |settings| {
                    settings.table_show_column_comment = val;
                });
                set_table_column_comment_in_header(val, cx);
            },
        )
        .default_value(defaults.table_show_column_comment),
    )
    .description("Display database comments next to the column names in the results table.")
}

/// 表格显示方式：网格 / 纵向。
fn table_view_mode_item(defaults: &AppSettings) -> SettingItem {
    SettingItem::new(
        "Table layout",
        SettingField::dropdown(
            vec![
                ("grid".into(), "Grid".into()),
                ("vertical".into(), "Vertical".into()),
            ],
            |cx: &App| SharedString::from(AppSettings::global(cx).table_view_mode.as_str()),
            |val: SharedString, cx: &mut App| {
                let mode = TableViewMode::from_str(val.as_ref());
                AppSettings::update_and_save(cx, |settings| {
                    settings.table_view_mode = mode;
                });
            },
        )
        .default_value(SharedString::from(defaults.table_view_mode.as_str())),
    )
    .description("Grid shows rows and columns. Vertical lists each field on a separate line for easier reading of wide tables.")
}

#[cfg(test)]
mod tests {

    /// 数据库页必须保留 SQL 编辑器与表格预览的字体设置。
    ///
    /// 这四项原先在「通用 → 字体」里，迁移过来后要是漏了哪一项，用户就再也找不到
    /// 改编辑器字体的入口了，所以用源码契约兜住。
    #[test]
    fn database_page_keeps_editor_and_table_font_items() {
        let source = include_str!("settings.rs")
            .split_once("\n#[cfg(test)]\nmod tests {")
            .map(|(implementation, _)| implementation)
            .expect("settings.rs has a tests module");

        assert!(source.contains("editor_font_setting_group"));
        for title in [
            "SQL editor font",
            "SQL editor font size",
            "Hover details",
            "Table preview font",
            "SQL query folder",
        ] {
            assert!(source.contains(title), "数据库页缺少设置项 {title}");
        }
    }
}
