use super::actions::ScrollDirection;
use super::{Action, Config, Params};

#[test]
fn test_parse_minimal_config() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
"#;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.name, "Test");
    assert_eq!(config.target.url, "https://example.com");
    assert!(config.actions.is_empty());
    assert!(!config.browser.headless);
}

#[test]
fn test_parse_browser_config() {
    let yaml = r#"
name: "Test"
browser:
  headless: true
  proxy: "http://localhost:8080"
  user_agent: "Custom UA"
target:
  url: "https://example.com"
"#;
    let config = Config::parse(yaml).unwrap();
    assert!(config.browser.headless);
    assert_eq!(config.browser.proxy, Some("http://localhost:8080".into()));
    assert_eq!(config.browser.user_agent, Some("Custom UA".into()));
}

#[test]
fn test_parse_navigation_actions() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
actions:
  - goto:
      url: "https://other.com"
  - back
  - forward
  - reload
"#;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 4);

    assert!(matches!(config.actions[0], Action::Goto(_)));
    assert!(matches!(config.actions[1], Action::Back));
    assert!(matches!(config.actions[2], Action::Forward));
    assert!(matches!(config.actions[3], Action::Reload));
}

#[test]
fn test_parse_wait_actions() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
actions:
  - wait:
      ms: 1000
  - wait_for_network_idle:
      idle_ms: 500
      timeout_ms: 5000
  - wait_for_text:
      text: "Hello"
      timeout_ms: 3000
  - wait_for_url:
      contains: "/success"
"#;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 4);

    if let Action::Wait(a) = &config.actions[0] {
        assert_eq!(a.ms, 1000);
    } else {
        panic!("Expected Wait action");
    }

    if let Action::WaitForNetworkIdle(a) = &config.actions[1] {
        assert_eq!(a.idle_ms, 500);
        assert_eq!(a.timeout_ms, 5000);
    } else {
        panic!("Expected WaitForNetworkIdle action");
    }

    if let Action::WaitForText(a) = &config.actions[2] {
        assert_eq!(a.text, "Hello");
        assert_eq!(a.timeout_ms, 3000);
    } else {
        panic!("Expected WaitForText action");
    }
}

#[test]
fn test_parse_click_actions() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - click:
      selector: "#btn"
      human: true
  - click:
      text: "Submit"
  - try_click:
      selector: ".optional"
  - try_click_any:
      texts: ["Accept", "OK", "Close"]
"##;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 4);

    if let Action::Click(a) = &config.actions[0] {
        assert_eq!(a.target.selector, Some("#btn".into()));
        assert!(a.human);
    } else {
        panic!("Expected Click action");
    }

    if let Action::Click(a) = &config.actions[1] {
        assert_eq!(a.target.text, Some("Submit".into()));
        assert!(!a.human);
    } else {
        panic!("Expected Click action");
    }

    if let Action::TryClickAny(a) = &config.actions[3] {
        assert_eq!(
            a.texts,
            Some(vec!["Accept".into(), "OK".into(), "Close".into()])
        );
    } else {
        panic!("Expected TryClickAny action");
    }
}

#[test]
fn test_parse_input_actions() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - fill:
      selector: "#email"
      value: "test@example.com"
  - type:
      text: "Search"
      value: "query"
  - clear:
      selector: "#input"
"##;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 3);

    if let Action::Fill(a) = &config.actions[0] {
        assert_eq!(a.target.selector, Some("#email".into()));
        assert_eq!(a.value, "test@example.com");
        assert_eq!(a.input_mode, eoka::InputMode::Sequential);
    } else {
        panic!("Expected Fill action");
    }
}

#[test]
fn test_parse_scroll_actions() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - scroll:
      direction: down
      amount: 3
  - scroll_to:
      selector: "#footer"
"##;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 2);

    if let Action::Scroll(a) = &config.actions[0] {
        assert!(matches!(a.direction, ScrollDirection::Down));
        assert_eq!(a.amount, 3);
    } else {
        panic!("Expected Scroll action");
    }
}

#[test]
fn test_parse_debug_actions() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
actions:
  - screenshot:
      path: "test.png"
  - log:
      message: "Step completed"
  - assert_text:
      text: "Success"
  - assert_url:
      contains: "/done"
"#;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 4);

    if let Action::Screenshot(a) = &config.actions[0] {
        assert_eq!(a.path, "test.png");
    } else {
        panic!("Expected Screenshot action");
    }

    if let Action::Log(a) = &config.actions[1] {
        assert_eq!(a.message, "Step completed");
    } else {
        panic!("Expected Log action");
    }
}

#[test]
fn test_parse_control_flow_actions() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
actions:
  - if_text_exists:
      text: "Cookie banner"
      then:
        - click:
            text: "Accept"
      else:
        - log:
            message: "No banner"
  - repeat:
      times: 3
      actions:
        - scroll:
            direction: down
