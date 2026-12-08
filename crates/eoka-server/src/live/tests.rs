use super::*;

fn with_human(reason: &str) -> ViewerStatus {
    ViewerStatus {
        control: false,
        handoff: Some(Handoff {
            reason: reason.to_owned(),
            state: HandoffState::WithHuman,
            note: None,
            requested_at_ms: 1,
            ended_at_ms: None,
        }),
    }
}

#[test]
fn a_handoff_gives_control_until_it_ends() {
    let mut status = with_human("Enter the code");
    assert!(status.control());
    assert!(status.end_handoff(HandoffState::Returned, Some("done".into())));
    assert!(!status.control());
    let handoff = status.handoff.unwrap();
    assert_eq!(handoff.state, HandoffState::Returned);
    assert_eq!(handoff.note.as_deref(), Some("done"));
    assert!(handoff.ended_at_ms.is_some());
}

#[test]
fn an_ended_handoff_cannot_end_twice() {
    let mut status = with_human("Log in");
    assert!(status.end_handoff(HandoffState::Returned, None));
    assert!(!status.end_handoff(HandoffState::Cancelled, None));
    assert_eq!(status.handoff.unwrap().state, HandoffState::Returned);
}

#[test]
fn watch_only_views_have_no_control_without_a_handoff() {
    assert!(!ViewerStatus::default().control());
    assert!(ViewerStatus {
        control: true,
        handoff: None
    }
    .control());
}

#[tokio::test]
async fn waiting_without_a_handoff_is_refused() {
    let live = Live::default();
    let error = live.wait(&HandoffWaitArgs::default()).await.unwrap_err();
    assert_eq!(error.detail().code, "invalid_state");
    assert!(!live.stop().await.stopped);
}

#[test]
fn tokens_are_long_and_unique() {
    let (a, b) = (token(), token());
    assert_eq!(a.len(), 64);
    assert_ne!(a, b);
}
