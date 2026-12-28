use std::{fs::File, io::Read, sync::Arc, time::Duration};
use optinel_vpn::{Route, Stream};
use tokio::{net::TcpStream, sync::Mutex, time::timeout};
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        ClientConfig, RootCertStore,
        crypto::ring,
        pki_types::{CertificateDer, ServerName, pem::PemObject},
    },
};
use zeroize::Zeroizing;
use crate::{Change, Command, Error, Profile, Protocol, Result, Row, Section, api, rest};

pub(crate) type Secure = TlsStream<Stream>;
const DEADLINE: Duration = Duration::from_secs(15);
const CA_LIMIT: u64 = 1024 * 1024;

struct Ticket(Route);
impl Drop for Ticket {
    fn drop(&mut self) {
        if let Some(ticket) = self.0.ticket() {
            optinel_vpn::stop_session(ticket);
        }
    }
}

enum Channel {
    Rest(rest::Sender),
    Api(Box<Secure>),
}

/// One explicitly selected router, login, TLS trust store, and route. There are
/// no system proxies, HTTP redirects, TLS exceptions or clear-text fallbacks.
pub struct Client {
    profile: Profile,
    password: Zeroizing<String>,
    route: Ticket,
    tls: TlsConnector,
    channel: Mutex<Option<Channel>>,
}

impl Client {
    pub fn new(
        profile: Profile,
        password: Zeroizing<String>,
        route: Route,
    ) -> impl std::future::Future<Output = Result<Self>> {
        // Acquire the ticket before the first poll. Cancelling a queued login
        // must release its route even when the worker never starts.
        let route = Ticket(route);
        async move {
            profile.validate()?;
            if password.len() > 4096 || password.contains(['\0', '\r', '\n']) {
                return Err(Error::Password);
            }
            if !route_matches(&profile, route.0) {
                return Err(Error::Route);
            }
            let path = profile.ca.clone();
            let tls = timeout(DEADLINE, tokio::task::spawn_blocking(move || trust(&path)))
                .await
                .map_err(|_| Error::Timeout)?
                .map_err(|_| Error::Ca)??;
            Ok(Self {
                profile,
                password,
                route,
                tls,
                channel: Mutex::new(None),
            })
        }
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn route(&self) -> Route {
        self.route.0
    }

    pub fn valid_route(&self) -> bool {
        route_matches(&self.profile, self.route.0)
    }

    pub async fn read(&self, section: Section) -> Result<Vec<Row>> {
        let mut session = self.channel.lock().await;
        let mut rows = self.execute(&mut session, &Command::list(section)).await?;
        match section {
            Section::Identity if rows.len() != 1 || rows[0].get("name").is_empty() => {
                return Err(Error::Protocol);
            }
            Section::Resources if rows.len() != 1 || rows[0].get("version").is_empty() => {
                return Err(Error::Protocol);
            }
            Section::Log => rows.reverse(),
            _ => {}
        }
        Ok(rows)
    }

    pub async fn apply(&self, change: &Change) -> Result<()> {
        let mut session = self.channel.lock().await;
        if change.original().is_some() {
            let rows = self
                .execute(&mut session, &Command::list(change.section()))
                .await?;
            if !change.matches(&rows) {
                return Err(Error::Stale);
            }
        }
        // Never replay a write, including after a transport error.
        self.execute(&mut session, change.command()).await?;
        Ok(())
    }

    async fn execute(&self, slot: &mut Option<Channel>, cmd: &Command) -> Result<Vec<Row>> {
        if !self.valid_route() {
            return Err(Error::Route);
        }
        let mut channel = match slot.take() {
            Some(Channel::Rest(tx)) if tx.is_closed() => self.connect().await?,
            Some(ch) => ch,
            None => self.connect().await?,
        };
        // Take ownership across awaits. A cancelled command must retire this
        // stream so a partial response cannot be parsed as the next reply.
        let response = timeout(DEADLINE, async {
            match &mut channel {
                Channel::Rest(tx) => {
                    let req = rest::request(&self.profile, &self.password, cmd)?;
                    rest::execute(tx, req, cmd).await
                }
                Channel::Api(io) => api::execute(io, cmd).await,
            }
        })
        .await
        .unwrap_or(Err(Error::Timeout));
        match response {
            Ok(rows) => {
                *slot = Some(channel);
                Ok(rows)
            }
            Err(Error::Timeout | Error::Closed | Error::Limit | Error::Protocol)
                if cmd.action.is_some() =>
            {
                Err(Error::Unconfirmed)
            }
            Err(e) => Err(e),
        }
    }

    async fn connect(&self) -> Result<Channel> {
        timeout(DEADLINE, async {
            let p = &self.profile;
            let name = ServerName::try_from(p.host.clone()).map_err(|_| Error::Address)?;
            let io = if self.route.0.is_system() {
                Stream::from(
                    TcpStream::connect((p.host.as_str(), p.port))
                        .await
                        .map_err(|_| Error::Connect)?,
                )
            } else {
                optinel_vpn::connect(self.route.0, &p.host, p.port)
                    .await
                    .map_err(|_| Error::Route)?
            };
            let mut tls = self.tls.connect(name, io).await.map_err(|_| Error::Tls)?;
            match p.protocol {
                Protocol::Rest => Ok(Channel::Rest(rest::open(tls).await?)),
                Protocol::ApiSsl => {
                    api::login(&mut tls, &p.username, &self.password).await?;
                    Ok(Channel::Api(Box::new(tls)))
                }
            }
        })
        .await
        .map_err(|_| Error::Timeout)?
    }
}

fn route_matches(p: &Profile, route: Route) -> bool {
    match p.vpn {
        Some(id) => route.required() == Some(id) && route.check_target(&p.host, p.port).is_ok(),
        None => route.is_system(),
    }
}

fn trust(path: &str) -> Result<TlsConnector> {
    let mut roots = RootCertStore::empty();
    if path.is_empty() {
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    } else {
        for der in private_ca(path)? {
            roots.add(der).map_err(|_| Error::Ca)?;
        }
    }
    if roots.is_empty() {
        return Err(Error::Ca);
    }
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|_| Error::Tls)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

fn private_ca(path: &str) -> Result<Vec<CertificateDer<'static>>> {
    let meta = std::fs::metadata(path).map_err(|_| Error::Ca)?;
    if !meta.is_file() || meta.len() > CA_LIMIT {
        return Err(Error::Ca);
    }
    let mut pem = Zeroizing::new(Vec::new());
    File::open(path)
        .map_err(|_| Error::Ca)?
        .take(CA_LIMIT + 1)
        .read_to_end(&mut pem)
        .map_err(|_| Error::Ca)?;
    if pem.len() as u64 > CA_LIMIT || pem.windows(11).any(|w| w == b"PRIVATE KEY") {
        return Err(Error::Ca);
    }
    CertificateDer::pem_slice_iter(&pem)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::Ca)
}
