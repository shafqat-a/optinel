use gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement, ParentElement, Pixels, Rems, Styled, div, rems,
};
use gpui_component::{ActiveTheme, Icon, Sizable, Size};
use one_assets::IconName;

pub(super) const COMPACT_TOOLBAR_HEIGHT: Rems = rems(3.);
pub(super) const COMPACT_TOOLBAR_ITEM_SIZE: Rems = rems(2.25);
pub(super) const WORKSPACE_TOOLBAR_HEIGHT: Rems = rems(3.75);
pub(super) const WORKSPACE_TOOLBAR_MIN_ITEM_WIDTH: Rems = rems(3.5);
pub(super) const WORKSPACE_TOOLBAR_ITEM_HEIGHT: Rems = rems(3.125);

/// Leave room for translated labels and for the outer padding and item gaps.
/// Use the toolbar's own width so opening either sidebar can change the mode.
pub(super) fn compact_toolbar(width: Pixels, item_count: usize, rem: Pixels) -> bool {
    // The longer comparison commands share space with short labels like BI.
    const LABEL_BUDGET: f32 = 5.0;
    const PADDING: f32 = 1.5;
    const GAP: f32 = 0.25;
    let item = rem * LABEL_BUDGET;
    width
        < rem * PADDING + item * item_count as f32 + rem * GAP * item_count.saturating_sub(1) as f32
}

#[derive(Clone, Copy)]
pub(super) enum DatabaseToolbarAction {
    ShowObjects,
    CreateQuery,
    Users,
    CompareSchema,
    CompareData,
    DataGenerator,
    Backup,
    Automation,
    Model,
    Bi,
}

#[derive(Clone, Copy)]
pub(super) enum DatabaseToolbarTone {
    Primary,
    Success,
    Warning,
    Info,
}

#[derive(Clone)]
pub(super) struct DatabaseToolbarItem {
    pub id: &'static str,
    pub label_i18n_key: &'static str,
    pub icon: IconName,
    pub action: DatabaseToolbarAction,
    pub tone: DatabaseToolbarTone,
}

pub(super) fn database_toolbar_items() -> Vec<DatabaseToolbarItem> {
    vec![
        toolbar_item(
            "db-toolbar-show",
            "DatabaseToolbar.show_objects",
            IconName::Eye,
            DatabaseToolbarAction::ShowObjects,
            DatabaseToolbarTone::Primary,
        ),
        toolbar_item(
            "db-toolbar-query",
            "DatabaseToolbar.create_query",
            IconName::Query,
            DatabaseToolbarAction::CreateQuery,
            DatabaseToolbarTone::Info,
        ),
        toolbar_item(
            "db-toolbar-users",
            "DatabaseToolbar.users",
            IconName::User,
            DatabaseToolbarAction::Users,
            DatabaseToolbarTone::Warning,
        ),
        toolbar_item(
            "db-toolbar-schema-compare",
            "DatabaseToolbar.compare_schema",
            IconName::SchemaCompare,
            DatabaseToolbarAction::CompareSchema,
            DatabaseToolbarTone::Primary,
        ),
        toolbar_item(
            "db-toolbar-data-compare",
            "DatabaseToolbar.compare_data",
            IconName::Sync,
            DatabaseToolbarAction::CompareData,
            DatabaseToolbarTone::Success,
        ),
        toolbar_item(
            "db-toolbar-data-generator",
            "DatabaseToolbar.data_generator",
            IconName::TableDesignTool,
            DatabaseToolbarAction::DataGenerator,
            DatabaseToolbarTone::Warning,
        ),
        toolbar_item(
            "db-toolbar-backup",
            "DatabaseToolbar.backup",
            IconName::Export,
            DatabaseToolbarAction::Backup,
            DatabaseToolbarTone::Primary,
        ),
        toolbar_item(
            "db-toolbar-automation",
            "DatabaseToolbar.automation",
            IconName::Play,
            DatabaseToolbarAction::Automation,
            DatabaseToolbarTone::Success,
        ),
        toolbar_item(
            "db-toolbar-model",
            "DatabaseToolbar.model",
            IconName::DataModel,
            DatabaseToolbarAction::Model,
            DatabaseToolbarTone::Info,
        ),
        toolbar_item(
            "db-toolbar-bi",
            "DatabaseToolbar.bi",
            IconName::ChartPie,
            DatabaseToolbarAction::Bi,
            DatabaseToolbarTone::Primary,
        ),
    ]
}

fn toolbar_item(
    id: &'static str,
    label_i18n_key: &'static str,
    icon: IconName,
    action: DatabaseToolbarAction,
    tone: DatabaseToolbarTone,
) -> DatabaseToolbarItem {
    DatabaseToolbarItem {
        id,
        label_i18n_key,
        icon,
        action,
        tone,
    }
}

pub(super) fn toolbar_tone_color(tone: DatabaseToolbarTone, cx: &App) -> Hsla {
    match tone {
        DatabaseToolbarTone::Primary => cx.theme().primary,
        DatabaseToolbarTone::Success => cx.theme().success,
        DatabaseToolbarTone::Warning => cx.theme().warning,
        DatabaseToolbarTone::Info => cx.theme().info,
    }
}

pub(super) fn toolbar_item_icon(icon: IconName, color: Hsla) -> AnyElement {
    Icon::new(icon)
        .mono()
        .with_size(Size::Large)
        .text_color(color)
        .into_any_element()
}

pub(super) fn toolbar_item_label(label: String, cx: &App) -> AnyElement {
    div()
        .text_center()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .whitespace_nowrap()
        .child(label)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn command_labels_adapt_to_the_space_between_sidebars() {
        let standard = px(16.);
        assert!(compact_toolbar(px(544.), 9, standard));
        assert!(!compact_toolbar(px(796.), 9, standard));
        assert!(!compact_toolbar(px(924.), 9, standard));
        assert!(compact_toolbar(px(924.), 9, standard * 1.25));
        assert!(!compact_toolbar(px(850.), 9, standard));
        assert!(compact_toolbar(px(850.), 10, standard));
    }

    #[test]
    fn command_bar_items_keep_stable_order_and_ids() {
        let items = database_toolbar_items();

        assert_eq!(items.len(), 10);
        assert_eq!(
            items.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![
                "db-toolbar-show",
                "db-toolbar-query",
                "db-toolbar-users",
                "db-toolbar-schema-compare",
                "db-toolbar-data-compare",
                "db-toolbar-data-generator",
                "db-toolbar-backup",
                "db-toolbar-automation",
                "db-toolbar-model",
                "db-toolbar-bi",
            ]
        );
    }

    #[test]
    fn command_bar_filtering_preserves_item_order() {
        let filtered = database_toolbar_items()
            .into_iter()
            .filter(|item| !matches!(item.action, DatabaseToolbarAction::Users))
            .collect::<Vec<_>>();

        assert_eq!(
            filtered.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![
                "db-toolbar-show",
                "db-toolbar-query",
                "db-toolbar-schema-compare",
                "db-toolbar-data-compare",
                "db-toolbar-data-generator",
                "db-toolbar-backup",
                "db-toolbar-automation",
                "db-toolbar-model",
                "db-toolbar-bi",
            ]
        );
    }
}
