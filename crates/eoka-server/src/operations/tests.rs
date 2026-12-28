use super::*;
use eoka_protocol::OperationRecord;

fn record(store: &Store, id: &str) -> OperationRecord {
    OperationRecord {
        id: id.into(),
        runtime_id: store.runtime.clone(),
        target_id: "target".into(),
        action: "click".into(),
        state: OperationState::Running,
        outcome: ActionOutcome::NotDispatched,
        dispatch_intent: false,
        preparation_intent: false,
        started_at_ms: timestamp(),
        finished_at_ms: None,
        receipt: None,
        error_code: None,
        error: None,
    }
}

#[tokio::test]
async fn admission_is_unique_conflicts_are_rejected_and_values_are_not_saved() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(directory.path().into()).await.unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    let canonical = b"super-secret-password".to_vec();
    assert!(
        store
            .admit(record(&store, &id), canonical.clone())
            .await
            .unwrap()
            .1
    );
    assert!(!store.admit(record(&store, &id), canonical).await.unwrap().1);
    assert!(store
        .admit(record(&store, &id), b"different".to_vec())
        .await
        .is_err());
    for entry in std::fs::read_dir(directory.path()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "lock") {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        assert!(!bytes
            .windows(b"super-secret-password".len())
            .any(|s| s == b"super-secret-password"));
    }
}

#[tokio::test]
async fn live_runtime_is_not_recovered_by_a_second_owner() {
    let directory = tempfile::tempdir().unwrap();
    let first = Store::open(directory.path().into()).await.unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    first.admit(record(&first, &id), vec![]).await.unwrap();
    let second = Store::open(directory.path().into()).await.unwrap();
    assert!(matches!(
        second.get(id.clone()).await.unwrap().state,
        OperationState::Running
    ));
    drop(first);
    let third = Store::open(directory.path().into()).await.unwrap();
    assert!(matches!(
        third.get(id).await.unwrap().state,
        OperationState::Interrupted
    ));
}

#[test]
fn crash_child() {
    let Ok(path) = std::env::var("EOKA_TEST_CRASH_STATE") else {
        return;
    };
    let stage = std::env::var("EOKA_TEST_CRASH_STAGE").unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let store = Store::open(path.into()).await.unwrap();
        let id = "6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b";
        store
            .admit(record(&store, id), b"action".to_vec())
            .await
            .unwrap();
        if stage == "intent" || stage == "complete" {
            store
                .update(id.into(), |record| {
                    record.dispatch_intent = true;
                    record.outcome = ActionOutcome::OutcomeUnknown;
                })
                .await
                .unwrap();
        }
        if stage == "complete" {
            store
                .update(id.into(), |record| {
                    record.state = OperationState::Finished;
                    record.outcome = ActionOutcome::VerifiedComplete;
                    record.finished_at_ms = Some(timestamp());
                })
                .await
                .unwrap();
        }
        std::process::exit(86);
    });
}

#[tokio::test]
async fn abrupt_process_exit_preserves_admission_intent_and_completion() {
    for stage in ["admission", "intent", "complete"] {
        let directory = tempfile::tempdir().unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "operations::tests::crash_child", "--nocapture"])
            .env("EOKA_TEST_CRASH_STATE", directory.path())
            .env("EOKA_TEST_CRASH_STAGE", stage)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(86));
        let store = Store::open(directory.path().into()).await.unwrap();
        let record = store
            .get("6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b".into())
            .await
            .unwrap();
        assert_eq!(
            record.outcome,
            match stage {
                "admission" => ActionOutcome::NotDispatched,
                "intent" => ActionOutcome::OutcomeUnknown,
                _ => ActionOutcome::VerifiedComplete,
            }
        );
        assert!(!matches!(record.state, OperationState::Running));
    }
}

fn sensitive(value: &str) -> Vec<String> {
    vec![value.to_owned()]
}

