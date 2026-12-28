#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::{json, Value};
use support::{Reply, Session, Site};

const LOGIN: &str = r#"<html><head><title>Login</title></head><body>
<form onsubmit="return false">
  <label for=email>Email</label><input id=email type=email>
  <label for=password>Password</label><input id=password type=password>
  <button type=button onclick="location.href='/account?user='+encodeURIComponent(document.querySelector('#email').value)">Sign in</button>
</form>
</body></html>"#;

const ACCOUNT: &str =
    r"<html><head><title>Account</title></head><body><h1>Welcome</h1></body></html>";

fn route(path: &str) -> Option<Reply> {
    if path == "/login" {
        Reply::html(LOGIN)
    } else if path.starts_with("/account") {
        Reply::html(ACCOUNT)
    } else {
        Reply::not_found()
    }
}

fn target(view: &Value, name: &str) -> String {
    view["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["name"] == name)
        .unwrap_or_else(|| panic!("no control named {name}: {view}"))["target"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
#[ignore = "requires Chrome; records a flow and replays it in the same session"]
fn a_recorded_flow_replays_and_a_broken_one_stops_with_context() {
    let session = Session::agent("script-cli");
    let site = Site::start(route);
    let login = site.url("/login");
    let script = session.directory.path().join("login.yaml");
    let script_arg = script.to_string_lossy().into_owned();

    session.run(&["open", &login]);
    let view = session.run(&["view"]);
    session.run(&["fill", &target(&view, "Email"), "ada@example.com"]);
    session.run(&["fill", "label:Password", "hunter2-secret"]);
    session.run(&["eval", "document.title"]);
    let expect = json!({"kind": "url", "value": "/account", "contains": true}).to_string();
    session.run(&["--expect", &expect, "click", &target(&view, "Sign in")]);

    let shown = session.run(&["script", "show"]);
    let steps = shown["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 4, "{shown}");
    assert_eq!(steps[1]["action"]["value"], "<15 characters>");
    assert!(!shown.to_string().contains("hunter2"));

    let saved = session.run(&["script", "save", &script_arg, "--name", "Login"]);
    assert_eq!(saved["params"], json!(["email", "password"]));
    let yaml = std::fs::read_to_string(&script).unwrap();
    assert!(!yaml.contains("hunter2"), "{yaml}");
    assert!(yaml.contains("name: Sign in"), "{yaml}");
    assert!(yaml.contains("role: textbox"), "{yaml}");
    eoka_runner::Config::parse_with_params(
        &yaml,
        &eoka_runner::Params::new()
            .set("email", "x")
            .set("password", "y"),
    )
    .unwrap();

    session.run(&["open", "about:blank"]);
    let replayed = session.run(&[
        "script",
        "run",
        &script_arg,
        "--param",
        "email=grace@example.com",
        "--param",
        "password=pw",
    ]);
    assert_eq!(replayed["completed"], 4, "{replayed}");
    let info = session.run(&["info"]);
    assert!(
        info["url"]
            .as_str()
            .unwrap()
            .contains("/account?user=grace%40example.com"),
        "{info}"
    );
    let rerecorded = session.run(&["script", "show"]);
    assert_eq!(rerecorded["steps"].as_array().unwrap().len(), 4);

    let mut broken: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
    let click = &mut broken["actions"][2]["perform"];
    click["action"]["target"]["query"]["name"] = "Sign up".into();
    click["options"]["missing_target_ms"] = 1000.into();
    let broken_path = session.directory.path().join("broken.yaml");
    std::fs::write(&broken_path, serde_yaml::to_string(&broken).unwrap()).unwrap();
    let broken_arg = broken_path.to_string_lossy().into_owned();
    let healed = session.run(&[
        "script",
        "run",
        &broken_arg,
        "--param",
        "email=a@b.c",
        "--param",
        "password=pw",
    ]);
    assert_eq!(healed["completed"], 4, "{healed}");
    assert_eq!(healed["retargeted"][0]["step"], 4, "{healed}");
    assert_eq!(healed["retargeted"][0]["recorded"], "role:button:Sign up");

    broken["actions"][2]["perform"]
        .as_mapping_mut()
        .unwrap()
        .remove("fallback");
    std::fs::write(&broken_path, serde_yaml::to_string(&broken).unwrap()).unwrap();
    let (output, report, _) = session.output(&[
        "script",
        "run",
        &broken_arg,
        "--param",
        "email=a@b.c",
        "--param",
        "password=pw",
    ]);
    assert!(!output.status.success(), "{report}");
    assert_eq!(report["ok"], false);
    assert_eq!(report["error_detail"]["code"], "script_step_failed");
    let data = &report["data"];
    assert_eq!(data["completed"], 3, "{report}");
    assert_eq!(data["failed_step"]["index"], 4);
    assert_eq!(data["failed_step"]["action"], "click");
    assert_eq!(data["failed_step"]["locator"], "role:button:Sign up");
    assert_eq!(data["failed_step"]["error"]["code"], "target_unavailable");
    let message = data["failed_step"]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("role:button:Sign up matched nothing")
            && message.contains("button controls on the page now"),
        "{message}"
    );
    assert_eq!(data["remaining"], json!([]));
    assert!(target(&data["observation"], "Sign in").starts_with('@'));
    assert!(data["next"]
        .as_str()
        .unwrap()
        .contains(&format!("script save {broken_arg}")));
    assert_eq!(data["status"], "not_dispatched", "{report}");

    let partial = session.run(&["script", "show"]);
    assert_eq!(partial["steps"].as_array().unwrap().len(), 3);
}

#[test]
#[ignore = "requires Chrome; a kept script is listed on its site and runs by name"]
fn a_kept_script_is_offered_on_its_site_and_runs_by_name() {
    let session = Session::agent("script-kept");
    let site = Site::start(route);
    let login = site.url("/login");

    session.run(&["open", &login]);
    session.run(&["fill", "label:Email", "ada@example.com"]);
    session.run(&["fill", "label:Password", "hunter2-secret"]);
    let expect = json!({"kind": "url", "value": "/account", "contains": true}).to_string();
    session.run(&["--expect", &expect, "click", "role:button:Sign in"]);
    let kept = session.run(&["script", "save", "--name", "Log in"]);
    assert_eq!(kept["kept"], "log-in", "{kept}");
    assert_eq!(kept["path"], Value::Null, "{kept}");
    let library = session.state_dir().join("scripts").join("log-in.yaml");
    assert!(!std::fs::read_to_string(&library)
        .unwrap()
        .contains("hunter2"));

    let listed = session.run(&["script", "list", "--url", &site.url("/elsewhere")]);
    assert_eq!(listed["scripts"][0]["name"], "log-in", "{listed}");
    assert_eq!(listed["scripts"][0]["params"], json!(["email", "password"]));
    assert_eq!(
        session.run(&["script", "list", "--url", "https://other.test/"])["scripts"],
        json!([])
    );

    let agent = Session::new("script-kept-agent")
        .flags(&["--agent"])
        .env(eoka_protocol::env::STATE_DIR, session.state_dir().display());
    let opened = agent.run_text(&["--headless", "open", &login]);
    assert!(
        opened.contains("kept scripts for this site")
            && opened.contains("log-in \"Log in\" starts at")
            && opened.contains("params: email, password"),
        "{opened}"
    );
    let ran = agent.run_text(&[
        "script",
        "run",
        "log-in",
        "--param",
        "email=grace@example.com",
        "--param",
        "password=pw",
    ]);
    assert!(
        ran.starts_with("Ran 4 steps of log-in (Log in).\n"),
        "{ran}"
    );
    assert!(ran.contains("Account | "), "{ran}");
    assert!(ran.contains("# Welcome"), "{ran}");

    let (output, missing, _) = session.output(&["script", "run", "checkout"]);
    assert!(!output.status.success());
    assert!(
        missing.to_string().contains("kept scripts: log-in"),
        "{missing}"
    );
}

const NEWSLETTER: &str = r#"<html><head><title>News</title></head><body>
<form id=f><label>Email<input name=email></label><button>Subscribe</button></form>
<p id=status role=status>Not subscribed</p>
<script>f.onsubmit=e=>{e.preventDefault();if(confirm("Subscribe "+f.email.value+"?"))document.querySelector('[role=status]').textContent="Subscribed "+f.email.value}</script>
</body></html>"#;

fn newsletter(path: &str) -> Option<Reply> {
    if path == "/news" {
        Reply::html(NEWSLETTER)
    } else {
        Reply::not_found()
    }
}

#[test]
#[ignore = "requires Chrome; a dialog answered by hand replays without a hand-back"]
fn a_dialog_answered_during_a_step_is_answered_again_on_replay() {
    let session = Session::agent("script-dialog");
    let site = Site::start(newsletter);
    session.run(&["open", &site.url("/news")]);
    session.run(&["fill", "label:Email", "ada@example.com"]);
    let step = json!({
        "action": {"kind": "click", "target": "role:button:Subscribe"},
        "expect": {"kind": "text", "target": {"query": {"kind": "role", "role": "status"}}, "value": "Subscribed", "contains": true}
    })
    .to_string();
    let (output, opened, _) = session.output(&["step", &step]);
    assert_eq!(output.status.code(), Some(3), "{opened}");
    let operation = opened["data"]["operation_id"].as_str().unwrap().to_owned();
    session.run(&["dialog", "accept"]);
    let finished = session.run(&["operations", "wait", &operation]);
    assert_eq!(finished["status"], "verified_complete", "{finished}");
    let kept = session.run(&["script", "save", "--name", "Subscribe"]);
    assert_eq!(kept["kept"], "subscribe");
    let yaml = std::fs::read_to_string(session.state_dir().join("scripts").join("subscribe.yaml"))
        .unwrap();
    assert!(yaml.contains("dialog: accept"), "{yaml}");

    session.run(&["open", "about:blank"]);
    let replayed = session.run(&[
        "script",
        "run",
        "subscribe",
        "--param",
        "email=grace@example.com",
    ]);
    assert_eq!(replayed["completed"], 3, "{replayed}");
    let text = session.run(&["text"]);
    assert!(
        text.as_str()
            .unwrap()
            .contains("Subscribed grace@example.com"),
        "{text}"
    );
}

const RESULTS: &str = r#"<html><head><title>Results</title></head><body>
<a href="/account">Account 1,321,528,187 downloads</a>
</body></html>"#;

fn results(path: &str) -> Option<Reply> {
    if path == "/results" {
        Reply::html(RESULTS)
    } else {
        route(path)
    }
}

#[test]
#[ignore = "requires Chrome; a new tab and a link whose text changes still replay"]
fn a_new_tab_is_recorded_and_a_link_replays_by_its_href() {
    let session = Session::agent("script-tab-link");
    let site = Site::start(results);
    session.run(&["open", &site.url("/login")]);
    session.run(&["tab", "new", &site.url("/results")]);
    let view = session.run(&["view"]);
    let expect = json!({"kind": "url", "value": "/account", "contains": true}).to_string();
    session.run(&[
        "--expect",
        &expect,
        "click",
        &target(&view, "Account 1,321,528,187 downloads"),
    ]);
    let shown = session.run(&["script", "show"]);
    let steps = shown["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3, "{shown}");
    assert_eq!(steps[1]["step"], "goto", "{shown}");
    assert_eq!(steps[1]["url"], site.url("/results"), "{shown}");
    let script = session.directory.path().join("results.yaml");
    let script_arg = script.to_string_lossy().into_owned();
    session.run(&["script", "save", &script_arg]);
    let yaml = std::fs::read_to_string(&script).unwrap();
    assert!(yaml.contains(r#"css:a[href="/account"]"#), "{yaml}");
    let mut changed: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
    changed["actions"][1]["perform"]["action"]["target"]["query"]["name"] =
        "Account 1,321,530,002 downloads".into();
    std::fs::write(&script, serde_yaml::to_string(&changed).unwrap()).unwrap();
    session.run(&["open", "about:blank"]);
    let replayed = session.run(&["script", "run", &script_arg]);
    assert_eq!(replayed["completed"], 3, "{replayed}");
    assert_eq!(replayed["retargeted"][0]["step"], 3, "{replayed}");
}

const PROFILE: &str = r#"<html><head><title>Profile</title></head><body>
<label>Nickname<input id=nickname></label><label>City<input id=city></label><button id=save>Save</button><p role=status>Not saved</p>
<script>
let kept = {}, timer, moves = 0;
const status = document.querySelector("[role=status]");
onmousemove = () => moves++;
oninput = event => { clearTimeout(timer); timer = setTimeout(() => { kept[event.target.id] = event.target.value; }, 400); };
save.onclick = () => { status.textContent = `Saved ${kept.nickname} of ${kept.city}`; };
</script></body></html>"#;

fn profile(path: &str) -> Option<Reply> {
    if path == "/profile" {
        Reply::html(PROFILE)
    } else {
        Reply::not_found()
    }
}

#[test]
#[ignore = "requires Chrome; --fast replays at machine speed and a page that reads fields late still gets them"]
fn a_fast_run_skips_the_human_pace_but_not_the_pages_reaction() {
    let session = Session::agent("script-fast");
    let site = Site::start(profile);
    session.run(&["open", &site.url("/profile")]);
    session.run(&["fill", "label:Nickname", "ada"]);
    session.run(&["fill", "label:City", "rome"]);
    let expect =
        json!({"kind": "text", "target": "css:[role=status]", "value": "Saved", "contains": true})
            .to_string();
    session.run(&["--expect", &expect, "click", "role:button:Save"]);
    session.run(&["script", "save", "--name", "Profile"]);
    let library = session.state_dir().join("scripts");
    let yaml = std::fs::read_to_string(library.join("profile.yaml")).unwrap();
    let replay = |name: &str, fast: bool| {
        let mut args = vec![
            "script",
            "run",
            name,
            "--param",
            "nickname=bob",
            "--param",
            "city=oslo",
        ];
        args.extend(fast.then_some("--fast"));
        let replayed = session.run(&args);
        assert_eq!(replayed["completed"], 4, "{replayed}");
        let status = session.run(&["eval", "status.textContent"]);
        (status, session.run(&["eval", "moves"]).as_u64().unwrap())
    };

    let (saved, moves) = replay("profile", true);
    assert_eq!(saved, "Saved bob of oslo");
    assert!(moves <= 2, "{moves} pointer moves");
    session.run(&["script", "save", "--name", "Again"]);
    let again = std::fs::read_to_string(library.join("again.yaml")).unwrap();
    assert!(again.contains("kind: click"), "{again}");
    assert!(
        !again.contains("pace:") && !again.contains("input_mode:"),
        "{again}"
    );

    let (_, moves) = replay("profile", false);
    assert!(moves > 5, "{moves} pointer moves");

    assert!(yaml.contains("kind: click"), "{yaml}");
    std::fs::write(
        library.join("own-pace.yaml"),
        yaml.replace("kind: click", "kind: click\n      pace: human")
            .replace("kind: fill", "kind: fill\n      input_mode: human"),
    )
    .unwrap();
    let (_, moves) = replay("own-pace", true);
    assert!(moves > 5, "{moves} pointer moves");
}

const CARD: &str = r#"<html><head><title>Pay</title></head><body><h1>Pay</h1>
<input id=card oninput="this.value=this.value.replace(/\D/g,'').replace(/(.{4})(?=.)/g,'$1-')">
<input id=zip></body></html>"#;

#[test]
#[ignore = "requires Chrome; saves a flow whose reformatted fill never verified"]
fn a_saved_flow_names_the_fill_that_never_verified() {
    let session = Session::agent("left-out-cli");
    let site = Site::start(|path| (path == "/pay").then(|| Reply::html(CARD)).flatten());
    session.run(&["open", &site.url("/pay")]);
    let (_, filled, _) = session.output(&["fill", "css:#card", "12345678"]);
    assert_eq!(filled["error_detail"]["code"], "value_mismatch", "{filled}");
    session.run(&["fill", "css:#zip", "94105"]);
    let script = session.directory.path().join("pay.yaml");
    let saved = session.run(&["script", "save", &script.to_string_lossy()]);
    assert_eq!(saved["steps"], 2, "{saved}");
    assert_eq!(saved["warnings"].as_array().unwrap().len(), 1, "{saved}");
    let warning = saved["warnings"][0].as_str().unwrap();
    assert!(
        warning.starts_with("fill css:#card (after step 1) was sent but ended in value_mismatch"),
        "{warning}"
    );
}

const STOCK: &str = r#"<title>Stock</title><button>Help</button><div id=list></div><p id=done></p><button>Help</button><script>
const [row, cell] = location.pathname === "/table" ? ["tr", "td"] : ["div", "span"];
const rows = JSON.parse(localStorage.names || "[]").map(name => `<${row} class=item><${cell}><input type=checkbox></${cell}><${cell}>${name}</${cell}><${cell}>$40</${cell}><${cell}><button onclick="done.textContent='Deleted ${name}'">Delete</button></${cell}></${row}>`).join("");
list.innerHTML = row === "tr" ? `<table>${rows}</table>` : rows;
</script>"#;

fn set_stock(session: &Session, names: &[&str]) {
    session.run(&[
        "eval",
        &format!("localStorage.names = {}", json!(json!(names).to_string())),
    ]);
}

fn nth_target(view: &Value, role: &str, nth: usize) -> String {
    view["controls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|control| control["role"] == role)
        .nth(nth)
        .unwrap()["target"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn deleted(session: &Session) -> Value {
    session.run(&["eval", "document.querySelector('#done').textContent"])
}

#[test]
#[ignore = "requires Chrome; a saved step in a list acts on its own row or on none"]
fn a_step_in_a_list_replays_on_the_same_row_or_not_at_all() {
    let session = Session::agent("script-rows");
    let site = Site::start(|_| Reply::html(STOCK));
    for path in ["/table", "/cards"] {
        session.run(&["open", &site.url(path)]);
        set_stock(&session, &["Desk 1", "Chair 2", "Lamp 3"]);
        session.run(&["script", "clear"]);
        session.run(&["open", &site.url(path)]);
        let view = session.run(&["view"]);
        let tick = json!({"action": {"kind": "click", "target": nth_target(&view, "checkbox", 2)}});
        session.run(&["step", &tick.to_string()]);
        let expect = json!({"kind": "text", "target": "css:#done", "value": "Deleted Lamp 3"});
        session.run(&[
            "--expect",
            &expect.to_string(),
            "click",
            &nth_target(&view, "button", 3),
        ]);
        let script = session.directory.path().join("delete.yaml");
        let script = script.to_string_lossy().into_owned();
        let saved = session.run(&["script", "save", &script, "--name", "Delete"]);
        assert_eq!(saved["warnings"], json!([]), "{path}: {saved}");

        set_stock(&session, &["Newest 0", "Desk 1", "Chair 2", "Lamp 3"]);
        let replayed = session.run(&["script", "run", &script]);
        assert_eq!(replayed["completed"], 3, "{path}: {replayed}");
        assert_eq!(deleted(&session), "Deleted Lamp 3", "{path}");
        let shown = session.run(&["script", "show"]);
        assert_eq!(shown["steps"][2]["row"], json!(["Lamp 3", "$40"]));
        assert_eq!(shown["steps"][2]["unstable"], Value::Null, "{shown}");

        for (names, said) in [
            (&["Desk 1", "Chair 2", "Lamp 30"][..], "\"Lamp 30\""),
            (&["Lamp 3", "Chair 2", "Lamp 3"][..], "2 rows"),
        ] {
            set_stock(&session, names);
            let mut quick: serde_yaml::Value =
                serde_yaml::from_str(&std::fs::read_to_string(&script).unwrap()).unwrap();
            let steps = quick["actions"].as_sequence_mut().unwrap();
            steps.remove(0);
            steps[0]["perform"]["options"]["missing_target_ms"] = 300.into();
            let changed = session.directory.path().join("changed.yaml");
            std::fs::write(&changed, serde_yaml::to_string(&quick).unwrap()).unwrap();
            let changed = changed.to_string_lossy().into_owned();
            let (output, report, _) = session.output(&["script", "run", &changed]);
            assert!(!output.status.success(), "{path}: {report}");
            let failed = &report["data"]["failed_step"];
            assert_eq!(failed["status"], "not_dispatched", "{path}: {report}");
            assert_eq!(failed["error"]["code"], "target_unavailable");
            let message = failed["error"]["message"].as_str().unwrap();
            assert!(message.contains(said), "{path}: {message}");
            assert_eq!(deleted(&session), "", "{path}");
        }
    }
}

#[test]
#[ignore = "requires Chrome; a step picked by position says so, and older scripts still run"]
fn a_step_saved_by_position_says_so_and_still_runs() {
    let session = Session::agent("script-position");
    let site = Site::start(|_| {
        Reply::html("<title>Help</title><header><button onclick=\"done.textContent='top'\">Help</button></header><p id=done></p><footer><button onclick=\"done.textContent='bottom'\">Help</button></footer>")
    });
    session.run(&["open", &site.url("/")]);
    let view = session.run(&["view"]);
    session.run(&[
        "--expect",
        &json!({"kind": "text", "target": "css:#done", "value": "bottom"}).to_string(),
        "click",
        &nth_target(&view, "button", 1),
    ]);
    let script = session.directory.path().join("help.yaml");
    let script = script.to_string_lossy().into_owned();
    let saved = session.run(&["script", "save", &script]);
    let warning = saved["warnings"][0].as_str().unwrap();
    assert!(
        warning.contains("role:button:Help [match 2] by its position"),
        "{warning}"
    );
    let replayed = session.run(&["script", "run", &script]);
    assert_eq!(replayed["completed"], 2, "{replayed}");
    assert_eq!(deleted(&session), "bottom");
}

const REQUESTS: &str = r#"<html><head><title>Requests</title></head><body>
<h1>Request from Ava</h1><button id=ok>Approve</button><p id=log></p>
<script>
const waiting = ["Ava", "Bob", "Cy"], done = [];
fetch("/forever");
ok.onclick = async () => {
  const name = waiting[0];
  await fetch("/slow", { method: "POST" });
  done.push(name);
  log.textContent = `Approved ${done.join(", ")}`;
  waiting.shift();
  document.querySelector("h1").textContent = `Request from ${waiting[0]}`;
};
</script></body></html>"#;

const ORDER: &str = r#"<html><head><title>Order</title></head><body>
<h1>Your basket</h1><button id=next>Next</button><p id=out></p>
<script>
let step = 1, checks = 0;
next.onclick = async () => {
  if (step === 2) { out.textContent = `Ordered after ${checks} check`; return; }
  checks += 1;
  out.textContent = "Checking";
  await fetch("/slow", { method: "POST" });
  step = 2;
  next.textContent = "Place order";
};
</script></body></html>"#;

const REPORTS: &str = r#"<html><head><title>Reports</title></head><body>
<h1>Reports</h1><a href="/report/7" target=_blank>Open report</a>
<button onclick="out.textContent='Approved all reports'">Approve</button><p id=out></p></body></html>"#;

const REPORT: &str = r#"<html><head><title>Report 7</title></head><body>
<h1>Report 7</h1><button onclick="out.textContent='Approved report 7'">Approve</button><p id=out></p></body></html>"#;

const ANSWERED_LATE: std::time::Duration = std::time::Duration::from_millis(1500);

fn office(path: &str) -> Option<Reply> {
    match path {
        "/requests" => Reply::html(REQUESTS),
        "/order" => Reply::html(ORDER),
        "/reports" => Reply::html(REPORTS),
        "/report/7" => Reply::html(REPORT),
        "/slow" => {
            std::thread::sleep(ANSWERED_LATE);
            Reply::html("done")
        }
        "/forever" => None,
        _ => Reply::not_found(),
    }
}

fn explore(session: &Session, name: &str) {
    let view = session.run(&["view"]);
    let step = json!({
        "action": {"kind": "click", "target": target(&view, name)},
        "mode": "explore"
    });
    session.output(&["step", &step.to_string()]);
}

fn expecting_text(session: &Session, name: &str, text: &str) {
    let view = session.run(&["view"]);
    let expect = json!({"kind": "visible", "target": format!("text:{text}")}).to_string();
    session.run(&["--expect", &expect, "click", &target(&view, name)]);
}

#[test]
#[ignore = "requires Chrome; a click recorded without an expectation waits for the server's answer"]
fn a_click_without_an_expectation_replays_its_answer_before_the_next_step() {
    let session = Session::agent("script-answers");
    let site = Site::start(office);
    session.run(&["open", &site.url("/requests")]);
    explore(&session, "Approve");
    session.run(&["wait", "--text", "Request from Bob"]);
    explore(&session, "Approve");
    session.run(&["wait", "--text", "Request from Cy"]);
    session.run(&["script", "save", "--name", "Approvals"]);
    let replayed = session.run(&["script", "run", "approvals", "--fast"]);
    assert_eq!(replayed["completed"], 3, "{replayed}");
    assert_eq!(
        session.run(&["eval", "log.textContent"]),
        "Approved Ava, Bob"
    );
}

#[test]
#[ignore = "requires Chrome; a fallback locator waits for the server's answer"]
fn a_fallback_is_not_tried_on_the_page_that_is_about_to_change() {
    let session = Session::agent("script-early-fallback");
    let site = Site::start(office);
    session.run(&["open", &site.url("/order")]);
    expecting_text(&session, "Next", "Checking");
    session.run(&["wait", "--text", "Place order"]);
    expecting_text(&session, "Place order", "Ordered");
    session.run(&["script", "save", "--name", "Order"]);
    let yaml = std::fs::read_to_string(session.state_dir().join("scripts/order.yaml")).unwrap();
    assert!(yaml.contains("css:#next"), "{yaml}");
    let replayed = session.run(&["script", "run", "order", "--fast"]);
    assert_eq!(replayed["completed"], 3, "{replayed}");
    assert!(replayed.get("retargeted").is_none(), "{replayed}");
    assert_eq!(
        session.run(&["eval", "out.textContent"]),
        "Ordered after 1 check"
    );
}

fn tab_titled(session: &Session, title: &str) -> String {
    let tabs = session.run(&["tab", "list"]);
    let listed = tabs.as_str().unwrap();
    let line = listed.lines().find(|line| line.ends_with(title)).unwrap();
    line.split(['[', ']']).nth(1).unwrap().to_owned()
}

#[test]
#[ignore = "requires Chrome; replays work in a tab that a click opened"]
fn work_in_a_tab_a_click_opened_replays_in_that_tab() {
    let session = Session::agent("script-new-tab");
    let site = Site::start(office);
    session.run(&["open", &site.url("/reports")]);
    explore(&session, "Open report");
    session.run(&["tab", "switch", &tab_titled(&session, "Report 7")]);
    expecting_text(&session, "Approve", "Approved report 7");
    session.run(&["script", "save", "--name", "Report"]);
    let yaml = std::fs::read_to_string(session.state_dir().join("scripts/report.yaml")).unwrap();
    assert!(yaml.contains("destination: new_tab"), "{yaml}");

    session.run(&["tab", "switch", &tab_titled(&session, "Reports")]);
    let replayed = session.run(&["script", "run", "report", "--fast"]);
    assert_eq!(replayed["completed"], 3, "{replayed}");
    assert_eq!(
        session.run(&["eval", "out.textContent"]),
        "Approved report 7"
    );
    session.run(&["tab", "switch", &tab_titled(&session, "Reports")]);
    assert_eq!(session.run(&["eval", "out.textContent"]), "");
}

#[test]
#[ignore = "requires Chrome; refuses to save steps replay would run in the wrong tab"]
fn a_step_in_a_tab_no_step_leads_to_is_not_saved() {
    let session = Session::agent("script-stranded");
    let site = Site::start(office);
    session.run(&["open", &site.url("/reports")]);
    session.run(&["tab", "new", &site.url("/report/7")]);
    expecting_text(&session, "Approve", "Approved report 7");
    session.run(&["tab", "switch", &tab_titled(&session, "Reports")]);
    expecting_text(&session, "Approve", "Approved all reports");
    let (output, refused, _) = session.output(&["script", "save", "--name", "Mixed"]);
    assert!(!output.status.success(), "{refused}");
    assert_eq!(refused["error_detail"]["code"], "script_not_saved");
    assert!(
        refused.to_string().contains("step 4 ran in another tab"),
        "{refused}"
    );
    let saved = session.run(&["script", "save", "--name", "Mixed", "--allow-unstable"]);
    assert!(
        saved["warnings"]
            .to_string()
            .contains("step 4 ran in another tab"),
        "{saved}"
    );
    session.run(&["script", "save", "--name", "Tail", "--from-step", "4"]);
}

const LETTER: &str = r#"<html><head><title>Letter</title></head><body>
<h1>Letter</h1><p>
<script>
const renamed = localStorage.renamed ? " and send to customer" : "";
document.write(`<button id=${renamed ? "send" : "keep"} onclick="out.textContent=this.textContent">Save${renamed}</button>`);
</script></p><p id=out></p></body></html>"#;

#[test]
#[ignore = "requires Chrome; a saved name matches only the whole name"]
fn a_saved_name_does_not_press_a_button_whose_name_only_contains_it() {
    let session = Session::agent("script-exact-name");
    let site = Site::start(|path| (path == "/letter").then(|| Reply::html(LETTER)).flatten());
    session.run(&["open", &site.url("/letter")]);
    let expect = json!({"kind": "text", "target": "css:#out", "value": "Save", "contains": true})
        .to_string();
    let view = session.run(&["view"]);
    session.run(&["--expect", &expect, "click", &target(&view, "Save")]);
    session.run(&["script", "save", "--name", "Letter"]);
    let replayed = session.run(&["script", "run", "letter", "--fast"]);
    assert_eq!(replayed["completed"], 2, "{replayed}");

    session.run(&["eval", "localStorage.renamed = 1"]);
    let (output, stopped, _) = session.output(&["script", "run", "letter", "--fast"]);
    assert!(!output.status.success(), "{stopped}");
    assert_eq!(stopped["error_detail"]["code"], "script_step_failed");
    assert_eq!(session.run(&["eval", "out.textContent"]), "");
}
