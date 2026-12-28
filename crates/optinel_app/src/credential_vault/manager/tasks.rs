use super::*;

pub(super) enum Task {
    Browse,
    Items(usize),
    Test,
}
enum Response {
    Vaults(Vec<Vault>),
    Items(usize, Vec<Item>),
    LastPassItems(String, Vec<Item>),
    Tested,
}

impl Panel {
    pub(super) fn run(&mut self, task: Task, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if let Err(error) = self.repository.ensure_manager_available(self.provider) {
            self.problem = Some(error.to_string());
            cx.notify();
            return;
        }
        let account = self.account.read(cx).value().trim().to_owned();
        let vault = match task {
            Task::Items(i) => self.vaults.get(i).map(|v| v.id.clone()),
            _ => None,
        };
        let link = self.link(cx);
        let provider = self.provider;
        let cancel = Cancel::default();
        self.pending = Some(cancel.clone());
        self.problem = None;
        self.checked = false;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match task {
                        Task::Browse if provider == Provider::LastPass => {
                            providers::lastpass_items(&account, &cancel)
                                .map(|(email, items)| Response::LastPassItems(email, items))
                        }
                        Task::Browse => providers::vaults(&account, &cancel).map(Response::Vaults),
                        Task::Items(i) => providers::items(
                            &account,
                            &vault.ok_or(providers::Error::Invalid)?,
                            &cancel,
                        )
                        .map(|items| Response::Items(i, items)),
                        // The actual value stays on the worker and is immediately dropped.
                        Task::Test => providers::resolve(&link?, &cancel).map(|_| Response::Tested),
                    }
                })
                .await;
            let _ = this.update_in(cx, |panel, window, cx| panel.complete(result, window, cx));
        })
        .detach();
    }

    fn complete(
        &mut self,
        result: Result<Response, providers::Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.pending.take() else {
            return;
        };
        if task.cancelled() {
            return;
        }
        if let Err(e) = self.repository.ensure_manager_available(self.provider) {
            self.problem = Some(e.to_string());
            cx.notify();
            return;
        }
        match result {
            Ok(Response::Vaults(list)) => {
                self.vaults = list;
                self.show_page(Page::Vaults, window, cx);
            }
            Ok(Response::Items(i, list)) => {
                self.items = list;
                self.show_page(Page::Items(i), window, cx);
            }
            Ok(Response::LastPassItems(email, list)) => {
                self.account
                    .update(cx, |s, cx| s.set_value(email, window, cx));
                self.items = list;
                self.show_page(Page::LastPassItems, window, cx);
            }
            Ok(Response::Tested) => self.checked = true,
            Err(error) => self.problem = Some(error.to_string()),
        }
        cx.notify();
    }

    pub(super) fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.problem = None;
        self.search.update(cx, |s, cx| {
            s.set_value("", window, cx);
            if !matches!(page, Page::Editor) {
                s.focus(window, cx);
            }
        });
        if matches!(page, Page::Editor) {
            self.vaults.clear();
            self.items.clear();
        }
        cx.notify();
    }
}
