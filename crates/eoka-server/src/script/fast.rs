use std::time::Duration;

use eoka::{Action, InputMode, Pace};

pub const AFTER_TYPING: Duration = Duration::from_millis(500);

pub fn hasten(action: &mut Action) -> bool {
    match action {
        Action::Click { pace, .. } | Action::Hover { pace, .. } if pace.is_none() => {
            *pace = Some(Pace::Native);
            true
        }
        Action::Fill { input_mode, .. } | Action::Type { input_mode, .. }
            if input_mode.is_none() =>
        {
            *input_mode = Some(InputMode::Sequential);
            true
        }
        _ => false,
    }
}

pub fn unpaced(action: &Action) -> Action {
    let mut action = action.clone();
    match &mut action {
        Action::Click { pace, .. } | Action::Hover { pace, .. } => *pace = None,
        Action::Fill { input_mode, .. } | Action::Type { input_mode, .. } => *input_mode = None,
        _ => {}
    }
    action
}

pub fn types_fast(action: &Action) -> bool {
    matches!(
        action,
        Action::Fill { input_mode, .. } | Action::Type { input_mode, .. }
            if *input_mode != Some(InputMode::Human)
    )
}
