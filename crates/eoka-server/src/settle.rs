use std::future::IntoFuture;
use std::time::Duration;

use eoka::{Expectation, Page};
use serde_json::{json, Value};

use crate::agent::document_identity;
use crate::engine::blockers;
use crate::page_context::{evaluate_in, open_world};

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

type Asked = (String, Value);

async fn asked(page: &Page) -> anyhow::Result<Asked> {
    let world = async { Ok(open_world(page.session(), page.target_id().as_str(), WORLD).await?) };
    tokio::try_join!(document_identity(page), world)
}

async fn settled_in(page: &Page, (document, world): Asked) -> anyhow::Result<Option<bool>> {
    let settled = async { Ok(evaluate_in(page.session(), &world, SETTLED).await?) };
    let (settled, now) = tokio::try_join!(settled, document_identity(page))?;
    Ok((document == now).then(|| settled == json!(true)))
}

pub(crate) async fn proven_settled(page: &Page) -> anyhow::Result<bool> {
    let idle = page
        .wait_until(Expectation::network_idle(Duration::ZERO))
        .into_future();
    let (idle, early) = tokio::join!(idle, asked(page));
    idle?;
    let known = match early {
        Ok(early) => settled_in(page, early).await.ok().flatten(),
        Err(_) => None,
    };
    let settled = match known {
        Some(settled) => settled,
        None => settled_in(page, asked(page).await?).await?.unwrap_or(false),
    };
    Ok(settled && !blockers::leaving(page))
}
