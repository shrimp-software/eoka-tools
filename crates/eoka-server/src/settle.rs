use std::future::IntoFuture;
use std::time::Duration;

use eoka::{Expectation, Page};
use serde_json::{json, Value};

use crate::agent::document_identity;
use crate::engine::blockers;
use crate::page_context::evaluate_in_world;

const WORLD: &str = "eoka-settle";
const WITNESS: &str = include_str!("js/settle.js");
const INJECTED: &str = "globalThis.injected = true";
const SETTLED: &str = "globalThis.settled?.() === true";

async fn on_new_documents(page: &Page, source: &str) -> eoka::Result<()> {
    page.session()
        .send::<_, Value>(
            "Page.addScriptToEvaluateOnNewDocument",
            &json!({ "source": source, "worldName": WORLD }),
        )
        .await
        .map(drop)
}

pub async fn witness(page: &Page) -> eoka::Result<()> {
    on_new_documents(page, WITNESS).await
}

pub async fn note_injected_script(page: &Page) -> eoka::Result<()> {
    on_new_documents(page, INJECTED).await
}

pub async fn quiet_or_settled(page: &Page, quiet: Duration, budget: Duration) -> eoka::Result<()> {
    let idle = page
        .wait_until(Expectation::network_idle(quiet))
        .timeout(budget)
        .into_future();
    tokio::select! {
        () = settled(page) => Ok(()),
        waited = idle => waited,
    }
}

async fn settled(page: &Page) {
    if !proven_settled(page).await.unwrap_or(false) {
        std::future::pending::<()>().await;
    }
}

pub(crate) async fn proven_settled(page: &Page) -> anyhow::Result<bool> {
    page.wait_until(Expectation::network_idle(Duration::ZERO))
        .await?;
    let document = document_identity(page).await?;
    let frame = page.target_id().as_str();
    if evaluate_in_world(page.session(), frame, WORLD, SETTLED).await? != json!(true) {
        return Ok(false);
    }
    Ok(document == document_identity(page).await? && !blockers::leaving(page))
}
