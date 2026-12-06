use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Target {
    pub selector: Option<String>,
    pub text: Option<String>,
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.selector, &self.text) {
            (Some(s), _) => write!(f, "selector '{}'", s),
            (_, Some(t)) => write!(f, "text '{}'", t),
            _ => write!(f, "unknown"),
        }
    }
}

macro_rules! actions {
    ($($variant:ident $(($payload:ty))? => $name:literal,)*) => {
        #[derive(Debug, Clone)]
        pub enum Action {
            $($variant $(($payload))?,)*
        }

        impl Action {
            pub fn name(&self) -> &'static str {
                match self {
                    $(actions!(@pattern $variant $(($payload))?) => $name,)*
                }
            }
        }

        const ACTION_NAMES: &[&str] = &[$($name,)*];

        fn unit_action(name: &str) -> Option<Action> {
            match name {
                $($name => actions!(@unit $variant $(($payload))?),)*
                _ => None,
            }
        }

        fn action_from_map<'de, M: MapAccess<'de>>(
            name: &str,
            map: &mut M,
        ) -> Result<Action, M::Error> {
            Ok(match name {
                $($name => actions!(@value map $variant $(($payload))?),)*
                other => return Err(de::Error::unknown_variant(other, ACTION_NAMES)),
            })
        }
    };
    (@pattern $variant:ident) => { Self::$variant };
    (@pattern $variant:ident ($payload:ty)) => { Self::$variant(_) };
    (@unit $variant:ident) => { Some(Action::$variant) };
    (@unit $variant:ident ($payload:ty)) => { None };
    (@value $map:ident $variant:ident) => {{
        $map.next_value::<serde_yaml::Value>()?;
        Action::$variant
    }};
    (@value $map:ident $variant:ident ($payload:ty)) => { Action::$variant($map.next_value()?) };
}

actions! {
    Perform(eoka_protocol::ActionPerformArgs) => "perform",
    Goto(GotoAction) => "goto",
    Back => "back",
    Forward => "forward",
    Reload => "reload",
    Wait(WaitAction) => "wait",
    WaitForNetworkIdle(WaitForNetworkIdleAction) => "wait_for_network_idle",
    WaitFor(WaitForAction) => "wait_for",
    WaitForVisible(WaitForAction) => "wait_for_visible",
    WaitForHidden(WaitForAction) => "wait_for_hidden",
    WaitForText(WaitForTextAction) => "wait_for_text",
    WaitForUrl(WaitForUrlAction) => "wait_for_url",
    WaitForEmail(WaitForEmailAction) => "wait_for_email",
    Click(ClickAction) => "click",
    TryClick(TargetAction) => "try_click",
    TryClickAny(TryClickAnyAction) => "try_click_any",
    Fill(FillAction) => "fill",
    Type(TypeAction) => "type",
    Clear(ClearAction) => "clear",
    Select(SelectAction) => "select",
    PressKey(PressKeyAction) => "press_key",
    Hover(TargetAction) => "hover",
    SetCookie(SetCookieAction) => "set_cookie",
    DeleteCookie(DeleteCookieAction) => "delete_cookie",
    Execute(ExecuteAction) => "execute",
    Scroll(ScrollAction) => "scroll",
    ScrollTo(TargetAction) => "scroll_to",
    Screenshot(ScreenshotAction) => "screenshot",
    Log(LogAction) => "log",
    AssertText(AssertTextAction) => "assert_text",
    AssertUrl(AssertUrlAction) => "assert_url",
    IfTextExists(IfTextExistsAction) => "if_text_exists",
    IfSelectorExists(IfSelectorExistsAction) => "if_selector_exists",
    Repeat(RepeatAction) => "repeat",
    Include(IncludeAction) => "include",
}

impl<'de> Deserialize<'de> for Action {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(ActionVisitor)
    }
}

struct ActionVisitor;

impl<'de> Visitor<'de> for ActionVisitor {
    type Value = Action;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an action (string for unit variants, or map with single key)")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        unit_action(value)
            .ok_or_else(|| de::Error::unknown_variant(value, &["back", "forward", "reload"]))
    }

    fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let key: String = map
            .next_key()?
            .ok_or_else(|| de::Error::custom("expected action type key"))?;
        action_from_map(&key, &mut map)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GotoAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WaitAction {
    pub ms: u64,
}

