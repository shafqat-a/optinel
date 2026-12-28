//! An explicitly selected, offline tour. No account or network is used.
use optinel_mikrotik::{Row, Section};

pub(super) fn rows(section: Section) -> Vec<Row> {
    use Section::*;
    let records: &[&str] = match section {
        Resources => &[
            "RB5009UG+S+|7.20.2 (stable)|12d 4h 26m|18|721420288|1073741824|805306368|1073741824|arm64|MikroTik|ARM|4|1400",
        ],
        Identity => &["Branch Office"],
        Interfaces => &[
            "ether1 · WAN|ether|true|4898320012|2188300120|1500|02:00:00:00:00:01",
            "ether2 · Office|ether|true|1283976192|3400123872|1500|02:00:00:00:00:02",
            "ether3 · Studio|ether|true|739780733|978880212|1500|02:00:00:00:00:03",
            "ether4|ether|false|0|0|1500|02:00:00:00:00:04",
            "sfp-sfpplus1|ether|false|0|0|1500|02:00:00:00:00:05",
            "bridge-lan|bridge|true|2244823213|3823912124|1500|02:00:00:00:00:06",
            "vlan20|vlan|true|889234185|318761284|1500|02:00:00:00:00:07",
        ],
        Bridges => &["bridge-lan|02:00:00:00:00:06|rstp|true|true|1500"],
        BridgePorts => &[
            "ether2 · Office|bridge-lan|1|true|false",
            "ether3 · Studio|bridge-lan|20|true|false",
        ],
        Vlans => &["vlan20|20|bridge-lan|true|1500"],
        Addresses => &[
            "192.0.2.2/30|ether1 · WAN|192.0.2.0|true",
            "10.42.0.1/24|bridge-lan|10.42.0.0|false",
            "10.42.20.1/24|vlan20|10.42.20.0|false",
        ],
        Routes => &[
            "0.0.0.0/0|192.0.2.1|1|true|main|false",
            "10.42.0.0/24|bridge-lan|0|true|main|true",
            "10.42.20.0/24|vlan20|0|true|main|true",
        ],
        Dhcp => &[
            "10.42.0.20|02:42:00:00:00:20|studio-mac|bound|office|2h18m|true",
            "10.42.0.21|02:42:00:00:00:21|desk|bound|office|3h12m|true",
            "10.42.0.23|02:42:00:00:00:23|printer|waiting|office||false",
        ],
        Arp => &[
            "10.42.0.20|02:42:00:00:00:20|bridge-lan|reachable|true",
            "10.42.0.21|02:42:00:00:00:21|bridge-lan|stale|true",
        ],
        Dns => &["gateway.example|10.42.0.1|A|1d"],
        Ipv6 => &["2001:db8:42::1/64|bridge-lan|true|false|false"],
        Firewall => &[
            "input|accept|icmp",
            "input|accept|tcp|10.42.0.0/24||443",
            "input|drop",
            "forward|accept|||10.42.0.0/24",
        ],
        Nat => &["srcnat|masquerade"],
        Lists => &["office|10.42.0.0/24", "guests|10.42.20.0/24"],
        Queues => &["Guest WiFi|10.42.20.0/24|20M/50M|0/0|none"],
        Health => &["cpu-temperature|42|C", "voltage|24|V"],
        Packages => &["routeros|7.20.2|2025-10|11.2 MiB"],
        Log => &[
            "09:42:10|system,info|Interface counters reset",
            "09:45:18|interface,info|ether2 link up (speed 1G, full duplex)",
            "09:51:02|dhcp,info|Office assigned 10.42.0.20 to studio-mac",
        ],
        Wifi => &[],
    };
    records
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let id = format!("*{:X}", idx + 1);
            let mut fields: Vec<_> = section.columns().zip(s.split('|')).collect();
            fields.push((".id", &id));
            Row::from_fields(section, &fields)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tour_dashboard_counts_only_up_links() {
        let interfaces = rows(Section::Interfaces);
        assert_eq!(interfaces.iter().filter(|r| r.flag("running")).count(), 5);
        assert_eq!(rows(Section::Resources)[0].number("cpu-load"), Some(18));
    }
}
