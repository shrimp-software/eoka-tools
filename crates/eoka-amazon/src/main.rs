const USAGE: &str = "Usage: eoka-amazon

Serves amazon_search, amazon_prepare_order, amazon_place_order, amazon_orders and amazon_sign_in over MCP on stdin and stdout.
Register it with: claude mcp add amazon -- eoka-amazon

Environment:
  EOKA_AMAZON_PROFILE   Chrome profile that keeps the Amazon login (default: eoka's `amazon` profile)
  EOKA_AMAZON_URL       Amazon site (default https://www.amazon.com)
  EOKA_HEADLESS         0 shows the browser window for every tool, not only amazon_sign_in
";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--help" | "-h") => {
            print!("{USAGE}");
            return Ok(());
        }
        Some(_) => {
            eprint!("{USAGE}");
            std::process::exit(2);
        }
    }
    eoka_amazon::serve(std::sync::Arc::new(eoka_amazon::from_env())).await
}
