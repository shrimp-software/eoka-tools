use std::fmt::Write;

use crate::{
    AgentChanges, AgentControl, AgentObservation, AgentStepResult, AgentTab, ErrorDetail,
    OperationRecord, OperationStatus, Response,
};

const SHOWN_OPTIONS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lists {
    Cut,
    Whole,
}

pub fn is_long_list(options: &[String]) -> bool {
    options.len() > 20
}

pub fn shell_word(value: &str) -> String {
    let plain = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/:=@%+,-".contains(c));
    if plain {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\"'\"'"))
    }
}

pub fn observation_text(observation: &AgentObservation) -> String {
    observed(observation, Lists::Cut)
}

pub fn whole_lists_text(observation: &AgentObservation) -> String {
    observed(observation, Lists::Whole)
}

fn observed(observation: &AgentObservation, lists: Lists) -> String {
    let mut text = String::new();
    if let Some(page) = &observation.page {
        let _ = writeln!(text, "{} | {}", page.title, page.url);
        if page.ready_state != "complete" {
            let _ = writeln!(text, "document {}", page.ready_state);
        }
        headings_and_messages(&mut text, &page.headings, &page.messages);
    }
    controls(&mut text, &observation.controls, lists);
    cut_note(&mut text, &observation.controls, lists);
    if let Some(page) = &observation.page {
        if !page.text_excerpt.is_empty() {
            let _ = writeln!(text, "text: {}", page.text_excerpt);
        }
        for frame in &page.frames {
            if !frame.text_excerpt.is_empty() {
                let _ = writeln!(text, "text in frame {}: {}", frame.url, frame.text_excerpt);
            }
        }
    }
    if observation.truncated {
        let _ = write!(
            text,
            "{} of {} controls",
            observation.controls.len(),
            observation.total_controls
        );
        if let Some(cursor) = &observation.next_cursor {
            let _ = write!(text, "; next cursor {cursor}");
        }
        text.push('\n');
    }
    if observation.tabs.len() > 1 {
        tabs(&mut text, &observation.tabs);
    }
    for warning in &observation.warnings {
        let _ = writeln!(text, "warning: {warning}");
    }
    text
}

pub fn step_text(step: &AgentStepResult) -> String {
    let mut text = outcome(step);
    if let Some(error) = &step.operation_error {
        if step.status != OperationStatus::VerifiedComplete {
            let _ = writeln!(text, "{}", error.labelled());
        }
    }
    match (&step.changes, &step.observation) {
        (Some(changes), _) => text.push_str(&changes_text(changes)),
        (None, Some(observation)) => text.push_str(&observation_text(observation)),
        (None, None) => {}
    }
    if let Some(error) = &step.observation_error {
        let _ = writeln!(text, "no fresh page state: {error}");
    }
    text
}

pub fn opened_text(record: OperationRecord, observed: Result<AgentObservation, String>) -> String {
    let (observation, observation_error) = match observed {
        Ok(observation) => (Some(observation), None),
        Err(error) => (None, Some(error)),
    };
    step_text(&AgentStepResult {
        status: record.status(),
        operation_id: record.id.clone(),
        operation_error: record.error.clone(),
        operation: Some(record),
        observation,
        changes: None,
        observation_error,
    })
}

pub fn action_text(record: OperationRecord, error: Option<&ErrorDetail>) -> String {
    let mut text = step_text(&AgentStepResult {
        status: record.status(),
        operation_id: record.id.clone(),
        operation_error: error.cloned().or_else(|| record.error.clone()),
        operation: Some(record),
        observation: None,
        changes: None,
        observation_error: None,
    });
    if let Some(hint) = error.and_then(|error| error.hint.as_deref()) {
        let _ = writeln!(text, "hint: {hint}");
    }
    text
}

pub fn kept_script_line(script: &crate::KeptScript) -> String {
    let mut line = format!(
        "{} \"{}\" starts at {}",
        script.name, script.title, script.url
    );
    if !script.params.is_empty() {
        let _ = write!(line, ", params: {}", script.params.join(", "));
    }
    line
}

