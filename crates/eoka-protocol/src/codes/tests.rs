use super::*;

#[test]
fn every_detail_code_is_unique_and_parses_back() {
    let mut seen = std::collections::BTreeSet::new();
    for code in DetailCode::ALL {
        assert!(seen.insert(code.as_str()), "{code} is listed twice");
        assert_eq!(DetailCode::parse(code.as_str()), Some(*code));
        assert!(code
            .as_str()
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_'));
    }
    assert_eq!(DetailCode::parse("never_a_code"), None);
}

#[test]
fn every_detail_code_names_a_next_step() {
    for code in DetailCode::ALL {
        let hint = code.hint();
        assert!(hint.len() > 20, "{code}: {hint}");
        assert!(hint.ends_with('.'), "{code}: {hint}");
    }
    assert_eq!(hint_for("never_a_code"), UNLISTED_HINT);
}

#[test]
fn every_wire_code_has_a_detail_code_that_maps_back() {
    let schema = serde_json::to_value(schemars::schema_for!(ErrorCode)).unwrap();
    let wire: Vec<ErrorCode> = serde_json::from_value(schema["enum"].clone()).unwrap();
    assert_eq!(wire.len(), 27);
    for code in wire {
        assert_eq!(code.detail_code().wire(), code, "{code:?}");
    }
}

#[test]
fn eoka_codes_keep_eoka_retry_advice() {
    let mut eoka_codes = 0;
    for code in DetailCode::ALL {
        if let Ok(eoka_code) = code.as_str().parse::<eoka::ErrorCode>() {
            eoka_codes += 1;
            assert_eq!(code.retryable(), Some(eoka_code.is_transient()), "{code}");
        }
    }
    // eoka 0.27 adds dialog_open, which eoka-tools already reported.
    assert!((42..=43).contains(&eoka_codes), "{eoka_codes}");
}

#[test]
fn exit_codes_follow_the_table() {
    assert_eq!(exit_code_for("operation_pending"), 3);
    assert_eq!(exit_code_for("outcome_unknown"), 4);
    assert_eq!(exit_code_for("operation_transport_error"), 4);
    assert_eq!(exit_code_for("element_not_found"), 1);
    assert_eq!(exit_code_for("never_a_code"), 1);
}

#[test]
fn an_unlisted_code_becomes_an_operation_error() {
    assert_eq!(ErrorCode::for_detail("never_a_code"), ErrorCode::Operation);
    assert_eq!(ErrorCode::for_detail("dialog_open"), ErrorCode::DialogOpen);
    assert_eq!(ErrorCode::for_detail("cdp_error"), ErrorCode::Cdp);
    assert_eq!(
        ErrorCode::for_detail("precondition_failed"),
        ErrorCode::Operation
    );
}