"#;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 2);

    if let Action::IfTextExists(a) = &config.actions[0] {
        assert_eq!(a.text, "Cookie banner");
        assert_eq!(a.then_actions.len(), 1);
        assert_eq!(a.else_actions.len(), 1);
    } else {
        panic!("Expected IfTextExists action");
    }

    if let Action::Repeat(a) = &config.actions[1] {
        assert_eq!(a.times, 3);
        assert_eq!(a.actions.len(), 1);
    } else {
        panic!("Expected Repeat action");
    }
}

#[test]
fn test_parse_success_conditions() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
success:
  any:
    - url_contains: "/cart"
    - text_contains: "Added to cart"
"#;
    let config = Config::parse(yaml).unwrap();
    let success = config.success.unwrap();
    let any = success.any.unwrap();
    assert_eq!(any.len(), 2);
}

#[test]
fn test_parse_on_failure() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
on_failure:
  screenshot: "error.png"
  retry:
    attempts: 3
    delay_ms: 1000
"#;
    let config = Config::parse(yaml).unwrap();
    let on_failure = config.on_failure.unwrap();
    assert_eq!(on_failure.screenshot, Some("error.png".into()));
    let retry = on_failure.retry.unwrap();
    assert_eq!(retry.attempts, 3);
    assert_eq!(retry.delay_ms, 1000);
}

#[test]
fn test_validation_missing_name() {
    let yaml = r#"
target:
  url: "https://example.com"
"#;
    let result = Config::parse(yaml);
    assert!(result.is_err());
}

#[test]
fn test_validation_missing_url() {
    let yaml = r#"
name: "Test"
target:
  url: ""
"#;
    let result = Config::parse(yaml);
    assert!(result.is_err());
}

#[test]
fn test_validation_empty_name() {
    let yaml = r#"
name: ""
target:
  url: "https://example.com"
"#;
    let result = Config::parse(yaml);
    assert!(result.is_err());
}

#[test]
fn test_default_values() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - wait_for_network_idle: {}
  - click:
      selector: "#btn"
"##;
    let config = Config::parse(yaml).unwrap();

    if let Action::WaitForNetworkIdle(a) = &config.actions[0] {
        assert_eq!(a.idle_ms, 500);
        assert_eq!(a.timeout_ms, 10000);
    } else {
        panic!("Expected WaitForNetworkIdle");
    }

    if let Action::Click(a) = &config.actions[1] {
        assert!(!a.human);
    } else {
        panic!("Expected Click");
    }
}

#[test]
fn test_load_example_config() {
    let config = Config::load("configs/example.yaml").unwrap();
    assert_eq!(config.name, "Example Automation");
    assert_eq!(config.target.url, "https://example.com");
}

#[test]
fn test_parse_new_actions() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - select:
      selector: "#country"
      value: "US"
  - press_key:
      key: "Enter"
  - hover:
      text: "Menu"
  - set_cookie:
      name: "session"
      value: "abc123"
      domain: ".example.com"
  - delete_cookie:
      name: "tracking"
  - execute:
      js: "window.scrollTo(0, 0)"
"##;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 6);

    if let Action::Select(a) = &config.actions[0] {
        assert_eq!(a.target.selector, Some("#country".into()));
        assert_eq!(a.value, "US");
    } else {
        panic!("Expected Select action");
    }

    if let Action::PressKey(a) = &config.actions[1] {
        assert_eq!(a.key, "Enter");
    } else {
        panic!("Expected PressKey action");
    }

    if let Action::Hover(a) = &config.actions[2] {
        assert_eq!(a.target.text, Some("Menu".into()));
    } else {
        panic!("Expected Hover action");
    }

    if let Action::SetCookie(a) = &config.actions[3] {
        assert_eq!(a.name, "session");
        assert_eq!(a.value, "abc123");
        assert_eq!(a.domain, Some(".example.com".into()));
    } else {
        panic!("Expected SetCookie action");
    }

    if let Action::DeleteCookie(a) = &config.actions[4] {
        assert_eq!(a.name, "tracking");
    } else {
        panic!("Expected DeleteCookie action");
    }

    if let Action::Execute(a) = &config.actions[5] {
        assert_eq!(a.js, "window.scrollTo(0, 0)");
    } else {
        panic!("Expected Execute action");
    }
}

#[test]
fn test_parse_viewport_config() {
    let yaml = r#"
name: "Test"
browser:
  headless: true
  viewport:
    width: 1920
    height: 1080
  proxy: "http://localhost:8080"
  user_agent: "Custom UA"
target:
  url: "https://example.com"
"#;
    let config = Config::parse(yaml).unwrap();
    assert!(config.browser.headless);
    assert_eq!(config.browser.proxy, Some("http://localhost:8080".into()));
    assert_eq!(config.browser.user_agent, Some("Custom UA".into()));
    let viewport = config.browser.viewport.unwrap();
    assert_eq!(viewport.width, 1920);
    assert_eq!(viewport.height, 1080);
}

