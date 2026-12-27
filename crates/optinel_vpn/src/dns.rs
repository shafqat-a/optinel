//! Single-label and private queries never reach the OS resolver. The DNS
//! server, UDP query and TCP retry all use the same restricted tunnel.
use std::{net::IpAddr, time::Duration};

use anyhow::{Result, ensure};
use hickory_proto::{
    op::{Message, MessageType, OpCode, Query, ResponseCode},
    rr::{DNSClass, Name, RData, RecordType},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UdpSocket,
    time::timeout,
};

use crate::Tunnel;

impl Tunnel {
    pub(crate) async fn lookup(&self, server: IpAddr, host: &str, v6: bool) -> Result<Vec<IpAddr>> {
        let mut name = Name::from_utf8(host)?;
        name.set_fqdn(true);
        let kind = if v6 { RecordType::AAAA } else { RecordType::A };
        let mut request = Message::query();
        request.metadata.recursion_desired = true;
        request.add_query(Query::query(name, kind));
        let reply = timeout(Duration::from_secs(4), self.exchange(server, &request)).await??;
        addresses(&request, reply)
    }

    async fn exchange(&self, server: IpAddr, request: &Message) -> Result<Message> {
        let address = self.target(server, 53)?;
        let socket = UdpSocket::bind(if server.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .await?;
        #[cfg(target_os = "linux")]
        {
            socket.bind_device(Some(self.interface.as_bytes()))?;
            ensure!(
                socket.device()?.as_deref() == Some(self.interface.as_bytes()),
                "DNS binding failed."
            );
        }
        self.verify()?;
        socket.connect(address).await?;
        let query = request.to_vec()?;
        socket.send(&query).await?;
        let mut buf = vec![0u8; 65535];
        let len = socket.recv(&mut buf).await?;
        if len >= 12 && buf[2] & 0x02 != 0 && buf[..2] == query[..2] {
            let mut tcp = self.dial(server, 53).await?;
            tcp.write_u16(u16::try_from(query.len())?).await?;
            tcp.write_all(&query).await?;
            let size = tcp.read_u16().await? as usize;
            tcp.read_exact(&mut buf[..size]).await?;
            return Ok(Message::from_vec(&buf[..size])?);
        }
        Ok(Message::from_vec(&buf[..len])?)
    }
}

fn addresses(request: &Message, reply: Message) -> Result<Vec<IpAddr>> {
    ensure!(
        reply.metadata.id == request.metadata.id
            && reply.metadata.message_type == MessageType::Response
            && reply.metadata.op_code == OpCode::Query
            && !reply.metadata.truncation
            && reply.metadata.response_code == ResponseCode::NoError
            && reply.queries == request.queries,
        "Unexpected VPN DNS response."
    );
    let mut name = &request.queries[0].name;
    for _ in 0..8 {
        let Some(next) = reply.answers.iter().find_map(|record| {
            if &record.name == name
                && record.dns_class == DNSClass::IN
                && let RData::CNAME(alias) = &record.data
            {
                Some(&alias.0)
            } else {
                None
            }
        }) else {
            break;
        };
        name = next;
    }
    Ok(reply
        .answers
        .iter()
        .filter(|record| {
            &record.name == name
                && record.dns_class == DNSClass::IN
                && record.data.record_type() == request.queries[0].query_type()
        })
        .filter_map(|record| record.data.ip_addr())
        .collect())
}
