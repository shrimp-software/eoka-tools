#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

fn eoka(arguments: &[&str]) -> std::process::Output {
    support::eoka()
        .args(arguments)
        .env("HOME", std::env::temp_dir())
        .output()
        .unwrap()
}

#[test]
fn agent_mode_reports_usage_errors_as_json() {
    for arguments in [
        &[
            "--agent",
            "click",
            "css:h1",
            "--expect",
            "{\"kind\":\"text\",\"target\":5}",
        ][..],
        &["--agent", "clik"][..],
        &["--json", "click"][..],
    ] {
        let output = eoka(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        let reply = support::parse(arguments, &output);
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["error_detail"]["code"], "invalid_input");
    }
}

#[test]
fn usage_errors_stay_plain_text_for_people() {
    let output = eoka(&["clik"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unrecognized subcommand"));
}