pub fn kept_scripts_text(list: &crate::ScriptList, run: &str) -> String {
    if list.scripts.is_empty() {
        return String::new();
    }
    let mut text =
        "kept scripts for this site; if one does your task, run it instead of doing it by hand:\n"
            .to_owned();
    for script in &list.scripts {
        let _ = writeln!(text, "  {}", kept_script_line(script));
    }
    let _ = writeln!(text, "{run}");
    text
}

pub fn kept_apis_text(list: &crate::ApiList, call: &str) -> String {
    if list.apis.is_empty() {
        return String::new();
    }
    let mut text =
        "kept APIs for this site; an endpoint that does your task returns its JSON without rendering:\n"
            .to_owned();
    for api in &list.apis {
        for (name, endpoint) in &api.endpoints {
            let params: Vec<String> = endpoint
                .params
                .iter()
                .map(|(param, details)| {
                    if details.required {
                        param.clone()
                    } else {
                        format!("{param}?")
                    }
                })
                .collect();
            let _ = writeln!(
                text,
                "  {} {name}({}): {} {}",
                api.name,
                params.join(", "),
                endpoint.method,
                endpoint.path
            );
        }
    }
    let _ = writeln!(text, "{call}");
    text
}

pub fn changes_text(changes: &AgentChanges) -> String {
    let mut text = String::new();
    if let Some(url) = &changes.url {
        let _ = writeln!(text, "url {url}");
    }
    if let Some(title) = &changes.title {
        let _ = writeln!(text, "title {title}");
    }
    headings_and_messages(&mut text, &changes.headings, &changes.messages);
    if let Some(changed) = &changes.text {
        let _ = writeln!(text, "text: {changed}");
    }
    for control in &changes.added {
        let _ = writeln!(text, "+ {}", control_line(control, Lists::Cut));
    }
    for control in &changes.changed {
        let _ = writeln!(text, "~ {}", control_line(control, Lists::Cut));
    }
    cut_note(
        &mut text,
        changes.added.iter().chain(&changes.changed),
        Lists::Cut,
    );
    for target in &changes.removed {
        let _ = writeln!(text, "- {target}");
    }
    if let Some(total) = changes.total_controls {
        let _ = writeln!(text, "{total} controls");
    }
    if let Some(list) = &changes.tabs {
        tabs(&mut text, list);
    }
    if text.is_empty() {
        text.push_str("no change in the controls or the text a view shows\n");
    }
    text
}

pub fn agent_text(cmd: &str, response: &Response, filtered: bool) -> Option<String> {
    let data = response.data.as_ref()?;
    let mut text = match cmd {
        "agent_observe" if filtered => {
            whole_lists_text(&serde_json::from_value(data.clone()).ok()?)
        }
        "agent_observe" => observation_text(&serde_json::from_value(data.clone()).ok()?),
        "agent_step" => step_text(&serde_json::from_value(data.clone()).ok()?),
        _ => return None,
    };
    if let Some(hint) = response
        .error_detail
        .as_ref()
        .and_then(|detail| detail.hint.as_deref())
    {
        let _ = writeln!(text, "hint: {hint}");
    }
    Some(text)
}

fn control_line(control: &AgentControl, lists: Lists) -> String {
    let mut line = format!("{} {} {:?}", control.target, control.role, control.name);
    if let Some(row) = &control.row {
        let _ = write!(line, " in {row:?}");
    }
    if let Some(value) = &control.value {
        let _ = write!(line, " value={value:?}");
    }
    let flags = [
        (control.disabled, "disabled"),
        (control.focused, "focused"),
        (control.readonly, "readonly"),
        (control.required, "required"),
        (control.checked == Some(true), "checked"),
        (control.expanded == Some(true), "expanded"),
        (
            control.expanded == Some(false)
                && !matches!(control.role.as_str(), "combobox" | "listbox"),
            "collapsed",
        ),
        (control.invalid, "invalid"),
    ];
    for (_, flag) in flags.iter().filter(|(on, _)| *on) {
        line.push(' ');
        line.push_str(flag);
    }
    if let Some(message) = &control.validation_message {
        let _ = write!(line, " {message:?}");
    }
    if !control.options.is_empty() {
        let shown = if cut(control, lists) {
            SHOWN_OPTIONS
        } else {
            control.options.len()
        };
        let quoted: Vec<String> = control
            .options
            .iter()
            .take(shown)
            .map(|option| format!("{option:?}"))
            .collect();
        let _ = write!(line, " options {}", quoted.join(" "));
        if shown < control.options.len() {
            let _ = write!(line, " and {} more", control.options.len() - shown);
        }
    }
    line
}

