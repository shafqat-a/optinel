use super::{Profile, Status};

pub(super) fn button(p: &Profile, state: &Status) -> (&'static str, bool) {
    if p.kind.managed() {
        return ("Refresh", !matches!(state, Status::Checking));
    }
    match state {
        Status::Connected(_) | Status::Unusable(_) => ("Disconnect", true),
        Status::Failed(_) => ("Retry", true),
        Status::Starting => ("Cancel", true),
        Status::Offline => ("Connect", true),
        Status::Stopping => ("Stopping…", false),
        Status::Unavailable(_) | Status::Checking => ("Connect", false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use optinel_vpn::{Kind, Uuid};

    #[test]
    fn linked_vpns_offer_lifecycle_controls_and_overlay_clients_only_refresh() {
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
        assert_eq!(button(&linked, &Status::Offline), ("Connect", true));
        assert_eq!(
            button(&linked, &Status::Failed("Sign in".into())),
            ("Retry", true)
        );
        assert_eq!(button(&linked, &blocked), ("Disconnect", true));
        assert_eq!(button(&linked, &Status::Starting), ("Cancel", true));
        assert!(!button(&linked, &Status::Stopping).1);
        assert!(!button(&linked, &Status::Unavailable("Missing".into())).1);
        assert!(!button(&linked, &Status::Checking).1);
        let zero_tier = Profile {
            kind: Kind::ZeroTier,
            ..Profile::default()
        };
        for p in [managed, zero_tier] {
            assert_eq!(button(&p, &blocked), ("Refresh", true));
            assert_eq!(
                button(&p, &Status::Unavailable("Offline".into())),
                ("Refresh", true)
            );
            assert_eq!(button(&p, &Status::Checking), ("Refresh", false));
        }
    }
}
