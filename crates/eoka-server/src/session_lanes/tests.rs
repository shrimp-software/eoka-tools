use super::*;
use serde_json::{json, Value};
use std::collections::HashMap;

fn request(cmd: &str, args: Value) -> Request {
    eoka_protocol::request_from_cmd(cmd, args).unwrap_or_else(|error| panic!("{cmd}: {error}"))
}

fn admission(cmd: &str, args: Value) -> Admission {
    Admission::of(&request(cmd, args), Some("tab"))
}

fn page(tab: &str) -> Admission {
    Admission {
        lane: Lane::Page(tab.to_owned()),
        apart: true,
        overtakes: Overtakes::Nothing,
    }
}

fn waiting(tab: &str) -> Admission {
    Admission::of(&request("wait", json!({"text": "Done"})), Some(tab))
}

fn click(tab: &str) -> Admission {
    Admission::of(&request("click", json!({"target": "Go"})), Some(tab))
}

fn read(tab: &str) -> Admission {
    Admission::of(&Request::Text, Some(tab))
}

fn fetch(tab: &str) -> Admission {
    Admission::of(
        &request("fetch", json!({"url": "https://a.test/"})),
        Some(tab),
    )
}

async fn starts(place: Place) -> Pass {
    tokio::time::timeout(Duration::from_secs(5), place.ready())
        .await
        .expect("the call starts")
}

async fn waits(place: Place) -> bool {
    tokio::time::timeout(Duration::from_millis(20), place.ready())
        .await
        .is_err()
}

fn lanes_of(cases: Vec<(&str, Value, Lane)>, apart: bool) {
    for (cmd, args, lane) in cases {
        let admission = admission(cmd, args.clone());
        assert_eq!(
            (admission.lane, admission.apart),
            (lane, apart),
            "{cmd} {args}"
        );
    }
}

#[test]
fn only_fetches_that_read_overlap_and_any_other_runs_alone() {
    let get = json!({"url": "https://a.test/"});
    let head = json!({"url": "https://a.test/", "method": "head"});
    lanes_of(
        vec![
            ("fetch", get, Lane::PageFetch("tab".into())),
            ("fetch", head, Lane::PageFetch("tab".into())),
        ],
        true,
    );
    for method in ["POST", "put", "PATCH", "DELETE", "OPTIONS", "QUERY"] {
        let fetch = json!({"url": "https://a.test/", "method": method});
        for tab in [Some("tab"), None] {
            let admission = Admission::of(&request("fetch", fetch.clone()), tab);
            assert_eq!(admission, Admission::whole_session(), "{method}");
        }
    }
}

#[test]
fn answering_a_dialog_waits_for_nothing() {
    lanes_of(
        vec![
            ("dialog_accept", json!({}), Lane::Independent),
            ("dialog_dismiss", json!({}), Lane::Independent),
        ],
        false,
    );
}

#[test]
fn reads_and_waits_leave_the_turn_and_other_page_calls_hold_it() {
    let tab = || Lane::Page("tab".into());
    lanes_of(
        vec![
            (
                "wait",
                json!({"text": "Done"}),
                Lane::PageLook("tab".into()),
            ),
            (
                "network_wait",
                json!({"pattern": "/api"}),
                Lane::PageLook("tab".into()),
            ),
            ("wait", json!({"ms": 100}), tab()),
            ("wait", json!({"load": "networkidle"}), tab()),
            ("text", json!({}), Lane::PageRead("tab".into())),
            ("snapshot", json!({}), tab()),
        ],
        true,
    );
    lanes_of(
        vec![
            ("agent_observe", json!({}), tab()),
            ("click", json!({"target": "Go"}), tab()),
            ("eval", json!({"code": "1"}), tab()),
            ("open", json!({"url": "https://a.test/"}), tab()),
        ],
        false,
    );
}

