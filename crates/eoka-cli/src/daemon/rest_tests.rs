use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_mins(1);
const BUSY: &str = "<button id=b>Go</button><script>
    document.addEventListener('visibilitychange', () => fetch('/' + document.visibilityState));
    (function draw() {
        const until = performance.now() + 3;
        while (performance.now() < until);
        b.style.opacity = 0.5 + Math.random() / 2;
        requestAnimationFrame(draw);
    })();
</script>";

fn site() -> (String, tokio::sync::mpsc::UnboundedReceiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/busy", listener.local_addr().unwrap());
    let (report, seen) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 4096];
            let read = stream.read(&mut request).unwrap_or_default();
            let request = String::from_utf8_lossy(&request[..read]).into_owned();
            let path = request.split_whitespace().nth(1).unwrap_or_default();
            let page = if path == "/busy" { BUSY } else { "" };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
            let _ = report.send(path.to_owned());
        }
    });
    (url, seen)
}

fn headless() -> eoka_protocol::LaunchSpec {
    let mut spec = eoka_protocol::LaunchSpec::launch(true);
    if let eoka_protocol::LaunchSpec::Launch { sandbox, .. } = &mut spec {
        *sandbox = !eoka_protocol::env::no_sandbox();
    }
    spec
}

async fn command(name: &str, cmd: &str, args: Value) -> eoka_sdk::Response {
    let socket = tokio::net::UnixStream::connect(eoka_sdk::session::socket_path(name))
        .await
        .unwrap();
    let (reader, mut writer) = socket.into_split();
    let mut reader = tokio::io::BufReader::new(reader);
    let frame = eoka_protocol::wire::request_frame(cmd, args);
    let call = eoka_protocol::wire::call(&mut reader, &mut writer, Some(&frame));
    let response = tokio::time::timeout(PATIENCE, call).await.unwrap().unwrap();
    assert!(response.ok, "{cmd}: {:?}", response.error_detail);
    response
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires Chrome"]
async fn a_daemon_rests_between_commands_and_wakes_for_the_next() {
    let session = async {
        let name = format!("rest-fixture-{}", std::process::id());
        let served = name.clone();
        let daemon = tokio::task::spawn_local(async move {
            super::run(
                &served,
                headless(),
                Duration::from_mins(30),
                eoka_server::rest::Rest::after(Duration::from_millis(100)),
            )
            .await
        });
        tokio::time::timeout(PATIENCE, async {
            while !eoka_sdk::session::socket_path(&name).exists() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let (url, mut seen) = site();
        let mut reported = async |state: &str| {
            tokio::time::timeout(PATIENCE, async {
                while seen.recv().await.unwrap() != state {}
            })
            .await
            .unwrap();
        };
        command(&name, "open", json!({ "url": url })).await;
        reported("/hidden").await;

        let look = json!({"code": "document.visibilityState"});
        let seen = command(&name, "eval", look).await;
        assert_eq!(seen.data.unwrap(), "visible");
        reported("/visible").await;
        command(&name, "shutdown", json!({})).await;
        tokio::time::timeout(PATIENCE, daemon)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    };
    tokio::task::LocalSet::new().run_until(session).await;
}
