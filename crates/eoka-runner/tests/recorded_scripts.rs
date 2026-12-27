#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka::{Action, ActionOptions, LocatorQuery, LocatorSpec};
use eoka_protocol::ScriptSaveArgs;
use eoka_runner::{Config, Params};
use eoka_server::engine::blockers::Remedies;
use eoka_server::script::{plan, replayable, save, Control, Origin, Planned, Recorder};

fn backend(id: i64) -> LocatorSpec {
    LocatorSpec::new(LocatorQuery::BackendNode { id: id.into() })
}

fn expecting(expect: serde_json::Value) -> ActionOptions {
    let mut options = ActionOptions::default();
    options.expect = Some(serde_json::from_value(expect).unwrap());
    options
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
        frame: None,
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
        "op",
        Some(&Origin::new("open")),
        &Action::navigate("https://shop.test/login"),
        &defaults,
        &[],
    );
    recorder.landed("https://shop.test/login".into());
    for (id, value) in [(11, "ada@example.com"), (12, "hunter2-secret")] {
        recorder.record(
            "op",
            Some(&through_view("fill", id)),
            &Action::Fill {
                target: backend(id),
                value: value.into(),
                input_mode: None,
            },
            &defaults,
            &[],
        );
    }
    let typed = expecting(serde_json::json!({
        "kind": "value", "target": {"query": {"kind": "label", "text": "Email"}}, "value": "ada@example.com"
    }));
    recorder.record(
        "op",
        Some(&Origin::new("step")),
        &Action::Type {
            target: Some(LocatorSpec::new(LocatorQuery::Label {
                text: "Email".into(),
                matching: eoka::TextMatch::Contains,
            })),
            text: "ada@example.com".into(),
            input_mode: None,
        },
        &typed,
        &[],
    );
    recorder.record(
        "op",
        Some(&through_view("click", 14)),
        &Action::click(backend(14)),
        &expecting(serde_json::json!({"kind": "url", "value": "/account", "contains": true})),
        &[],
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
            eoka_runner::Action::Perform(perform)
                if perform.request.action.kind() == eoka::ActionKind::Type =>
            {
                Some(perform.request.clone())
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

#[test]
fn a_step_saved_inside_an_iframe_is_a_runner_perform_with_its_frame() {
    let frames = [
        ("T", "https://shop.test/checkout"),
        ("F", "https://pay.test/card?session=4"),
    ]
    .map(|(id, url)| eoka_protocol::FrameSummary {
        id: id.into(),
        url: url.into(),
        name: None,
    });
    let mut target = LocatorSpec::new(LocatorQuery::Label {
        text: "Card number".into(),
        matching: eoka::TextMatch::Contains,
    });
    target.frame_id = Some("F".into());
    let mut recorder = Recorder::default();
    recorder.record(
        "op",
        None,
        &Action::navigate("https://shop.test/checkout"),
        &ActionOptions::default(),
        &[],
    );
    recorder.record(
        "op",
        Some(&Origin::new("fill")),
        &Action::Fill {
            target,
            value: "4242".into(),
            input_mode: None,
        },
        &ActionOptions::default(),
        &frames,
    );
    let saved = save(
        &recorder.steps(),
        &ScriptSaveArgs::default(),
        Remedies::new(None),
    )
    .unwrap();
    let config =
        Config::parse_with_params(&saved.yaml, &Params::new().set("card_number", "5555")).unwrap();
    let eoka_runner::Action::Perform(perform) = &config.actions[0] else {
        panic!("not a perform step");
    };
    assert_eq!(
        perform.frame.as_ref().unwrap().url.as_deref(),
        Some("https://pay.test/card")
    );
    assert_eq!(
        perform
            .request
            .action
            .target()
            .unwrap()
            .frame_id
            .as_ref()
            .map(eoka::FrameId::as_str),
        Some("@frame")
    );
}

#[test]
fn an_explicit_input_mode_survives_saving_and_the_default_stays_unwritten() {
    use eoka::InputMode;

    let modes = [
        None,
        Some(InputMode::Sequential),
        Some(InputMode::Bulk),
        Some(InputMode::Human),
    ];
    let mut recorder = Recorder::default();
    recorder.record(
        "op",
        Some(&Origin::new("open")),
        &Action::navigate("https://shop.test/login"),
        &ActionOptions::default(),
        &[],
    );
    for input_mode in modes {
        let target = LocatorSpec::css("#email");
        for action in [
            Action::Fill {
                target: target.clone(),
                value: "ada".into(),
                input_mode,
            },
            Action::Type {
                target: Some(target),
                text: "ada".into(),
                input_mode,
            },
        ] {
            recorder.record(
                "op",
                Some(&Origin::new("fill")),
                &action,
                &ActionOptions::default(),
                &[],
            );
        }
    }
    let saved = save(
        &recorder.steps(),
        &ScriptSaveArgs {
            inline_values: true,
            ..Default::default()
        },
        Remedies::new(None),
    )
    .unwrap();
    assert_eq!(saved.yaml.matches("input_mode").count(), 6);

    let mode = |action: &Action| match action {
        Action::Fill { input_mode, .. } | Action::Type { input_mode, .. } => *input_mode,
        other => panic!("not a text step: {other:?}"),
    };
    let expected: Vec<_> = modes.into_iter().flat_map(|mode| [mode, mode]).collect();
    let run: Vec<_> = Config::parse(&saved.yaml)
        .unwrap()
        .actions
        .iter()
        .map(|action| match action {
            eoka_runner::Action::Perform(perform) => mode(&perform.request.action),
            other => panic!("not a perform step: {other:?}"),
        })
        .collect();
    assert_eq!(run, expected);
    let replayed: Vec<_> = plan(
        &saved.yaml,
        &std::collections::BTreeMap::new(),
        Remedies::new(None),
    )
    .unwrap()
    .steps
    .iter()
    .filter_map(|step| match step {
        Planned::Perform(request, ..) => Some(mode(&request.action)),
        Planned::Goto(_) => None,
    })
    .collect();
    assert_eq!(replayed, expected);
}