#[test]
fn only_waits_and_calls_that_act_on_the_page_run_beside_a_wait() {
    let id = "11111111-1111-4111-8111-111111111111";
    let command =
        |name: &str| json!({"operation_id": id, "command": name, "arguments": {"target": "Go"}});
    for (cmd, args) in [
        ("wait", json!({"text": "Done"})),
        ("wait", json!({"ms": 100})),
        ("network_wait", json!({"pattern": "/api"})),
        ("exec", json!({"code": "go()"})),
        ("open", json!({"url": "https://a.test/"})),
        ("click", json!({"target": "Go"})),
        ("dblclick", json!({"target": "Go"})),
        ("fill", json!({"target": "Name", "text": "Ada"})),
        ("reload", json!({})),
        ("scroll", json!({"target": "Go"})),
        ("mouse_down", json!({"x": 1, "y": 1, "button": "left"})),
        ("action_command", command("click")),
        ("action_command", command("dblclick")),
        (
            "action_perform",
            json!({"operation_id": id, "action": {"kind": "reload"}}),
        ),
        ("agent_step", json!({"action": {"kind": "back"}})),
    ] {
        let overtakes = admission(cmd, args.clone()).overtakes;
        assert_eq!(overtakes, Overtakes::Waits, "{cmd} {args}");
    }
    for (cmd, args) in [
        ("eval", json!({"code": "1"})),
        ("fetch", json!({"url": "https://a.test/"})),
        ("text", json!({})),
        ("snapshot", json!({})),
        ("agent_observe", json!({})),
        ("tab_close", json!({"tab_id": "tab"})),
        ("cookies", json!({})),
        ("close", json!({})),
        ("action_command", command("download_start")),
    ] {
        let overtakes = admission(cmd, args.clone()).overtakes;
        assert_eq!(overtakes, Overtakes::Nothing, "{cmd} {args}");
    }
}

#[tokio::test]
async fn a_wait_starts_in_order_and_then_lets_the_page_move_on() {
    let lanes = SessionLanes::default();
    let read = starts(lanes.enter(page("a"), "text")).await;
    let mut wait = lanes.enter(waiting("a"), "wait");
    let mut acting = lanes.enter(click("a"), "click");
    let reading = lanes.enter(page("a"), "text");
    assert!(wait.started.try_recv().is_err(), "the wait overtook a read");
    drop(read);
    let wait = starts(wait).await;
    assert!(
        acting.started.try_recv().is_err(),
        "a click ran before the wait looked"
    );
    let occupant = |admission: &Admission| lanes.occupant(Some(admission)).map(|(name, _)| name);
    assert_eq!(occupant(&click("a")).as_deref(), Some("wait"));
    let turn = wait.turn();
    let looked = turn.leave_once_wanted(std::future::pending::<()>(), async { true });
    let clicked = tokio::select! {
        () = looked => unreachable!(),
        clicked = starts(acting) => clicked,
    };
    assert_eq!(occupant(&page("a")).as_deref(), Some("wait"));
    drop(clicked);
    assert_eq!(occupant(&click("a")), None);
    assert!(waits(lanes.enter(Admission::whole_session(), "close")).await);
    drop(wait);
    starts(reading).await;
}

fn script(tab: &str, argument: u64) -> Admission {
    let call = json!({"function": true, "code": "n => n", "arguments": [argument]});
    Admission::of(&request("eval", call), Some(tab))
}

#[test]
fn only_functions_that_leave_the_page_alone_run_beside_each_other() {
    assert_eq!(script("a", 1), script("a", 2));
    assert!(matches!(script("a", 1).lane, Lane::PageScript(..)));
    for call in [
        json!({"function": true, "code": "n => n"}),
        json!({"code": "n => n", "arguments": [1]}),
        json!({"code": "1"}),
        json!({"function": true, "code": "n => n", "arguments": [1], "raw": true}),
        json!({"function": true, "code": "async id => { document.getElementById(id).click(); await 0; return document.title }", "arguments": ["a"]}),
        json!({"function": true, "code": "url => fetch(url, {method: 'POST'})", "arguments": ["/a"]}),
    ] {
        let admission = admission("eval", call.clone());
        assert_eq!(admission.lane, Lane::Page("tab".into()), "{call}");
        assert!(!admission.runs_apart(), "{call}");
    }
}

