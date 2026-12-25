use super::{Action, Config, Params};

fn with_actions(actions: &str) -> String {
    format!("name: T\ntarget:\n  url: https://example.com\nactions:\n{actions}")
}

#[test]
fn every_action_parses_with_its_fields_and_defaults() {
    let yaml = with_actions(
        r##"  - goto: { url: "https://other.com" }
  - back
  - wait: { ms: 1000 }
  - wait_for_network_idle: { idle_ms: 400, timeout_ms: 5000 }
  - wait_for_network_idle: {}
  - wait_for_text: { text: Hello, timeout_ms: 3000 }
  - wait_for_url: { contains: /success }
  - click: { selector: "#btn", human: true }
  - click: { text: Submit }
  - try_click: { selector: .optional }
  - try_click_any: { texts: [Accept, OK] }
  - fill: { selector: "#email", value: a@example.com }
  - fill: { selector: "#email", value: b, input_mode: human }
  - type: { text: Search, value: query }
  - clear: { selector: "#input" }
  - scroll: { direction: down, amount: 3 }
  - scroll_to: { selector: "#footer" }
  - screenshot: { path: test.png }
  - log: { message: Step completed }
  - assert_text: { text: Success }
  - assert_url: { contains: /done }
  - select: { selector: "#country", value: US }
  - press_key: { key: Enter }
  - hover: { text: Menu }
  - set_cookie: { name: session, value: abc123, domain: .example.com }
  - delete_cookie: { name: tracking }
  - execute: { js: "window.scrollTo(0, 0)" }
  - include: { path: flows/login.yaml, params: { email: e@x.test } }
  - include: { path: common/setup.yaml }
  - if_text_exists:
      text: Cookie banner
      then: [{ click: { text: Accept } }]
      else: [{ log: { message: No banner } }]
  - repeat: { times: 3, actions: [{ scroll: { direction: down } }] }
"##,
    );
    let actions = Config::parse(&yaml).unwrap().actions;
    let expected: &[(&str, &[&str])] = &[
        ("goto", &["\"https://other.com\""]),
        ("back", &[]),
        ("wait", &["ms: 1000"]),
        (
            "wait_for_network_idle",
            &["idle_ms: 400", "timeout_ms: 5000"],
        ),
        (
            "wait_for_network_idle",
            &["idle_ms: 500", "timeout_ms: 10000"],
        ),
        ("wait_for_text", &["\"Hello\"", "timeout_ms: 3000"]),
        ("wait_for_url", &["\"/success\""]),
        ("click", &["Some(\"#btn\")", "human: true"]),
        ("click", &["Some(\"Submit\")", "human: false"]),
        ("try_click", &["Some(\".optional\")"]),
        ("try_click_any", &["[\"Accept\", \"OK\"]"]),
        ("fill", &["\"a@example.com\"", "input_mode: None"]),
        ("fill", &["Human"]),
        ("type", &["Some(\"Search\")", "\"query\""]),
        ("clear", &["Some(\"#input\")"]),
        ("scroll", &["Down", "amount: 3"]),
        ("scroll_to", &["Some(\"#footer\")"]),
        ("screenshot", &["\"test.png\""]),
        ("log", &["\"Step completed\""]),
        ("assert_text", &["\"Success\""]),
        ("assert_url", &["\"/done\""]),
        ("select", &["Some(\"#country\")", "\"US\""]),
        ("press_key", &["\"Enter\""]),
        ("hover", &["Some(\"Menu\")"]),
        (
            "set_cookie",
            &["\"session\"", "\"abc123\"", "Some(\".example.com\")"],
        ),
        ("delete_cookie", &["\"tracking\""]),
        ("execute", &["\"window.scrollTo(0, 0)\""]),
        (
            "include",
            &["\"flows/login.yaml\"", "\"email\": \"e@x.test\""],
        ),
        ("include", &["\"common/setup.yaml\"", "params: {}"]),
        (
            "if_text_exists",
            &["\"Cookie banner\"", "\"Accept\"", "\"No banner\""],
        ),
        ("repeat", &["times: 3", "Down"]),
    ];
    assert_eq!(actions.len(), expected.len());
    for (action, (name, fragments)) in actions.iter().zip(expected) {
        let debug = format!("{action:?}");
        assert_eq!(action.name(), *name, "{debug}");
        for fragment in *fragments {
            assert!(
                debug.contains(fragment),
                "{name}: {fragment} not in {debug}"
            );
        }
    }
}

