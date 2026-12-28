use super::*;
use super::tasks::Task;

const SHOW: usize = 60;

fn matches_query(name: &str, id: &str, query: &str) -> bool {
    query.is_empty() || name.to_lowercase().contains(query) || id.to_lowercase().contains(query)
}

fn selected_mode(original: Option<Mode>, picked: Mode, current: Mode) -> Option<Mode> {
    if picked == Mode::Login && original.unwrap_or(current) == Mode::Password {
        return Some(Mode::Password);
    }
    original.is_none_or(|mode| mode == picked).then_some(picked)
}

impl Panel {
    fn choices(&self, cx: &App) -> Vec<usize> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        match self.page {
            Page::Vaults => self
                .vaults
                .iter()
                .enumerate()
                .filter(|(_, v)| matches_query(&v.name, &v.id, &query))
                .map(|(i, _)| i)
                .collect(),
            Page::Items(_) | Page::LastPassItems => self
                .items
                .iter()
                .enumerate()
                .filter(|(_, v)| matches_query(&v.title, &v.id, &query))
                .map(|(i, _)| i)
                .collect(),
            Page::Editor => Vec::new(),
        }
    }

    pub(super) fn pick_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(&idx) = self.choices(cx).first() {
            self.select(idx, window, cx);
        }
    }

    fn select(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        match self.page {
            Page::Vaults => self.run(Task::Items(i), window, cx),
            Page::Items(_) | Page::LastPassItems => {
                let Some(item) = self.items.get(i) else {
                    return;
                };
                let email = self.account.read(cx).value();
                let link = match self.page {
                    Page::Items(index) => {
                        let Some(vault) = self.vaults.get(index) else {
                            return;
                        };
                        item.link(email.trim(), vault)
                    }
                    Page::LastPassItems => {
                        Provider::LastPass.link(email.trim(), &item.id, self.mode)
                    }
                    _ => return,
                };
                match link {
                    Ok(link) => self.fill_link(link, item.title.clone(), window, cx),
                    Err(e) => {
                        self.problem = Some(e.to_string());
                        cx.notify();
                    }
                }
            }
            Page::Editor => {}
        }
    }

    fn fill_link(
        &mut self,
        link: Link,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let original = self.original.as_ref().map(|s| s.link.mode());
        let Some(mode) = selected_mode(original, link.mode(), self.mode) else {
            self.problem =
                Some("Choose an item with the same sign-in type or create a new link.".into());
            cx.notify();
            return;
        };
        self.mode = mode;
        let name = self.name.read(cx).value();
        if name.trim().is_empty() || self.suggested_name.as_deref() == Some(name.as_ref()) {
            self.suggested_name = Some(title.clone());
            self.name.update(cx, |s, cx| s.set_value(title, window, cx));
        }
        self.reference.update(cx, |s, cx| {
            s.set_value(link.reference().to_owned(), window, cx)
        });
        self.checked = false;
        self.show_page(Page::Editor, window, cx);
    }

    fn row(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, name, category, id) = match self.page {
            Page::Items(_) | Page::LastPassItems => {
                let v = &self.items[i];
                (
                    IconName::Key,
                    v.title.clone(),
                    match v.category.as_str() {
                        "SSH_KEY" => "SSH key",
                        "PASSWORD" => "Password",
                        "SERVER" => "Server",
                        "DATABASE" => "Database",
                        "LASTPASS" => "Item",
                        _ => "Login",
                    },
                    &v.id,
                )
            }
            _ => {
                let v = &self.vaults[i];
                (IconName::Folder, v.name.clone(), "Vault", &v.id)
            }
        };
        let suffix = if self.provider == Provider::LastPass {
            id.as_str()
        } else {
            &id[id.len().saturating_sub(5)..]
        };
        let detail = format!("{category}  ·  {suffix}");
        let label = format!("{name}, {detail}");
        Button::new(("manager-choice", i))
            .ghost()
            .w_full()
            .h(rems(2.6))
            .justify_start()
            .accessibility_label(label.clone())
            .tooltip(label)
            .disabled(self.pending.is_some())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(Icon::new(icon).text_color(cx.theme().primary))
                    .child(div().min_w_0().flex_1().truncate().child(name))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    ),
            )
            .on_click(cx.listener(move |s, _, w, cx| s.select(i, w, cx)))
    }

    pub(super) fn browser(&self, height: gpui::Pixels, cx: &mut Context<Self>) -> gpui::Div {
        let choices = self.choices(cx);
        let total = choices.len();
        let (title, back) = match self.page {
            Page::Items(i) => (self.vaults[i].name.clone(), Page::Vaults),
            Page::LastPassItems => ("Choose a LastPass item".into(), Page::Editor),
            _ => ("Choose a vault".into(), Page::Editor),
        };
        let count = if total > SHOW {
            format!("First {SHOW} of {total} · Search to narrow results")
        } else if total == 0 {
            "No matches".to_string()
        } else {
            total.to_string()
        };
        let mut rows = v_flex().gap_1().pr_1();
        for &i in choices.iter().take(SHOW) {
            rows = rows.child(self.row(i, cx));
        }
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("manager-back")
                            .icon(IconName::ArrowLeft)
                            .ghost()
                            .small()
                            .accessibility_label("Back")
                            .disabled(self.pending.is_some())
                            .on_click(cx.listener(move |s, _, w, cx| s.show_page(back, w, cx))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(count),
                    ),
            )
            .child(
                Input::new(&self.search)
                    .prefix(Icon::new(IconName::Search))
                    .cleanable(true)
                    .w_full(),
            )
            .child(
                div()
                    .id("manager-choices")
                    .w_full()
                    .h((height - px(84.)).max(px(110.)).min(px(320.)))
                    .overflow_y_scrollbar()
                    .child(rows),
            )
            .when(total == 0, |list| {
                list.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Try another name or paste a field reference instead."),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choosing_an_item_does_not_expand_a_password_only_link() {
        use Mode::*;
        assert_eq!(selected_mode(None, Login, Password), Some(Password));
        assert_eq!(
            selected_mode(Some(Password), Login, Password),
            Some(Password)
        );
        assert_eq!(selected_mode(Some(Login), Password, Login), None);
        assert_eq!(selected_mode(None, SshKey, Login), Some(SshKey));
        assert_eq!(selected_mode(Some(SshKey), Login, SshKey), None);
    }

    #[test]
    fn searches_the_complete_vault_by_name_or_id() {
        assert!(matches_query("Café server", "ab123", "café"));
        assert!(matches_query("Other", "AB123", "b12"));
        assert!(!matches_query("Other", "AB123", "server"));
    }
}
