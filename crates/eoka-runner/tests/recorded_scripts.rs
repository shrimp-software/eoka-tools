use eoka::{Action, ActionOptions, InputMode, LocatorQuery, LocatorSpec};
use eoka_protocol::ScriptSaveArgs;
use eoka_runner::{Config, Params};
use eoka_server::engine::blockers::Remedies;
use eoka_server::script::{replayable, save, Control, Origin, Recorder};

fn backend(id: i64) -> LocatorSpec {
    LocatorSpec {
        query: LocatorQuery::BackendNode { id },
        frame_id: None,
        index: None,
    }
}

fn through_view(command: &str, id: i64) -> Origin {
    let controls = [
        (11, "textbox", "Email"),
        (12, "textbox", "Password"),
        (13, "button", "Sign in"),
        (14, "button", ""),
        (15, "button", ""),
    ]
    .map(|(backend, role, name)| Control {
        backend,
        role: role.into(),
        name: name.into(),
    });
    Origin::new(command).with_target(Some(replayable(&controls, id, "@ns:x")))
}

fn recorded() -> Recorder {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record(
        Some(&Origin::new("open")),
        &Action::Navigate {
            url: "https://shop.test/login".into(),
            referrer: None,
        },
        &defaults,
    );
    recorder.landed("https://shop.test/login".into());
    for (id, value) in [(11, "ada@example.com"), (12, "hunter2-secret")] {
        recorder.record(
            Some(&through_view("fill", id)),
            &Action::Fill {
                target: backend(id),
                value: value.into(),
                input_mode: InputMode::Sequential,
            },
            &defaults,
        );
    }
    let typed = ActionOptions {
        expect: Some(
            serde_json::from_value(serde_json::json!({
                "kind": "value", "target": {"query": {"kind": "label", "text": "Email"}}, "value": "ada@example.com"
            }))
            .unwrap(),
        ),
        ..Default::default()
    };
    recorder.record(
        Some(&Origin::new("step")),
        &Action::Type {
            target: LocatorSpec {
                query: LocatorQuery::Label {
                    text: "Email".into(),
                    exact: false,
                },
                frame_id: None,
                index: None,
            },
            text: "ada@example.com".into(),
            input_mode: InputMode::Sequential,
        },
        &typed,
    );
    recorder.record(
        Some(&through_view("click", 14)),
        &Action::Click {
            target: backend(14),
            human: false,
            double: false,
        },
        &ActionOptions {
            expect: Some(
                serde_json::from_value(
                    serde_json::json!({"kind": "url", "value": "/account", "contains": true}),
                )
                .unwrap(),
            ),
            ..Default::default()
        },
    );
    recorder
}

#[test]
fn a_saved_script_is_an_eoka_runner_config_with_required_params() {
    let steps = recorded().steps();
    let saved = save(
        &steps,
        &ScriptSaveArgs {
            name: Some("login".into()),
            allow_unstable: true,
            ..Default::default()
        },
        Remedies::new(None),
    )
    .unwrap();
    assert_eq!(saved.warnings.len(), 1);
    let config = Config::parse_with_params(
        &saved.yaml,
        &Params::new()
            .set("email", "grace@example.com")
            .set("password", "pw"),
    )
    .unwrap();
    assert_eq!(config.name, "login");
    assert_eq!(config.target.url, "https://shop.test/login");
    assert_eq!(config.actions.len(), 4);
    assert!(config.params["password"].required);
    let typed = config
        .actions
        .iter()
        .find_map(|action| match action {
            eoka_runner::Action::Perform(request) if request.action.kind() == "type" => {
                Some(request.clone())
            }
            _ => None,
        })
        .unwrap();
    assert!(typed.operation_id.is_empty());
    let expect = serde_json::to_value(typed.options.expect.unwrap()).unwrap();
    assert_eq!(expect["value"], "grace@example.com");
    assert!(Config::parse(&saved.yaml).is_err());

    let inline = save(
        &steps,
        &ScriptSaveArgs {
            inline_values: true,
            allow_unstable: true,
            ..Default::default()
        },
        Remedies::new(None),
    )
    .unwrap();
    assert!(inline.yaml.contains("hunter2-secret"));
    Config::parse(&inline.yaml).unwrap();
    let tail = save(
        &steps,
        &ScriptSaveArgs {
            from_step: 5,
            allow_unstable: true,
            ..Default::default()
        },
        Remedies::new(None),
    )
    .unwrap();
    Config::parse(&tail.yaml).unwrap();
}
