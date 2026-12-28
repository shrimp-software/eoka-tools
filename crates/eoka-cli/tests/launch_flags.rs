#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use eoka_protocol::{LaunchSpec, Request};
use eoka_sdk::EokaClient;
use support::Session;

fn without_chrome(prefix: &str) -> Session {
    Session::new(prefix)
        .flags(&["--json"])
        .env(eoka_protocol::env::CHROME_PATH, "/no/such/chrome")
}

async fn hello(session: &Session) -> serde_json::Value {
    EokaClient::new(&session.name, LaunchSpec::Reuse)
        .call(Request::SessionHello)
        .await
        .unwrap()
        .data
        .unwrap()
}

#[tokio::test]
async fn every_launch_setting_reaches_the_daemon() {
    let profile = tempfile::tempdir().unwrap();
    let session = without_chrome("launch-flags").flags(&[
        "--headed",
        "--from-profile",
        profile.path().to_str().unwrap(),
        "--clone-state-from",
        "ws://127.0.0.1:9/devtools/browser/none",
        "--no-stealth",
        "--proxy",
        "http://user:pass@127.0.0.1:9",
        "--no-js",
        "--js-allow",
        "allowed.test",
        "--js-block",
        "blocked.test",
        "--persist",
        "--geo-align",
        "--auto-solve-cloudflare",
        "--no-sandbox",
    ]);
    let started = session.output(&["open", "about:blank"]).1;
    assert_eq!(started["ok"], false, "{started}");

    let hello = hello(&session).await;
    assert_eq!(hello["mode"], "headed");
    for (setting, default) in LaunchSpec::launch(true).setting_fingerprints() {
        assert_ne!(
            hello["settingFingerprints"][&setting], default,
            "the daemon runs with the default `{setting}`: pass it in launch_daemon, and set it above"
        );
    }

    let again = session.output(&["open", "about:blank"]).1;
    assert_ne!(
        again["error_detail"]["code"], "session_configuration_conflict",
        "the same flags reach the same session: {again}"
    );
}

#[test]
fn a_session_refuses_a_different_cdp_url() {
    let session = without_chrome("other-cdp");
    let code = |id: &str| {
        let url = format!("ws://127.0.0.1:9/devtools/browser/{id}");
        let response = session.output(&["--cdp", &url, "open", "about:blank"]).1;
        response["error_detail"]["code"].clone()
    };
    assert_ne!(code("first"), "session_configuration_conflict");
    assert_eq!(code("second"), "session_configuration_conflict");
    assert_ne!(code("first"), "session_configuration_conflict");
}

#[tokio::test]
async fn geo_alignment_switched_off_by_the_environment_starts_a_session() {
    let session = without_chrome("geo-env")
        .flags(&["--no-sandbox"])
        .env(eoka_protocol::env::GEO_ALIGN, "false");
    let started = session.output(&["open", "about:blank"]).1;
    assert_eq!(
        started["error_detail"]["code"], "launch_failed",
        "{started}"
    );
    let defaults = LaunchSpec::launch(true).setting_fingerprints();
    assert_eq!(
        hello(&session).await["settingFingerprints"]["geo_align"],
        defaults["geo_align"]
    );
}

#[test]
fn a_sandbox_switched_off_by_the_environment_never_refuses_a_running_session() {
    let anywhere = "ws://127.0.0.1:9/devtools/browser/none";
    for start in [&["--cdp", anywhere][..], &["--headed"]] {
        let session = without_chrome("sandbox-env").env(eoka_protocol::env::NO_SANDBOX, "1");
        let mut open = start.to_vec();
        open.extend(["open", "about:blank"]);
        let started = session.output(&open).1;
        let again = session.output(&["open", "about:blank"]).1;
        assert_eq!(
            again["error_detail"]["code"], started["error_detail"]["code"],
            "{start:?}: {again}"
        );
        let refused = session.output(&["--no-js", "open", "about:blank"]).1;
        assert_eq!(
            refused["error_detail"]["code"], "session_configuration_conflict",
            "{start:?}: {refused}"
        );
    }
}

#[tokio::test]
async fn a_sandbox_switched_off_by_the_environment_reaches_the_daemon() {
    let session = without_chrome("sandbox-off").env(eoka_protocol::env::NO_SANDBOX, "1");
    session.output(&["open", "about:blank"]);
    assert_ne!(
        hello(&session).await["settingFingerprints"]["sandbox"],
        LaunchSpec::launch(true).setting_fingerprints()["sandbox"]
    );
}
