use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eoka::cdp::{CdpEvent, Session as CdpSession, Transport};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{
    FetchArgs, NetworkCleared, NetworkCompactEntry, NetworkExport, NetworkLog, NetworkLogFilters,
    NetworkLogRow, NetworkMatch, NetworkMeta, NetworkRecording, NetworkReplayArgs, NetworkShow,
    NetworkShowEntry, NetworkStatus,
};
use serde_json::{json, Map, Value};
use tokio::sync::{broadcast, Mutex, Notify, Semaphore};

use crate::tabs::Tab;

mod har;
mod model;

use har::{atomic_write_json, har_export, json_export};
pub use model::NetworkConfig;
use model::{
    Applied, BodyCapture, NetworkEntry, NetworkStore, ResponseBody, DEFAULT_TOTAL_BUFFER_SIZE,
};

const NO_UPLOADS: usize = 1;
const STOP_LIMIT: Duration = Duration::from_millis(250);
const LAST_BODIES_LIMIT: Duration = Duration::from_secs(30);
const OTHER_TAB_PATIENCE: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub struct NetworkRecorder {
    namespace: String,
    store: Arc<Mutex<NetworkStore>>,
    notify: Arc<Notify>,
}

impl NetworkRecorder {
    pub fn spawn(namespace: impl Into<String>, transport: Arc<Transport>) -> Self {
        let recorder = Self {
            namespace: namespace.into(),
            store: Arc::default(),
            notify: Arc::default(),
        };
        tokio::spawn(recorder.clone().follow(transport.subscribe(), transport));
        recorder
    }

