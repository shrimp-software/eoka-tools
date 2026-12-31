use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::{json, Map, Value};

use eoka_protocol::ReadArgs;
use eoka_server::extract::{check_max_chars, Piece};

use super::EokaServer;

const PAGED: &[&str] = &["text", "content", "snapshot", "find", READ];
const READ: &str = "read";
const WHOLE_PAGE: u32 = u32::MAX;
const CUT_META: &str = "eoka/cut";

const WINDOW: &[(&str, &str)] = &[
    (
        "max_chars",
        "Characters to return; a longer reply is cut and names the offset to continue from.",
    ),
    ("offset", "Character to start from."),
];

pub(super) struct Unread {
    tool: String,
    arguments: Value,
    next: usize,
    whole: String,
}

pub(super) struct Limit {
    paged: bool,
    window: ReadArgs,
}

impl Limit {
    pub(super) fn take(cmd: &str, arguments: &mut Value) -> Result<Option<Self>, String> {
        let paged = PAGED.contains(&cmd);
        if !paged && cmd != "screenshot" {
            return Ok(None);
        }
        let mut given = Map::new();
        if let Some(arguments) = arguments.as_object_mut().filter(|_| paged) {
            for (name, _) in WINDOW {
                given.extend(arguments.remove_entry(*name));
            }
        }
        let window: ReadArgs = serde_json::from_value(Value::Object(given))
            .map_err(|error| format!("failed to deserialize parameters: {error}"))?;
        check_max_chars(window.max_chars).map_err(|error| error.message)?;
        if cmd == READ {
            arguments["max_chars"] = json!(WHOLE_PAGE);
        }
        Ok(Some(Self { paged, window }))
    }

    fn cut(&self, whole: &str) -> (String, Option<Value>, Option<usize>) {
        let piece = Piece::of(whole, self.window.offset, self.window.max_chars);
        let next = piece.next_offset();
        let cut =
            next.map(|end| json!({"offset": self.window.offset, "end": end, "total": piece.total}));
        let shown = if self.paged {
            piece.into_text()
        } else {
            piece.into_text_naming("; agent_observe lists every control, a page at a time")
        };
        (shown, cut, next.filter(|_| self.paged))
    }
}

impl EokaServer {
    fn unread(&self) -> std::sync::MutexGuard<'_, Option<Unread>> {
        self.unread
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn forget_other_readings(&self, tool: &str) {
        self.unread().take_if(|unread| unread.tool != tool);
    }

    pub(super) fn continued(
        &self,
        tool: &str,
        arguments: &Value,
        limit: Option<&Limit>,
    ) -> Option<CallToolResult> {
        let limit = limit?;
        let unread = self.unread().take()?;
        if unread.arguments != *arguments || unread.next != limit.window.offset {
            return None;
        }
        let whole = CallToolResult::success(vec![ContentBlock::text(unread.whole)]);
        Some(self.limited(tool, arguments, Some(limit), whole))
    }

    pub(super) fn limited(
        &self,
        tool: &str,
        arguments: &Value,
        limit: Option<&Limit>,
        mut result: CallToolResult,
    ) -> CallToolResult {
        let Some(limit) = limit else {
            return result;
        };
        if result.is_error == Some(true) {
            return result;
        }
        for block in &mut result.content {
            let ContentBlock::Text(content) = block else {
                continue;
            };
            let (shown, cut, next) = limit.cut(&content.text);
            let whole = std::mem::replace(&mut content.text, shown);
            if let Some(cut) = cut {
                result
                    .meta
                    .get_or_insert_default()
                    .insert(CUT_META.to_owned(), cut);
            }
            if let Some(next) = next {
                *self.unread() = Some(Unread {
                    tool: tool.to_owned(),
                    arguments: arguments.clone(),
                    next,
                    whole,
                });
            }
        }
        result
    }
}

