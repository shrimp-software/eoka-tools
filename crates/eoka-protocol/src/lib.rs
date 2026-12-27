#[macro_use]
mod catalog_macro;

mod agent;
mod agent_text;
mod api;
mod args;
mod catalog;
pub mod codes;
mod context;
mod datadome;
mod download;
pub mod env;
mod extract;
pub mod launch_spec;
mod live;
mod metadata;
mod network;
mod operations;
mod response;
mod results;
#[cfg(feature = "runner-config")]
pub mod runner_config;
mod script;
pub mod sidecar;
mod turnstile;
pub mod wire;

pub use agent::*;
pub use agent_text::{
    action_text, agent_text, changes_text, is_long_list, kept_apis_text, kept_script_line,
    kept_scripts_text, observation_text, opened_text, shell_word, step_text, whole_lists_text,
};
pub use api::*;
pub use args::*;
pub use catalog::*;
pub use codes::DetailCode;
pub use context::*;
pub use datadome::*;
pub use download::*;
pub use extract::*;
pub use launch_spec::{auto_connect, resolve_cdp_spec, resolve_proxy_spec, LaunchSpec};
pub use live::*;
pub use metadata::{
    OperationCapability, OperationExposure, OperationNeeds, OperationReply, ToolManifestEntry,
};
pub use network::*;
pub use operations::*;
pub use response::{Answer, ErrorDetail, Reply, Response, ResponseMeta};
pub use results::*;
pub use script::*;
pub use turnstile::*;

#[cfg(test)]
mod tests;