#[expect(clippy::string_slice, reason = "test fixtures are ASCII")]
fn fuses_with_a_word(message: &str) -> bool {
    message.match_indices(REDACTED).any(|(start, marker)| {
        message[..start]
            .chars()
            .next_back()
            .is_some_and(word_character)
            || message[start + marker.len()..]
                .chars()
                .next()
                .is_some_and(word_character)
    })
}

#[test]
fn redaction_never_rewrites_the_inside_of_a_word() {
    let prose = "Action deadline exceeded during preparation: target not found";
    for value in ["x", "e", "ex", "ded", "prep", "o", " ", ": ", "t n"] {
        let message = redact(prose, &sensitive(value));
        assert!(message.contains("exceeded"), "{value:?}: {message}");
        assert!(!fuses_with_a_word(&message), "{value:?}: {message}");
    }
    assert_eq!(redact(prose, &sensitive("x")), prose);
    assert_eq!(redact(prose, &sensitive("")), prose);
    assert_eq!(redact(prose, &[]), prose);
    assert_eq!(
        redact(
            "CDP command 'Runtime.evaluate' timed out after 30s (id=48)",
            &sensitive("30")
        ),
        "CDP command 'Runtime.evaluate' timed out after 30s (id=48)"
    );
}

#[test]
fn redaction_still_removes_an_echoed_value() {
    for (value, message, expected) in [
        (
            "hunter2-Secret!",
            "Evaluation failed: rejected value \"hunter2-Secret!\" for #password",
            "Evaluation failed: rejected value \"[redacted]\" for #password",
        ),
        (
            "correct horse battery",
            "TypeError: cannot store correct horse battery, correct horse battery.",
            "TypeError: cannot store [redacted], [redacted].",
        ),
        ("x", "unexpected value: x", "unexpected value: [redacted]"),
        (
            "123",
            "invalid cvv=123; retry",
            "invalid cvv=[redacted]; retry",
        ),
        (
            "4111 1111",
            "card '4111 1111' declined",
            "card '[redacted]' declined",
        ),
        ("pässwörd", "wrong: pässwörd", "wrong: [redacted]"),
        (
            "a\"b\\c",
            r#"SyntaxError: bad literal "a\"b\\c" near a"b\c"#,
            r#"SyntaxError: bad literal "[redacted]" near [redacted]"#,
        ),
        ("secret", "secret", "[redacted]"),
    ] {
        let redacted = redact(message, &sensitive(value));
        assert_eq!(redacted, expected, "{value:?}");
        assert!(!fuses_with_a_word(&redacted), "{value:?}: {redacted}");
    }
}

fn deadline(context: &str) -> Error {
    eoka::testing::action_error(
        eoka::ErrorCode::ActionTimeout,
        receipt(DispatchState::NotSent),
        eoka::testing::error(
            eoka::ErrorCode::Timeout,
            format!("Action deadline exceeded during {context}"),
        ),
    )
}

#[test]
fn a_stored_diagnostic_keeps_its_wording_for_every_single_character_value() {
    let id = "6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b";
    let expected = "Action deadline exceeded during preparation: target not found";
    let error = deadline("preparation: target not found");
    for value in ('a'..='z')
        .chain('A'..='Z')
        .chain('0'..='9')
        .chain(" :.-_".chars())
    {
        let stored = diagnostic(&error, &sensitive(&value.to_string()), id);
        assert_eq!(stored.message, expected, "{value:?}");
        assert_eq!(stored.code, "action_timeout");
        let context = stored.context.unwrap();
        assert_eq!(context.phase.as_deref(), Some("preparation"), "{value:?}");
        assert_eq!(context.operation_id.as_deref(), Some(id));
    }
    let record = serde_json::to_string(&diagnostic(&error, &sensitive("o"), id)).unwrap();
    assert!(record.contains(expected), "{record}");
    assert!(!record.contains(REDACTED), "{record}");
}