pub(super) fn with_window(cmd: &str, mut schema: Value) -> Value {
    if cmd == READ || !PAGED.contains(&cmd) {
        return schema;
    }
    let read = super::lean::lean(eoka_protocol::input_schema_for_cmd(READ));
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

    fn server() -> EokaServer {
        EokaServer::with(super::super::routes::Listing::parse("all"))
    }

    fn reply(whole: &str) -> CallToolResult {
        CallToolResult::success(vec![ContentBlock::text(whole)])
    }

    fn seen(result: &CallToolResult) -> (String, Value) {
        let result = serde_json::to_value(result).unwrap();
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        (text, result["_meta"][CUT_META].clone())
    }

    fn answered(server: &EokaServer, cmd: &str, mut given: Value, whole: &str) -> (String, Value) {
        let limit = Limit::take(cmd, &mut given).unwrap().unwrap();
        seen(&server.limited(cmd, &given, Some(&limit), reply(whole)))
    }

    fn continued(server: &EokaServer, cmd: &str, mut given: Value) -> Option<String> {
        let limit = Limit::take(cmd, &mut given).unwrap().unwrap();
        server
            .continued(cmd, &given, Some(&limit))
            .map(|result| seen(&result).0)
    }

    #[test]
    fn a_reply_at_the_limit_is_unchanged_and_a_longer_one_says_it_was_cut() {
        let server = server();
        let fits = "x".repeat(40_000);
        let long = "x".repeat(40_001);
        for (cmd, rest) in [
            ("text", "continue with offset 40000]"),
            ("snapshot", "continue with offset 40000]"),
            ("content", "continue with offset 40000]"),
            (
                "screenshot",
                "agent_observe lists every control, a page at a time]",
            ),
        ] {
            assert_eq!(
                answered(&server, cmd, json!({}), &fits),
                (fits.clone(), Value::Null),
                "{cmd}"
            );
            let (cut, marked) = answered(&server, cmd, json!({}), &long);
            assert!(
                cut.starts_with(&format!("{fits}\n\n[cut at character 40000 of 40001; ")),
                "{cmd}"
            );
            assert!(cut.ends_with(rest), "{cmd}");
            assert_eq!(
                marked,
                json!({"offset": 0, "end": 40_000, "total": 40_001}),
                "{cmd}"
            );
        }
        assert_eq!(
            answered(&server, "text", json!({"offset": 40_000}), &long).0,
            "x"
        );
        assert_eq!(
            answered(&server, "text", json!({"max_chars": 50_000}), &long).0,
            long
        );
    }

    #[test]
    fn replies_read_by_programs_are_never_cut() {
        for cmd in [
            "eval",
            "exec",
            "frame_eval",
            "get_text",
            "get_attribute",
            "storage",
            "dump_storage",
            "network_show",
            "api_call",
            "fetch",
            "cookies",
        ] {
            let mut arguments = json!({"offset": 1});
            assert!(Limit::take(cmd, &mut arguments).unwrap().is_none(), "{cmd}");
            assert_eq!(arguments, json!({"offset": 1}), "{cmd}");
        }
    }

    #[test]
    fn the_next_piece_comes_from_the_text_that_was_cut() {
        let server = server();
        let first = json!({"max_chars": 2});
        let next = |offset: usize| json!({"max_chars": 2, "offset": offset});
        assert!(answered(&server, "text", first.clone(), "abcde")
            .0
            .starts_with("ab\n"));
        assert!(continued(&server, "text", next(2))
            .unwrap()
            .starts_with("cd\n"));
        assert_eq!(continued(&server, "text", next(4)).unwrap(), "e");
        assert_eq!(continued(&server, "text", next(4)), None);

        answered(&server, "text", first.clone(), "abcde");
        assert_eq!(continued(&server, "text", next(3)), None);
        assert_eq!(continued(&server, "text", next(2)), None);

        answered(&server, "snapshot", first.clone(), "abcde");
        let other = json!({"max_chars": 2, "offset": 2, "all": true});
        assert_eq!(continued(&server, "snapshot", other), None);

        answered(&server, "text", first, "abcde");
        server.forget_other_readings("text");
        assert!(server.unread().is_some());
        server.forget_other_readings("click");
        assert_eq!(continued(&server, "text", next(2)), None);
    }

    #[test]
    fn a_long_read_is_taken_from_the_page_once() {
        let server = server();
        let first = json!({"selector": "main", "max_chars": 2});
        let mut asked = first.clone();
        Limit::take("read", &mut asked).unwrap();
        assert_eq!(
            asked,
            json!({"selector": "main", "max_chars": WHOLE_PAGE}),
            "the page is read whole"
        );
        assert_eq!(
            answered(&server, "read", first, "abcde"),
            (
                "ab\n\n[cut at character 2 of 5; continue with offset 2]".into(),
                json!({"offset": 0, "end": 2, "total": 5})
            )
        );
        let rest = json!({"selector": "main", "offset": 2});
        assert_eq!(continued(&server, "read", rest).unwrap(), "cde");
        let elsewhere = json!({"selector": "aside", "max_chars": 2});
        answered(&server, "read", elsewhere, "abcde");
        let rest = json!({"selector": "main", "offset": 2});
        assert_eq!(continued(&server, "read", rest), None);
    }

    #[test]
    fn the_window_is_not_sent_to_the_page_and_errors_are_not_cut() {
        let mut arguments = json!({"text": "p", "offset": 5, "max_chars": 2});
        let limit = Limit::take("find", &mut arguments).unwrap().unwrap();
        assert_eq!(arguments, json!({"text": "p"}));
        let failure = CallToolResult::error(vec![ContentBlock::text("not found")]);
        assert_eq!(
            serde_json::to_value(server().limited(
                "find",
                &arguments,
                Some(&limit),
                failure.clone()
            ))
            .unwrap(),
            serde_json::to_value(failure).unwrap()
        );
        for bad in [json!({"max_chars": 0}), json!({"offset": "far"})] {
            assert!(Limit::take("text", &mut bad.clone()).is_err(), "{bad}");
        }
    }
}
