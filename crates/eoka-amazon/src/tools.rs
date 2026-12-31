use crate::Amazon;
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router, ErrorData, ServerHandler, ServiceExt,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Deserialize, schemars::JsonSchema)]
pub struct SearchArgs {
    #[schemars(description = "What to search for, as typed into Amazon's search box")]
    pub query: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PrepareArgs {
    #[schemars(description = "The item's 10-character ASIN from amazon_search")]
    pub asin: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PlaceArgs {
    #[schemars(description = "The asin amazon_prepare_order returned")]
    pub asin: String,
    #[schemars(description = "The total amazon_prepare_order returned, exactly, such as $12.99")]
    pub total: String,
}

#[derive(Clone)]
pub struct AmazonTools {
    amazon: Arc<Amazon>,
    tool_router: ToolRouter<AmazonTools>,
}

fn reply<T: Serialize>(result: anyhow::Result<T>) -> CallToolResult {
    match result.and_then(|value| Ok(serde_json::to_string_pretty(&value)?)) {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(format!("{error:#}"))]),
    }
}

#[tool_router]
impl AmazonTools {
    pub fn new(amazon: Arc<Amazon>) -> Self {
        Self {
            amazon,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Search Amazon. Returns up to 20 results with asin, title, price, rating, and Prime and Sponsored flags.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn amazon_search(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(reply(self.amazon.search(&args.query).await))
    }

    #[tool(
        description = "Start buying one of an item with Buy Now and stop on Amazon's final checkout page without ordering. Returns the order total and the checkout page text (address, payment, delivery). Show the item, total, address and delivery to the user and ask them to confirm before calling amazon_place_order.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = true
        )
    )]
    async fn amazon_prepare_order(
        &self,
        Parameters(args): Parameters<PrepareArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(reply(self.amazon.prepare_order(&args.asin).await))
    }

    #[tool(
        description = "Place the order amazon_prepare_order prepared, spending the user's money. Call it only after the user has explicitly said yes to this item and total. It refuses when the asin or total differ from the prepared order, when the checkout total has changed, or when the order was prepared over 10 minutes ago. Never call it twice for one confirmation: if it reports an unknown outcome, check amazon_orders.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn amazon_place_order(
        &self,
        Parameters(args): Parameters<PlaceArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(reply(
            self.amazon.place_order(&args.asin, &args.total).await,
        ))
    }

    #[tool(
        description = "List the most recent Amazon orders with order number, date, total, delivery status and items.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn amazon_orders(&self) -> Result<CallToolResult, ErrorData> {
        Ok(reply(self.amazon.orders().await))
    }

    #[tool(
        description = "Open a visible Chrome window on Amazon for the user to sign in, or to solve a captcha Amazon showed. Tell the user to sign in there with Keep me signed in ticked. Waits up to 5 minutes. The login is kept in a persistent profile, so this is needed only when another tool says the user is signed out.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = true
        )
    )]
    async fn amazon_sign_in(&self) -> Result<CallToolResult, ErrorData> {
        Ok(reply(self.amazon.sign_in().await))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for AmazonTools {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("eoka-amazon", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Search and order on Amazon in the user's own signed-in browser profile. To buy: amazon_search, then amazon_prepare_order, then show the user the total and checkout details and wait for their explicit yes, then amazon_place_order.",
            )
    }
}

pub async fn serve(amazon: Arc<Amazon>) -> anyhow::Result<()> {
    let service = AmazonTools::new(Arc::clone(&amazon))
        .serve(rmcp::transport::stdio())
        .await?;
    tokio::select! {
        result = service.waiting() => { result?; }
        _ = tokio::signal::ctrl_c() => {}
    }
    amazon.close().await;
    Ok(())
}