    async fn follow(
        self,
        mut events: broadcast::Receiver<Arc<CdpEvent>>,
        transport: Arc<Transport>,
    ) {
        let permits = Arc::new(Semaphore::new(8));
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    self.store.lock().await.lagged_events += skipped;
                    continue;
                }
                Err(broadcast::error::RecvError::Closed) => {
                    self.store.lock().await.disconnected = true;
                    self.notify.notify_waiters();
                    return;
                }
            };
            let CdpEvent {
                method,
                params,
                session_id,
                ..
            } = &*event;
            let Some(session_id) = session_id
                .as_ref()
                .map(eoka::SessionId::as_str)
                .filter(|_| method.starts_with("Network."))
            else {
                continue;
            };
            let applied = self.store.lock().await.apply(session_id, method, params);
            if matches!(applied, Applied::Ignored) {
                continue;
            }
            self.notify.notify_waiters();
            if let Applied::FetchBody {
                entry_id,
                request_id,
                max_body_bytes,
            } = applied
            {
                let recorder = self.clone();
                let (transport, permits) = (transport.clone(), permits.clone());
                let session_id = session_id.to_owned();
                tokio::spawn(async move {
                    let _permit = permits.acquire_owned().await;
                    let body = match transport
                        .send_to_session::<_, ResponseBody>(
                            &eoka::SessionId::from(session_id.as_str()),
                            "Network.getResponseBody",
                            &json!({ "requestId": request_id }),
                        )
                        .await
                    {
                        Ok(response) => BodyCapture::decode(response, max_body_bytes),
                        Err(error) => BodyCapture::omitted(format!("body unavailable: {error}")),
                    };
                    recorder.store.lock().await.store_body(entry_id, body);
                    recorder.notify.notify_waiters();
                });
            }
        }
    }

    async fn update(&self, apply: impl FnOnce(&mut NetworkStore)) -> NetworkRecording {
        let mut store = self.store.lock().await;
        apply(&mut store);
        self.notify.notify_waiters();
        self.recording(&store)
    }

    pub async fn start(
        &self,
        tab: &Tab,
        config: NetworkConfig,
    ) -> Result<NetworkRecording, String> {
        let (session_id, target_id) = ids(tab.page.session());
        self.store.lock().await.change_settings();
        let changes = tab.network_changes();
        enable(tab.page.session(), &config).await?;
        Ok(self
            .update(|store| {
                store.configured.insert(session_id.clone(), changes);
                store.start(session_id, target_id, config);
            })
            .await)
    }

    pub async fn follow_tab(&self, tab: &Tab) -> Result<(), String> {
        let (session_id, target_id) = ids(tab.page.session());
        let changes = tab.network_changes();
        let outdated = {
            let mut store = self.store.lock().await;
            if store.configured.get(&session_id) == Some(&changes) {
                None
            } else {
                store.configured.remove(&session_id);
                Some(store.config.clone())
            }
        };
        if let Some(config) = outdated {
            enable(tab.page.session(), &config).await?;
        }
        self.update(|store| {
            store.configured.insert(session_id.clone(), changes);
            store.follow(session_id, target_id);
        })
        .await;
        Ok(())
    }

    pub async fn follow_beside(&self, tabs: &[Arc<Tab>]) {
        futures_util::future::join_all(tabs.iter().map(|tab| self.follow_other_tab(tab))).await;
    }

    async fn follow_other_tab(&self, tab: &Tab) {
        let session = tab.page.session().clone();
        let (session_id, target_id) = ids(&session);
        let changes = tab.network_changes();
        let begun = self
            .store
            .lock()
            .await
            .begin_setup(&session_id, target_id, changes);
        let Some((setup, config)) = begun else {
            return;
        };
        let recorder = self.clone();
        let setup_session = session_id.clone();
        let mut answer = Box::pin(async move {
            let accepted = enable(&session, &config).await.is_ok();
            recorder
                .store
                .lock()
                .await
                .finish_setup(setup_session, setup, accepted);
        });
        if tokio::time::timeout(OTHER_TAB_PATIENCE, &mut answer)
            .await
            .is_err()
        {
            self.store.lock().await.unanswered.insert(session_id, setup);
            tokio::spawn(answer);
        }
    }

    pub async fn stop(&self, tabs: &[Arc<Tab>]) -> NetworkRecording {
        let (config, recorded) = {
            let store = self.store.lock().await;
            (store.config.clone(), store.recorded.clone())
        };
        let mut stopped = 0;
        let recording = self
            .update(|store| {
                store.stop();
                stopped = store.settings;
            })
            .await;
        if config.capture_bodies {
            let sessions = tabs
                .iter()
                .map(|tab| tab.page.session())
                .filter(|session| recorded.contains_key(session.session_id().as_str()));
            let sessions: Vec<CdpSession> = sessions.cloned().collect();
            let quiet = sessions
                .iter()
                .map(|session| configure(session, &config, NO_UPLOADS));
            let _ = tokio::time::timeout(STOP_LIMIT, futures_util::future::join_all(quiet)).await;
            tokio::spawn(self.clone().drop_kept_bodies(sessions, stopped));
        }
        recording
    }

    async fn drop_kept_bodies(self, sessions: Vec<CdpSession>, stopped: u64) {
        let deadline = Instant::now() + LAST_BODIES_LIMIT;
        loop {
            let changed = self.notify.notified();
            let store = self.store.lock().await;
            if store.settings != stopped {
                return;
            }
            let waiting = store.body_pending > 0 || !store.in_flight.is_empty();
            if !waiting || Instant::now() >= deadline {
                let config = NetworkConfig {
                    capture_bodies: false,
                    ..NetworkConfig::default()
                };
                let dropped = sessions
                    .iter()
                    .map(|session| configure(session, &config, NO_UPLOADS));
                let _ =
                    tokio::time::timeout(STOP_LIMIT, futures_util::future::join_all(dropped)).await;
                return;
            }
            drop(store);
            let _ = tokio::time::timeout_at(deadline.into(), changed).await;
        }
    }

    pub async fn clear(&self) -> NetworkCleared {
        let recording = self.update(NetworkStore::clear).await;
        NetworkCleared {
            cleared: true,
            meta: recording.meta,
        }
    }

    pub async fn status(&self) -> NetworkRecording {
        self.recording(&*self.store.lock().await)
    }

    pub async fn is_active(&self) -> bool {
        self.store.lock().await.active
    }

    pub async fn log(
        &self,
        limit: usize,
        pattern: Option<&str>,
        method: Option<&str>,
        status: Option<u16>,
        since: Option<u64>,
        compact: bool,
    ) -> NetworkLog {
        let store = self.store.lock().await;
        let mut rows: Vec<NetworkLogRow> = store
            .entries
            .range(since.map_or(0, |since| since.saturating_add(1))..)
            .map(|(_, entry)| entry)
            .filter(|entry| entry.matches(pattern, method, status))
            .rev()
            .take(limit)
            .map(|entry| {
                if compact {
                    NetworkLogRow::Compact(NetworkCompactEntry {
                        id: entry.id,
                        url: entry.url.clone(),
                        method: entry.method.clone(),
                        status: entry.status,
                        complete: entry.complete,
                    })
                } else {
                    NetworkLogRow::Full(entry.log_entry())
                }
            })
            .collect();
        rows.reverse();
        let next_since = rows
            .last()
            .map(|row| match row {
                NetworkLogRow::Full(entry) => entry.id,
                NetworkLogRow::Compact(entry) => entry.id,
            })
            .or(since)
            .unwrap_or(0);
        NetworkLog {
            meta: self.meta(&store, next_since),
            count: rows.len(),
            entries: rows,
            filters: NetworkLogFilters {
                limit,
                pattern: pattern.map(str::to_owned),
                method: method.map(str::to_owned),
                status,
                since,
                compact,
            },
        }
    }

    pub async fn show(
        &self,
        id: u64,
        include_body: bool,
        max_body: Option<usize>,
    ) -> Option<NetworkShow> {
        let store = self.store.lock().await;
        store.entries.get(&id).map(|entry| NetworkShow {
            meta: self.meta(&store, id),
            entry: if include_body {
                NetworkShowEntry::WithBody(entry.full_detail_with_body_limit(max_body))
            } else {
                NetworkShowEntry::Metadata(entry.metadata_detail())
            },
        })
    }

    pub async fn replay(&self, args: NetworkReplayArgs) -> Option<Result<FetchArgs, ServerError>> {
        let store = self.store.lock().await;
        store
            .entries
            .get(&args.id)
            .map(|entry| replay_args(entry, args))
    }

    pub async fn exchanges(&self) -> Vec<crate::api::Exchange> {
        self.settle(5000).await;
        let store = self.store.lock().await;
        let text = |body: &Option<model::BodyCapture>| {
            body.as_ref()
                .filter(|body| body.omitted.is_none())
                .and_then(|body| String::from_utf8(body.bytes.to_vec()).ok())
        };
        store
            .entries
            .values()
            .filter(|entry| entry.complete)
            .map(|entry| crate::api::Exchange {
                method: entry.method.clone(),
                url: entry.url.clone(),
                resource_type: entry.resource_type.clone(),
                request_headers: entry
                    .request_headers
                    .iter()
                    .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                    .collect(),
                request_body: text(&entry.request_post_data),
                status: entry.status,
                response_mime: entry.mime_type.clone(),
                response_body: text(&entry.response_body),
            })
            .collect()
    }

    pub async fn entry_id_for_network(
        &self,
        session_id: Option<&str>,
        request_id: Option<&str>,
        url: &str,
        method: &str,
    ) -> Option<u64> {
        let store = self.store.lock().await;
        if let (Some(session_id), Some(request_id)) = (session_id, request_id) {
            if let Some(id) = store.latest_id(session_id, request_id) {
                return Some(id);
            }
        }
        store
            .entries
            .values()
            .rev()
            .find(|entry| entry.url == url && entry.method.eq_ignore_ascii_case(method))
            .map(|entry| entry.id)
    }

    pub async fn export(
        &self,
        path: &Path,
        format: &str,
        settle_ms: Option<u64>,
    ) -> Result<NetworkExport, String> {
        self.settle(settle_ms.unwrap_or(5000)).await;
        let snapshot: Vec<NetworkEntry> =
            self.store.lock().await.entries.values().cloned().collect();
        match format {
            "har" => atomic_write_json(path, &har_export(&snapshot))?,
            "json" => atomic_write_json(path, &json_export(&snapshot))?,
            other => return Err(format!("Unknown network export format '{other}'")),
        }
        let in_flight = snapshot.iter().filter(|entry| !entry.complete).count();
        let store = self.store.lock().await;
        Ok(NetworkExport {
            meta: self.meta(&store, snapshot.last().map_or(0, |entry| entry.id)),
            path: path.to_string_lossy().into_owned(),
            format: format.to_owned(),
            entries: snapshot.len(),
            exported: snapshot.len() - in_flight,
            skipped_in_flight: in_flight,
            body_pending: store.body_pending,
            body_omitted: snapshot
                .iter()
                .flat_map(NetworkEntry::bodies)
                .filter(|body| body.omitted.is_some())
                .count(),
            warnings: Vec::new(),
        })
    }

    pub async fn high_water_id(&self) -> u64 {
        self.store.lock().await.next_id
    }

    pub async fn wait(
        &self,
        pattern: Option<&str>,
        method: Option<&str>,
        status: Option<u16>,
        since: Option<u64>,
        include_existing: bool,
        timeout_ms: u64,
    ) -> Option<NetworkMatch> {
        let floor = match (since, include_existing) {
            (Some(id), _) => id,
            (None, true) => 0,
            (None, false) => self.high_water_id().await,
        };
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let changed = self.notify.notified();
            {
                let store = self.store.lock().await;
                if let Some(entry) = store
                    .entries
                    .range(floor.saturating_add(1)..)
                    .map(|(_, entry)| entry)
                    .find(|entry| entry.matches(pattern, method, status))
                {
                    return Some(NetworkMatch {
                        meta: self.meta(&store, entry.id),
                        entry: entry.log_entry(),
                        matched: true,
                    });
                }
                if store.disconnected {
                    return None;
                }
            }
            tokio::time::timeout_at(deadline.into(), changed)
                .await
                .ok()?;
        }
    }

    pub async fn disconnected(&self) -> bool {
        self.store.lock().await.disconnected
    }

    pub async fn settle(&self, timeout_ms: u64) {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        while self.store.lock().await.body_pending > 0 && self.notified_before(deadline).await {}
    }

    async fn notified_before(&self, deadline: Instant) -> bool {
        tokio::time::timeout_at(deadline.into(), self.notify.notified())
            .await
            .is_ok()
    }

    fn recording(&self, store: &NetworkStore) -> NetworkRecording {
        NetworkRecording {
            meta: self.meta(store, store.next_id),
            status: store.status(),
        }
    }

    fn meta(&self, store: &NetworkStore, next_since: u64) -> NetworkMeta {
        NetworkMeta {
            namespace: self.namespace.clone(),
            active: store.active,
            entry_count: store.entries.len(),
            in_flight: store.in_flight.len(),
            last_id: store.next_id,
            next_since,
            body_pending: store.body_pending,
            body_failed: store.body_failed,
            warnings: Vec::new(),
            suggested_commands: super::blockers::Remedies::new(None).network_follow_ups(next_since),
        }
    }
}

