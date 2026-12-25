use eoka_protocol::{AgentObservation, OperationRecord};

pub fn opened_text(
    record: OperationRecord,
    observed: Result<AgentObservation, String>,
    run: &str,
    call: &str,
) -> String {
    let url = observed
        .as_ref()
        .ok()
        .and_then(|observation| observation.page.as_ref())
        .map(|page| page.url.clone());
    let kept = url
        .as_deref()
        .map(|url| crate::script::library::list(Some(url)))
        .unwrap_or_default();
    let apis = url
        .as_deref()
        .map(|url| crate::api::library::list(Some(url)))
        .unwrap_or_default();
    format!(
        "{}{}{}",
        eoka_protocol::opened_text(record, observed),
        eoka_protocol::kept_scripts_text(&kept, run),
        eoka_protocol::kept_apis_text(&apis, call)
    )
}
