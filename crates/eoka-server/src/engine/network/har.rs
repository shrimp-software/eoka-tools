use std::path::Path;

use serde::{Serialize, Serializer};
use serde_json::{json, Map, Number, Value};

use super::model::{header_text, BodyCapture};
use super::NetworkEntry;

#[derive(Serialize)]
struct HarFile<'a> {
    log: Document<'a, &'static str>,
}

#[derive(Serialize)]
struct Document<'a, V> {
    creator: Creator,
    entries: Entries<'a>,
    version: V,
}

#[derive(Serialize)]
struct Creator {
    name: &'static str,
    version: &'static str,
}

impl Creator {
    fn eoka() -> Self {
        Self {
            name: "eoka",
            version: crate::engine::host_version(),
        }
    }
}

struct Entries<'a> {
    recorded: &'a [NetworkEntry],
    render: fn(&NetworkEntry) -> Option<Value>,
}

impl Serialize for Entries<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.recorded.iter().filter_map(self.render))
    }
}

pub(super) fn har_export(recorded: &[NetworkEntry]) -> impl Serialize + '_ {
    HarFile {
        log: Document {
            creator: Creator::eoka(),
            entries: Entries {
                recorded,
                render: |entry| entry.complete.then(|| har_entry(entry)),
            },
            version: "1.2",
        },
    }
}

pub(super) fn json_export(recorded: &[NetworkEntry]) -> impl Serialize + '_ {
    Document {
        creator: Creator::eoka(),
        entries: Entries {
            recorded,
            render: |entry| Some(json!(entry.full_detail())),
        },
        version: 1,
    }
}

pub(super) fn har_entry(entry: &NetworkEntry) -> Value {
    json!({
        "startedDateTime": har_time(entry),
        "time": entry.duration_ms(),
        "request": {
            "method": entry.method,
            "url": entry.url,
            "httpVersion": "HTTP/1.1",
            "cookies": request_cookies(entry),
            "headers": har_headers(&entry.request_headers),
            "queryString": har_query(&entry.url),
            "headersSize": header_size(entry.request_headers_text.as_deref()),
            "bodySize": request_body_size(entry),
            "postData": har_post_data(entry),
        },
        "response": {
            "status": entry.status.unwrap_or(0),
            "statusText": entry.status_text.clone().unwrap_or_default(),
            "httpVersion": entry.protocol.clone().unwrap_or_else(|| "HTTP/1.1".to_string()),
            "cookies": response_cookies(entry),
            "headers": har_headers(&entry.response_headers),
            "content": har_content(entry),
            "redirectURL": entry.redirect_url.clone().unwrap_or_default(),
            "headersSize": header_size(entry.response_headers_text.as_deref()),
            "bodySize": response_body_size(entry),
        },
        "cache": {},
        "timings": har_timings(entry),
        "serverIPAddress": entry.remote_ip,
        "_eoka": {
            "id": entry.id,
            "session_id": entry.session_id,
            "target_id": entry.target_id,
            "request_id": entry.request_id,
            "hop": entry.hop,
            "resource_type": entry.resource_type,
            "failure": entry.failure_text,
            "request_body_omitted": entry.request_post_data.as_ref().and_then(|body| body.omitted.clone()),
            "response_body_omitted": entry.response_body.as_ref().and_then(|body| body.omitted.clone()),
        }
    })
}

fn har_headers(headers: &Map<String, Value>) -> Vec<Value> {
    headers
        .iter()
        .map(|(name, value)| {
            json!({
                "name": name,
                "value": header_text(value),
            })
        })
        .collect()
}

fn request_cookies(entry: &NetworkEntry) -> Vec<Value> {
    header_value(&entry.request_headers, "cookie")
        .map_or_else(Default::default, parse_cookie_header)
}

fn response_cookies(entry: &NetworkEntry) -> Vec<Value> {
    let Some(header) = header_value(&entry.response_headers, "set-cookie") else {
        return Vec::new();
    };
    header
        .split(',')
        .filter_map(|cookie| cookie.split(';').next())
        .filter_map(cookie_pair)
        .collect()
}

fn parse_cookie_header(header: &str) -> Vec<Value> {
    header.split(';').filter_map(cookie_pair).collect()
}