#[test]
fn config_sections_parse() {
    let config = Config::parse(
        "name: T\nbrowser:\n  headless: true\n  viewport: { width: 1920, height: 1080 }\n  proxy: http://localhost:8080\n  user_agent: Custom UA\ntarget:\n  url: https://example.com\nsuccess:\n  any: [{ url_contains: /cart }, { text_contains: Added }]\non_failure:\n  screenshot: error.png\n  retry: { attempts: 3, delay_ms: 1000 }\n",
    )
    .unwrap();
    let debug = format!("{config:?}");
    for fragment in [
        "headless: true",
        "width: 1920",
        "height: 1080",
        "Some(\"http://localhost:8080\")",
        "Some(\"Custom UA\")",
        "\"/cart\"",
        "\"Added\"",
        "Some(\"error.png\")",
        "attempts: 3",
        "delay_ms: 1000",
    ] {
        assert!(debug.contains(fragment), "{fragment} not in {debug}");
    }
    let minimal = Config::load("configs/example.yaml").unwrap();
    assert_eq!(minimal.name, "Example Automation");
    assert!(!minimal.browser.headless);
}

#[test]
fn invalid_configs_are_refused() {
    for (yaml, expected) in [
        ("target:\n  url: https://example.com\n", "name"),
        ("name: \"\"\ntarget:\n  url: https://example.com\n", "name"),
        ("name: T\ntarget:\n  url: \"\"\n", "url"),
        (
            "name: T\ntarget:\n  url: https://example.com\nsuccess:\n  any: [{ url_contains: /a }]\n  all: [{ text_contains: b }]\n",
            "either 'any' or 'all'",
        ),
        (
            "name: T\ntarget:\n  url: https://example.com\non_failure:\n  retry: { attempts: 0, delay_ms: 1 }\n",
            "at least 1",
        ),
        (
            "name: T\nparams:\n  api_key: { required: true }\ntarget:\n  url: https://example.com/${api_key}\n",
            "api_key",
        ),
    ] {
        let error = Config::parse(yaml).unwrap_err().to_string();
        assert!(error.contains(expected), "{yaml}: {error}");
    }
}

#[test]
fn params_substitute_into_actions_and_target() {
    let yaml = "name: T\nparams:\n  email: { required: true }\n  query: { default: default query }\n  env: { default: staging }\ntarget:\n  url: https://${env}.example.com\nactions:\n  - fill: { selector: \"#email\", value: \"${email}\" }\n  - fill: { selector: \"#q\", value: \"${query}\" }\n";
    let params = Params::new()
        .set("email", "a@example.com")
        .set("env", "production");
    let config = Config::parse_with_params(yaml, &params).unwrap();
    assert_eq!(config.target.url, "https://production.example.com");
    let values: Vec<String> = config
        .actions
        .iter()
        .map(|action| match action {
            Action::Fill(fill) => fill.value.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(values, ["a@example.com", "default query"]);
}

#[test]
fn unit_actions_parse_as_strings_or_single_key_maps() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
actions:
  - back
  - back: ~
  - forward: {}
  - reload
"#;
    let names: Vec<&str> = Config::parse(yaml)
        .unwrap()
        .actions
        .iter()
        .map(Action::name)
        .collect();
    assert_eq!(names, ["back", "back", "forward", "reload"]);
}

#[test]
fn unknown_actions_are_refused_with_the_known_names() {
    let as_map =
        Config::parse("name: T\ntarget:\n  url: https://example.com\nactions:\n  - teleport: {}\n")
            .unwrap_err()
            .to_string();
    assert!(as_map.contains("teleport"), "{as_map}");
    assert!(as_map.contains("wait_for_email"), "{as_map}");
    let as_string =
        Config::parse("name: T\ntarget:\n  url: https://example.com\nactions:\n  - goto\n")
            .unwrap_err()
            .to_string();
    assert!(
        as_string.contains("`back`, `forward`, `reload`"),
        "{as_string}"
    );
}

#[test]
fn bundled_configs_parse() {
    let params = Params::new()
        .set("email", "a@example.com")
        .set("password", "secret")
        .set("query", "rust");
    for path in [
        "configs/example.yaml",
        "configs/login.yaml",
        "configs/search.yaml",
        "configs/flows/dismiss_cookies.yaml",
    ] {
        Config::load_with_params(path, &params).unwrap_or_else(|error| panic!("{path}: {error}"));
    }
}

fn parse_error(actions: &str) -> String {
    Config::parse(&with_actions(actions))
        .unwrap_err()
        .to_string()
}

#[test]
fn unknown_top_level_keys_are_refused_with_a_suggestion() {
    let error = Config::parse("name: T\ntarget:\n  url: https://example.com\nactoins: []\n")
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "unknown key `actoins` in `config`; valid keys: `actions`, `browser`, \
         `name`, `on_failure`, `params`, `success`, `target`; did you mean `actions`?"
    );
}

