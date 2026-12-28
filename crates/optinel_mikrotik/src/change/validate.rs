use super::*;
use std::{collections::BTreeMap, net::Ipv4Addr};

pub(super) fn validate(
    section: Section,
    row: Option<&Row>,
    values: &[(&str, &str)],
) -> Result<BTreeMap<&'static str, String>> {
    let mut changes = BTreeMap::new();
    if values.len() != section.editable().len() {
        return Err(Error::Protocol);
    }
    for &key in section.editable() {
        let value = values
            .iter()
            .find_map(|(k, v)| (*k == key).then_some(*v))
            .ok_or(Error::Protocol)?;
        if value.chars().any(char::is_control) || value.len() > 512 {
            return Err(Error::Invalid("Use a single line of up to 512 bytes."));
        }
        if value == row.map_or("", |r| r.get(key)) && (row.is_some() || key == "comment") {
            continue;
        }
        check_field(section, key, value)?;
        changes.insert(key, value.to_string());
    }
    if changes.is_empty() {
        return Err(Error::Invalid("Enter a change first."));
    }
    Ok(changes)
}

fn check_field(section: Section, key: &str, value: &str) -> Result<()> {
    let optional = matches!(section, Nat | Firewall) || key == "comment";
    if key != "comment" && (value.trim() != value || (!optional && value.is_empty())) {
        return Err(Error::Invalid(
            "Fill in all required fields without leading or trailing spaces.",
        ));
    }
    match (section, key) {
        (Interfaces, "mtu") if value != "auto" && !value.parse::<u16>().is_ok_and(|n| n >= 68) => {
            Err(Error::Invalid(
                "MTU must be auto or a value between 68 and 65535.",
            ))
        }
        (Vlans, "vlan-id") if !value.parse::<u16>().is_ok_and(|n| (1..=4094).contains(&n)) => {
            Err(Error::Invalid("Use a VLAN ID from 1 to 4094."))
        }
        (Dns, "address") if value.parse::<std::net::IpAddr>().is_err() => {
            Err(Error::Invalid("Enter one IP address for the DNS record."))
        }
        (Identity, "name") if value.len() > 64 => {
            Err(Error::Invalid("Use a router name up to 64 bytes."))
        }
        (Addresses, "address") | (Routes, "dst-address") if !ipv4_cidr(value) => Err(
            Error::Invalid("Enter an IPv4 address and prefix, e.g. 192.0.2.1/24."),
        ),
        (Routes, "distance") if !value.parse::<u8>().is_ok_and(|d| d > 0) => {
            Err(Error::Invalid("Enter a distance between 1 and 255."))
        }
        (Dhcp | Arp, "address") if value.parse::<Ipv4Addr>().is_err() => {
            Err(Error::Invalid("Enter a single IPv4 address."))
        }
        (Dhcp | Arp, "mac-address") if !mac(value) => Err(Error::Invalid(
            "Enter six colon-separated hexadecimal pairs.",
        )),
        (Lists, "address") if !ipv4_cidr(value) && value.parse::<Ipv4Addr>().is_err() => {
            Err(Error::Invalid("Enter an IPv4 address or prefix."))
        }
        (Queues, "max-limit")
            if !value
                .split_once('/')
                .is_some_and(|(u, d)| rate(u) && rate(d)) =>
        {
            Err(Error::Invalid("Use upload/download limits, e.g. 5M/20M."))
        }
        _ => Ok(()),
    }
}

fn mac(value: &str) -> bool {
    value.len() == 17
        && value
            .split(':')
            .all(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn rate(s: &str) -> bool {
    let value = s.strip_suffix(['k', 'K', 'M', 'G']).unwrap_or(s);
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

fn ipv4_cidr(value: &str) -> bool {
    value.split_once('/').is_some_and(|(ip, prefix)| {
        ip.parse::<Ipv4Addr>().is_ok() && prefix.parse::<u8>().is_ok_and(|p| p <= 32)
    })
}
