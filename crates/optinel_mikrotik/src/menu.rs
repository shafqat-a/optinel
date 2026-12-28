use std::collections::BTreeMap;

// Keep each view's endpoint, displayed columns and allowed response fields together.
macro_rules! menus {
    ($($kind:ident => $label:literal, $path:literal, $fields:literal;)+) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Section { $($kind,)+ }
        impl Section {
            pub const ALL: &[Self] = &[$(Self::$kind,)+];
            pub const fn title(self) -> &'static str {
                match self { $(Self::$kind => $label,)+ }
            }
            pub const fn path(self) -> &'static str {
                match self { $(Self::$kind => $path,)+ }
            }
            pub const fn properties(self) -> &'static str {
                match self { $(Self::$kind => $fields,)+ }
            }
        }
    };
}

menus! {
    Resources => "Overview", "system/resource", "board-name,version,uptime,cpu-load,free-memory,total-memory,free-hdd-space,total-hdd-space,architecture-name,platform,cpu,cpu-count,cpu-frequency,build-time";
    Interfaces => "Interfaces", "interface", ".id,name,type,running,rx-byte,tx-byte,mtu,mac-address,disabled,dynamic,actual-mtu,rx-packet,tx-packet,rx-error,tx-error,rx-drop,tx-drop,comment";
    Bridges => "Bridges", "interface/bridge", ".id,name,mac-address,protocol-mode,running,vlan-filtering,mtu,disabled,comment";
    BridgePorts => "Bridge ports", "interface/bridge/port", ".id,interface,bridge,pvid,hw,inactive,disabled,dynamic,comment";
    Vlans => "VLANs", "interface/vlan", ".id,name,vlan-id,interface,running,mtu,disabled,comment";
    Wifi => "WiFi", "interface/wifi/registration-table", ".id,mac-address,interface,ssid,signal,uptime,rx-rate,tx-rate,band,authorized";
    Addresses => "IP addresses", "ip/address", ".id,address,interface,network,dynamic,disabled,invalid,actual-interface,comment";
    Routes => "Routes", "ip/route", ".id,dst-address,gateway,distance,active,routing-table,dynamic,disabled,static,connect,immediate-gw,comment";
    Dhcp => "DHCP leases", "ip/dhcp-server/lease", ".id,address,mac-address,host-name,status,server,expires-after,dynamic,disabled,active-address,last-seen,comment";
    Arp => "ARP", "ip/arp", ".id,address,mac-address,interface,status,dynamic,complete,disabled,comment";
    Dns => "DNS records", "ip/dns/static", ".id,name,address,type,ttl,disabled,comment";
    Ipv6 => "IPv6 addresses", "ipv6/address", ".id,address,interface,advertise,disabled,dynamic,invalid,comment";
    Firewall => "Firewall", "ip/firewall/filter", ".id,chain,action,protocol,src-address,dst-address,dst-port,in-interface,out-interface,src-port,in-interface-list,out-interface-list,src-address-list,dst-address-list,connection-state,bytes,packets,disabled,dynamic,invalid,comment";
    Nat => "NAT", "ip/firewall/nat", ".id,chain,action,protocol,dst-port,to-addresses,to-ports,src-address,dst-address,in-interface,out-interface,bytes,packets,disabled,dynamic,invalid,comment";
    Lists => "Address lists", "ip/firewall/address-list", ".id,list,address,timeout,dynamic,disabled,comment";
    Queues => "Simple queues", "queue/simple", ".id,name,target,max-limit,limit-at,parent,bytes,packets,dynamic,disabled,comment";
    Health => "Health", "system/health", ".id,name,value,type,temperature,voltage,cpu-temperature";
    Packages => "Packages", "system/package", ".id,name,version,build-time,size,disabled,scheduled";
    Log => "Log", "log", ".id,time,topics,message";
    Identity => "Identity", "system/identity", "name";
}

impl Section {
    pub fn available(self) -> impl Iterator<Item = &'static str> {
        let extra: &[&str] = if self == Section::Interfaces {
            &["rx-bps", "tx-bps"]
        } else {
            &[]
        };
        self.columns().chain(extra.iter().copied())
    }

    pub fn columns(self) -> impl Iterator<Item = &'static str> {
        self.properties().split(',').filter(|s| *s != ".id")
    }
}

#[derive(Default, Clone, Eq, PartialEq)]
pub struct Row(BTreeMap<&'static str, String>);

impl Row {
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map(String::as_str).unwrap_or_default()
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn flag(&self, key: &str) -> bool {
        matches!(self.get(key), "true" | "yes" | "1")
    }

    pub fn number(&self, key: &str) -> Option<u64> {
        self.get(key).parse().ok()
    }

    pub fn contains(&self, text: &str) -> bool {
        self.0.values().any(|v| v.to_lowercase().contains(text))
    }

    pub fn from_fields(section: Section, fields: &[(&str, &str)]) -> Self {
        let mut row = Self::default();
        for (key, value) in fields {
            row.insert(section, key, (*value).to_owned());
        }
        row
    }

    pub(crate) fn insert(&mut self, section: Section, key: &str, value: String) {
        if let Some(name) = section.properties().split(',').find(|s| *s == key) {
            self.0.insert(name, value);
        }
    }
}
