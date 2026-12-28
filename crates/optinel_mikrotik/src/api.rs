//! RouterOS API sentences on an authenticated TLS stream. There is only one
//! in-flight sentence, so a partial or unexpected reply discards the connection.
use crate::{Command, Error, Result, Row, Section, MAX_REPLY, MAX_ROWS, MAX_WORD};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use zeroize::Zeroizing;

pub(super) fn prefix(n: u32) -> Vec<u8> {
    match n {
        0..0x80 => vec![n as u8],
        0x80..0x4000 => (n | 0x8000).to_be_bytes()[2..].to_vec(),
        0x4000..0x20_0000 => (n | 0xc0_0000).to_be_bytes()[1..].to_vec(),
        0x20_0000..0x1000_0000 => (n | 0xe000_0000).to_be_bytes().to_vec(),
        _ => [vec![0xf0], n.to_be_bytes().to_vec()].concat(),
    }
}

pub(super) async fn length(r: &mut (impl AsyncRead + Unpin)) -> Result<u32> {
    let b = r.read_u8().await.map_err(|_| Error::Closed)?;
    let (extra, mask) = match b {
        0..=0x7f => return Ok(b as u32),
        0x80..=0xbf => (1, 0x3f),
        0xc0..=0xdf => (2, 0x1f),
        0xe0..=0xef => (3, 0x0f),
        0xf0 => (4, 0),
        _ => return Err(Error::Protocol),
    };
    let mut n = (b & mask) as u32;
    for _ in 0..extra {
        n = (n << 8) | (r.read_u8().await.map_err(|_| Error::Closed)? as u32);
    }
    Ok(n)
}

async fn send<'a>(
    w: &mut (impl AsyncWrite + Unpin),
    words: impl IntoIterator<Item = &'a str>,
) -> Result<()> {
    let mut buffer = Zeroizing::new(Vec::new());
    for s in words {
        if s.is_empty() || s.len() > MAX_WORD {
            return Err(Error::Limit);
        }
        buffer.extend(prefix(s.len() as u32));
        buffer.extend_from_slice(s.as_bytes());
    }
    buffer.push(0);
    w.write_all(&buffer).await.map_err(|_| Error::Closed)?;
    w.flush().await.map_err(|_| Error::Closed)
}

pub(super) async fn login(
    io: &mut (impl AsyncRead + AsyncWrite + Unpin),
    user: &str,
    secret: &str,
) -> Result<()> {
    let username = format!("=name={user}");
    let password = Zeroizing::new(format!("=password={secret}"));
    send(io, ["/login", &username, &password]).await?;
    reply(io, None).await.map_err(|_| Error::Login)?;
    Ok(())
}

pub(super) async fn execute(
    io: &mut (impl AsyncRead + AsyncWrite + Unpin),
    cmd: &Command,
) -> Result<Vec<Row>> {
    let words = cmd.api_words();
    send(io, words.iter().map(String::as_str)).await?;
    reply(io, Some(cmd.section)).await
}

async fn word(r: &mut (impl AsyncRead + Unpin), remaining: &mut usize) -> Result<String> {
    let n = length(r).await? as usize;
    if n > MAX_WORD {
        return Err(Error::Limit);
    }
    *remaining = remaining.checked_sub(n + 1).ok_or(Error::Limit)?;
    let mut buf = vec![0; n];
    r.read_exact(&mut buf).await.map_err(|_| Error::Closed)?;
    String::from_utf8(buf).map_err(|_| Error::Protocol)
}

pub(super) async fn reply(
    r: &mut (impl AsyncRead + Unpin),
    section: Option<Section>,
) -> Result<Vec<Row>> {
    let mut left = MAX_REPLY;
    let mut rows = Vec::new();
    loop {
        let kind = word(r, &mut left).await?;
        match kind.as_str() {
            "!trap" => return Err(Error::Rejected),
            "!fatal" => return Err(Error::Closed),
            "!done" | "!empty" | "!re" => {}
            _ => return Err(Error::Protocol),
        }
        let row = record(r, &mut left, section).await?;
        match kind.as_str() {
            "!done" => return Ok(rows),
            "!re" if section.is_none() => return Err(Error::Login),
            "!re" if rows.len() >= MAX_ROWS => return Err(Error::Limit),
            "!re" => rows.push(row),
            _ => {}
        }
    }
}

async fn record(
    r: &mut (impl AsyncRead + Unpin),
    remaining: &mut usize,
    section: Option<Section>,
) -> Result<Row> {
    let mut row = Row::default();
    for _ in 0..=128 {
        let s = word(r, remaining).await?;
        if s.is_empty() {
            return Ok(row);
        }
        let Some(section) = section else {
            return Err(Error::Login);
        };
        let (key, v) = s
            .strip_prefix('=')
            .and_then(|s| s.split_once('='))
            .ok_or(Error::Protocol)?;
        if row.has(key) {
            return Err(Error::Protocol);
        }
        row.insert(section, key, v.to_string());
    }
    Err(Error::Limit)
}
