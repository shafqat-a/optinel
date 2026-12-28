use super::*;

pub(super) fn sources(kind: Kind, selected: Option<Uuid>) -> (Vec<Item>, String) {
    let mut items = vec![Item::new("Define in Optinel", "native")];
    let mut key = "native".to_owned();
    for link in manager()
        .snapshot()
        .existing
        .iter()
        .filter(|l| l.supports(kind))
    {
        items.push(Item::new(format!("Link · {}", link.name), link.uuid));
    }
    if let Some(id) = selected {
        key = id.to_string();
        if !items.iter().any(|item| item.1 == key) {
            items.push(Item::new("Missing system VPN", id));
        }
    }
    (items, key)
}

pub(super) fn protocols(kind: Kind, selected: &str, window: &mut Window, cx: &mut App) -> Choices {
    let names = if kind == Kind::OpenConnect {
        &["anyconnect", "gp", "pulse", "nc", "f5", "array", "fortinet"][..]
    } else {
        &["udp", "tcp"][..]
    };
    let items = names
        .iter()
        .map(|n| Item::new(n.to_uppercase(), n))
        .collect();
    choices(
        items,
        if names.contains(&selected) {
            selected
        } else {
            names[0]
        },
        window,
        cx,
    )
}

pub(super) fn profile_hint(p: &Profile, snap: &Snapshot) -> String {
    if p.external.is_some() {
        return "Connect and disconnect in Optinel. NetworkManager handles sign-in and keeps the system routes.".into();
    }
    if p.kind.managed() {
        return format!(
            "Connect in {} first. Optinel checks membership and uses the active interface for selected sessions.",
            p.kind.label()
        );
    }
    if snap.error.is_some() {
        return "You can save this profile now. Connect once NetworkManager is available.".into();
    }
    let available = |name: &str| snap.available.iter().any(|s| s == name);
    if snap.ready && !available(p.kind.provider()) {
        return format!(
            "You can save this profile. Install the NetworkManager {} plugin to connect.",
            p.kind.provider()
        );
    }
    if snap.ready && p.kind == Kind::Ikev2 && !available("strongswan-isolated") {
        return "For IKEv2, link an existing system VPN or configure isolated strongSwan routing as described in the VPN guide.".into();
    }
    "Enter networks in CIDR format, separated by commas. For private hostnames, add a DNS server inside those networks.".into()
}

pub(super) fn passwords(cx: &App) -> Vec<Item> {
    cx.try_global::<GlobalStorageState>()
        .and_then(|s| s.storage.get::<CredentialRepository>())
        .and_then(|r| r.list_summaries().ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.has_password)
        .map(|s| Item::new(s.picker_label(), s.id))
        .collect()
}