#[test]
fn the_failure_phase_is_read_before_the_value_is_removed() {
    let id = "6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b";
    for (context, phase) in [
        ("preparation", "preparation"),
        ("queue admission", "queue"),
        ("input dispatch", "dispatch"),
        ("verification", "verification"),
    ] {
        let stored = diagnostic(&deadline(context), &sensitive(context), id);
        assert_eq!(stored.message, "Action deadline exceeded during [redacted]");
        assert_eq!(stored.context.unwrap().phase.as_deref(), Some(phase));
    }
    let echoed = eoka::testing::error(
        eoka::ErrorCode::CdpError,
        "JavaScript error: rejected hunter2 during verification",
    );
    let stored = diagnostic(&echoed, &sensitive("hunter2"), id);
    assert_eq!(stored.code, "action_failed");
    assert!(!stored.message.contains("hunter2"), "{}", stored.message);
    assert!(stored
        .message
        .contains("rejected [redacted] during verification"));
    assert_eq!(
        stored.context.unwrap().phase.as_deref(),
        Some("verification")
    );
}

#[test]
fn redaction_leaves_a_value_embedded_in_a_longer_word_alone() {
    assert_eq!(
        redact("unexpected token in maxed_out", &sensitive("x")),
        "unexpected token in maxed_out"
    );
    assert_eq!(
        redact("id=sessionid42 rejected 42", &sensitive("42")),
        "id=sessionid42 rejected [redacted]"
    );
}

fn receipt(dispatch: DispatchState) -> ActionReceipt {
    let mut receipt = eoka::testing::receipt(eoka::ActionKind::Navigate, "target");
    receipt.outcome = ActionOutcome::OutcomeUnknown;
    receipt.dispatch = dispatch;
    receipt
}

fn failed(dispatch: DispatchState) -> Option<eoka::Result<ActionReceipt>> {
    Some(Err(eoka::testing::action_error(
        eoka::ErrorCode::ActionTimeout,
        receipt(dispatch),
        eoka::testing::error(
            eoka::ErrorCode::Timeout,
            "Action deadline exceeded during preparation",
        ),
    )))
}

#[test]
fn only_a_navigation_whose_command_never_returned_is_abandoned() {
    assert!(navigation_unanswered(
        failed(DispatchState::MayHaveBeenSent).as_ref(),
        true
    ));
    assert!(!navigation_unanswered(
        failed(DispatchState::Acknowledged).as_ref(),
        true
    ));
    assert!(!navigation_unanswered(
        failed(DispatchState::NotSent).as_ref(),
        false
    ));
    assert!(!navigation_unanswered(
        Some(&Ok(receipt(DispatchState::Acknowledged))),
        true
    ));
    assert!(!navigation_unanswered(
        Some(&Err(eoka::testing::error(
            eoka::ErrorCode::Timeout,
            "unrelated"
        ))),
        true
    ));
    assert!(navigation_unanswered(None, true));
    assert!(!navigation_unanswered(None, false));
}

#[test]
fn navigation_actions_are_the_only_ones_that_can_be_abandoned() {
    let target = eoka::LocatorSpec::css("#field");
    for action in [
        Action::navigate("https://example.test/"),
        Action::Navigate {
            url: "https://example.test/".into(),
            referrer: None,
            headers: Default::default(),
        },
        Action::reload(),
        Action::back(),
        Action::forward(),
        Action::History { delta: -2 },
    ] {
        assert!(navigates(&action), "{}", action.kind());
    }
    for action in [
        Action::click(target.clone()),
        Action::Fill {
            target,
            value: "value".into(),
            input_mode: Default::default(),
        },
        Action::PressKey {
            key: "Enter".into(),
        },
    ] {
        assert!(!navigates(&action), "{}", action.kind());
    }
}

#[tokio::test]
async fn stopping_one_target_leaves_other_targets_running() {
    let manager = OperationManager::default();
    let mut receivers = Vec::new();
    for (id, target) in [("first", "a"), ("second", "b"), ("third", "a")] {
        receivers.push((id, manager.register(id, target)));
    }
    let signalled = |receivers: &[(&str, watch::Receiver<bool>)]| -> Vec<String> {
        receivers
            .iter()
            .filter(|(_, canceled)| *canceled.borrow())
            .map(|(id, _)| (*id).to_owned())
            .collect()
    };
    let selected = manager.signal(|target| target == "a");
    assert_eq!(
        selected
            .iter()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        ["first", "third"].into_iter().collect()
    );
    assert_eq!(signalled(&receivers), ["first", "third"]);
    manager.signal(|_| true);
    assert_eq!(signalled(&receivers), ["first", "second", "third"]);
}

