use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use eoka_protocol::{
    NetworkBody, NetworkBodySummary, NetworkEntryDetail, NetworkLogEntry, NetworkRequestDetail,
    NetworkResponseDetail, NetworkStatus,
};
use serde::Deserialize;
use serde_json::{Map, Number, Value};

use super::har::header_value;
use super::url_matches;

const DEFAULT_BODY_LIMIT: usize = 10 * 1024 * 1024;
const DEFAULT_BODY_POOL_LIMIT: usize = 512 * 1024 * 1024;
const DEFAULT_ENTRY_LIMIT: usize = 10_000;
pub(super) const DEFAULT_TOTAL_BUFFER_SIZE: usize = 128 * 1024 * 1024;

#[derive(Clone)]
pub struct NetworkConfig {
    pub patterns: Vec<String>,
    pub capture_bodies: bool,
    pub max_body_bytes: usize,
    pub body_pool_bytes: usize,
    pub entry_limit: usize,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            patterns: vec!["http://*".to_string(), "https://*".to_string()],
            capture_bodies: true,
            max_body_bytes: DEFAULT_BODY_LIMIT,
            body_pool_bytes: DEFAULT_BODY_POOL_LIMIT,
            entry_limit: DEFAULT_ENTRY_LIMIT,
        }
    }
}

#[derive(Clone, Default)]
pub struct BodyCapture {
    pub bytes: Arc<Vec<u8>>,
    pub base64_encoded: bool,
    pub mime_type: Option<String>,
    pub omitted: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ResponseBody {
    body: Option<String>,
    #[serde(default)]
    base64_encoded: bool,
}

impl BodyCapture {
    pub(super) fn omitted(reason: impl Into<String>) -> Self {
        Self {
            omitted: Some(reason.into()),
            ..Self::default()
        }
    }

    pub(super) fn len(&self) -> usize {
        self.bytes.len()
    }

    pub(super) fn text(data: &str, limit: usize, enabled: bool) -> Self {
        match (enabled, data.len() > limit) {
            (false, _) => Self::omitted("disabled"),
            (true, true) => Self::omitted("too large"),
            (true, false) => Self {
                bytes: Arc::new(data.as_bytes().to_vec()),
                ..Self::default()
            },
        }
    }

    fn binary(bytes: Vec<u8>, limit: usize) -> Self {
        if bytes.len() > limit {
            return Self::omitted("too large");
        }
        Self {
            bytes: Arc::new(bytes),
            base64_encoded: true,
            ..Self::default()
        }
    }

    pub(super) fn decode(response: ResponseBody, limit: usize) -> Self {
        let Some(text) = response.body else {
            return Self::omitted("empty");
        };
        let bytes = if response.base64_encoded {
            match base64::engine::general_purpose::STANDARD.decode(text) {
                Ok(bytes) => bytes,
                Err(error) => return Self::omitted(format!("decode failed: {error}")),
            }
        } else {
            text.into_bytes()
        };
        if bytes.len() > limit {
            return Self::omitted("too large");
        }
        Self {
            bytes: Arc::new(bytes),
            base64_encoded: response.base64_encoded,
            ..Self::default()
        }
    }

    pub(super) fn to_text(&self) -> Option<String> {
        if self.omitted.is_some() {
            return None;
        }
        if self.base64_encoded {
            return Some(base64::engine::general_purpose::STANDARD.encode(self.bytes.as_slice()));
        }
        String::from_utf8(self.bytes.to_vec()).ok()
    }

    fn summary(&self) -> NetworkBodySummary {
        NetworkBodySummary {
            bytes: self.len(),
            base64: self.base64_encoded,
            omitted: self.omitted.clone(),
        }
    }