fn cut(control: &AgentControl, lists: Lists) -> bool {
    lists == Lists::Cut && is_long_list(&control.options)
}

fn cut_note<'a>(
    text: &mut String,
    controls: impl IntoIterator<Item = &'a AgentControl>,
    lists: Lists,
) {
    if controls.into_iter().any(|control| cut(control, lists)) {
        text.push_str("long lists are cut: select takes any option's label; view with the control's name or role as filter prints every option\n");
    }
}

fn controls(text: &mut String, list: &[AgentControl], lists: Lists) {
    let mut frame: Option<&str> = None;
    for control in list {
        let current = control.frame.as_deref();
        if current != frame {
            if let Some(url) = current {
                let _ = writeln!(text, "frame {url}");
            }
            frame = current;
        }
        let indent = if frame.is_some() { " " } else { "" };
        let _ = writeln!(text, "{indent}{}", control_line(control, lists));
    }
}

fn headings_and_messages(text: &mut String, headings: &[String], messages: &[String]) {
    for heading in headings {
        let _ = writeln!(text, "# {heading}");
    }
    for message in messages {
        let _ = writeln!(text, "! {message}");
    }
}

fn tabs(text: &mut String, list: &[AgentTab]) {
    text.push_str("tabs:\n");
    for tab in list {
        let marker = if tab.selected { "*" } else { " " };
        let _ = writeln!(text, "{marker}{} {:?} {}", tab.id, tab.title, tab.url);
    }
}

