use super::*;

pub(super) fn selected_auth(p: &Profile) -> &'static str {
    match p.auth {
        Auth::Provider if p.kind.enterprise() && p.external.is_none() => "provider",
        Auth::Keychain => "vault",
        _ => "ask",
    }
}

pub(super) fn set_auth(p: &mut Profile, choice: &str, keys: (Option<i64>, Option<i64>)) {
    p.credential = None;
    p.secondary = None;
    // A previously selected desktop agent suppresses the password field.
    // Recompute which secrets are needed using the new selection.
    p.auth = Auth::Ask;
    if p.externally_configured() || (p.kind.enterprise() && choice == "provider") {
        p.auth = Auth::Provider;
    } else if p.primary_label().is_none() && p.secondary_label().is_none() {
        p.auth = Auth::File;
    } else if choice == "vault" {
        p.auth = Auth::Keychain;
        if p.primary_label().is_some() {
            p.credential = keys.0;
        }
        if p.secondary_label().is_some() {
            p.secondary = keys.1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enterprise_auth_can_switch_from_desktop_to_keychain_and_back() {
        let mut p = Profile {
            kind: Kind::Fortinet,
            auth: Auth::Provider,
            ..Profile::default()
        };
        assert_eq!(selected_auth(&p), "provider");
        set_auth(&mut p, "vault", (Some(5), Some(6)));
        assert_eq!(p.auth, Auth::Keychain);
        assert_eq!(p.primary_label(), Some("Password"));
        assert_eq!((p.credential, p.secondary), (Some(5), None));
        set_auth(&mut p, "ask", (Some(5), None));
        assert_eq!(p.auth, Auth::Ask);
        assert_eq!(p.credential, None);
        set_auth(&mut p, "provider", (Some(5), None));
        assert_eq!(p.auth, Auth::Provider);
        assert_eq!(p.primary_label(), None);
        assert_eq!(p.credential, None);
    }

    #[test]
    fn linked_and_overlay_profiles_do_not_request_credentials() {
        let mut p = Profile {
            kind: Kind::L2tp,
            ..Profile::default()
        };
        set_auth(&mut p, "vault", (Some(2), Some(3)));
        assert_eq!((p.credential, p.secondary), (Some(2), Some(3)));
        p.external = Some(Uuid::new_v4());
        set_auth(&mut p, "vault", (Some(2), Some(3)));
        assert_eq!(p.auth, Auth::Provider);
        assert_eq!((p.credential, p.secondary), (None, None));
        p.external = None;
        p.kind = Kind::ZeroTier;
        set_auth(&mut p, "ask", (None, None));
        assert_eq!(p.auth, Auth::Provider);
    }
}
