#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::{json, Value};
use support::{Reply, Session, Site};

#[test]
#[ignore = "requires Chrome; cancellation while browser handler waits"]
fn cancellation_and_status_remain_responsive_during_fill_and_step() {
    let session = Session::agent("cancel-cli");
    session.run(&["open", "about:blank"]);
    for step in [false, true] {
        session.run(&[
            "exec",
            "()=>{document.body.innerHTML='<input aria-label=Name id=field>'}",
        ]);
        let id = uuid::Uuid::new_v4().to_string();
        let text = "x".repeat(400);
        let request = json!({"operation_id":id,"action":{"kind":"fill","target":session.run(&["view"])["controls"][0]["target"],"text":text},"timeout_ms":20000}).to_string();
        let mut command = if step {
            session.command(&["step", &request])
        } else {
            session.command(&["--operation-id", &id, "fill", "css:#field", &text])
        };
        let child = command
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let start = std::time::Instant::now();
        loop {
            let (_, response, _) = session.output(&["operations", "get", &id]);
            if response["data"]["dispatch_intent"] == true {
                break;
            }
            assert!(
                start.elapsed().as_secs() < 5,
                "operation was not admitted: {response}"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        session.run(&["operations", "cancel", &id]);
        assert!(
            start.elapsed().as_secs() < 5,
            "control requests waited for the fill"
        );
        let output = child.wait_with_output().unwrap();
        let response: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(response["data"]["status"], "outcome_unknown", "{response}");
        let length = session
            .run(&["eval", "()=>field.value.length"])
            .as_u64()
            .unwrap();
        assert!(length < 400, "cancellation arrived after the complete fill");
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(session.run(&["eval", "()=>field.value.length"]), length);
    }
}

#[test]
#[ignore = "requires Chrome; popup recovery after selected tab changes"]
fn popup_step_recovers_without_replaying_after_destination_selection() {
    let session = Session::agent("popup-recovery");
    session.run(&["open", "about:blank"]);
    session.run(&["exec", "()=>{window.hits=0;document.body.innerHTML='<button id=go>Go</button>';go.onclick=()=>{hits++;const child=window.open('about:blank');child.document.body.innerHTML='<button id=ready>Ready</button>'}}"]);
    let target = session.run(&["view"])["controls"][0]["target"].clone();
    let mut request = json!({"operation_id":uuid::Uuid::new_v4().to_string(),"action":{"kind":"click","target":target},"expect":{"kind":"visible","target":{"query":{"kind":"css","selector":"#ready"}}}});
    let first = session.run(&["step", &request.to_string()]);
    let second = session.run(&["step", &request.to_string()]);
    assert_eq!(first["operation"], second["operation"]);
    assert_eq!(
        first["observation"]["tab_id"],
        second["observation"]["tab_id"]
    );
    assert_eq!(
        first["observation"]["tabs"].as_array().unwrap().len(),
        second["observation"]["tabs"].as_array().unwrap().len()
    );
    request["expect"]["target"]["query"]["selector"] = json!("#different");
    let (_, response, _) = session.output(&["step", &request.to_string()]);
    assert!(response["error"]
        .as_str()
        .unwrap()
        .contains("operation_id_conflict"));
    session.run(&[
        "tab",
        "switch",
        first["operation"]["target_id"].as_str().unwrap(),
    ]);
    assert_eq!(session.run(&["eval", "()=>window.hits"]), 1);
}

#[test]
#[ignore = "requires Chrome; click verified in the tab it opened"]
fn a_click_verified_in_a_new_tab_makes_that_tab_current() {
    let session = Session::agent("click-new-tab");
    session.run(&["open", "about:blank"]);
    session.run(&["exec", "()=>{document.body.innerHTML='<button id=go>Go</button>';go.onclick=()=>{const child=window.open('about:blank');child.document.body.innerHTML='<p id=ready>Ready</p>'}}"]);
    let response = session.run(&[
        "--expect",
        r#"{"kind":"visible","target":"css:#ready"}"#,
        "click",
        "css:#go",
    ]);
    assert_eq!(response["outcome"], "verified_complete", "{response}");
    assert_eq!(
        session.run(&["eval", "()=>document.querySelector('#ready')?.textContent"]),
        "Ready"
    );
}

#[test]
#[ignore = "requires Chrome; shared JSON result validation"]
fn cli_rejects_lossy_function_results() {
    let session = Session::agent("json-cli");
    session.run(&["open", "about:blank"]);
    for code in [
        "()=>({missing:undefined})",
        "()=>({n:NaN})",
        "()=>9007199254740992",
        "()=>new Date(0)",
        "()=> 'é'.repeat(524288)",
    ] {
        let (output, response, _) = session.output(&["eval", code]);
        assert!(!output.status.success(), "{code}: {response}");
        assert_eq!(response["ok"], false);
    }
    session.run(&["exec", "()=>{const v={};v.self=v;return v}"]);
}

#[test]
#[ignore = "requires Chrome; CLI agent loop through SDK and daemon"]
fn view_step_and_recovery_work_through_the_actual_cli() {
    let session = Session::agent("agent-cli");
    session.run(&["open", "about:blank"]);
    session.run(&["exec", "--raw", "document.body.innerHTML='<button id=go>Save</button><p id=status>Ready</p>';window.hits=0;document.querySelector('#go').onclick=()=>{window.hits++;document.querySelector('#status').textContent='Saved'}"]);
    let view = session.run(&["view"]);
    let target = view["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["name"] == "Save")
        .unwrap()["target"]
        .clone();
    let request = json!({
        "operation_id": uuid::Uuid::new_v4().to_string(),
        "action": {"kind":"click", "target":target},
        "expect":{"kind":"text","target":{"query":{"kind":"css","selector":"#status"}},"value":"Saved"}
    })
    .to_string();
    let result = session.run(&["step", &request]);
    assert_eq!(result["operation"]["outcome"], "verified_complete");
    assert!(result["observation"]["page"]["text_excerpt"]
        .as_str()
        .unwrap()
        .contains("Saved"));
    session.run(&["step", &request]);
    let view = session.run(&["view"]);
    assert!(view["controls"]
        .as_array()
        .unwrap()
        .iter()
        .any(|control| control["target"] == target));
    assert_eq!(session.run(&["eval", "()=>window.hits"]), 1);
}

#[test]
#[ignore = "requires headed Chrome and DISPLAY; session and completion contracts"]
fn headed_session_is_reused_and_failed_actions_are_not_successful() {
    let session = Session::agent("identity");
    session.run(&["--headed", "open", "about:blank"]);
    session.run(&["exec", "()=>{window.marker=42;window.hits=0;document.body.innerHTML='<button onclick=hits++>Go</button>'}"]);
    assert_eq!(session.run(&["eval", "()=>window.marker"]), 42);
    let doctor = session.run(&["doctor"]);
    assert_eq!(doctor["daemon"]["mode"], "headed");
    assert_eq!(doctor["session"], session.name);
    let (_, result, _) = session.output(&["--headless", "info"]);
    assert_eq!(result["error_detail"]["code"], "session_mode_conflict");
    assert_eq!(session.run(&["eval", "()=>window.marker"]), 42);
    let view = session.run(&["view"]);
    let target = &view["controls"][0]["target"];
    session.run(&["snapshot"]);
    session.run(&["hover", target.as_str().unwrap()]);
    let request = json!({"action":{"kind":"click","target":target}}).to_string();
    let (output, result, _) = session.output(&["step", &request]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(result["data"]["status"], "not_dispatched");
    assert_eq!(session.run(&["eval", "()=>window.hits"]), 0);
    let request = json!({"action":{"kind":"click","target":target},"mode":"explore"}).to_string();
    let (output, result, _) = session.output(&["step", &request]);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(result["data"]["status"], "outcome_unknown");
    assert_eq!(session.run(&["eval", "()=>window.hits"]), 1);
    let (output, result, _) =
        session.output(&["exec", "async()=>{throw new Error('exception-marker')}"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(result["error"]
        .as_str()
        .unwrap()
        .contains("exception-marker"));
}

#[test]
#[ignore = "requires Chrome; CLI agent regression"]
fn agent_view_and_step_print_compact_text_unless_json_is_asked() {
    let session = Session::new("compact");
    session.run_text(&["--headless", "open", "about:blank"]);
    session.run_text(&[
        "exec",
        r#"()=>{document.body.innerHTML='<label>Gift<input type=checkbox></label><p id=out></p><button onclick="out.textContent=`Saved`">Save</button>'}"#,
    ]);
    let view = session.run_text(&["--agent", "view"]);
    assert!(
        view.contains("@e1 checkbox \"Gift\"\n@e2 button \"Save\"\n"),
        "{view}"
    );
    let request = json!({"action":{"kind":"click","target":"@e2"},"mode":"explore"}).to_string();
    let output = session
        .command(&["--agent", "step", &request])
        .output()
        .unwrap();
    let step = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(4), "{step}");
    assert!(step.starts_with("click: outcome_unknown"), "{step}");
    assert!(step.contains("\ntext: Saved\n"), "{step}");
    assert!(!step.contains("@e1"), "{step}");
    let tree = session.run_text(&["--agent", "snapshot"]);
    assert!(tree.contains("@e2 button \"Save\""), "{tree}");
    let json: serde_json::Value =
        serde_json::from_str(&session.run_text(&["--agent", "--json", "view"])).unwrap();
    assert_eq!(
        json["data"]["controls"][0],
        json!({"target":"@e1","role":"checkbox","name":"Gift","checked":false})
    );
}

#[test]
#[ignore = "requires Chrome; references stay unique across browser restarts"]
fn a_reference_from_before_a_restart_never_reaches_a_new_element() {
    let session = Session::agent("restart-refs");
    session.run(&["open", "data:text/html,<button>Alpha</button>"]);
    let before = session.run(&["view"])["controls"][0]["target"]
        .as_str()
        .unwrap()
        .to_owned();
    session.run(&["close"]);
    session.run(&[
        "open",
        "data:text/html,<button onclick=\"document.title='deleted'\">Delete account</button>",
    ]);
    let after = session.run(&["view"])["controls"][0]["target"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(before, after, "the restarted browser reissued {before}");
    let request = json!({"mode":"explore","action":{"kind":"click","target":before}}).to_string();
    let (_, response, _) = session.output(&["step", &request]);
    assert!(
        response.to_string().contains("stale_reference"),
        "{response}"
    );
    assert_ne!(session.run(&["eval", "()=>document.title"]), "deleted");
}

#[test]
#[ignore = "requires Chrome; a reused operation ID reports operation_id_conflict"]
fn reusing_an_operation_id_with_other_arguments_is_a_conflict() {
    let session = Session::agent("id-conflict");
    session.run(&[
        "open",
        "data:text/html,<button onclick=\"document.title='a'\">A</button><button onclick=\"document.title='b'\">B</button>",
    ]);
    let id = uuid::Uuid::new_v4().to_string();
    let expect =
        |title: &str| json!({"kind":"text","target":"css:title","value":title}).to_string();
    session.run(&[
        "--operation-id",
        &id,
        "--expect",
        &expect("a"),
        "click",
        "text:A",
    ]);
    let (_, response, _) = session.output(&[
        "--operation-id",
        &id,
        "--expect",
        &expect("b"),
        "click",
        "text:B",
    ]);
    assert_eq!(
        response["error_detail"]["code"], "operation_id_conflict",
        "{response}"
    );
    assert_eq!(response["data"]["status"], "not_dispatched", "{response}");
    assert_eq!(session.run(&["eval", "()=>document.title"]), "a");
}

#[test]
#[ignore = "requires Chrome; long drop-downs in the text view"]
fn a_long_drop_down_prints_whole_only_in_a_filtered_view_or_json() {
    let session = Session::new("long-list-cli");
    session.run_text(&["--headless", "open", "about:blank"]);
    session.run_text(&[
        "exec",
        "()=>{document.body.innerHTML='<select aria-label=Year>'+Array.from({length:120},(_,n)=>`<option>${1907+n}</option>`).join('')+'</select>'}",
    ]);
    let cut = session.run_text(&["--agent", "view"]);
    assert!(
        cut.contains(
            "options \"1907\" \"1908\" \"1909\" \"1910\" \"1911\" and 115 more\nlong lists are cut"
        ),
        "{cut}"
    );
    let whole = session.run_text(&["--agent", "view", "--name", "year"]);
    assert!(whole.contains("\"2025\" \"2026\"\n"), "{whole}");
    let json = session.run(&["--json", "view"]);
    assert_eq!(
        json["controls"][0]["options"].as_array().unwrap().len(),
        120
    );
}

#[test]
#[ignore = "requires Chrome; the agent snapshot of a big page is cut and pages"]
fn an_agent_snapshot_is_cut_and_json_stays_whole() {
    let session = Session::new("snapshot-pieces");
    session.run_text(&["open", "about:blank"]);
    session.run_text(&["exec", "()=>{for(let i=0;i<2000;i++){const row=document.createElement('p');row.textContent='Row number '+i;document.body.append(row)}}"]);
    let json: Value =
        serde_json::from_str(&session.run_text(&["--agent", "--json", "snapshot"])).unwrap();
    let whole = json["data"].as_str().unwrap();
    let total = whole.chars().count();
    assert!(whole.contains("Row number 1999"));
    assert_eq!(session.run_text(&["snapshot"]), format!("{whole}\n"));
    let first = session.run_text(&["--agent", "snapshot"]);
    let piece = first
        .strip_suffix(&format!(
            "\n\n[cut at character 40000 of {total}; continue with offset 40000]\n"
        ))
        .unwrap();
    let rest = session.run_text(&[
        "--agent",
        "snapshot",
        "--offset",
        "40000",
        "--max-chars",
        "500000",
    ]);
    assert_eq!(format!("{piece}{rest}"), format!("{whole}\n"));
    let refused = session
        .command(&["--json", "snapshot", "--offset", "1"])
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2));
}

#[test]
#[ignore = "requires Chrome; an error page names its HTTP status"]
fn opening_a_page_the_server_refused_names_its_http_status() {
    let session = Session::new("http-status-cli").flags(&["--agent"]);
    let site = Site::start(|path| {
        if path == "/fine" {
            Reply::html("<title>Fine</title><h1>Fine</h1>")
        } else {
            Reply::not_found()
        }
    });
    let fine = session.run_text(&["open", &site.url("/fine")]);
    assert!(!fine.contains("HTTP "), "{fine}");
    let missing = session.run_text(&["open", &site.url("/missing")]);
    assert!(missing.starts_with("navigate: verified"), "{missing}");
    assert!(
        missing.contains("The server answered this page with HTTP 404."),
        "{missing}"
    );
    let back = session.run_text(&["open", &site.url("/fine")]);
    assert!(!back.contains("HTTP "), "{back}");
}