fn open_dialog() -> Blocker {
    Blocker::Dialog(blockers::Dialog {
        kind: "alert".into(),
        message: "are you sure?".into(),
        url: "https://example.test/".into(),
        since: std::time::Instant::now(),
    })
}

#[test]
fn an_operation_a_dialog_interrupts_says_whether_its_input_was_sent() {
    let id = "6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b";
    let sent = interruption(&open_dialog(), "click", id, true);
    assert_eq!(sent.code, "dialog_open");
    assert!(sent.message.contains("dialog is open"), "{}", sent.message);
    assert!(sent.message.contains("are you sure?"), "{}", sent.message);
    assert!(
        sent.message.contains("click input was dispatched"),
        "{}",
        sent.message
    );
    assert!(
        sent.message.contains("was sent to the page once"),
        "{}",
        sent.message
    );
    assert!(sent.message.contains("is not repeated"), "{}", sent.message);
    let hint = sent.hint.unwrap();
    assert!(
        hint.contains("dialog.accept") && hint.contains("dialog.dismiss"),
        "{hint}"
    );
    assert!(hint.contains("Do not repeat the click blindly"), "{hint}");
    let context = sent.context.unwrap();
    assert_eq!(context.operation_id.as_deref(), Some(id));
    assert_eq!(context.phase.as_deref(), Some("execution"));
    assert!(matches!(
        context.action_status,
        Some(eoka_protocol::ActionStatus::MayHaveExecuted)
    ));
    assert_eq!(sent.retryable, Some(false));

    let unsent = interruption(&open_dialog(), "fill", id, false);
    assert!(
        unsent
            .message
            .contains("before the fill input was dispatched"),
        "{}",
        unsent.message
    );
    assert!(
        unsent.message.contains("nothing was sent"),
        "{}",
        unsent.message
    );
    assert!(!unsent.hint.unwrap().contains("Do not repeat"));
    assert!(matches!(
        unsent.context.unwrap().action_status,
        Some(eoka_protocol::ActionStatus::NotAttempted)
    ));
}

#[tokio::test]
async fn an_interrupted_operation_keeps_a_receipt_of_what_was_dispatched() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(directory.path().into()).await.unwrap();
    let mut stored = record(&store, "6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b");
    stored.started_at_ms = 1_000;
    stored.finished_at_ms = Some(1_480);
    stored.preparation_intent = true;
    stored.dispatch_intent = true;
    stored.outcome = ActionOutcome::OutcomeUnknown;
    let receipt = interrupted_receipt(&stored).unwrap();
    assert_eq!(receipt.dispatch, DispatchState::MayHaveBeenSent);
    assert!(matches!(receipt.outcome, ActionOutcome::OutcomeUnknown));
    assert_eq!(receipt.target_id, stored.target_id);
    assert_eq!(receipt.action.as_str(), stored.action);
    assert_eq!(
        (receipt.started_at, receipt.finished_at),
        (
            std::time::UNIX_EPOCH + Duration::from_millis(1_000),
            std::time::UNIX_EPOCH + Duration::from_millis(1_480)
        )
    );
    assert_eq!(receipt.elapsed, Duration::from_millis(480));
    assert!(receipt.preparation_may_have_executed);
    assert!(receipt.cleanup_pending);
    assert!(receipt.verification.is_none());

    stored.dispatch_intent = false;
    stored.preparation_intent = false;
    stored.outcome = ActionOutcome::NotDispatched;
    let receipt = interrupted_receipt(&stored).unwrap();
    assert_eq!(receipt.dispatch, DispatchState::NotSent);
    assert!(matches!(receipt.outcome, ActionOutcome::NotDispatched));
    assert!(!receipt.preparation_may_have_executed);
    assert!(!receipt.cleanup_pending);
}