fn ids(session: &CdpSession) -> (String, String) {
    (
        session.session_id().to_string(),
        session.target_id().to_string(),
    )
}

async fn enable(session: &CdpSession, config: &NetworkConfig) -> Result<(), String> {
    let uploads = if config.capture_bodies {
        config.max_body_bytes.max(NO_UPLOADS)
    } else {
        NO_UPLOADS
    };
    configure(session, config, uploads).await
}

async fn configure(
    session: &CdpSession,
    config: &NetworkConfig,
    max_upload_bytes: usize,
) -> Result<(), String> {
    let (total, resource) = if config.capture_bodies {
        (DEFAULT_TOTAL_BUFFER_SIZE, config.max_body_bytes)
    } else {
        (0, 0)
    };
    session
        .send::<_, Value>(
            "Network.enable",
            &json!({
                "maxTotalBufferSize": total,
                "maxResourceBufferSize": resource,
                "maxPostDataSize": max_upload_bytes,
            }),
        )
        .await
        .map(drop)
        .map_err(|error| error.to_string())
}

pub fn idle_status() -> NetworkStatus {
    NetworkStore::default().status()
}

#[expect(clippy::string_slice, reason = "indices come from find")]
pub fn url_matches(pattern: &str, url: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return url.contains(pattern);
    }

    let mut pos = 0;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        match url[pos..].find(part) {
            Some(found) => {
                if i == 0 && found != 0 {
                    return false;
                }
                pos += found + part.len();
            }
            None => return false,
        }
    }
    true
}

