use super::{Profile, Status};

pub(super) fn button(p: &Profile, state: &Status) -> (&'static str, bool) {
    if p.external_control() {
        return ("Refresh", !matches!(state, Status::Checking));
    }
    match state {
        Status::Connected(_) | Status::Unusable(_) => ("Disconnect", true),
        Status::Failed(_) => ("Retry", true),
        Status::Starting => ("Cancel", true),
        Status::Offline => ("Connect", true),
        Status::Unavailable(_) | Status::Checking | Status::Stopping => ("Connect", false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use optinel_vpn::{Kind, Uuid};

    #[test]
    fn linked_and_managed_buttons_only_refresh() {
        let blocked = Status::Unusable("Check the interface".into());
        let native = Profile::default();
        assert_eq!(button(&native, &blocked), ("Disconnect", true));
        assert_eq!(button(&native, &Status::Starting), ("Cancel", true));
        let linked = Profile {
            external: Some(Uuid::new_v4()),
            ..native
        };
        let managed = Profile {
            kind: Kind::Tailscale,
            ..Profile::default()
        };
        for p in [linked, managed] {
            assert_eq!(button(&p, &blocked), ("Refresh", true));
            assert_eq!(
                button(&p, &Status::Unavailable("Offline".into())),
                ("Refresh", true)
            );
            assert_eq!(button(&p, &Status::Checking), ("Refresh", false));
        }
    }
}
