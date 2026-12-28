use crate::{Error, Result, Row, Section, MAX_REPLY, MAX_ROWS, MAX_WORD};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::fmt;

pub(crate) fn parse(section: Section, bytes: &[u8]) -> Result<Vec<Row>> {
    if bytes.len() > MAX_REPLY {
        return Err(Error::Limit);
    }
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let rows = serde::Deserializer::deserialize_any(&mut json, Rows(section))
        .map_err(|_| Error::Protocol)?;
    json.end().map_err(|_| Error::Protocol)?;
    Ok(rows)
}

struct Rows(Section);
struct Item(Section);

impl<'de> Visitor<'de> for Rows {
    type Value = Vec<Row>;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a record or list")
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> std::result::Result<Self::Value, A::Error> {
        Ok(vec![Item(self.0).visit_map(map)?])
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut rows = vec![];
        while let Some(r) = seq.next_element_seed(Item(self.0))? {
            if rows.len() >= MAX_ROWS {
                return Err(de::Error::custom("row limit"));
            }
            rows.push(r);
        }
        Ok(rows)
    }
}
impl<'de> DeserializeSeed<'de> for Item {
    type Value = Row;
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> std::result::Result<Row, D::Error> {
        d.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Item {
    type Value = Row;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a RouterOS record")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Row, A::Error> {
        let mut row = Row::default();
        let mut count = 0;
        while let Some(key) = map.next_key::<String>()? {
            count += 1;
            if key == "error" || count > 128 {
                return Err(de::Error::custom("unexpected response"));
            }
            if !self.0.properties().split(',').any(|name| name == key) {
                map.next_value::<de::IgnoredAny>()?;
                continue;
            }
            let value = match map.next_value::<Value>()? {
                Value::String(s) => s,
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Null => continue,
                _ => return Err(de::Error::custom("not a scalar")),
            };
            if value.len() > MAX_WORD || row.has(&key) {
                return Err(de::Error::custom("invalid property"));
            }
            row.insert(self.0, &key, value);
        }
        Ok(row)
    }
}

use base64::{Engine as _, engine::general_purpose::STANDARD};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Request,
    client::conn::http1,
    header::{HeaderValue, AUTHORIZATION},
};
use hyper_util::rt::TokioIo;
use zeroize::Zeroizing;
use crate::{Command, Profile};

pub(super) type Sender = http1::SendRequest<Full<Bytes>>;

pub(super) fn request(
    profile: &Profile,
    password: &str,
    cmd: &Command,
) -> Result<Request<Full<Bytes>>> {
    let data = Zeroizing::new(format!("{}:{password}", profile.username));
    let mut encoded = Zeroizing::new(String::with_capacity(6 + data.len().div_ceil(3) * 4));
    encoded.push_str("Basic ");
    STANDARD.encode_string(data.as_bytes(), &mut encoded);
    let mut auth = HeaderValue::from_str(&encoded).map_err(|_| Error::Password)?;
    auth.set_sensitive(true);
    let mut builder = Request::builder()
        .method(cmd.method())
        .uri(cmd.path())
        .header("Host", profile.authority())
        .header(AUTHORIZATION, auth)
        .header("Accept", "application/json");
    let body = if cmd.values.is_empty() {
        Bytes::new()
    } else {
        builder = builder.header("Content-Type", "application/json");
        Bytes::from(serde_json::to_vec(&cmd.values).map_err(|_| Error::Protocol)?)
    };
    builder.body(Full::new(body)).map_err(|_| Error::Protocol)
}

pub(super) fn status(code: u16) -> Result<()> {
    match code {
        200..=299 => Ok(()),
        401 => Err(Error::Login),
        404 | 405 => Err(Error::Unavailable),
        400..=499 => Err(Error::Rejected),
        _ => Err(Error::Protocol),
    }
}

pub(super) async fn open(io: crate::client::Secure) -> Result<Sender> {
    let (sender, connection) = http1::handshake(TokioIo::new(io))
        .await
        .map_err(|_| Error::Protocol)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(sender)
}

pub(super) async fn execute(
    sender: &mut Sender,
    req: Request<Full<Bytes>>,
    cmd: &Command,
) -> Result<Vec<Row>> {
    let response = sender.send_request(req).await.map_err(|_| Error::Closed)?;
    status(response.status().as_u16())?;
    let body = Limited::new(response.into_body(), MAX_REPLY)
        .collect()
        .await
        .map_err(|error| {
            if error.is::<http_body_util::LengthLimitError>() {
                Error::Limit
            } else {
                Error::Closed
            }
        })?
        .to_bytes();
    if body.is_empty() && cmd.action.is_some() {
        return Ok(vec![]);
    }
    // RouterOS writes can return a record with more properties than requested.
    // Only retain the same small set as the list command.
    parse(cmd.section, &body)
}