const BROWSER_HEADERS: &[&str] = &[
    "accept-encoding",
    "connection",
    "content-length",
    "cookie",
    "host",
    "origin",
    "referer",
    "user-agent",
];

fn replay_args(entry: &NetworkEntry, args: NetworkReplayArgs) -> Result<FetchArgs, ServerError> {
    let invalid =
        |message: &str| ServerError::coded(eoka_protocol::DetailCode::InvalidParams, message);
    let mut headers: Map<String, Value> = entry
        .request_headers
        .iter()
        .filter(|(name, _)| {
            let name = name.to_ascii_lowercase();
            !(BROWSER_HEADERS.contains(&name.as_str())
                || name.starts_with("sec-")
                || name.starts_with("proxy-")
                || name.starts_with(':'))
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    if let Some(overrides) = args.headers {
        let Value::Object(overrides) = overrides else {
            return Err(invalid("Headers must be an object of string values"));
        };
        for (name, value) in overrides {
            headers.retain(|existing, _| !existing.eq_ignore_ascii_case(&name));
            if value.as_str().is_some_and(|value| !value.is_empty()) {
                headers.insert(name, value);
            }
        }
    }
    let body = match (args.body, &entry.request_post_data) {
        (Some(body), _) => Some(body),
        (None, None) => None,
        (None, Some(capture)) if capture.base64_encoded || capture.omitted.is_some() => {
            return Err(invalid(
                "The recorded request body is binary or was not captured; pass body to replay it",
            ))
        }
        (None, Some(capture)) => Some(String::from_utf8_lossy(&capture.bytes).into_owned()),
    };
    Ok(FetchArgs {
        url: args.url.unwrap_or_else(|| entry.url.clone()),
        method: Some(args.method.unwrap_or_else(|| entry.method.clone())),
        headers: Some(Value::Object(headers)),
        body,
        redirect: None,
        body_only: args.body_only,
        max_body: args.max_body,
        from: None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn build_har(entries: &[NetworkEntry]) -> Value {
        serde_json::to_value(har_export(entries)).unwrap()
    }

    fn sample_entry() -> NetworkEntry {
        let mut request_headers = Map::new();
        request_headers.insert("Content-Type".into(), json!("application/json"));
        request_headers.insert("Accept".into(), json!("application/json"));

        let mut response_headers = Map::new();
        response_headers.insert("content-type".into(), json!("application/json"));
        response_headers.insert("x-trace".into(), json!("abc123"));

        NetworkEntry {
            id: 7,
            session_id: "session-1".into(),
            target_id: "target-1".into(),
            request_id: "request-1".into(),
            url: "https://example.com/api/data?x=1&y=two".into(),
            method: "POST".into(),
            resource_type: Some("Fetch".into()),
            started_at: 2.0,
            wall_time: Some(1_700_000_000.123),
            request_headers,
            request_post_data: Some(BodyCapture {
                bytes: Arc::new(br#"{"hello":"world"}"#.to_vec()),
                mime_type: Some("application/json".into()),
                ..BodyCapture::default()
            }),
            status: Some(201),
            status_text: Some("Created".into()),
            protocol: Some("h2".into()),
            mime_type: Some("application/json".into()),
            response_headers,
            remote_ip: Some("127.0.0.1".into()),
            remote_port: Some(443),
            encoded_data_length: Some(42.0),
            response_body: Some(BodyCapture {
                bytes: Arc::new(br#"{"ok":true}"#.to_vec()),
                mime_type: Some("application/json".into()),
                ..BodyCapture::default()
            }),
            finished_at: Some(2.25),
            complete: true,
            ..NetworkEntry::default()
        }
    }

    fn recorder_with_entries(entries: Vec<NetworkEntry>) -> NetworkRecorder {
        let mut store = NetworkStore::default();
        for entry in entries {
            store.push_entry(entry);
        }
        NetworkRecorder {
            namespace: "session:test".into(),
            store: Arc::new(Mutex::new(store)),
            notify: Arc::default(),
        }
    }

    #[test]
    fn glob_matching() {
        assert!(url_matches(
            "*/api/data*",
            "https://example.com/api/data?foo=1"
        ));
        assert!(url_matches(
            "*/biometrics/*",
            "https://api.facetec.com/biometrics/process-request"
        ));
        assert!(!url_matches("*/api/data*", "https://example.com/other"));
        assert!(url_matches("example.com", "https://example.com/foo"));
    }

    #[test]
    fn body_limit_omits_large_bodies() {
        let body = BodyCapture::text("abcdef", 3, true);

        assert_eq!(body.omitted.as_deref(), Some("too large"));
    }

    #[test]
    fn har_skips_incomplete_entries() {
        let mut entry = sample_entry();
        entry.complete = false;

        assert_eq!(
            build_har(&[entry])["log"]["entries"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn har_exports_request_response_and_eoka_metadata() {
        let har = build_har(&[sample_entry()]);
        let entry = &har["log"]["entries"][0];

        assert_eq!(entry["startedDateTime"], "2023-11-14T22:13:20.123Z");
        assert_eq!(entry["time"], 250.0);
        assert_eq!(entry["request"]["method"], "POST");
        assert_eq!(
            entry["request"]["url"],
            "https://example.com/api/data?x=1&y=two"
        );
        assert_eq!(entry["request"]["postData"]["mimeType"], "application/json");
        assert_eq!(entry["request"]["postData"]["text"], r#"{"hello":"world"}"#);
        assert_eq!(entry["response"]["status"], 201);
        assert_eq!(entry["response"]["statusText"], "Created");
        assert_eq!(entry["response"]["content"]["mimeType"], "application/json");
        assert_eq!(entry["response"]["content"]["text"], r#"{"ok":true}"#);
        assert_eq!(entry["serverIPAddress"], "127.0.0.1");
        assert_eq!(entry["_eoka"]["id"], 7);
        assert_eq!(entry["_eoka"]["resource_type"], "Fetch");
    }

    #[test]
    fn har_exports_query_string_pairs() {
        let har = build_har(&[sample_entry()]);
        let query = har["log"]["entries"][0]["request"]["queryString"]
            .as_array()
            .unwrap();

        assert_eq!(query[0], json!({ "name": "x", "value": "1" }));
        assert_eq!(query[1], json!({ "name": "y", "value": "two" }));
    }

    #[test]
    fn har_marks_binary_response_content_base64() {
        let mut entry = sample_entry();
        entry.response_body = Some(BodyCapture {
            bytes: Arc::new(vec![0, 159, 146, 150]),
            base64_encoded: true,
            mime_type: Some("application/octet-stream".into()),
            omitted: None,
        });

        let har = build_har(&[entry]);
        let content = &har["log"]["entries"][0]["response"]["content"];

        assert_eq!(content["encoding"], "base64");
        assert_eq!(content["text"], "AJ+Slg==");
        assert_eq!(content["size"], 4);
    }

    #[test]
    fn har_exports_cookie_redirect_timing_and_sizes() {
        let mut entry = sample_entry();
        entry
            .request_headers
            .insert("Cookie".into(), json!("sid=abc; theme=dark"));
        entry
            .response_headers
            .insert("Set-Cookie".into(), json!("next=one; Path=/"));
        entry.response_headers_text = Some("HTTP/1.1 302 Found\r\nLocation: /next\r\n\r\n".into());
        entry.request_headers_text = Some("POST /api HTTP/1.1\r\nCookie: sid=abc\r\n\r\n".into());
        entry.redirect_url = Some("/next".into());
        entry.response_timing = serde_json::from_value(json!({
            "dnsStart": 1.0,
            "dnsEnd": 2.0,
            "connectStart": 2.0,
            "connectEnd": 4.0,
            "sslStart": 2.5,
            "sslEnd": 3.5,
            "sendStart": 5.0,
            "sendEnd": 6.0,
            "receiveHeadersEnd": 10.0,
        }))
        .ok();

        let har = build_har(&[entry]);
        let entry = &har["log"]["entries"][0];

        assert_eq!(
            entry["request"]["cookies"][0],
            json!({ "name": "sid", "value": "abc" })
        );
        assert_eq!(
            entry["response"]["cookies"][0],
            json!({ "name": "next", "value": "one" })
        );
        assert_eq!(entry["response"]["redirectURL"], "/next");
        assert_eq!(entry["timings"]["dns"], 1.0);
        assert_eq!(entry["timings"]["connect"], 2.0);
        assert!(entry["request"]["headersSize"].as_i64().unwrap() > 0);
        assert!(entry["response"]["headersSize"].as_i64().unwrap() > 0);
    }

    #[test]
    fn body_pool_eviction_preserves_metadata_and_marks_omission() {
        let mut store = NetworkStore {
            config: NetworkConfig {
                body_pool_bytes: 5,
                ..NetworkConfig::default()
            },
            ..NetworkStore::default()
        };
        store.push_entry(sample_entry());

        let entry = &store.entries[&1];
        assert_eq!(entry.url, "https://example.com/api/data?x=1&y=two");
        assert_eq!(
            entry.request_post_data.as_ref().unwrap().omitted.as_deref(),
            Some("evicted")
        );
        assert_eq!(
            entry.response_body.as_ref().unwrap().omitted.as_deref(),
            Some("evicted")
        );
    }

    #[test]
    fn entry_limit_evicts_oldest_metadata() {
        let mut store = NetworkStore {
            config: NetworkConfig {
                entry_limit: 1,
                ..NetworkConfig::default()
            },
            ..NetworkStore::default()
        };
        let mut first = sample_entry();
        first.request_id = "first".into();
        let mut second = sample_entry();
        second.request_id = "second".into();
        second.url = "https://example.com/api/second".into();

        store.push_entry(first);
        store.push_entry(second);

        assert!(!store.entries.contains_key(&1));
        assert_eq!(store.entries[&2].url, "https://example.com/api/second");
    }

    #[tokio::test]
    async fn log_filters_since_and_compacts_entries() {
        let mut first = sample_entry();
        first.id = 1;
        first.method = "GET".into();
        first.status = Some(200);
        let mut second = sample_entry();
        second.id = 2;
        second.method = "GET".into();
        second.status = Some(200);
        second.url = "https://example.com/api/second".into();
        let recorder = recorder_with_entries(vec![first, second]);

        let log = serde_json::to_value(
            recorder
                .log(10, Some("*/api/*"), Some("GET"), Some(200), Some(1), true)
                .await,
        )
        .unwrap();
        let rows = log["entries"].as_array().unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["id"], 2);
        assert!(rows[0].get("duration_ms").is_none());
        assert_eq!(log["meta"]["next_since"], 2);
    }

    #[tokio::test]
    async fn show_omits_body_until_requested_and_can_truncate() {
        let mut entry = sample_entry();
        entry.id = 1;
        let recorder = recorder_with_entries(vec![entry]);

        let metadata = serde_json::to_value(recorder.show(1, false, None).await).unwrap();
        assert!(metadata["entry"]["response"]["body"].get("text").is_none());

        let full = serde_json::to_value(recorder.show(1, true, Some(4)).await).unwrap();
        assert_eq!(full["entry"]["response"]["body"]["text"], r#"{"ok"#);
        assert_eq!(full["entry"]["response"]["body"]["truncated"], true);
    }

    #[tokio::test]
    async fn wait_ignores_existing_entries_by_default() {
        let mut entry = sample_entry();
        entry.id = 1;
        let recorder = recorder_with_entries(vec![entry]);

        assert!(recorder
            .wait(Some("*/api/*"), None, None, None, false, 1)
            .await
            .is_none());
        assert!(recorder
            .wait(Some("*/api/*"), None, None, None, true, 1)
            .await
            .is_some());
    }

    #[tokio::test]
    async fn wait_wakes_when_new_matching_entry_is_notified() {
        let recorder = recorder_with_entries(Vec::new());
        let waiting = {
            let recorder = recorder.clone();
            tokio::spawn(async move {
                recorder
                    .wait(
                        Some("*/api/*"),
                        Some("POST"),
                        Some(201),
                        Some(0),
                        false,
                        1000,
                    )
                    .await
            })
        };
        let mut entry = sample_entry();
        entry.id = 0;
        {
            let mut store = recorder.store.lock().await;
            store.push_entry(entry);
        }
        recorder.notify.notify_waiters();

        let result = serde_json::to_value(waiting.await.unwrap()).unwrap();
        assert_eq!(result["matched"], true);
        assert_eq!(result["entry"]["status"], 201);
    }

    #[test]
    fn a_bare_host_pattern_matches_only_that_host() {
        let entry = sample_entry();
        assert!(entry.matches(Some("example.com"), Some("post"), Some(201)));
        assert!(!entry.matches(Some("ample.com"), None, None));
        assert!(entry.matches(Some("*ample.com/*"), None, None));
        assert!(!entry.matches(None, Some("GET"), None));
        assert!(!entry.matches(None, None, Some(200)));
    }

    #[test]
    fn every_recorded_tab_keeps_its_own_target_and_stop_forgets_them() {
        let mut store = NetworkStore::default();
        let send = |store: &mut NetworkStore, session: &str, request: &str| {
            let params = json!({
                "requestId": request,
                "request": {"url": format!("https://fixture.invalid/{request}"), "method": "GET"},
            });
            store.apply(session, "Network.requestWillBeSent", &params);
        };
        store.start("first".into(), "tab-1".into(), NetworkConfig::default());
        store.follow("second".into(), "tab-2".into());
        send(&mut store, "first", "a");
        send(&mut store, "second", "b");
        send(&mut store, "unrecorded", "c");
        let targets: Vec<_> = store
            .entries
            .values()
            .map(|entry| (entry.request_id.as_str(), entry.target_id.as_str()))
            .collect();
        assert_eq!(targets, [("a", "tab-1"), ("b", "tab-2")]);
        assert_eq!(store.status().target_id.as_deref(), Some("tab-2"));
        store.stop();
        store.start("third".into(), "tab-3".into(), NetworkConfig::default());
        send(&mut store, "second", "d");
        assert_eq!(store.entries.len(), 2);
    }

    #[test]
    fn replay_keeps_page_headers_and_applies_overrides() {
        let mut store = NetworkStore::default();
        store.start("s".into(), "t".into(), NetworkConfig::default());
        store.apply("s", "Network.requestWillBeSent", &json!({"requestId": "r", "timestamp": 1.0, "request": {"url": "https://a.test/api", "method": "POST", "postData": "q=1"}}));
        store.apply("s", "Network.requestWillBeSentExtraInfo", &json!({"requestId": "r", "headers": {"Cookie": "sid=1", "X-Api-Key": "k", "Accept": "application/json", "sec-ch-ua": "x", "Host": "a.test"}}));
        let entry = store.entries.values().next().unwrap();
        let args = |headers| NetworkReplayArgs {
            id: 1,
            headers,
            ..Default::default()
        };
        let fetch = replay_args(entry, args(None)).unwrap();
        assert_eq!(fetch.url, "https://a.test/api");
        assert_eq!(fetch.method.as_deref(), Some("POST"));
        assert_eq!(fetch.body.as_deref(), Some("q=1"));
        assert_eq!(
            fetch.headers.unwrap(),
            json!({"Accept": "application/json", "X-Api-Key": "k"})
        );
        let fetch =
            replay_args(entry, args(Some(json!({"x-api-key": "", "X-Page": "2"})))).unwrap();
        assert_eq!(
            fetch.headers.unwrap(),
            json!({"Accept": "application/json", "X-Page": "2"})
        );
    }

    #[test]
    fn a_body_chrome_left_out_is_marked_and_not_replayed_as_empty() {
        let left_out = json!({"url": "https://a.test/api", "method": "POST", "hasPostData": true});
        let mut empty = left_out.clone();
        empty["postDataEntries"] = json!([{"bytes": ""}]);
        for (capture_bodies, request, omitted) in [
            (
                true,
                &left_out,
                Some("too large, or sent from a Blob or file"),
            ),
            (false, &left_out, Some("disabled")),
            (true, &empty, None),
        ] {
            let config = NetworkConfig {
                capture_bodies,
                ..NetworkConfig::default()
            };
            let mut store = NetworkStore::default();
            store.start("s".into(), "t".into(), config);
            store.apply(
                "s",
                "Network.requestWillBeSent",
                &json!({"requestId": "r", "timestamp": 1.0, "request": request}),
            );
            let entry = &store.entries[&1];
            let body = entry.request_post_data.as_ref();
            assert_eq!(body.and_then(|body| body.omitted.as_deref()), omitted);
            assert_eq!(
                replay_args(entry, NetworkReplayArgs::default()).is_err(),
                omitted.is_some()
            );
        }
    }

    #[test]
    fn a_binary_body_is_kept_byte_for_byte_and_not_replayed_as_text() {
        let body = |entries: Value, garbled: &str| {
            let mut store = NetworkStore::default();
            store.start("s".into(), "t".into(), NetworkConfig::default());
            let request = json!({"url": "https://a.test/api", "method": "POST", "hasPostData": true, "postData": garbled, "postDataEntries": entries});
            store.apply(
                "s",
                "Network.requestWillBeSent",
                &json!({"requestId": "r", "timestamp": 1.0, "request": request}),
            );
            let mut entry = store.entries[&1].clone();
            entry.complete = true;
            let replayed = replay_args(&entry, NetworkReplayArgs::default())
                .ok()
                .and_then(|fetch| fetch.body);
            let har = build_har(std::slice::from_ref(&entry));
            let posted = har["log"]["entries"][0]["request"]["postData"].clone();
            (entry.request_post_data.unwrap(), replayed, posted)
        };

        let (binary, replayed, posted) = body(
            json!([{"bytes": "AQI="}, {"bytes": "/wA="}]),
            "\u{1}\u{2}\u{ff}\u{0}",
        );
        assert_eq!(*binary.bytes, [1, 2, 255, 0]);
        assert_eq!(replayed, None);
        assert_eq!(posted["text"], "AQL/AA==");
        assert_eq!(posted["encoding"], "base64");

        for entries in [json!([{"bytes": "w7w="}]), json!([{}]), Value::Null] {
            let (text, replayed, posted) = body(entries, "ü");
            assert!(!text.base64_encoded);
            assert_eq!(replayed.as_deref(), Some("ü"));
            assert_eq!(posted["text"], "ü");
            assert_eq!(posted.get("encoding"), None);
        }
    }

    #[test]
    fn a_response_known_to_be_over_the_limit_is_not_fetched() {
        for (last, fetched) in [(40, true), (41, false)] {
            let mut store = NetworkStore::default();
            let config = NetworkConfig {
                max_body_bytes: 100,
                ..NetworkConfig::default()
            };
            store.start("s".into(), "t".into(), config);
            store.apply(
                "s",
                "Network.requestWillBeSent",
                &json!({"requestId": "r", "request": {"url": "https://a.test/app.js"}}),
            );
            for length in [60, last] {
                store.apply(
                    "s",
                    "Network.dataReceived",
                    &json!({"requestId": "r", "timestamp": 1.0, "dataLength": length, "encodedDataLength": 0}),
                );
            }
            let applied = store.apply("s", "Network.loadingFinished", &json!({"requestId": "r"}));
            assert_eq!(matches!(applied, Applied::FetchBody { .. }), fetched);
            assert_eq!(store.body_pending, usize::from(fetched));
            assert_eq!(store.body_failed, usize::from(!fetched));
            assert_eq!(
                store.entries[&1]
                    .response_body
                    .as_ref()
                    .and_then(|body| body.omitted.as_deref()),
                (!fetched).then_some("too large")
            );
        }
    }

    #[test]
    fn extra_info_after_loading_finished_still_reaches_the_entry() {
        let mut store = NetworkStore::default();
        store.start("s".into(), "t".into(), NetworkConfig::default());
        store.apply(
            "s",
            "Network.requestWillBeSent",
            &json!({"requestId": "r", "timestamp": 1.0, "request": {"url": "https://a.test/api"}}),
        );
        store.apply(
            "s",
            "Network.loadingFinished",
            &json!({"requestId": "r", "timestamp": 2.0, "encodedDataLength": 1}),
        );
        store.apply(
            "s",
            "Network.requestWillBeSentExtraInfo",
            &json!({"requestId": "r", "headers": {"Cookie": "sid=1"}}),
        );
        store.apply(
            "s",
            "Network.responseReceivedExtraInfo",
            &json!({"requestId": "r", "statusCode": 200, "headers": {"Set-Cookie": "a=b"}}),
        );
        let entry = store.entries.values().next().unwrap();
        assert!(entry.complete);
        assert_eq!(entry.request_headers["Cookie"], "sid=1");
        assert_eq!(entry.response_headers["Set-Cookie"], "a=b");
    }

    #[test]
    fn events_fill_one_entry_per_hop_and_queue_its_body() {
        let mut store = NetworkStore::default();
        store.start("s".into(), "t".into(), NetworkConfig::default());
        let sent = json!({"requestId": "r", "timestamp": 1.0, "request": {"url": "https://a.test/", "method": "POST", "postData": "x=1"}});
        store.apply("s", "Network.requestWillBeSent", &sent);
        store.apply("s", "Network.responseReceived", &json!({"requestId": "r", "response": {"status": 302, "headers": {"Location": "/next"}, "timing": {"dnsStart": 1, "label": "x"}}}));
        store.apply(
            "s",
            "Network.requestWillBeSent",
            &json!({"requestId": "r", "timestamp": 2.0, "request": {"url": "https://a.test/next"}}),
        );
        store.apply("s", "Network.responseReceivedExtraInfo", &json!({"requestId": "r", "statusCode": 200, "headers": {"a": "b"}, "headersText": "HTTP/1.1 200"}));
        let finished = store.apply(
            "s",
            "Network.loadingFinished",
            &json!({"requestId": "r", "timestamp": 3.0, "encodedDataLength": 10}),
        );

        let Applied::FetchBody {
            entry_id: 2,
            request_id,
            ..
        } = finished
        else {
            panic!("the finished hop must queue its body");
        };
        assert_eq!(request_id, "r");
        let (first, second) = (&store.entries[&1], &store.entries[&2]);
        assert_eq!(
            (first.hop, first.status, first.complete),
            (0, Some(302), true)
        );
        assert_eq!(first.redirect_url.as_deref(), Some("/next"));
        assert_eq!(first.response_timing.as_ref().map(BTreeMap::len), Some(1));
        assert_eq!(
            first.request_post_data.as_ref().map(BodyCapture::len),
            Some(3)
        );
        assert_eq!(
            (second.hop, second.status, second.method.as_str()),
            (1, Some(200), "GET")
        );
        assert_eq!(second.duration_ms(), 1000.0);
        assert_eq!(store.status().body_pending, 1);
        store.store_body(2, BodyCapture::text("ok", 10, true));
        assert_eq!(store.status().body_pending, 0);
        assert!(matches!(
            store.apply("s", "Network.loadingFailed", &json!({"requestId": "r"})),
            Applied::Ignored
        ));
    }

    #[tokio::test]
    async fn export_writes_json_snapshot() {
        let dir =
            std::env::temp_dir().join(format!("eoka-json-export-test-{}", std::process::id()));
        let path = dir.join("capture.json");
        let mut entry = sample_entry();
        entry.id = 1;
        let recorder = recorder_with_entries(vec![entry]);

        let result =
            serde_json::to_value(recorder.export(&path, "json", Some(0)).await.unwrap()).unwrap();
        let parsed: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();

        assert_eq!(result["format"], "json");
        assert_eq!(result["entries"], 1);
        assert_eq!(parsed["version"], 1);
        assert_eq!(parsed["entries"][0]["id"], 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    fn odd_entries() -> Vec<NetworkEntry> {
        let body = |bytes: &[u8], base64_encoded| {
            Some(BodyCapture {
                bytes: Arc::new(bytes.to_vec()),
                base64_encoded,
                ..BodyCapture::default()
            })
        };
        let escapes = "quote\" back\\slash \n\t\u{0}\u{1f}\u{7f} é 漢 🦀 \u{2028}".repeat(5_000);
        let number = |value| serde_json::Number::from_f64(value).unwrap();
        let mut redirected = sample_entry();
        redirected.response_timing = Some(BTreeMap::from([
            ("sendStart".into(), number(0.1)),
            ("sendEnd".into(), number(0.1 + 0.2)),
        ]));
        redirected.redirect_url = Some("/next".into());
        vec![
            sample_entry(),
            NetworkEntry::default(),
            NetworkEntry {
                response_body: body(escapes.as_bytes(), false),
                ..sample_entry()
            },
            NetworkEntry {
                response_body: body(&[0, 159, 146, 150], true),
                request_post_data: body(&[0, 159, 146, 150], false),
                finished_at: Some(f64::NAN),
                ..sample_entry()
            },
            NetworkEntry {
                response_body: Some(BodyCapture::omitted("evicted")),
                complete: false,
                ..sample_entry()
            },
            NetworkEntry {
                complete: true,
                ..NetworkEntry::default()
            },
            redirected,
        ]
    }

    #[test]
    fn streamed_exports_match_one_pretty_printed_tree() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("capture");
        let creator = json!({"name": "eoka", "version": crate::engine::host_version()});
        for entries in [odd_entries(), vec![NetworkEntry::default()], Vec::new()] {
            let complete: Vec<Value> = entries
                .iter()
                .filter(|entry| entry.complete)
                .map(har::har_entry)
                .collect();
            let har = json!({"log": {"version": "1.2", "creator": creator, "entries": complete}});
            atomic_write_json(&path, &har_export(&entries)).unwrap();
            assert!(std::fs::read(&path).unwrap() == serde_json::to_vec_pretty(&har).unwrap());

            let details: Vec<_> = entries.iter().map(NetworkEntry::full_detail).collect();
            let json = json!({"version": 1, "creator": creator, "entries": details});
            atomic_write_json(&path, &json_export(&entries)).unwrap();
            assert!(std::fs::read(&path).unwrap() == serde_json::to_vec_pretty(&json).unwrap());
        }
    }

    #[test]
    fn copied_entries_share_their_bodies() {
        let entry = sample_entry();
        let copy = entry.clone();
        for (body, copied) in entry.bodies().zip(copy.bodies()) {
            assert!(Arc::ptr_eq(&body.bytes, &copied.bytes));
        }
    }

    #[test]
    fn atomic_har_write_creates_parent_and_valid_json() {
        let dir = std::env::temp_dir().join(format!("eoka-har-test-{}", std::process::id()));
        let path = dir.join("nested").join("capture.har");
        let har = build_har(&[sample_entry()]);

        atomic_write_json(&path, &har).unwrap();

        let parsed: Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).expect("har should parse");
        assert_eq!(parsed["log"]["version"], "1.2");
        assert_eq!(parsed["log"]["entries"].as_array().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(dir);
    }
}