#[test]
fn unknown_action_keys_name_the_action_and_the_valid_keys() {
    let error = parse_error("  - fill: { selector: \"#a\", value: x, human: true }\n");
    assert!(error.contains("unknown key `human` in `fill`"), "{error}");
    assert!(error.contains("`input_mode`"), "{error}");
    assert!(error.contains("use `input_mode: human` instead"), "{error}");

    let error = parse_error("  - click: { text: Go, scroll_into_view: true }\n");
    assert!(
        error.contains("unknown key `scroll_into_view` in `click`"),
        "{error}"
    );
    assert!(
        error.contains("always scroll their target into view"),
        "{error}"
    );

    let error = parse_error("  - wait_for_text: { txt: Hi }\n");
    assert!(error.contains("did you mean `text`?"), "{error}");
}

#[test]
fn unknown_nested_keys_are_refused_with_their_path() {
    let error =
        parse_error("  - wait_for_email:\n      imap: { hots: h, username: u, password: p }\n");
    assert!(
        error.contains("unknown key `hots` in `wait_for_email.imap`"),
        "{error}"
    );
    assert!(error.contains("did you mean `host`?"), "{error}");

    let error = parse_error("  - click: { text: Go, expect: { kind: url, valeu: /next } }\n");
    assert!(
        error.contains("unknown key `valeu` in `click.expect`"),
        "{error}"
    );
    assert!(error.contains("did you mean `value`?"), "{error}");

    let error = parse_error(
        "  - repeat:\n      times: 2\n      actions:\n        - if_text_exists:\n            text: x\n            then:\n              - hover: { text: y, humn: true }\n",
    );
    assert!(error.contains("unknown key `humn` in `hover`"), "{error}");

    let error = parse_error(
        "  - perform:\n      operation_id: op\n      action: { kind: click, target: { query: { kind: css, selector: a }, nth: 0 } }\n",
    );
    assert!(
        error.contains("unknown key `nth` in `perform.action.target`"),
        "{error}"
    );
}