#[test]
fn test_validation_both_any_and_all() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
success:
  any:
    - url_contains: "/success"
  all:
    - text_contains: "Done"
"#;
    let result = Config::parse(yaml);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("either 'any' or 'all'"));
}

#[test]
fn test_validation_zero_retry_attempts() {
    let yaml = r#"
name: "Test"
target:
  url: "https://example.com"
on_failure:
  retry:
    attempts: 0
    delay_ms: 1000
"#;
    let result = Config::parse(yaml);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("at least 1"));
}

#[test]
fn test_params_substitution() {
    let yaml = r##"
name: "Login"
params:
  email:
    required: true
  password:
    required: true
target:
  url: "https://example.com/login"
actions:
  - fill:
      selector: "#email"
      value: "${email}"
  - fill:
      selector: "#password"
      value: "${password}"
"##;
    let params = Params::new()
        .set("email", "test@example.com")
        .set("password", "secret123");
    let config = Config::parse_with_params(yaml, &params).unwrap();

    if let Action::Fill(a) = &config.actions[0] {
        assert_eq!(a.value, "test@example.com");
    } else {
        panic!("Expected Fill action");
    }

    if let Action::Fill(a) = &config.actions[1] {
        assert_eq!(a.value, "secret123");
    } else {
        panic!("Expected Fill action");
    }
}

#[test]
fn test_params_default_value() {
    let yaml = r##"
name: "Test"
params:
  search_text:
    default: "default query"
target:
  url: "https://example.com"
actions:
  - fill:
      selector: "#search"
      value: "${search_text}"
"##;
    let config = Config::parse(yaml).unwrap();
    if let Action::Fill(a) = &config.actions[0] {
        assert_eq!(a.value, "default query");
    } else {
        panic!("Expected Fill action");
    }
}

#[test]
fn test_params_missing_required() {
    let yaml = r##"
name: "Test"
params:
  api_key:
    required: true
target:
  url: "https://example.com/${api_key}"
"##;
    let result = Config::parse(yaml);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("api_key"));
}

#[test]
fn test_params_in_target_url() {
    let yaml = r##"
name: "Test"
params:
  env:
    default: "staging"
target:
  url: "https://${env}.example.com"
"##;
    let params = Params::new().set("env", "production");
    let config = Config::parse_with_params(yaml, &params).unwrap();
    assert_eq!(config.target.url, "https://production.example.com");
}

#[test]
fn test_parse_include_action() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - include:
      path: "flows/login.yaml"
      params:
        email: "test@example.com"
        password: "secret"
  - click:
      text: "Continue"
"##;
    let config = Config::parse(yaml).unwrap();
    assert_eq!(config.actions.len(), 2);

    if let Action::Include(a) = &config.actions[0] {
        assert_eq!(a.path, "flows/login.yaml");
        assert_eq!(a.params.get("email"), Some(&"test@example.com".to_string()));
        assert_eq!(a.params.get("password"), Some(&"secret".to_string()));
    } else {
        panic!("Expected Include action");
    }
}

#[test]
fn test_parse_include_simple() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - include:
      path: "common/setup.yaml"
"##;
    let config = Config::parse(yaml).unwrap();

    if let Action::Include(a) = &config.actions[0] {
        assert_eq!(a.path, "common/setup.yaml");
        assert!(a.params.is_empty());
    } else {
        panic!("Expected Include action");
    }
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
fn fill_takes_an_input_mode() {
    let yaml = r##"
name: "Test"
target:
  url: "https://example.com"
actions:
  - fill:
      selector: "#email"
      value: "a@example.com"
      input_mode: human
"##;
    let config = Config::parse(yaml).unwrap();
    let Action::Fill(fill) = &config.actions[0] else {
        panic!("Expected Fill action");
    };
    assert_eq!(fill.input_mode, eoka::InputMode::Human);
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
    let yaml = format!("name: T\ntarget:\n  url: https://example.com\nactions:\n{actions}");
    Config::parse(&yaml).unwrap_err().to_string()
}

#[test]
fn unknown_top_level_keys_are_refused_with_a_suggestion() {
    let error = Config::parse("name: T\ntarget:\n  url: https://example.com\nactoins: []\n")
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "config error: unknown key `actoins` in `config`; valid keys: `actions`, `browser`, \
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
    assert!(error.contains("open_link takes no keys"), "{error}");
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
    let (first, _) = crate::runner::prepare_for_tests(&config.actions[0]).unwrap();
    let (second, _) = crate::runner::prepare_for_tests(&config.actions[0]).unwrap();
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
