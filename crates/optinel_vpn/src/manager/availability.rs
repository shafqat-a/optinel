use super::*;

fn offline(p: &Profile, report: &Report) -> Status {
    let message = if p.external.is_some()
        && !report
            .existing
            .iter()
            .any(|e| Some(e.uuid) == p.external && e.supports(p.kind))
    {
        "System VPN missing or changed. Edit this profile to link it again.".into()
    } else if p.kind.managed() {
        format!("Connect in {} to use this network.", p.kind.label())
    } else if !report.available.iter().any(|s| s == p.kind.provider()) {
        format!(
            "Install the NetworkManager {} provider to start this VPN.",
            p.kind.provider()
        )
    } else if p.external.is_none()
        && p.kind == Kind::Ikev2
        && !report.available.iter().any(|s| s == "strongswan-isolated")
    {
        "IKEv2 needs the isolated strongSwan configuration. See the VPN guide or link a system VPN."
            .into()
    } else {
        return Status::Offline;
    };
    Status::Unavailable(message)
}

pub(super) fn observe(p: &Profile, report: &Report) -> Status {
    let Some(row) = report.rows.get(&p.id) else {
        return offline(p, report);
    };
    match row.state.as_str() {
        "starting" => Status::Starting,
        "stopping" => Status::Stopping,
        "unavailable" => Status::Unavailable(row.reason.clone()),
        "up" => row
            .tunnel(p)
            .map_or_else(|e| Status::Unusable(e.to_string()), Status::Connected),
        _ => Status::Unusable(row.reason.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linked_profiles_are_offline_only_when_the_saved_system_connection_is_usable() {
        for kind in Kind::ALL.into_iter().filter(|k| !k.managed()) {
            let id = Uuid::new_v4();
            let profile = Profile {
                kind,
                external: Some(id),
                ..Profile::default()
            };
            let mut report = Report::default();
            report.existing.push(Link {
                uuid: id,
                provider: kind.provider().into(),
                name: "Work".into(),
                preset: kind.enterprise().then_some(kind),
            });
            assert!(matches!(observe(&profile, &report), Status::Unavailable(_)));
            report.available.push(kind.provider().into());
            assert_eq!(observe(&profile, &report), Status::Offline, "{kind:?}");
            report.existing[0].uuid = Uuid::new_v4();
            assert!(matches!(observe(&profile, &report), Status::Unavailable(_)));
            report.existing[0].uuid = id;
            report.existing[0].provider = "other".into();
            assert!(matches!(observe(&profile, &report), Status::Unavailable(_)));
        }
    }

    #[test]
    fn installed_providers_allow_connect_and_managed_networks_cannot_be_started() {
        use crate::provider::{Observation, Report};
        for kind in Kind::ALL {
            let p = Profile {
                kind,
                ..Profile::default()
            };
            let mut report = Report::default();
            assert!(matches!(offline(&p, &report), Status::Unavailable(_)));
            report.available.push(kind.provider().into());
            if kind.managed() {
                report.rows.insert(
                    p.id,
                    Observation {
                        state: "unavailable".into(),
                        reason: "Check membership.".into(),
                        activation: String::new(),
                        interface: String::new(),
                        index: 0,
                        dns: Vec::new(),
                    },
                );
                let state = observe(&p, &report);
                assert_eq!(state, Status::Unavailable("Check membership.".into()));
                assert!(!state.busy());
                continue;
            }
            if kind == Kind::Ikev2 {
                assert!(matches!(offline(&p, &report), Status::Unavailable(_)));
                report.available.push("strongswan-isolated".into());
            }
            assert_eq!(offline(&p, &report), Status::Offline, "{kind:?}");
            let linked = Profile {
                external: Some(Uuid::new_v4()),
                ..p
            };
            assert!(matches!(offline(&linked, &report), Status::Unavailable(_)));
        }
    }
}