#[test]
fn interrupted_targets_are_remembered_until_their_input_is_released() {
    let manager = OperationManager::default();
    assert!(manager.note_interrupted("a", true));
    assert!(!manager.note_interrupted("a", true));
    assert!(manager.note_interrupted("a", false));
    assert!(!manager.note_interrupted("a", false));
}

#[test]
fn only_a_frame_waiting_action_that_timed_out_preparing_is_checked_for_frames() {
    for kind in ["click", "double_click", "hover", "drag", "scroll_into_view"] {
        assert!(awaited_frames(kind, &deadline("preparation")), "{kind}");
        assert!(
            awaited_frames(kind, &deadline("preparation: target not found")),
            "{kind}"
        );
        assert!(!awaited_frames(kind, &deadline("input dispatch")), "{kind}");
        assert!(!awaited_frames(kind, &deadline("verification")), "{kind}");
    }
    for kind in ["fill", "type", "press_key", "select", "focus", "navigate"] {
        assert!(!awaited_frames(kind, &deadline("preparation")), "{kind}");
    }
    assert!(!awaited_frames(
        "click",
        &eoka::testing::error(eoka::ErrorCode::ElementNotFound, "Action target")
    ));
}

#[test]
fn a_preparation_timeout_without_frames_says_whether_the_tab_was_hidden() {
    let stored = diagnostic(&deadline("preparation"), &[], "operation");
    let unchanged = without_frames(stored.clone(), "click", None);
    assert_eq!(unchanged.message, stored.message);
    assert!(unchanged.hint.is_none());

    let hidden = without_frames(stored.clone(), "double_click", Some(Unpainted::Hidden));
    assert_eq!(
        hidden.message,
        "Action deadline exceeded during preparation: the tab is hidden \
         (document.visibilityState is hidden) and ran no animation frame, and a double click \
         waits one animation frame to confirm its target has stopped moving"
    );
    assert!(hidden
        .hint
        .as_deref()
        .unwrap()
        .starts_with("Bring this tab to the front"));
    assert_eq!(hidden.code, stored.code);
    assert_eq!(
        hidden.context.as_ref().unwrap().phase.as_deref(),
        Some("preparation")
    );

    let visible = without_frames(stored, "scroll_into_view", Some(Unpainted::Visible));
    assert!(
        visible.message.ends_with(
            "the page ran no animation frame, and a scroll into view waits one animation frame to \
             confirm its target has stopped moving"
        ),
        "{}",
        visible.message
    );
    assert!(!visible.message.contains("hidden"));
}

#[test]
fn a_target_that_cannot_be_used_gets_a_hint_that_says_what_to_do() {
    for (reason, advice) in [
        (
            "covered by div#cookies[Cookies] (css:#go)",
            "Close or dismiss what covers",
        ),
        ("covered (css:#go)", "Close or dismiss what covers"),
        ("disabled (css:#go)", "do first what enables it"),
        (
            "readonly or not editable (css:#go)",
            "use the control that sets it",
        ),
        ("hidden (css:#go)", "act on its visible label"),
    ] {
        let error = deadline(&format!("preparation: target {reason}"));
        let stored = diagnostic(&error, &[], "operation");
        let hinted = unready_target(stored.clone());
        assert_eq!(hinted.message, stored.message);
        let hint = hinted.hint.unwrap();
        assert!(hint.contains(advice), "{reason}: {hint}");
        assert!(!hint.contains("timeout"), "{reason}: {hint}");
    }
    for context in [
        "preparation: target not found",
        "preparation: target moving (css:#go)",
        "input dispatch",
        "verification",
    ] {
        let kept = unready_target(diagnostic(&deadline(context), &[], "operation"));
        assert!(kept.hint.is_none(), "{context}");
    }
}

