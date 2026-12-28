mod list;
use super::*;
use one_core::{
    crypto,
    storage::{
        GlobalStorageState,
        routers::{RouterRepository, Password, SavedRouter},
    },
};
use optinel_mikrotik::Error;
use zeroize::Zeroizing;

fn store(cx: &App) -> RouterRepository {
    RouterRepository::new(cx.global::<GlobalStorageState>().storage.connection())
}

impl RouterTab {
    pub(super) fn refresh_saved(&mut self, cx: &mut Context<Self>) {
        self.login.unlocked = crypto::has_master_key();
        if !self.login.unlocked {
            self.login.saved.clear();
            return;
        }
        let db = store(cx);
        self.profile_task=Some(cx.spawn(async move|this,cx|{
            let list=cx.background_spawn(async move{db.list()}).await;
            let _=this.update(cx,|s,cx|{
                if !crypto::has_master_key(){return;}
                match list{
                    Ok(rows)=>s.login.saved=rows,
                    Err(_)=>s.error(Error::Invalid("Could not verify saved routers. Unlock the correct vault before retrying."),cx),
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if !crypto::has_master_key() {
            (self.unlock)(window, cx);
            return;
        }
        let p = match self.login.profile(cx) {
            Ok(p) => p,
            Err(e) => return self.error(e, cx),
        };
        let pass = Zeroizing::new(input_value(&self.login.password, cx));
        let existing = self.login.current.as_ref();
        let revision = existing.map(|r| r.revision);
        let password = if !self.login.remember {
            Password::Forget
        } else if !pass.is_empty() {
            Password::Replace(pass)
        } else if existing.is_some_and(|r| r.has_password && r.profile.same_login_target(&p)) {
            Password::Keep
        } else {
            return self.error(
                Error::Invalid(
                    "Enter the password for this destination or turn off password saving.",
                ),
                cx,
            );
        };
        let db = store(cx);
        self.busy = true;
        self.login.persisting = true;
        self.message = None;
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let saved = cx
                .background_spawn(async move { db.save(&p, revision, password) })
                .await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                s.login.persisting = false;
                match saved {
                    Err(_) => s.error(
                        Error::Invalid(
                            "Could not save this router. Check the vault and reload the list.",
                        ),
                        cx,
                    ),
                    Ok(row) => {
                        if row.has_password {
                            set(&s.login.password, "", w, cx);
                        }
                        s.login.current = Some(row);
                        s.failed = false;
                        s.login.removing = false;
                        s.message = Some("Router saved in this vault.".into());
                        s.refresh_saved(cx);
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn connect_saved(&mut self, p: Profile, w: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self.login.current.clone() else {
            return;
        };
        if !p.same_login_target(&saved.profile) {
            return self.error(
                Error::Invalid("The destination, route or account changed. Re-enter the password."),
                cx,
            );
        }
        if !crypto::has_master_key() {
            (self.unlock)(w, cx);
            return;
        }
        let db = store(cx);
        self.busy = true;
        self.task = Some(cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_spawn(async move { db.password(&saved) })
                .await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                match result {
                    Ok(password) if crypto::has_master_key() => s.start(p, password, w, cx),
                    _ => s.error(
                        Error::Invalid(
                            "The saved login changed or the vault is locked. Reload and try again.",
                        ),
                        cx,
                    ),
                }
            });
        }));
        cx.notify();
    }

    fn remove(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(saved) = self.login.current.clone() else {
            return;
        };
        let db = store(cx);
        self.busy = true;
        self.login.persisting = true;
        self.task = Some(cx.spawn_in(w, async move |this, cx| {
            let result = cx.background_spawn(async move { db.remove(&saved) }).await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                s.login.persisting = false;
                s.login.removing = false;
                if result.is_err() {
                    s.error(
                        Error::Invalid("The profile changed or is locked. Reload and try again."),
                        cx,
                    );
                } else {
                    s.login.fill(None, w, cx);
                    s.refresh_saved(cx);
                    s.message = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}
