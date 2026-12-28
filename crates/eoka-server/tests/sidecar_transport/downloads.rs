use crate::support::*;
use std::io::{Read, Write};
use std::sync::{Arc, Condvar, Mutex};

const WITHIN: Duration = Duration::from_secs(30);
const PAGE: &str = "<!doctype html><title>files</title><a id=file href='/now/clicked'>File</a>";

const START: [u8; 4096] = [b'.'; 4096];

#[derive(Default)]
struct Gate {
    held: Mutex<(usize, bool)>,
    changed: Condvar,
}

impl Gate {
    fn hold(&self) {
        let mut held = self.held.lock().unwrap();
        held.0 += 1;
        self.changed.notify_all();
        drop(self.changed.wait_while(held, |held| !held.1).unwrap());
    }

    fn reached(&self, count: usize) {
        let held = self.held.lock().unwrap();
        let (held, _) = self
            .changed
            .wait_timeout_while(held, WITHIN, |held| held.0 < count)
            .unwrap();
        assert_eq!(held.0, count, "transfers that overlapped");
    }

    fn open(&self) {
        self.held.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
}

fn answer(stream: &mut std::net::TcpStream, gate: &Gate) -> std::io::Result<()> {
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte)?;
        request.push(byte[0]);
    }
    let request = String::from_utf8_lossy(&request).into_owned();
    let path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
    let Some((kind, name)) = path.trim_start_matches('/').split_once('/') else {
        let status = if path == "/missing" { 404 } else { 200 };
        return write!(
            stream,
            "HTTP/1.1 {status} Fixture\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
            PAGE.len()
        );
    };
    let suggested = name.split('?').next().unwrap_or(name);
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename={suggested}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        name.len() + START.len()
    )?;
    stream.write_all(&START)?;
    stream.flush()?;
    if kind == "held" {
        gate.hold();
    }
    stream.write_all(name.as_bytes())
}

struct Files {
    tabs: Blocked,
    gate: Arc<Gate>,
    page: String,
    directory: std::path::PathBuf,
}

impl Files {
    fn new() -> Self {
        let gate = Arc::new(Gate::default());
        let served = gate.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let fixture = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let gate = served.clone();
                std::thread::spawn(move || answer(&mut stream, &gate));
            }
        });
        let mut tabs = Blocked::serving(fixture);
        let page = tabs.page();
        let directory = tabs.root.path().join("files");
        std::fs::create_dir(&directory).unwrap();
        Self {
            tabs,
            gate,
            page,
            directory,
        }
    }

    fn start(&mut self, path: &str, output: &std::path::Path) -> Value {
        let url = format!("{}{path}", self.tabs.origin);
        let params = json!({"pageId":self.page,"url":url,"output":output});
        self.tabs.call("download.start", params).0
    }

    fn started(&mut self, path: &str, output: &std::path::Path) -> String {
        let reply = self.start(path, output);
        reply["result"]["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{path}: {reply}"))
            .to_owned()
    }

    fn wait(&mut self, id: &str) -> u64 {
        let params = json!({"pageId":self.page,"id":id,"timeout_ms":60_000});
        self.tabs.send("download.wait", params)
    }

    fn finished(&mut self, wait: u64) -> Value {
        let reply = self
            .tabs
            .inbox
            .take(&self.tabs.server, wait, WITHIN)
            .unwrap_or_else(|| panic!("wait {wait} did not answer"));
        if reply["result"].is_object() {
            reply["result"].clone()
        } else {
            reply["error"]["data"]["result"].clone()
        }
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .directory
            .read_dir()
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn contents(record: &Value) -> String {
        assert_eq!(record["state"], "completed", "{record}");
        let content = std::fs::read_to_string(record["published_path"].as_str().unwrap()).unwrap();
        content.trim_start_matches('.').to_owned()
    }
}

fn code(reply: &Value) -> &Value {
    &reply["error"]["data"]["detail"]["code"]
}

#[test]
#[ignore = "requires Chrome"]
fn files_transfer_together_and_each_keeps_its_own_bytes() {
    let mut files = Files::new();
    let directory = files.directory.clone();
    let mut waits = Vec::new();
    for (path, output) in [
        ("held/a.bin", directory.join("first")),
        ("held/b.bin", directory.join("second")),
        ("held/report.csv?1", directory.clone()),
        ("held/report.csv?2", directory.clone()),
    ] {
        let id = files.started(&format!("/{path}"), &output);
        waits.push((path, files.wait(&id)));
    }
    files.gate.reached(4);
    let missing = files.started("/missing", &directory.join("missing"));
    let missing = files.wait(&missing);
    let failed = files.finished(missing);
    assert_eq!(failed["state"], "failed", "{failed}");
    assert_eq!(failed["error"]["code"], "download_not_started", "{failed}");
    files.gate.open();
    for (path, wait) in waits {
        let record = files.finished(wait);
        let name = path.trim_start_matches("held/");
        assert_eq!(Files::contents(&record), name);
        assert!(record["staging_path"].is_null(), "{record}");
    }
    assert_eq!(
        files.names(),
        ["first", "report (2).csv", "report.csv", "second"]
    );
    files.tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_canceled_file_leaves_the_others_and_what_cannot_join_them_is_refused() {
    let mut files = Files::new();
    let directory = files.directory.clone();
    let kept = files.started("/held/kept", &directory.join("kept"));
    let canceled = files.started("/held/canceled", &directory.join("canceled"));
    let (kept, wait) = (files.wait(&kept), files.wait(&canceled));
    files.gate.reached(2);

    let taken = files.start("/now/x", &directory.join("kept"));
    assert_eq!(code(&taken), "download_destination_exists", "{taken}");
    let elsewhere = files.tabs.root.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let away = files.start("/now/x", &elsewhere.join("x"));
    assert_eq!(code(&away), "download_busy", "{away}");
    let click = json!({"pageId":files.page,"click":"css:#file","output":directory.join("clicked")});
    let (refused, _) = files.tabs.call("download.start", click.clone());
    assert_eq!(code(&refused), "download_busy", "{refused}");

    let page = files.page.clone();
    files
        .tabs
        .ok("download.cancel", json!({"pageId":page,"id":canceled}));
    assert_eq!(files.finished(wait)["state"], "canceled");
    files.gate.open();
    assert_eq!(Files::contents(&files.finished(kept)), "kept");
    assert_eq!(files.names(), ["kept"]);

    let id = files.tabs.ok("download.start", click)["id"].clone();
    let wait = files.wait(id.as_str().unwrap());
    assert_eq!(Files::contents(&files.finished(wait)), "clicked");
    let away = files.started("/now/x", &elsewhere.join("x"));
    let wait = files.wait(&away);
    assert_eq!(Files::contents(&files.finished(wait)), "x");
    files.tabs.finish();
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires Chrome"]
fn losing_chrome_ends_every_transfer() {
    let mut files = Files::new();
    let waits: Vec<u64> = (0..3)
        .map(|index| {
            let output = files.directory.join(index.to_string());
            let id = files.started(&format!("/held/{index}"), &output);
            files.wait(&id)
        })
        .collect();
    files.gate.reached(3);
    let chrome = browser_pid(&files.tabs.root.path().join("profile")).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &chrome.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    for wait in waits {
        let record = files.finished(wait);
        assert_eq!(record["state"], "failed", "{record}");
        assert_eq!(record["error"]["code"], "download_event_loss", "{record}");
    }
    assert!(files.names().iter().all(|name| name.starts_with('.')));
}
