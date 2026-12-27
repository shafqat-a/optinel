use super::*;

pub fn route_label(route: Route, state: &Snapshot) -> String {
    match route.saved() {
        Route::System => "System routing".into(),
        Route::Require(id) => state
            .find(id)
            .map_or_else(|| "Missing VPN".into(), |p| p.name.clone()),
        _ => "Ask every time".into(),
    }
}

fn routes(snapshot: &Snapshot, route: Route) -> Vec<Item> {
    let mut rows = vec![
        Item::new("System routing", "system"),
        Item::new("Ask every time", "ask"),
    ];
    rows.extend(
        snapshot
            .profiles
            .iter()
            .map(|p| Item::new(format!("Require VPN · {}", p.name), p.id)),
    );
    if let Route::Require(id) = route
        && snapshot.find(id).is_none()
    {
        rows.push(Item::new("Missing VPN · choose a replacement", id));
    }
    rows
}

pub struct RouteField {
    pub(super) original: Route,
    select: Choices,
}
impl RouteField {
    pub fn new(
        saved: Option<&StoredConnection>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let rule = saved.map_or(Route::Ask, |c| {
            c.network_route()
                .unwrap_or(Route::Require(Uuid::nil()))
                .saved()
        });
        Self::for_rule(rule, window, cx)
    }

    pub fn for_rule(rule: Route, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let key = match rule {
            Route::System => "system".to_string(),
            Route::Require(id) => id.to_string(),
            _ => "ask".to_string(),
        };
        let items = routes(&manager().snapshot(), rule);
        let select = choices(items, &key, window, cx);
        cx.new(|_| Self {
            select,
            original: rule,
        })
    }

    pub fn value(&self, cx: &App) -> Route {
        match selection(&self.select, cx).as_str() {
            "system" => Route::System,
            "ask" => Route::Ask,
            id => Route::Require(id.parse().unwrap_or_default()),
        }
    }

    fn create(&self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.weak_entity();
        open_editor(
            None,
            Some(Rc::new(move |id, window, cx| {
                let _ = field.update(cx, |field, cx| {
                    let items = routes(&manager().snapshot(), Route::Require(id));
                    field.select.update(cx, |state, cx| {
                        state.set_items(MenuItems::new(items), window, cx);
                        state.set_selected_value(&id.to_string(), window, cx);
                    });
                    cx.notify();
                });
            })),
            window,
            cx,
        );
    }
}

impl Render for RouteField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Select::new(&self.select).w_full().cleanable(false)),
            )
            .child(
                Button::new("add-vpn")
                    .icon(IconName::Plus)
                    .label("New VPN")
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| this.create(window, cx))),
            )
    }
}