    fn full(&self) -> NetworkBody {
        NetworkBody {
            bytes: self.len(),
            base64: self.base64_encoded,
            text: self.to_text(),
            omitted: self.omitted.clone(),
            mime_type: self.mime_type.clone(),
            truncated: None,
        }
    }
}

#[derive(Clone, Default)]
pub struct NetworkEntry {
    pub id: u64,
    pub session_id: String,
    pub target_id: String,
    pub request_id: String,
    pub hop: u32,
    pub url: String,
    pub method: String,
    pub resource_type: Option<String>,
    pub started_at: f64,
    pub wall_time: Option<f64>,
    pub request_headers: Map<String, Value>,
    pub request_post_data: Option<BodyCapture>,
    pub status: Option<u16>,
    pub status_text: Option<String>,
    pub protocol: Option<String>,
    pub mime_type: Option<String>,
    pub response_headers: Map<String, Value>,
    pub response_headers_text: Option<String>,
    pub request_headers_text: Option<String>,
    pub remote_ip: Option<String>,
    pub remote_port: Option<u64>,
    pub encoded_data_length: Option<f64>,
    pub received_bytes: usize,
    pub response_timing: Option<BTreeMap<String, Number>>,
    pub redirect_url: Option<String>,
    pub response_body: Option<BodyCapture>,
    pub finished_at: Option<f64>,
    pub failed_at: Option<f64>,
    pub failure_text: Option<String>,
    pub canceled: bool,
    pub complete: bool,
}

impl NetworkEntry {
    pub(super) fn duration_ms(&self) -> f64 {
        let end = self
            .finished_at
            .or(self.failed_at)
            .unwrap_or(self.started_at);
        ((end - self.started_at) * 1000.0).max(0.0)
    }

    pub(super) fn bodies(&self) -> impl Iterator<Item = &BodyCapture> {
        self.request_post_data
            .iter()
            .chain(self.response_body.as_ref())
    }

    pub(super) fn body_bytes(&self) -> usize {
        self.bodies().map(BodyCapture::len).sum()
    }

    pub(super) fn matches(
        &self,
        pattern: Option<&str>,
        method: Option<&str>,
        status: Option<u16>,
    ) -> bool {
        method.is_none_or(|method| self.method.eq_ignore_ascii_case(method))
            && status.is_none_or(|status| self.status == Some(status))
            && pattern.is_none_or(|pattern| {
                url_matches(pattern, &self.url)
                    && (pattern.contains(['*', '/'])
                        || url::Url::parse(&self.url)
                            .is_ok_and(|url| url.host_str() == Some(pattern)))
            })
    }

    pub(super) fn log_entry(&self) -> NetworkLogEntry {
        NetworkLogEntry {
            id: self.id,
            url: self.url.clone(),
            method: self.method.clone(),
            status: self.status,
            resource_type: self.resource_type.clone(),
            duration_ms: self.duration_ms(),
            request_body: self.request_post_data.as_ref().map(BodyCapture::summary),
            response_body: self.response_body.as_ref().map(BodyCapture::summary),
            complete: self.complete,
            failed: self.failure_text.clone(),
        }
    }

    pub(super) fn full_detail(&self) -> NetworkEntryDetail<NetworkBody> {
        self.detail(BodyCapture::full)
    }

    pub(super) fn metadata_detail(&self) -> NetworkEntryDetail<NetworkBodySummary> {
        self.detail(BodyCapture::summary)
    }

    fn detail<B>(&self, body: fn(&BodyCapture) -> B) -> NetworkEntryDetail<B> {
        NetworkEntryDetail {
            id: self.id,
            session_id: self.session_id.clone(),
            target_id: self.target_id.clone(),
            request_id: self.request_id.clone(),
            hop: self.hop,
            url: self.url.clone(),
            method: self.method.clone(),
            resource_type: self.resource_type.clone(),
            started_at: self.wall_time,
            duration_ms: self.duration_ms(),
            request: NetworkRequestDetail {
                headers: header_map(&self.request_headers),
                headers_text: self.request_headers_text.clone(),
                post_data: self.request_post_data.as_ref().map(body),
            },
            response: NetworkResponseDetail {
                status: self.status,
                status_text: self.status_text.clone(),
                protocol: self.protocol.clone(),
                mime_type: self.mime_type.clone(),
                headers: header_map(&self.response_headers),
                headers_text: self.response_headers_text.clone(),
                remote_ip: self.remote_ip.clone(),
                remote_port: self.remote_port,
                encoded_data_length: self.encoded_data_length,
                timing: self.response_timing.clone(),
                redirect_url: self.redirect_url.clone(),
                body: self.response_body.as_ref().map(body),
            },
            failure: self.failure_text.clone(),
            canceled: self.canceled,
            complete: self.complete,
        }
    }