#[tokio::test]
async fn scripts_of_one_function_overlap_and_every_other_call_waits_for_them() {
    let lanes = SessionLanes::default();
    let first = starts(lanes.enter(script("a", 1), "eval")).await;
    let mut second = lanes.enter(script("a", 2), "eval");
    assert!(
        second.started.try_recv().is_err(),
        "a script began too soon"
    );
    first.turn().leave();
    let second = starts(second).await;
    let of = |cmd: &str, args: Value, tab: &str| Admission::of(&request(cmd, args), Some(tab));
    let mut held = Vec::new();
    for admission in [
        read("a"),
        read("b"),
        click("b"),
        waiting("b"),
        fetch("b"),
        script("b", 1),
        of("tab_switch", json!({"tab_id": "b"}), "a"),
        of("tab_new", json!({"url": "https://b.test/"}), "a"),
        of("tab_list", json!({}), "a"),
    ] {
        let occupant = lanes.occupant(Some(&admission)).map(|(name, _)| name);
        assert_eq!(occupant.as_deref(), Some("eval"), "{admission:?}");
        held.push(lanes.enter(admission, "held"));
    }
    drop(first);
    for place in &mut held {
        assert!(
            place.started.try_recv().is_err(),
            "a call overtook a script"
        );
    }
    starts(lanes.enter(of("dialog_accept", json!({}), "a"), "accept")).await;
    drop(second);
    for place in held.into_iter().take(5) {
        starts(place).await;
    }
}

#[tokio::test]
async fn any_number_of_waits_leaves_room_for_the_call_that_satisfies_them() {
    let lanes = SessionLanes::default();
    let mut passes = Vec::new();
    for _ in 0..MAX_APART * 3 {
        passes.push(starts(lanes.enter(waiting("a"), "wait")).await);
    }
    let acting = lanes.enter(click("a"), "click");
    for pass in &passes {
        pass.turn().leave();
    }
    starts(acting).await;
    starts(lanes.enter(fetch("b"), "fetch")).await;
}

#[test]
fn tab_commands_wait_only_for_the_tab_they_close() {
    lanes_of(
        vec![
            ("tab_new", json!({}), Lane::Independent),
            (
                "tab_new",
                json!({"url": "https://shop.a.test/"}),
                Lane::TabLoad("a.test".into()),
            ),
            ("tab_switch", json!({"tab_id": "other"}), Lane::Independent),
            ("tab_list", json!({}), Lane::Independent),
            (
                "tab_close",
                json!({"tab_id": "other"}),
                Lane::Page("other".into()),
            ),
        ],
        false,
    );
}

#[test]
fn session_wide_commands_run_alone() {
    for (cmd, args) in [
        ("close", json!({})),
        ("action_batch", json!({"actions": []})),
        ("script_run", json!({"name": "demo"})),
        ("intercept_list", json!({})),
        ("js_mode", json!({"mode": "block-all"})),
        ("network_record_start", json!({})),
        ("network_record_stop", json!({})),
        ("clear_cookies", json!({})),
        (
            "open",
            json!({"url": "https://a.test/", "load_state": "state.json"}),
        ),
    ] {
        assert_eq!(admission(cmd, args), Admission::whole_session(), "{cmd}");
    }
    assert_eq!(
        Admission::of(&Request::Shutdown, None),
        Admission::whole_session()
    );
}

#[tokio::test]
async fn a_refused_call_gives_its_place_back() {
    let lanes = SessionLanes::default();
    let running = starts(lanes.enter(fetch("a"), "fetch")).await;
    assert!(waits(lanes.enter(page("a"), "text")).await);
    let overlapping = starts(lanes.enter(fetch("a"), "fetch")).await;
    drop(running);
    drop(overlapping);
    starts(lanes.enter(page("a"), "text")).await;
}

#[tokio::test]
async fn a_call_dropped_after_its_turn_came_frees_the_lane() {
    let lanes = SessionLanes::default();
    drop(lanes.enter(page("a"), "text"));
    starts(lanes.enter(Admission::whole_session(), "close")).await;
}

#[tokio::test]
async fn the_occupant_is_the_call_that_delays_the_refused_one() {
    let lanes = SessionLanes::default();
    let _wait = starts(lanes.enter(page("a"), "wait")).await;
    let _read = starts(lanes.enter(page("b"), "read")).await;
    let occupant = |admission: &Admission| lanes.occupant(Some(admission)).map(|(name, _)| name);
    assert_eq!(occupant(&page("b")).as_deref(), Some("read"));
    assert_eq!(occupant(&page("a")).as_deref(), Some("wait"));
    assert_eq!(occupant(&page("c")), None);
    assert_eq!(
        occupant(&Admission::whole_session()).as_deref(),
        Some("wait")
    );
}

#[tokio::test]
async fn calls_beside_the_turn_are_bounded() {
    let lanes = SessionLanes::default();
    let mut running = Vec::new();
    for _ in 0..MAX_APART {
        running.push(starts(lanes.enter(fetch("a"), "fetch")).await);
    }
    assert!(waits(lanes.enter(fetch("a"), "fetch")).await);
    running.pop();
    starts(lanes.enter(fetch("a"), "fetch")).await;
}

