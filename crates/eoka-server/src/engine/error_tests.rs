use super::*;
use eoka_protocol::sidecar::ErrorCode;
use eoka_protocol::DetailCode;

fn through_engine(error: impl Into<ServerError>) -> (Response, ServerError) {
    let error = error.into();
    let sidecar = crate::state::catalog_result(Err(error.clone()), None).unwrap_err();
    (Response::server_error(error), sidecar)
}

#[test]
fn an_eoka_code_survives_an_engine_reply_as_its_detail_code() {
    let (response, error) = through_engine(eoka::testing::error(
        eoka::ErrorCode::PreconditionFailed,
        "Frame not in this page: f",
    ));
    let detail = response.error_detail.as_ref().unwrap();
    assert_eq!(detail.code, "precondition_failed");
    assert_eq!(detail.retryable, Some(true));
    assert_eq!(
        detail.hint.as_deref(),
        Some(DetailCode::PreconditionFailed.hint())
    );
    assert_eq!(error.code, ErrorCode::Operation);
    assert_eq!(
        error.message,
        "precondition_failed: Frame not in this page: f"
    );
    assert_eq!(
        error.data.unwrap().detail.unwrap().code,
        "precondition_failed"
    );
}

#[test]
fn cdp_evidence_survives_an_engine_reply() {
    let (response, error) = through_engine(eoka::testing::cdp_error("DOM.focus", -32000, "nope"));
    assert!(response.data.as_ref().unwrap().get("cdp").is_some());
    assert_eq!(error.code, ErrorCode::Cdp);
    let data = error.data.unwrap();
    assert_eq!(data.cdp.unwrap().method.as_deref(), Some("DOM.focus"));
    assert_eq!(data.detail.unwrap().code, "cdp_error");
}

#[test]
fn file_output_paths_survive_an_engine_reply() {
    let mut error = ServerError::new(ErrorCode::FileOutput, "disk full");
    error.data.get_or_insert_with(Default::default).partial_path = Some("/tmp/x.part".into());
    let (response, error) = through_engine(error);
    assert_eq!(response.error_detail.as_ref().unwrap().code, "file_output");
    assert_eq!(error.code, ErrorCode::FileOutput);
    assert_eq!(
        error.data.unwrap().partial_path.as_deref(),
        Some("/tmp/x.part")
    );
}

#[test]
fn invalid_params_keep_their_code_through_an_engine_reply() {
    let (response, error) = through_engine(ServerError::invalid_params(
        "quality must be between 0 and 100",
    ));
    assert_eq!(
        response.error_detail.as_ref().unwrap().code,
        "invalid_params"
    );
    assert_eq!(error.code, ErrorCode::InvalidParams);
}

#[test]
fn engine_preconditions_are_coded_rather_than_guessed() {
    let response = Response::server_error(no_browser());
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "no_browser_open");
    assert!(detail.hint.unwrap().contains("eoka open"));
    assert_eq!(
        Response::server_error(no_tab()).error_detail.unwrap().code,
        "no_active_tab"
    );
    let unclassified: ServerError = anyhow::anyhow!("something odd").into();
    assert_eq!(
        Response::server_error(unclassified)
            .error_detail
            .unwrap()
            .code,
        "eoka_error"
    );
}

#[test]
fn an_unanswered_dialog_command_says_no_dialog_is_open() {
    let error = blockers::unanswered(eoka::testing::cdp_error(
        "Page.handleJavaScriptDialog",
        -32602,
        "No dialog is showing",
    ));
    assert_eq!(error.code, ErrorCode::Cdp);
    let data = error.data.unwrap();
    assert_eq!(data.cdp.unwrap().code, Some(-32602));
    let detail = data.detail.unwrap();
    assert_eq!(detail.code, "no_dialog");
    assert_eq!(detail.retryable, Some(false));
    assert!(detail
        .hint
        .unwrap()
        .contains("nothing to accept or dismiss"));
    let other = blockers::unanswered(eoka::testing::cdp_error(
        "Page.handleJavaScriptDialog",
        -32000,
        "x",
    ));
    assert_eq!(other.data.unwrap().detail.unwrap().code, "cdp_error");
}

#[test]
fn a_missing_browser_or_tab_after_chrome_died_is_named_browser_lost() {
    for missing in [no_browser(), no_tab()] {
        let explained = explain_lost_browser(missing);
        assert_eq!(explained.detail().code, "browser_lost");
        assert!(
            explained.message.contains("Chrome exited"),
            "{}",
            explained.message
        );
    }
    let unrelated = ServerError::invalid_params("quality must be between 0 and 100");
    assert_eq!(
        explain_lost_browser(unrelated).detail().code,
        "invalid_params"
    );
}

#[test]
fn a_command_cut_off_by_chrome_dying_keeps_its_cause_and_context() {
    let cut = ServerError::from(eoka::testing::error(
        eoka::ErrorCode::Transport,
        "CDP transport is closed",
    ))
    .with_result(serde_json::json!({"operation_id": "op"}));
    let lost = lost_mid_command(cut);
    let detail = lost.detail();
    assert_eq!(detail.code, "browser_lost");
    assert_eq!(lost.message, detail.message);
    assert!(
        lost.message.contains("CDP transport is closed"),
        "{}",
        lost.message
    );
    assert_eq!(lost.data.unwrap().result.unwrap()["operation_id"], "op");
}