fn outcome(step: &AgentStepResult) -> String {
    let receipt = step
        .operation
        .as_ref()
        .and_then(|record| record.receipt.as_ref());
    let action = step
        .operation
        .as_ref()
        .map_or("step", |record| record.action.as_str());
    let status = match step.status {
        OperationStatus::VerifiedComplete => "verified",
        OperationStatus::NotDispatched => "not_dispatched",
        OperationStatus::OutcomeUnknown => "outcome_unknown",
        OperationStatus::Running => "running",
    };
    let mut line = format!("{action}: {status}");
    if let Some(effect) = receipt.and_then(|receipt| receipt.effect) {
        let _ = write!(line, ", saw {effect}");
    }
    if let Some(receipt) = receipt {
        let _ = write!(line, " ({} ms)", receipt.elapsed.as_millis());
    }
    if step.status != OperationStatus::VerifiedComplete {
        let _ = write!(line, "; operation {}", step.operation_id);
    }
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_error_names_its_code_once() {
        assert_eq!(
            ErrorDetail::new("ambiguous_target", "ambiguous_target: two matches").labelled(),
            "ambiguous_target: two matches"
        );
        assert_eq!(
            ErrorDetail::new("timeout", "took too long").labelled(),
            "timeout: took too long"
        );
    }

    fn control(target: &str, role: &str, name: &str) -> AgentControl {
        serde_json::from_value(json!({"target": target, "role": role, "name": name})).unwrap()
    }

    fn observation() -> AgentObservation {
        serde_json::from_value(json!({
            "observation_id": "o1",
            "tab_id": "T",
            "page": {
                "tab_id": "T", "url": "http://x/", "title": "Demo", "ready_state": "complete",
                "headings": ["Hello"], "messages": ["Saved"], "text_excerpt": "Hello there",
                "truncated": false,
                "frames": [{"url": "http://pay/", "title": "", "headings": [], "messages": [], "text_excerpt": "Card", "truncated": false}]
            },
            "tabs": [{"id": "T", "url": "http://x/", "title": "Demo", "selected": true}],
            "controls": [
                {"target": "@e1", "role": "textbox", "name": "Email", "required": true, "editable": true},
                {"target": "@e2", "role": "checkbox", "name": "Agree", "checked": false},
                {"target": "@e3", "role": "button", "name": "Menu", "expanded": false},
                {"target": "@e4", "role": "combobox", "name": "Country", "expanded": false},
                {"target": "@e5", "role": "textbox", "name": "Card", "invalid": true, "validation_message": "Too short", "frame": "http://pay/"}
            ],
            "truncated": true,
            "next_cursor": "o1:5",
            "total_controls": 9
        }))
        .unwrap()
    }

    #[test]
    fn a_view_prints_one_line_per_control_and_only_set_flags() {
        assert_eq!(
            observation_text(&observation()),
            "Demo | http://x/\n# Hello\n! Saved\n@e1 textbox \"Email\" required\n@e2 checkbox \"Agree\"\n@e3 button \"Menu\" collapsed\n@e4 combobox \"Country\"\nframe http://pay/\n @e5 textbox \"Card\" invalid \"Too short\"\ntext: Hello there\ntext in frame http://pay/: Card\n5 of 9 controls; next cursor o1:5\n"
        );
    }

    #[test]
    fn default_fields_are_left_out_of_the_json() {
        let json = serde_json::to_value(control("@e1", "button", "Go")).unwrap();
        assert_eq!(
            json,
            json!({"target": "@e1", "role": "button", "name": "Go"})
        );
    }

    #[test]
    fn several_tabs_are_listed_with_the_selected_one_marked() {
        let mut view = observation();
        view.tabs.push(AgentTab {
            id: "U".into(),
            url: "http://y/".into(),
            title: "Popup".into(),
            selected: false,
        });
        assert!(observation_text(&view)
            .ends_with("tabs:\n*T \"Demo\" http://x/\n U \"Popup\" http://y/\n"));
    }

    #[test]
    fn a_step_prints_its_outcome_and_only_what_changed() {
        let step: AgentStepResult = serde_json::from_value(json!({
            "status": "outcome_unknown",
            "operation_id": "op-1",
            "operation": null,
            "operation_error": {"code": "outcome_unknown", "message": "Inspect it"},
            "observation": observation(),
            "changes": {
                "url": "http://x/#done",
                "messages": ["Coupon applied"],
                "text": "Coupon applied",
                "added": [{"target": "@e9", "role": "button", "name": "Remove coupon"}],
                "changed": [{"target": "@e2", "role": "checkbox", "name": "Agree", "checked": true}],
                "removed": ["@e3"]
            },
            "observation_error": null
        }))
        .unwrap();
        assert_eq!(
            step_text(&step),
            "step: outcome_unknown; operation op-1\noutcome_unknown: Inspect it\nurl http://x/#done\n! Coupon applied\ntext: Coupon applied\n+ @e9 button \"Remove coupon\"\n~ @e2 checkbox \"Agree\" checked\n- @e3\n"
        );
    }

    fn select(name: &str, count: usize) -> AgentControl {
        let mut control = control("@e1", "combobox", name);
        control.options = (1..=count).map(|n| format!("Región {n}")).collect();
        control.value = control.options.last().cloned();
        control
    }

    fn with_controls(controls: Vec<AgentControl>) -> AgentObservation {
        serde_json::from_value(json!({
            "observation_id": "o1", "tab_id": "T", "page": null, "tabs": [],
            "total_controls": controls.len(), "controls": controls, "truncated": false
        }))
        .unwrap()
    }

    #[test]
    fn a_long_list_prints_its_value_its_first_options_and_how_many_were_cut() {
        let view = with_controls(vec![select("Region", 21), select("Province", 300)]);
        let text = observation_text(&view);
        assert_eq!(
            text,
            "@e1 combobox \"Region\" value=\"Región 21\" options \"Región 1\" \"Región 2\" \"Región 3\" \"Región 4\" \"Región 5\" and 16 more\n@e1 combobox \"Province\" value=\"Región 300\" options \"Región 1\" \"Región 2\" \"Región 3\" \"Región 4\" \"Región 5\" and 295 more\nlong lists are cut: select takes any option's label; view with the control's name or role as filter prints every option\n"
        );
    }

    #[test]
    fn a_list_of_twenty_options_prints_whole_and_without_a_note() {
        let text = observation_text(&with_controls(vec![select("Region", 20)]));
        assert!(text.ends_with(" \"Región 19\" \"Región 20\"\n"));
        assert_eq!(text.matches("\"Región ").count(), 21);
    }

    #[test]
    fn a_filtered_view_prints_every_option() {
        let view = with_controls(vec![select("Region", 300)]);
        let response = Response::ok(serde_json::to_value(&view).unwrap());
        let whole = agent_text("agent_observe", &response, true).unwrap();
        assert!(whole.ends_with(" \"Región 299\" \"Región 300\"\n"));
        assert_eq!(whole.matches("\"Región ").count(), 301);
        assert!(agent_text("agent_observe", &response, false)
            .unwrap()
            .contains(" and 295 more\n"));
    }

    #[test]
    fn a_step_cuts_the_long_lists_it_changed_and_says_so_once() {
        let changes = AgentChanges {
            added: vec![select("Region", 300)],
            changed: vec![select("Province", 300)],
            removed: vec!["@e9".into()],
            ..Default::default()
        };
        let text = changes_text(&changes);
        assert_eq!(text.matches(" and 295 more\n").count(), 2);
        assert_eq!(text.matches("long lists are cut").count(), 1);
        assert!(text.contains("value=\"Región 300\""));
        assert!(text.ends_with("prints every option\n- @e9\n"));
    }

    #[test]
    fn a_step_without_changes_prints_the_full_view() {
        let step = AgentStepResult {
            status: OperationStatus::VerifiedComplete,
            operation_id: "op-1".into(),
            operation: None,
            operation_error: None,
            observation: Some(observation()),
            changes: None,
            observation_error: None,
        };
        assert!(step_text(&step).starts_with("step: verified\nDemo | http://x/\n"));
    }

    #[test]
    fn an_open_prints_its_outcome_then_the_view_or_why_there_is_none() {
        let record: OperationRecord = serde_json::from_value(json!({
            "action": "navigate", "dispatch_intent": true, "id": "op-1",
            "outcome": "verified_complete", "preparation_intent": false,
            "receipt": {"action": "navigate", "already_satisfied": false, "cleanup_pending": false,
                "dispatch": "acknowledged", "elapsed_ms": 26, "finished_at_ms": 0,
                "outcome": "verified_complete", "preparation_may_have_executed": false,
                "started_at_ms": 0, "target_id": "T", "verification": "document_ready"},
            "runtime_id": "r", "started_at_ms": 0, "finished_at_ms": 0, "state": "finished",
            "status": "verified_complete", "target_id": "T"
        }))
        .unwrap();
        assert!(opened_text(record.clone(), Ok(observation()))
            .starts_with("navigate: verified (26 ms)\nDemo | http://x/\n# Hello\n"));
        assert_eq!(
            opened_text(record, Err("dialog_open".into())),
            "navigate: verified (26 ms)\nno fresh page state: dialog_open\n"
        );
    }

    #[test]
    fn an_empty_change_says_so() {
        assert_eq!(
            changes_text(&AgentChanges::default()),
            "no change in the controls or the text a view shows\n"
        );
    }

    #[test]
    fn only_view_and_step_replies_render_as_text() {
        let response = Response::ok(serde_json::to_value(observation()).unwrap());
        assert!(agent_text("agent_observe", &response, false).is_some());
        assert!(agent_text("text", &response, false).is_none());
    }
}