#[test]
fn unknown_keys_in_config_sections_are_refused() {
    for (yaml, expected) in [
        (
            "browser:\n  viewport: { width: 1, hieght: 2 }\n",
            "unknown key `hieght` in `config.browser.viewport`",
        ),
        (
            "params:\n  email: { requird: true }\n",
            "unknown key `requird` in `config.params.email`",
        ),
        (
            "on_failure:\n  retry: { attempts: 1, delay: 5 }\n",
            "unknown key `delay` in `config.on_failure.retry`",
        ),
        (
            "success:\n  any:\n    - url_contains: /a\n      text: b\n",
            "unknown key `text` in `config.success.any[0]`",
        ),
    ] {
        let error = Config::parse(&format!(
            "name: T\ntarget:\n  url: https://example.com\n{yaml}"
        ))
        .unwrap_err()
        .to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn actions_take_exactly_one_key() {
    let error = parse_error("  - click: { text: A }\n    fill: { text: B, value: c }\n");
    assert!(
        error.contains("action `click` has a sibling key `fill`"),
        "{error}"
    );
    let error = parse_error("  - back: { steps: 2 }\n");
    assert!(error.contains("`back` takes no keys"), "{error}");
    let error = parse_error(
        "  - wait_for_email:\n      imap: { host: h, username: u, password: p }\n      action: { open_link: { new_tab: true } }\n",
    );
    assert!(error.contains("`open_link` takes no keys"), "{error}");
}

#[test]
fn readme_yaml_examples_parse() {
    let readme = include_str!("../../README.md").replace("\r\n", "\n");
    let params = Params::new()
        .set("email", "a@example.com")
        .set("password", "secret");
    let blocks: Vec<&str> = readme
        .split("```yaml\n")
        .skip(1)
        .filter_map(|block| block.split_once("```").map(|(yaml, _)| yaml))
        .collect();
    assert_eq!(blocks.len(), 7);
    for block in blocks {
        let yaml = if block.contains("\nname:") || block.starts_with("name:") {
            block.to_string()
        } else {
            format!("name: T\ntarget:\n  url: https://example.com\n{block}")
        };
        Config::parse_with_params(&yaml, &params)
            .unwrap_or_else(|error| panic!("{error}\n{block}"));
    }
}

#[test]
fn perform_without_an_operation_id_gets_a_fresh_one_each_run() {
    let config = Config::parse(
        "name: t\ntarget:\n  url: https://example.com\nactions:\n  - perform:\n      action: { kind: fill, target: { query: { kind: label, text: Email } }, value: a }\n",
    )
    .unwrap();
    let Action::Perform(perform) = &config.actions[0] else {
        panic!("perform was not parsed");
    };
    assert!(perform.request.operation_id.is_empty());
    assert!(perform.frame.is_none());
    let (first, _) = crate::runner::operations::prepare(&config.actions[0]).unwrap();
    let (second, _) = crate::runner::operations::prepare(&config.actions[0]).unwrap();
    assert!(uuid::Uuid::parse_str(&first.operation_id).is_ok());
    assert_ne!(first.operation_id, second.operation_id);
}

#[test]
fn a_perform_step_can_address_an_iframe() {
    let config = Config::parse(
        "name: t\ntarget:\n  url: https://example.com\nactions:\n  - perform:\n      frame: { url: https://pay.test/card, index: 1 }\n      action: { kind: fill, target: { query: { kind: label, text: Card }, frame_id: '@frame' }, value: a }\n      options: { expect: { kind: value, target: { query: { kind: label, text: Card }, frame_id: '@frame' }, value: a } }\n",
    )
    .unwrap();
    let Action::Perform(perform) = &config.actions[0] else {
        panic!("perform was not parsed");
    };
    let frame = perform.frame.as_ref().unwrap();
    assert_eq!(frame.url.as_deref(), Some("https://pay.test/card"));
    assert_eq!(frame.index, Some(1));
    let bound = eoka_protocol::bind_script_frame(perform.request.clone(), "F7").unwrap();
    let bound = serde_json::to_value(bound).unwrap();
    assert_eq!(bound["action"]["target"]["frame_id"], "F7");
    assert_eq!(bound["options"]["expect"]["target"]["frame_id"], "F7");

    for (step, expected) in [
        (
            "frame: { url: https://pay.test/card }\n      action: { kind: click, target: { query: { kind: css, selector: a } } }",
            "no locator names frame_id",
        ),
        (
            "action: { kind: click, target: { query: { kind: css, selector: a }, frame_id: '@frame' } }",
            "no frame address",
        ),
        (
            "frame: { url: https://pay.test/card, selector: iframe }\n      action: { kind: click, target: { query: { kind: css, selector: a }, frame_id: '@frame' } }",
            "selector",
        ),
    ] {
        let error = Config::parse(&format!(
            "name: t\ntarget:\n  url: https://example.com\nactions:\n  - perform:\n      {step}\n"
        ))
        .unwrap_err()
        .to_string();
        assert!(error.contains(expected), "{step}: {error}");
    }
}

#[test]
fn a_perform_step_that_answers_a_dialog_is_refused_by_the_runner() {
    let config = Config::parse(
        "name: t\ntarget:\n  url: https://example.com\nactions:\n  - perform:\n      action: { kind: click, target: { query: { kind: role, role: button, name: Delete } } }\n      dialog: { prompt: yes }\n",
    )
    .unwrap();
    let Action::Perform(perform) = &config.actions[0] else {
        panic!("perform was not parsed");
    };
    assert_eq!(
        perform.dialog,
        Some(eoka_protocol::ScriptDialog::Prompt("yes".into()))
    );
    let refused = crate::runner::operations::prepare(&config.actions[0]).unwrap_err();
    assert!(refused.to_string().contains("eoka script run"), "{refused}");
}

#[test]
fn a_param_fills_a_numeric_or_boolean_field() {
    let yaml = "name: T\nparams:\n  wait: { default: \"250\" }\n  idle: { default: \"true\" }\ntarget:\n  url: https://example.com\nactions:\n  - wait: { ms: \"${wait}\" }\n  - fill: { selector: \"#zip\", value: \"${wait}\" }\n";
    let config = Config::parse_with_params(yaml, &Params::new().set("wait", "1500")).unwrap();
    let text = format!("{:?}", config.actions);
    assert!(text.contains("1500"), "{text}");
    assert!(text.contains("\"1500\""), "{text}");
}
