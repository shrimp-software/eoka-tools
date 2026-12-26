use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::{Map, Value};

use eoka_protocol::ReadArgs;
use eoka_server::extract::{check_max_chars, Piece};

const PAGED: &[&str] = &[
    "text",
    "content",
    "snapshot",
    "find",
    "get_text",
    "get_attribute",
    "storage",
    "dump_storage",
    "network_show",
];

const WINDOW: &[(&str, &str)] = &[
    (
        "max_chars",
        "Characters to return; a longer reply is cut and names the offset to continue from.",
    ),
    ("offset", "Character to start from."),
];

enum Rest {
    Offset,
    MaxSize,
    LessCode,
    Observe,
}

impl Rest {
    fn of(cmd: &str, arguments: &Value) -> Option<Self> {
        match cmd {
            "eval" if arguments["max_size"].is_null() => Some(Self::MaxSize),
            "frame_eval" => Some(Self::LessCode),
            "screenshot" => Some(Self::Observe),
            _ if PAGED.contains(&cmd) => Some(Self::Offset),
            _ => None,
        }
    }

    fn shown(&self, piece: Piece) -> String {
        match self {
            Self::Offset => piece.into_text(),
            Self::MaxSize => piece.into_text_naming(
                ". The code has run. For the rest, return only the part you need, or set max_size (bytes) to get the whole value",
            ),
            Self::LessCode => piece.into_text_naming(
                ". The code has run. For the rest, return only the part you need",
            ),
            Self::Observe => piece.into_text_naming(
                "; agent_observe lists every control, a page at a time",
            ),
        }
    }
}

pub(super) struct Limit {
    rest: Option<Rest>,
    window: ReadArgs,
}

impl Limit {
    pub(super) fn take(cmd: &str, arguments: &mut Value) -> Result<Self, String> {
        let mut given = Map::new();
        if let Some(arguments) = arguments.as_object_mut().filter(|_| PAGED.contains(&cmd)) {
            for (name, _) in WINDOW {
                given.extend(arguments.remove_entry(*name));
            }
        }
        let window: ReadArgs = serde_json::from_value(Value::Object(given))
            .map_err(|error| format!("failed to deserialize parameters: {error}"))?;
        check_max_chars(window.max_chars).map_err(|error| error.message)?;
        Ok(Self {
            rest: Rest::of(cmd, arguments),
            window,
        })
    }

    pub(super) fn apply(&self, mut result: CallToolResult) -> CallToolResult {
        let Some(rest) = self.rest.as_ref().filter(|_| result.is_error != Some(true)) else {
            return result;
        };
        for block in &mut result.content {
            if let ContentBlock::Text(content) = block {
                content.text = rest.shown(Piece::of(
                    &content.text,
                    self.window.offset,
                    self.window.max_chars,
                ));
            }
        }
        result
    }
}

pub(super) fn with_window(cmd: &str, mut schema: Value) -> Value {
    if !PAGED.contains(&cmd) {
        return schema;
    }
    let read = super::lean::lean(eoka_protocol::input_schema_for_cmd("read"));
    for (name, about) in WINDOW {
        let mut property = read["properties"][name].clone();
        property["description"] = Value::from(*about);
        schema["properties"][name] = property;
    }
    schema
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shown(cmd: &str, mut arguments: Value, whole: &str) -> String {
        let limit = Limit::take(cmd, &mut arguments).unwrap();
        let result = limit.apply(CallToolResult::success(vec![ContentBlock::text(whole)]));
        serde_json::to_value(&result.content[0]).unwrap()["text"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn a_reply_at_the_limit_is_unchanged_and_a_longer_one_says_how_to_get_the_rest() {
        let fits = "x".repeat(40_000);
        let long = "x".repeat(40_001);
        for (cmd, rest) in [
            ("text", "continue with offset 40000]"),
            ("snapshot", "continue with offset 40000]"),
            ("eval", "max_size (bytes) to get the whole value]"),
            ("frame_eval", "return only the part you need]"),
            (
                "screenshot",
                "agent_observe lists every control, a page at a time]",
            ),
        ] {
            assert_eq!(shown(cmd, json!({}), &fits), fits, "{cmd}");
            let cut = shown(cmd, json!({}), &long);
            assert!(
                cut.starts_with(&format!("{fits}\n\n[cut at character 40000 of 40001")),
                "{cmd}"
            );
            assert!(cut.ends_with(rest), "{cmd}");
        }
        assert_eq!(shown("text", json!({"offset": 40_000}), &long), "x");
        assert_eq!(shown("text", json!({"max_chars": 50_000}), &long), long);
        assert_eq!(shown("eval", json!({"max_size": 50_000}), &long), long);
        assert_eq!(shown("download_get", json!({}), &long), long);
    }

    #[test]
    fn the_window_is_not_sent_to_the_page_and_errors_are_not_cut() {
        let mut arguments = json!({"selector": "p", "offset": 5, "max_chars": 2});
        let limit = Limit::take("get_text", &mut arguments).unwrap();
        assert_eq!(arguments, json!({"selector": "p"}));
        let failure = CallToolResult::error(vec![ContentBlock::text("not found")]);
        assert_eq!(
            serde_json::to_value(limit.apply(failure.clone())).unwrap(),
            serde_json::to_value(failure).unwrap()
        );
        for bad in [json!({"max_chars": 0}), json!({"offset": "far"})] {
            assert!(Limit::take("text", &mut bad.clone()).is_err(), "{bad}");
        }
    }
}