fn default_idle_ms() -> u64 {
    500
}
fn default_timeout_ms() -> u64 {
    10000
}

#[derive(Debug, Clone, Deserialize)]
pub struct WaitForNetworkIdleAction {
    #[serde(default = "default_idle_ms")]
    pub idle_ms: u64,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WaitForAction {
    pub selector: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WaitForTextAction {
    pub text: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WaitForUrlAction {
    pub contains: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImapConfigAction {
    pub host: String,
    #[serde(default = "ImapConfigAction::default_port")]
    pub port: u16,
    #[serde(default = "ImapConfigAction::default_tls")]
    pub tls: bool,
    pub username: String,
    pub password: String,
    #[serde(default = "ImapConfigAction::default_mailbox")]
    pub mailbox: String,
}

impl ImapConfigAction {
    fn default_port() -> u16 {
        993
    }
    fn default_tls() -> bool {
        true
    }
    fn default_mailbox() -> String {
        "INBOX".into()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct EmailFilterAction {
    pub from: Option<String>,
    pub subject_contains: Option<String>,
    pub unseen_only: bool,
    pub since_minutes: Option<i64>,
    pub mark_seen: bool,
}

impl Default for EmailFilterAction {
    fn default() -> Self {
        Self {
            from: None,
            subject_contains: None,
            unseen_only: true,
            since_minutes: None,
            mark_seen: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct WaitForEmailAction {
    pub imap: ImapConfigAction,
    #[serde(default)]
    pub filter: EmailFilterAction,
    #[serde(default = "WaitForEmailAction::default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "WaitForEmailAction::default_poll_interval_ms")]
    pub poll_interval_ms: u64,
    #[serde(default)]
    pub extract: EmailExtractAction,
    #[serde(default)]
    pub action: Option<EmailAction>,
}

impl WaitForEmailAction {
    fn default_timeout_ms() -> u64 {
        120_000
    }
    fn default_poll_interval_ms() -> u64 {
        2_000
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct EmailExtractAction {
    pub link: Option<EmailLinkExtract>,
    pub code: Option<EmailCodeExtract>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EmailLinkExtract {
    pub allow_domains: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EmailCodeExtract {
    pub regex: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailAction {
    OpenLink(EmailOpenLinkAction),
    Fill(EmailFillAction),
}

#[derive(Debug, Clone, Default)]
pub struct EmailOpenLinkAction;

impl<'de> Deserialize<'de> for EmailOpenLinkAction {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let v = serde_yaml::Value::deserialize(deserializer)?;
        match v {
            serde_yaml::Value::Null | serde_yaml::Value::Mapping(_) => Ok(Self),
            _ => Err(serde::de::Error::custom(
                "expected null or empty map for open_link",
            )),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct EmailFillAction {
    pub selector: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClickAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    #[serde(default)]
    pub human: bool,
    #[serde(default)]
    pub scroll_into_view: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TryClickAnyAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    pub selectors: Option<Vec<String>>,
    pub texts: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FillAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    pub value: String,
    #[serde(default)]
    pub input_mode: eoka::InputMode,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TypeAction {
    #[serde(default)]
    pub input_mode: eoka::InputMode,
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClearAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SelectAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PressKeyAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    pub key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TargetAction {
    #[serde(flatten)]
    pub operation: eoka_protocol::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetCookieAction {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeleteCookieAction {
    pub name: String,
    pub domain: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExecuteAction {
    pub js: String,
}

fn default_scroll_amount() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScrollAction {
    pub direction: ScrollDirection,
    #[serde(default = "default_scroll_amount")]
    pub amount: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScreenshotAction {
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogAction {
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssertTextAction {
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssertUrlAction {
    pub contains: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IfTextExistsAction {
    pub text: String,
    #[serde(rename = "then")]
    pub then_actions: Vec<Action>,
    #[serde(rename = "else", default)]
    pub else_actions: Vec<Action>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IfSelectorExistsAction {
    pub selector: String,
    #[serde(rename = "then")]
    pub then_actions: Vec<Action>,
    #[serde(rename = "else", default)]
    pub else_actions: Vec<Action>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RepeatAction {
    pub times: u32,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IncludeAction {
    pub path: String,

    #[serde(default)]
    pub params: std::collections::HashMap<String, String>,
}