#[test]
fn an_exact_expectation_that_saw_a_longer_text_names_contains() {
    let explained = |seen: &str, expect: serde_json::Value| {
        let error = deadline(&format!("verification; last seen: {seen}"));
        let expect = serde_json::from_value(expect).unwrap();
        let stored = diagnostic(&error, &sensitive("Page"), "operation");
        let named = partial_match(stored.clone(), &error, Some(&expect));
        let named_contains = named.message.contains("\"contains\":true");
        assert_eq!(named_contains, named.message != stored.message);
        assert_eq!(named_contains, named.hint.is_some());
        named_contains
    };
    let text = |value: &str, contains: bool| serde_json::json!({"kind": "text", "target": "css:#n", "value": value, "contains": contains});
    let seen = r#"css:#n text was "Page 2 of \"5\"""#;
    assert!(explained(seen, text("Page 2", false)));
    assert!(explained(seen, text("of  \"5\"", false)));
    assert!(explained(
        seen,
        serde_json::json!({"kind": "all", "conditions": [{"kind": "document_ready"}, text("Page 2", false)]})
    ));
    assert!(explained(
        "the URL was http://shop.test/home",
        serde_json::json!({"kind": "url", "value": "/home"})
    ));
    assert!(!explained(seen, text("Page 3", false)));
    assert!(!explained(seen, text("", false)));
    assert!(!explained(seen, text("Page 2", true)));
    assert!(!explained(
        "css:#m text was \"Page 2\"",
        text("Page", false)
    ));
    assert!(!explained(
        "css:#n was not found",
        serde_json::json!({"kind": "text", "target": "css:#n", "value": "found"})
    ));
}

fn finished(mut record: OperationRecord) -> OperationRecord {
    record.state = OperationState::Finished;
    record.finished_at_ms = Some(timestamp());
    record
}

async fn running_operation(manager: &OperationManager) -> (Arc<Store>, String) {
    let store = manager.store().await.unwrap().clone();
    let id = uuid::Uuid::new_v4().to_string();
    store.admit(record(&store, &id), vec![]).await.unwrap();
    manager.register(&id, "target");
    (store, id)
}