fn cookie_pair(raw: &str) -> Option<Value> {
    let (name, value) = raw.trim().split_once('=')?;
    Some(json!({ "name": name.trim(), "value": value.trim() }))
}

fn header_size(text: Option<&str>) -> i64 {
    text.map_or(-1, |text| text.len() as i64)
}

fn request_body_size(entry: &NetworkEntry) -> i64 {
    entry
        .request_post_data
        .as_ref()
        .map_or(0, |body| body.len() as i64)
}

fn response_body_size(entry: &NetworkEntry) -> i64 {
    entry
        .encoded_data_length
        .map(|length| length.round() as i64)
        .or_else(|| entry.response_body.as_ref().map(|body| body.len() as i64))
        .unwrap_or(-1)
}

fn har_timings(entry: &NetworkEntry) -> Value {
    let Some(timing) = &entry.response_timing else {
        return json!({
            "send": 0,
            "wait": entry.duration_ms(),
            "receive": 0,
        });
    };
    let span = |start: &str, end: &str| {
        let at = |name| timing.get(name).and_then(Number::as_f64).unwrap_or(-1.0);
        let (start, end) = (at(start), at(end));
        (start >= 0.0 && end >= start).then_some(end - start)
    };
    json!({
        "blocked": -1,
        "dns": span("dnsStart", "dnsEnd").unwrap_or(-1.0),
        "connect": span("connectStart", "connectEnd").unwrap_or(-1.0),
        "ssl": span("sslStart", "sslEnd").unwrap_or(-1.0),
        "send": span("sendStart", "sendEnd").unwrap_or(0.0),
        "wait": span("sendEnd", "receiveHeadersEnd").unwrap_or_else(|| entry.duration_ms()),
        "receive": 0,
    })
}

fn har_query(url: &str) -> Vec<Value> {
    url::Url::parse(url)
        .ok()
        .map_or_else(Default::default, |url| {
            url.query_pairs()
                .map(|(name, value)| json!({ "name": name, "value": value }))
                .collect()
        })
}

fn har_post_data(entry: &NetworkEntry) -> Value {
    let Some(body) = entry.request_post_data.as_ref() else {
        return Value::Null;
    };
    let Some(text) = body.to_text() else {
        return Value::Null;
    };
    let mut posted = json!({
        "mimeType": header_value(&entry.request_headers, "content-type")
            .unwrap_or("application/octet-stream"),
        "text": text,
    });
    if body.base64_encoded {
        posted["encoding"] = "base64".into();
    }
    posted
}

fn har_content(entry: &NetworkEntry) -> Value {
    let body = entry.response_body.as_ref();
    let mime_type = entry
        .mime_type
        .as_deref()
        .or_else(|| body.and_then(|body| body.mime_type.as_deref()))
        .unwrap_or("application/octet-stream");
    let text = body.and_then(BodyCapture::to_text).unwrap_or_default();
    let encoding = body
        .filter(|body| body.base64_encoded)
        .map(|_| "base64".to_string());
    json!({
        "size": body.map_or(0, |body| body.len() as i64),
        "mimeType": mime_type,
        "text": text,
        "encoding": encoding,
    })
}

fn har_time(entry: &NetworkEntry) -> String {
    let secs = entry.wall_time.unwrap_or_default();
    let millis = (secs * 1000.0).round() as i64;
    let whole = millis.div_euclid(1000);
    let ms = millis.rem_euclid(1000);
    let date = time::OffsetDateTime::from_unix_timestamp(whole)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
        .format(time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]"
        ))
        .unwrap_or_default();
    format!("{date}.{ms:03}Z")
}

pub(super) fn atomic_write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::saved_state::stream_private_atomic(path, |file| {
        serde_json::to_writer_pretty(file, value).map_err(std::io::Error::from)
    })
    .map_err(|e| e.to_string())
}

pub(super) fn header_value<'a>(
    headers: &'a Map<String, Value>,
    lowercase_name: &str,
) -> Option<&'a str> {
    headers
        .get(lowercase_name)
        .or_else(|| {
            headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(lowercase_name))
                .map(|(_, value)| value)
        })
        .and_then(Value::as_str)
}
