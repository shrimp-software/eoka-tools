mod shop;
mod tools;

pub use shop::{Amazon, OrderSummary, PlacedOrder, PreparedOrder, SearchResult};
pub use tools::{serve, AmazonTools};

pub const URL: &str = "EOKA_AMAZON_URL";
pub const PROFILE: &str = "EOKA_AMAZON_PROFILE";

pub fn from_env() -> Amazon {
    let base = std::env::var(URL).unwrap_or_else(|_| "https://www.amazon.com".to_owned());
    let profile = std::env::var_os(PROFILE).map_or_else(
        || eoka_protocol::launch_spec::profile_dir("amazon"),
        Into::into,
    );
    let headless = std::env::var(eoka_protocol::env::HEADLESS)
        .map_or(true, |value| value != "0" && value != "false");
    Amazon::new(base, profile, headless)
}