async fn yields(times: u64) {
    for _ in 0..times {
        tokio::task::yield_now().await;
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Switch(u64),
    Fetch,
    Read,
    Write,
    Everything,
}

fn steps(random: &mut Random) -> Vec<Step> {
    (0..60)
        .map(|_| match random.below(12) {
            0..=3 => Step::Switch(random.below(4)),
            4..=6 => Step::Fetch,
            7..=8 => Step::Read,
            9..=10 => Step::Write,
            _ => Step::Everything,
        })
        .collect()
}

#[derive(Default)]
struct Site {
    tabs: HashMap<u64, u64>,
    active: usize,
    peak: usize,
}

impl Site {
    fn value(&self, tab: u64) -> u64 {
        self.tabs.get(&tab).copied().unwrap_or_default()
    }

    fn write(&mut self, tab: u64, step: usize) {
        let next = self.value(tab) * 31 + step as u64 + 1;
        self.tabs.insert(tab, next % 1_000_003);
    }
}

fn serially(steps: &[Step]) -> (Vec<u64>, HashMap<u64, u64>) {
    let mut site = Site::default();
    let mut tab = 0;
    let seen = steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            match step {
                Step::Switch(next) => tab = *next,
                Step::Write => site.write(tab, index),
                Step::Everything => (0..4).for_each(|tab| site.write(tab, index)),
                Step::Fetch | Step::Read => {}
            }
            site.value(tab)
        })
        .collect();
    (seen, site.tabs)
}

async fn act(site: &Mutex<Site>, step: Step, index: usize, tab: u64, pauses: [u64; 2]) -> u64 {
    let before = {
        let mut site = lock(site);
        site.active += 1;
        site.peak = site.peak.max(site.active);
        site.value(tab)
    };
    for pause in pauses {
        yields(pause).await;
        assert_eq!(
            lock(site).value(tab),
            before,
            "step {index} was overtaken on its tab"
        );
    }
    let mut site = lock(site);
    site.active -= 1;
    match step {
        Step::Write => site.write(tab, index),
        Step::Everything => (0..4).for_each(|tab| site.write(tab, index)),
        Step::Switch(_) | Step::Fetch | Step::Read => {}
    }
    site.value(tab)
}

#[tokio::test]
async fn random_interleavings_give_every_tab_its_serial_results() {
    let mut most_at_once = 0;
    for seed in 1..=200 {
        let mut random = Random(seed * 0x9E37_79B9);
        let steps = steps(&mut random);
        let (expected, last) = serially(&steps);
        let lanes = SessionLanes::default();
        let turns = SessionLanes::default();
        let site = Arc::new(Mutex::new(Site::default()));
        let current = Arc::new(Mutex::new(0));
        let mut calls = Vec::new();
        for (index, step) in steps.iter().copied().enumerate() {
            let place = turns.enter(Admission::whole_session(), "call");
            let pauses = [random.below(9), random.below(9)];
            let late = random.below(5);
            let (lanes, site, current) = (lanes.clone(), site.clone(), current.clone());
            calls.push(tokio::spawn(async move {
                yields(late).await;
                let turn = starts(place).await;
                if let Step::Switch(tab) = step {
                    *lock(&current) = tab;
                }
                let tab = *lock(&current);
                let name = tab.to_string();
                let admission = match step {
                    Step::Switch(_) => return (tab, None),
                    Step::Fetch => fetch(&name),
                    Step::Read => read(&name),
                    Step::Write => Admission {
                        apart: false,
                        ..page(&name)
                    },
                    Step::Everything => Admission::whole_session(),
                };
                let apart = admission.runs_apart();
                let place = lanes.enter(admission, "call");
                let _held = (!apart).then_some(turn);
                let _pass = starts(place).await;
                (tab, Some(act(&site, step, index, tab, pauses).await))
            }));
        }
        for (index, call) in calls.into_iter().enumerate() {
            let (_, seen) = call.await.unwrap();
            if let Some(seen) = seen {
                assert_eq!(seen, expected[index], "seed {seed}, step {index}");
            }
        }
        let site = lock(&site);
        assert_eq!(site.tabs, last, "seed {seed}");
        most_at_once = most_at_once.max(site.peak);
    }
    assert!(most_at_once > 3, "calls never overlapped: {most_at_once}");
}
