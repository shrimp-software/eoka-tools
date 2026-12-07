pub mod actions;
mod keys;
pub mod params;
pub mod schema;
#[cfg(test)]
mod tests;

pub use actions::{Action, PerformAction, Target};
pub use params::{ParamDef, Params};
pub use schema::{BrowserConfig, Config, SuccessCondition, TargetUrl};