#[tokio::test]
async fn a_waiter_wakes_on_the_completion_signal_without_polling_the_store() {
    let directory = tempfile::tempdir().unwrap();
    let manager = OperationManager::in_directory(directory.path().into());
    let (store, id) = running_operation(&manager).await;
    let waiter = tokio::spawn({
        let manager = manager.clone();
        let id = id.clone();
        async move { manager.wait(&id, 60_000).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!waiter.is_finished());
    let signalled = std::time::Instant::now();
    manager.complete(&id, Some(finished(record(&store, &id))));
    let returned = waiter.await.unwrap().unwrap();
    assert!(signalled.elapsed() < Duration::from_millis(1000));
    assert!(matches!(returned.state, OperationState::Finished));
    assert!(!manager.is_active());
}

#[tokio::test]
async fn a_waiter_returns_the_record_the_store_persisted() {
    let directory = tempfile::tempdir().unwrap();
    let manager = OperationManager::in_directory(directory.path().into());
    let (store, id) = running_operation(&manager).await;
    let waiter = tokio::spawn({
        let manager = manager.clone();
        let id = id.clone();
        async move { manager.wait(&id, 60_000).await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    let persisted = store
        .update(id.clone(), |record| {
            record.state = OperationState::Finished;
            record.finished_at_ms = Some(timestamp());
            record.error_code = Some("operation_canceled".into());
        })
        .await;
    manager.complete(&id, persisted.ok());
    let returned = waiter.await.unwrap().unwrap();
    let stored = store.get(id.clone()).await.unwrap();
    assert_eq!(
        serde_json::to_value(&returned).unwrap(),
        serde_json::to_value(&stored).unwrap()
    );
    assert_eq!(
        serde_json::to_value(manager.wait(&id, 0).await.unwrap()).unwrap(),
        serde_json::to_value(&stored).unwrap()
    );
}

#[tokio::test]
async fn a_wait_times_out_with_the_running_record() {
    let directory = tempfile::tempdir().unwrap();
    let manager = OperationManager::in_directory(directory.path().into());
    let (_store, id) = running_operation(&manager).await;
    let started = std::time::Instant::now();
    let returned = manager.wait(&id, 80).await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(80));
    assert!(matches!(returned.state, OperationState::Running));
    let started = std::time::Instant::now();
    assert!(matches!(
        manager.wait(&id, 0).await.unwrap().state,
        OperationState::Running
    ));
    assert!(started.elapsed() < Duration::from_millis(1000));
    assert!(manager.wait(&id, 86_400_001).await.is_err());
}

#[tokio::test]
async fn an_unpersisted_completion_leaves_the_waiter_reading_the_store() {
    let directory = tempfile::tempdir().unwrap();
    let manager = OperationManager::in_directory(directory.path().into());
    let (_store, id) = running_operation(&manager).await;
    let waiter = tokio::spawn({
        let manager = manager.clone();
        let id = id.clone();
        async move { manager.wait(&id, 300).await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    manager.complete(&id, None);
    let returned = waiter.await.unwrap().unwrap();
    assert!(matches!(returned.state, OperationState::Running));
}

#[tokio::test]
async fn an_operation_another_runtime_owns_resolves_by_polling() {
    let directory = tempfile::tempdir().unwrap();
    let manager = OperationManager::in_directory(directory.path().into());
    manager.store().await.unwrap();
    let owner = Store::open(directory.path().into()).await.unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    owner.admit(record(&owner, &id), vec![]).await.unwrap();
    let finisher = tokio::spawn({
        let owner = owner.clone();
        let id = id.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(400)).await;
            owner
                .update(id, |record| *record = finished(record.clone()))
                .await
                .unwrap()
        }
    });
    let returned = manager.wait(&id, 10_000).await.unwrap();
    let persisted = finisher.await.unwrap();
    assert_eq!(returned.runtime_id, owner.runtime);
    assert!(matches!(returned.state, OperationState::Finished));
    assert_eq!(
        serde_json::to_value(&returned).unwrap(),
        serde_json::to_value(&persisted).unwrap()
    );
}

#[tokio::test]
async fn lock_files_of_finished_runtimes_do_not_pile_up() {
    let directory = tempfile::tempdir().unwrap();
    let locks = || {
        std::fs::read_dir(directory.path())
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with("runtime-")
            })
            .count()
    };
    for _ in 0..3 {
        drop(Store::open(directory.path().into()).await.unwrap());
    }
    let live = Store::open(directory.path().into()).await.unwrap();
    assert_eq!(locks(), 1);
    let other = Store::open(directory.path().into()).await.unwrap();
    assert_eq!(locks(), 2, "a live runtime's lock was removed");
    drop((live, other));
}

#[tokio::test]
async fn old_operations_expire_and_then_are_forgotten() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(directory.path().into()).await.unwrap();
    let day = 24 * 60 * 60 * 1000;
    for (id, age) in [("recent", day), ("month", 40 * day), ("quarter", 100 * day)] {
        let mut old = record(&store, id);
        old.state = OperationState::Finished;
        old.finished_at_ms = Some(timestamp() - age);
        store
            .admit(old.clone(), id.as_bytes().to_vec())
            .await
            .unwrap();
        store
            .run(move |connection| {
                connection.execute(
                    "UPDATE operations SET state='finished',finished=? WHERE id=?",
                    rusqlite::params![old.finished_at_ms, old.id],
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }
    drop(store);
    let reopened = Store::open(directory.path().into()).await.unwrap();
    assert!(matches!(
        reopened.get("recent".into()).await.unwrap().state,
        OperationState::Finished
    ));
    drop(reopened);
    let again = Store::open(directory.path().into()).await.unwrap();
    assert!(matches!(
        again.get("month".into()).await.unwrap().state,
        OperationState::Expired
    ));
    assert!(again.find("quarter".into()).await.unwrap().is_none());
}