    pub(super) fn full_detail_with_body_limit(
        &self,
        max_body: Option<usize>,
    ) -> NetworkEntryDetail<NetworkBody> {
        let mut detail = self.full_detail();
        if let Some(max_body) = max_body {
            for body in [&mut detail.request.post_data, &mut detail.response.body]
                .into_iter()
                .flatten()
            {
                if let Some(text) = body.text.as_mut().filter(|text| text.len() > max_body) {
                    *text = text.chars().take(max_body).collect();
                    body.truncated = Some(true);
                }
            }
        }
        detail
    }
}

fn header_map(headers: &Map<String, Value>) -> BTreeMap<String, String> {
    headers
        .iter()
        .map(|(name, value)| (name.clone(), header_text(value)))
        .collect()
}

pub(super) fn header_text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Request {
    #[serde(default)]
    url: String,
    method: Option<String>,
    #[serde(default)]
    headers: Map<String, Value>,
    post_data: Option<String>,
    post_data_entries: Option<Vec<PostDataEntry>>,
    #[serde(default)]
    has_post_data: bool,
}

#[derive(Deserialize, Default)]
struct PostDataEntry {
    bytes: Option<String>,
}

impl Request {
    fn binary_body(&self) -> Option<Vec<u8>> {
        let mut body = Vec::new();
        for entry in self.post_data_entries.as_deref()? {
            base64::engine::general_purpose::STANDARD
                .decode_vec(entry.bytes.as_deref()?, &mut body)
                .ok()?;
        }
        std::str::from_utf8(&body).is_err().then_some(body)
    }

