mod config;
mod runner;
mod session;

pub use config::{
    Action, BrowserConfig, Config, ParamDef, Params, PerformAction, SuccessCondition, Target,
    TargetUrl,
};
pub use runner::{RunResult, Runner};
pub use session::in_session;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("config error: {0}")]
    Config(String),

    #[error("yaml parse error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("browser error: {0}")]
    Browser(#[from] eoka::Error),

    #[error("action failed: {0}")]
    ActionFailed(String),

    #[error("timeout: {0}")]
    Timeout(String),

    #[error("assertion failed: {0}")]
    AssertionFailed(String),

    #[error("{}", operation_text(.0))]
    Operation(Box<eoka_protocol::OperationRecord>),
}

impl From<eoka_protocol::runner_config::ConfigError> for Error {
    fn from(error: eoka_protocol::runner_config::ConfigError) -> Self {
        use eoka_protocol::runner_config::ConfigError;
        match error {
            ConfigError::Invalid(message) => Self::Config(message),
            ConfigError::Yaml(error) => Self::Yaml(error),
            ConfigError::Io(error) => Self::Io(error),
        }
    }
}

fn operation_text(record: &eoka_protocol::OperationRecord) -> String {
    let mut text = format!(
        "Operation {}: {:?} ({})",
        record.id,
        record.outcome,
        record.error_code.as_deref().unwrap_or_default()
    );
    if let Some(error) = &record.error {
        text.push_str(": ");
        text.push_str(&error.message);
    }
    text
}
