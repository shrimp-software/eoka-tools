use super::*;
use eoka_protocol::sidecar::ErrorCode;
use eoka_protocol::DetailCode;

fn through_engine(error: impl Into<EngineError>) -> Response {
    error.into().into_response()
}

#[test]
fn an_eoka_code_survives_an_engine_reply_as_its_detail_code() {
    let response = through_engine(eoka::Error::coded(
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
    let error = crate::state::catalog_result(response, None).unwrap_err();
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
    let response = through_engine(eoka::Error::cdp("DOM.focus", -32000, "nope"));
    assert!(response.data.as_ref().unwrap().get("cdp").is_some());
    let error = crate::state::catalog_result(response, None).unwrap_err();
    assert_eq!(error.code, ErrorCode::Cdp);
    let data = error.data.unwrap();
    assert_eq!(data.cdp.unwrap().method.as_deref(), Some("DOM.focus"));
    assert_eq!(data.detail.unwrap().code, "cdp_error");
}

#[test]
fn file_output_paths_survive_an_engine_reply() {
    let mut error = ServerError::new(ErrorCode::FileOutput, "disk full");
    error.data.get_or_insert_with(Default::default).partial_path = Some("/tmp/x.part".into());
    let response = through_engine(error);
    assert_eq!(response.error_detail.as_ref().unwrap().code, "file_output");
    let error = crate::state::catalog_result(response, None).unwrap_err();
    assert_eq!(error.code, ErrorCode::FileOutput);
    assert_eq!(
        error.data.unwrap().partial_path.as_deref(),
        Some("/tmp/x.part")
    );
}

#[test]
fn invalid_params_keep_their_code_through_an_engine_reply() {
    let response = through_engine(ServerError::invalid_params(
        "quality must be between 0 and 100",
    ));
    assert_eq!(
        response.error_detail.as_ref().unwrap().code,
        "invalid_params"
    );
    let error = crate::state::catalog_result(response, None).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidParams);
}

#[test]
fn engine_preconditions_are_coded_rather_than_guessed() {
    let response = no_browser().into_response();
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "no_browser_open");
    assert!(detail.hint.unwrap().contains("eoka open"));
    assert_eq!(
        no_tab().into_response().error_detail.unwrap().code,
        "no_active_tab"
    );
    let unclassified: EngineError = anyhow::anyhow!("something odd").into();
    assert_eq!(
        unclassified.into_response().error_detail.unwrap().code,
        "eoka_error"
    );
}

#[test]
fn an_unanswered_dialog_command_says_no_dialog_is_open() {
    let error = blockers::unanswered(eoka::Error::cdp(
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
    let other = blockers::unanswered(eoka::Error::cdp("Page.handleJavaScriptDialog", -32000, "x"));
    assert_eq!(other.data.unwrap().detail.unwrap().code, "cdp_error");
}
