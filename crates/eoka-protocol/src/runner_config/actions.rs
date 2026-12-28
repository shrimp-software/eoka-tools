use super::keys;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;

#[derive(Debug, Clone, Deserialize, Default, JsonSchema)]
pub struct Target {
    pub selector: Option<String>,
    pub text: Option<String>,
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.selector, &self.text) {
            (Some(s), _) => write!(f, "selector '{s}'"),
            (_, Some(t)) => write!(f, "text '{t}'"),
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
                $($name => actions!(@value map $name $variant $(($payload))?),)*
                other => return Err(de::Error::unknown_variant(other, ACTION_NAMES)),
            })
        }
    };
    (@pattern $variant:ident) => { Self::$variant };
    (@pattern $variant:ident ($payload:ty)) => { Self::$variant(_) };
    (@unit $variant:ident) => { Some(Action::$variant) };
    (@unit $variant:ident ($payload:ty)) => { None };
    (@value $map:ident $name:literal $variant:ident) => {{
        unit_payload($name, concat!("- ", $name), $map.next_value()?)?;
        Action::$variant
    }};
    (@value $map:ident $name:literal $variant:ident ($payload:ty)) => {
        Action::$variant(payload::<$payload, M::Error>($name, $map.next_value()?)?)
    };
}

actions! {
    Perform(Box<PerformAction>) => "perform",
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

fn unit_payload<E: de::Error>(
    name: &str,
    example: &str,
    value: serde_yaml::Value,
) -> Result<(), E> {
    match value {
        serde_yaml::Value::Null => Ok(()),
        serde_yaml::Value::Mapping(map) if map.is_empty() => Ok(()),
        _ => Err(E::custom(format!(
            "`{name}` takes no keys; write `{example}`"
        ))),
    }
}

fn payload<P: DeserializeOwned + JsonSchema, E: de::Error>(
    name: &str,
    mut value: serde_yaml::Value,
) -> Result<P, E> {
    keys::check::<P>(name, &value).map_err(E::custom)?;
    keys::coerce::<P>(&mut value);
    if name == "perform" {
        if let serde_yaml::Value::Mapping(map) = &mut value {
            map.entry("operation_id".into())
                .or_insert_with(|| serde_yaml::Value::String(String::new()));
        }
    }
    serde_yaml::from_value(value).map_err(|error| E::custom(format!("`{name}`: {error}")))
}

impl JsonSchema for Action {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Action".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({})
    }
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
        let action = action_from_map(&key, &mut map)?;
        if let Action::Perform(perform) = &action {
            crate::check_script_frame(&perform.request, perform.frame.as_ref())
                .map_err(|problem| de::Error::custom(format!("`perform`: {problem}")))?;
        }
        match map.next_key::<String>()? {
            Some(extra) => Err(de::Error::custom(keys::single_key_map_error(
                "action", &key, &extra,
            ))),
            None => Ok(action),
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct PerformAction {
    #[serde(default)]
    pub frame: Option<crate::ScriptFrame>,
    #[serde(default)]
    #[schemars(
        description = "Other targets for the same element, tried in order when the action's target matches nothing. script save records them from the element's test id, id, name, placeholder, label and text."
    )]
    pub fallback: Vec<crate::LocatorSpec>,
    #[serde(default)]
    #[schemars(
        description = "Text of the row, list item or card the target sits in, one entry per line or cell. The step acts only on the target whose row holds every entry exactly, and refuses before acting when no row or several rows do. target must be a role: locator; its index then counts inside the row. script save records it for controls that repeat in a list; remove entries that change, such as a time."
    )]
    pub row: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Answer for the JavaScript dialog the action opens, as script save recorded it when the dialog was answered. Only `eoka script run` answers it; eoka-runner refuses such a step."
    )]
    pub dialog: Option<crate::ScriptDialog>,
    #[serde(flatten)]
    pub request: crate::ActionPerformArgs,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GotoAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitAction {
    pub ms: u64,
}

fn default_idle_ms() -> u64 {
    500
}
fn default_timeout_ms() -> u64 {
    10000
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitForNetworkIdleAction {
    #[serde(default = "default_idle_ms")]
    pub idle_ms: u64,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitForAction {
    pub selector: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitForTextAction {
    pub text: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitForUrlAction {
    pub contains: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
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

impl std::fmt::Debug for ImapConfigAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImapConfigAction")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls", &self.tls)
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .field("mailbox", &self.mailbox)
            .finish()
    }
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

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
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

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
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

#[derive(Debug, Clone, Deserialize, Default, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailExtractAction {
    pub link: Option<EmailLinkExtract>,
    pub code: Option<EmailCodeExtract>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailLinkExtract {
    pub allow_domains: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailCodeExtract {
    pub regex: String,
}

#[derive(Debug, Clone, JsonSchema)]
#[schemars(rename_all = "snake_case")]
pub enum EmailAction {
    OpenLink(EmailOpenLinkAction),
    Fill(EmailFillAction),
}

impl<'de> Deserialize<'de> for EmailAction {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let serde_yaml::Value::Mapping(map) = serde_yaml::Value::deserialize(deserializer)? else {
            return Err(de::Error::custom(
                "expected `open_link: {}` or `fill: { selector }`",
            ));
        };
        let mut entries = map.into_iter();
        let (Some((serde_yaml::Value::String(kind), value)), None) =
            (entries.next(), entries.next())
        else {
            return Err(de::Error::custom(
                "an email action has exactly one key: `open_link` or `fill`",
            ));
        };
        let action = match kind.as_str() {
            "open_link" => unit_payload("open_link", "open_link: {}", value)
                .map(|()| Self::OpenLink(EmailOpenLinkAction)),
            "fill" => serde_yaml::from_value(value).map(Self::Fill),
            other => return Err(de::Error::unknown_variant(other, &["open_link", "fill"])),
        };
        action.map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, Default, JsonSchema)]
pub struct EmailOpenLinkAction;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailFillAction {
    pub selector: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClickAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    #[serde(default)]
    pub human: bool,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TryClickAnyAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    pub selectors: Option<Vec<String>>,
    pub texts: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FillAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    pub value: String,
    #[serde(default)]
    pub input_mode: Option<eoka::InputMode>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypeAction {
    #[serde(default)]
    pub input_mode: Option<eoka::InputMode>,
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClearAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SelectAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PressKeyAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    pub key: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TargetAction {
    #[serde(flatten)]
    pub operation: crate::ActionSettings,
    #[serde(flatten)]
    pub target: Target,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetCookieAction {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteCookieAction {
    pub name: String,
    pub domain: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExecuteAction {
    pub js: String,
}

fn default_scroll_amount() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScrollAction {
    pub direction: ScrollDirection,
    #[serde(default = "default_scroll_amount")]
    pub amount: u32,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScreenshotAction {
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogAction {
    pub message: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssertTextAction {
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssertUrlAction {
    pub contains: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IfTextExistsAction {
    pub text: String,
    #[serde(rename = "then")]
    pub then_actions: Vec<Action>,
    #[serde(rename = "else", default)]
    pub else_actions: Vec<Action>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IfSelectorExistsAction {
    pub selector: String,
    #[serde(rename = "then")]
    pub then_actions: Vec<Action>,
    #[serde(rename = "else", default)]
    pub else_actions: Vec<Action>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RepeatAction {
    pub times: u32,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IncludeAction {
    pub path: String,

    #[serde(default)]
    pub params: std::collections::HashMap<String, String>,
}