    fn captured_body(&self, limit: usize, enabled: bool) -> Option<BodyCapture> {
        match &self.post_data {
            Some(data) => Some(self.binary_body().filter(|_| enabled).map_or_else(
                || BodyCapture::text(data, limit, enabled),
                |bytes| BodyCapture::binary(bytes, limit),
            )),
            None if self.has_post_data && self.post_data_entries.is_none() => {
                Some(BodyCapture::omitted(if enabled {
                    "too large, or sent from a Blob or file"
                } else {
                    "disabled"
                }))
            }
            None => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestWillBeSent {
    request_id: String,
    #[serde(default)]
    request: Request,
    #[serde(rename = "type")]
    resource_type: Option<String>,
    timestamp: Option<f64>,
    wall_time: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Response {
    status: Option<u16>,
    status_text: Option<String>,
    protocol: Option<String>,
    mime_type: Option<String>,
    #[serde(default)]
    headers: Map<String, Value>,
    #[serde(rename = "remoteIPAddress")]
    remote_ip: Option<String>,
    remote_port: Option<u64>,
    timing: Option<Map<String, Value>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResponseReceived {
    request_id: String,
    #[serde(default)]
    response: Response,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExtraInfo {
    request_id: String,
    #[serde(default)]
    headers: Map<String, Value>,
    headers_text: Option<String>,
    status_code: Option<u16>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DataReceived {
    request_id: String,
    data_length: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoadingFinished {
    request_id: String,
    timestamp: Option<f64>,
    encoded_data_length: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoadingFailed {
    request_id: String,
    timestamp: Option<f64>,
    error_text: Option<String>,
    #[serde(default)]
    canceled: bool,
}

fn event<'a, T: Deserialize<'a>>(params: &'a Value) -> Option<T> {
    T::deserialize(params).ok()
}

pub(super) enum Applied {
    Ignored,
    Changed,
    FetchBody {
        entry_id: u64,
        request_id: String,
        max_body_bytes: usize,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Setup {
    settings: u64,
    changes: u64,
}

#[derive(Default)]
pub struct NetworkStore {
    pub(super) active: bool,
    pub(super) disconnected: bool,
    pub(super) session_id: Option<String>,
    pub(super) target_id: Option<String>,
    pub(super) recorded: HashMap<String, String>,
    pub(super) configured: HashMap<String, u64>,
    pub(super) unanswered: HashMap<String, Setup>,
    pub(super) settings: u64,
    pub(super) config: NetworkConfig,
    pub(super) entries: BTreeMap<u64, NetworkEntry>,
    pub(super) in_flight: HashMap<(String, String), u64>,
    pub(super) next_id: u64,
    pub(super) body_bytes: usize,
    pub(super) body_pending: usize,
    pub(super) body_failed: usize,
    pub(super) lagged_events: u64,
    pub(super) dropped_events: u64,
    pub(super) started_at: Option<u64>,
}

impl NetworkStore {
    pub(super) fn start(&mut self, session_id: String, target_id: String, config: NetworkConfig) {
        self.active = true;
        self.config = config;
        self.started_at.get_or_insert_with(now_secs);
        self.follow(session_id, target_id);
    }

    pub(super) fn follow(&mut self, session_id: String, target_id: String) {
        if self.active {
            self.recorded.insert(session_id.clone(), target_id.clone());
            self.session_id = Some(session_id);
            self.target_id = Some(target_id);
        }
    }

    pub(super) fn change_settings(&mut self) {
        self.settings += 1;
        self.configured.clear();
    }

    pub(super) fn begin_setup(
        &mut self,
        session_id: &str,
        target_id: String,
        changes: u64,
    ) -> Option<(Setup, NetworkConfig)> {
        let setup = Setup {
            settings: self.settings,
            changes,
        };
        if !self.active
            || self.configured.get(session_id) == Some(&changes)
            || self.unanswered.get(session_id) == Some(&setup)
        {
            return None;
        }
        self.configured.remove(session_id);
        self.recorded.insert(session_id.to_owned(), target_id);
        Some((setup, self.config.clone()))
    }

    pub(super) fn finish_setup(&mut self, session_id: String, setup: Setup, accepted: bool) {
        if self.unanswered.get(&session_id) == Some(&setup) {
            self.unanswered.remove(&session_id);
        }
        if accepted && self.settings == setup.settings {
            self.configured.insert(session_id, setup.changes);
        }
    }

    pub(super) fn stop(&mut self) {
        self.active = false;
        self.recorded.clear();
        self.change_settings();
        self.session_id = None;
        self.target_id = None;
    }

    pub(super) fn clear(&mut self) {
        *self = Self {
            active: self.active,
            disconnected: self.disconnected,
            session_id: self.session_id.take(),
            target_id: self.target_id.take(),
            recorded: std::mem::take(&mut self.recorded),
            configured: std::mem::take(&mut self.configured),
            unanswered: std::mem::take(&mut self.unanswered),
            settings: self.settings,
            config: self.config.clone(),
            started_at: self.started_at,
            ..Self::default()
        };
    }

    pub(super) fn push_entry(&mut self, mut entry: NetworkEntry) {
        self.next_id += 1;
        entry.id = self.next_id;
        self.in_flight.insert(
            (entry.session_id.clone(), entry.request_id.clone()),
            entry.id,
        );
        self.body_bytes += entry.body_bytes();
        self.entries.insert(entry.id, entry);
        while self.entries.len() > self.config.entry_limit {
            let Some((_, entry)) = self.entries.pop_first() else {
                break;
            };
            self.body_bytes = self.body_bytes.saturating_sub(entry.body_bytes());
            self.in_flight.remove(&(entry.session_id, entry.request_id));
        }
        self.enforce_body_limit();
    }

    fn in_flight_id(&self, session_id: &str, request_id: &str) -> Option<u64> {
        self.in_flight
            .get(&(session_id.to_owned(), request_id.to_owned()))
            .copied()
    }

    fn in_flight_mut(&mut self, session_id: &str, request_id: &str) -> Option<&mut NetworkEntry> {
        let id = self.in_flight_id(session_id, request_id)?;
        self.entries.get_mut(&id)
    }

    pub(super) fn latest_id(&self, session_id: &str, request_id: &str) -> Option<u64> {
        self.in_flight_id(session_id, request_id).or_else(|| {
            self.entries
                .values()
                .rev()
                .find(|entry| entry.session_id == session_id && entry.request_id == request_id)
                .map(|entry| entry.id)
        })
    }

    fn latest_mut(&mut self, session_id: &str, request_id: &str) -> Option<&mut NetworkEntry> {
        let id = self.latest_id(session_id, request_id)?;
        self.entries.get_mut(&id)
    }

    fn finish(&mut self, session_id: &str, request_id: &str) -> Option<&mut NetworkEntry> {
        let id = self
            .in_flight
            .remove(&(session_id.to_owned(), request_id.to_owned()))?;
        let entry = self.entries.get_mut(&id)?;
        entry.complete = true;
        Some(entry)
    }

    pub(super) fn store_body(&mut self, entry_id: u64, mut body: BodyCapture) {
        self.body_pending = self.body_pending.saturating_sub(1);
        if body.omitted.is_some() {
            self.body_failed += 1;
        }
        if let Some(entry) = self.entries.get_mut(&entry_id) {
            body.mime_type = body.mime_type.or_else(|| entry.mime_type.clone());
            self.body_bytes += body.len();
            entry.response_body = Some(body);
            self.enforce_body_limit();
        }
    }

    fn enforce_body_limit(&mut self) {
        for entry in self.entries.values_mut() {
            if self.body_bytes <= self.config.body_pool_bytes {
                return;
            }
            for body in [&mut entry.request_post_data, &mut entry.response_body]
                .into_iter()
                .flatten()
                .filter(|body| body.len() > 0)
            {
                self.body_bytes = self.body_bytes.saturating_sub(body.len());
                *body = BodyCapture::omitted("evicted");
                if self.body_bytes <= self.config.body_pool_bytes {
                    return;
                }
            }
        }
    }

    pub(super) fn apply(&mut self, session_id: &str, method: &str, params: &Value) -> Applied {
        let applied = match method {
            "Network.requestWillBeSent" => event(params).map(|e| self.sent(session_id, e)),
            "Network.requestWillBeSentExtraInfo" => event(params).map(|e: ExtraInfo| {
                let entry = self.latest_mut(session_id, &e.request_id)?;
                entry.request_headers = e.headers;
                entry.request_headers_text = e.headers_text;
                Some(Applied::Changed)
            }),
            "Network.responseReceived" => event(params).map(|e: ResponseReceived| {
                let entry = self.in_flight_mut(session_id, &e.request_id)?;
                let response = e.response;
                entry.redirect_url = header_value(&response.headers, "location").map(str::to_owned);
                entry.status = response.status;
                entry.status_text = response.status_text;
                entry.protocol = response.protocol;
                entry.mime_type = response.mime_type;
                entry.response_headers = response.headers;
                entry.remote_ip = response.remote_ip;
                entry.remote_port = response.remote_port;
                entry.response_timing = response.timing.map(|timing| {
                    timing
                        .into_iter()
                        .filter_map(|(name, value)| match value {
                            Value::Number(number) => Some((name, number)),
                            _ => None,
                        })
                        .collect()
                });
                Some(Applied::Changed)
            }),
            "Network.responseReceivedExtraInfo" => event(params).map(|e: ExtraInfo| {
                let entry = self.latest_mut(session_id, &e.request_id)?;
                entry.status = entry.status.or(e.status_code);
                if let Some(redirect) = header_value(&e.headers, "location") {
                    entry.redirect_url = Some(redirect.to_owned());
                }
                entry.response_headers = e.headers;
                entry.response_headers_text = e.headers_text;
                Some(Applied::Changed)
            }),
            "Network.dataReceived" => event(params).map(|e: DataReceived| {
                let entry = self.in_flight_mut(session_id, &e.request_id)?;
                entry.received_bytes = entry.received_bytes.saturating_add(e.data_length);
                None
            }),
            "Network.loadingFinished" => event(params).map(|e: LoadingFinished| {
                let entry = self.finish(session_id, &e.request_id)?;
                entry.finished_at = e.timestamp;
                entry.encoded_data_length = e.encoded_data_length;
                let (entry_id, received_bytes) = (entry.id, entry.received_bytes);
                if !self.config.capture_bodies {
                    return Some(Applied::Changed);
                }
                self.body_pending += 1;
                if received_bytes > self.config.max_body_bytes {
                    self.store_body(entry_id, BodyCapture::omitted("too large"));
                    return Some(Applied::Changed);
                }
                Some(Applied::FetchBody {
                    entry_id,
                    request_id: e.request_id,
                    max_body_bytes: self.config.max_body_bytes,
                })
            }),
            "Network.loadingFailed" => event(params).map(|e: LoadingFailed| {
                let entry = self.finish(session_id, &e.request_id)?;
                entry.failed_at = e.timestamp;
                entry.failure_text = e.error_text;
                entry.canceled = e.canceled;
                Some(Applied::Changed)
            }),
            _ => None,
        };
        applied.flatten().unwrap_or(Applied::Ignored)
    }

    fn sent(&mut self, session_id: &str, event: RequestWillBeSent) -> Option<Applied> {
        let target_id = self
            .recorded
            .get(session_id)
            .filter(|_| self.active)?
            .clone();
        let request = event.request;
        if !self
            .config
            .patterns
            .iter()
            .any(|pattern| url_matches(pattern, &request.url))
        {
            return None;
        }
        if let Some(previous) = self.in_flight_mut(session_id, &event.request_id) {
            previous.complete = true;
            previous.finished_at = event.timestamp;
        }
        let hop = self
            .entries
            .values()
            .filter(|entry| entry.session_id == session_id && entry.request_id == event.request_id)
            .count();
        let (limit, capture) = (self.config.max_body_bytes, self.config.capture_bodies);
        let request_post_data = request.captured_body(limit, capture);
        self.push_entry(NetworkEntry {
            session_id: session_id.to_owned(),
            target_id,
            request_id: event.request_id,
            hop: u32::try_from(hop).unwrap_or(u32::MAX),
            url: request.url,
            method: request.method.unwrap_or_else(|| "GET".to_owned()),
            resource_type: event.resource_type,
            started_at: event.timestamp.unwrap_or_default(),
            wall_time: event.wall_time,
            request_headers: request.headers,
            request_post_data,
            ..NetworkEntry::default()
        });
        Some(Applied::Changed)
    }

    pub(super) fn status(&self) -> NetworkStatus {
        NetworkStatus {
            active: self.active,
            session_id: self.session_id.clone(),
            target_id: self.target_id.clone(),
            patterns: self.config.patterns.clone(),
            entry_count: self.entries.len(),
            in_flight: self.in_flight.len(),
            captured_body_bytes: self.body_bytes,
            body_pending: self.body_pending,
            body_failed: self.body_failed,
            body_limit_bytes: self.config.body_pool_bytes,
            per_body_limit_bytes: self.config.max_body_bytes,
            lagged_events: self.lagged_events,
            dropped_events: self.dropped_events,
            started_at: self.started_at,
            last_id: self.next_id,
            next_since: self.next_id,
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}
