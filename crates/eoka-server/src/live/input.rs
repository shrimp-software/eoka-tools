use serde::Deserialize;
use serde_json::{json, Value};

pub const MAX_PASTE_CHARS: usize = 2_000;
pub const MAX_NOTE_CHARS: usize = 2_000;
const MAX_COORDINATE: f64 = 100_000.0;
const MAX_WHEEL_DELTA: f64 = 10_000.0;
const CONTROL: i64 = 2;
const META: i64 = 4;

#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ViewerMessage {
    Mouse(Mouse),
    Key(KeyStroke),
    Text {
        text: String,
    },
    Handback {
        #[serde(default)]
        note: Option<String>,
    },
}

#[derive(Debug, Deserialize)]
pub struct Mouse {
    #[serde(rename = "type")]
    kind: MouseKind,
    x: f64,
    y: f64,
    #[serde(default)]
    button: MouseButton,
    #[serde(default)]
    buttons: u8,
    #[serde(default, rename = "clickCount")]
    click_count: u8,
    #[serde(default)]
    modifiers: u8,
    #[serde(default, rename = "deltaX")]
    delta_x: f64,
    #[serde(default, rename = "deltaY")]
    delta_y: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum MouseKind {
    #[serde(rename = "mousePressed")]
    Pressed,
    #[serde(rename = "mouseReleased")]
    Released,
    #[serde(rename = "mouseMoved")]
    Moved,
    #[serde(rename = "mouseWheel")]
    Wheel,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MouseButton {
    #[default]
    None,
    Left,
    Middle,
    Right,
    Back,
    Forward,
}

#[derive(Debug, Deserialize)]
pub struct KeyStroke {
    #[serde(rename = "type")]
    kind: KeyKind,
    key: String,
    #[serde(default)]
    code: String,
    #[serde(default, rename = "keyCode")]
    key_code: u16,
    #[serde(default)]
    location: u8,
    #[serde(default)]
    modifiers: u8,
    #[serde(default)]
    repeat: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum KeyKind {
    Down,
    Up,
}

fn coordinate(value: f64) -> Option<f64> {
    value.is_finite().then(|| value.clamp(0.0, MAX_COORDINATE))
}

impl Mouse {
    pub fn command(&self) -> Option<Value> {
        let kind = match self.kind {
            MouseKind::Pressed => "mousePressed",
            MouseKind::Released => "mouseReleased",
            MouseKind::Moved => "mouseMoved",
            MouseKind::Wheel => "mouseWheel",
        };
        let button = match self.button {
            MouseButton::None => "none",
            MouseButton::Left => "left",
            MouseButton::Middle => "middle",
            MouseButton::Right => "right",
            MouseButton::Back => "back",
            MouseButton::Forward => "forward",
        };
        let mut params = json!({
            "type": kind,
            "x": coordinate(self.x)?,
            "y": coordinate(self.y)?,
            "button": button,
            "buttons": self.buttons & 0x1f,
            "modifiers": self.modifiers & 0x0f,
            "pointerType": "mouse",
        });
        match self.kind {
            MouseKind::Pressed | MouseKind::Released => {
                params["clickCount"] = json!(self.click_count.clamp(1, 3));
            }
            MouseKind::Wheel => {
                let delta = |value: f64| {
                    value
                        .is_finite()
                        .then(|| value.clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA))
                };
                params["deltaX"] = json!(delta(self.delta_x)?);
                params["deltaY"] = json!(delta(self.delta_y)?);
            }
            MouseKind::Moved => {}
        }
        Some(params)
    }
}

fn typed_text(key: &str, modifiers: i64) -> Option<String> {
    if modifiers & (CONTROL | META) != 0 {
        return None;
    }
    if key == "Enter" {
        return Some("\r".to_owned());
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) if !only.is_control() => Some(only.to_string()),
        _ => None,
    }
}

impl KeyStroke {
    pub fn command(&self) -> Option<Value> {
        if self.key.is_empty() || self.key.chars().count() > 32 || self.code.len() > 32 {
            return None;
        }
        let modifiers = i64::from(self.modifiers & 0x0f);
        let mut params = json!({
            "key": self.key,
            "code": self.code,
            "windowsVirtualKeyCode": self.key_code,
            "nativeVirtualKeyCode": self.key_code,
            "location": self.location.min(3),
            "modifiers": modifiers,
        });
        match self.kind {
            KeyKind::Up => params["type"] = json!("keyUp"),
            KeyKind::Down => {
                params["autoRepeat"] = json!(self.repeat);
                match typed_text(&self.key, modifiers) {
                    Some(text) => {
                        params["type"] = json!("keyDown");
                        params["unmodifiedText"] = json!(text);
                        params["text"] = json!(text);
                    }
                    None => params["type"] = json!("rawKeyDown"),
                }
            }
        }
        Some(params)
    }
}

pub fn paste_commands(text: &str) -> Vec<Value> {
    text.chars()
        .take(MAX_PASTE_CHARS)
        .filter(|ch| *ch == '\n' || !ch.is_control())
        .flat_map(|ch| {
            let (key, code, text, key_code) = if ch == '\n' {
                ("Enter".to_owned(), "Enter", "\r".to_owned(), 13)
            } else {
                (ch.to_string(), "", ch.to_string(), 0)
            };
            [
                json!({
                    "type": "keyDown",
                    "key": key,
                    "code": code,
                    "text": text,
                    "unmodifiedText": text,
                    "windowsVirtualKeyCode": key_code,
                }),
                json!({
                    "type": "keyUp",
                    "key": key,
                    "code": code,
                    "windowsVirtualKeyCode": key_code,
                }),
            ]
        })
        .collect()
}

pub fn clean_note(note: Option<String>) -> Option<String> {
    note.map(|note| note.trim().chars().take(MAX_NOTE_CHARS).collect::<String>())
        .filter(|note| !note.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(value: Value) -> ViewerMessage {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_click_becomes_a_trusted_mouse_event_with_a_click_count() {
        let ViewerMessage::Mouse(mouse) = parse(json!({
            "t": "mouse", "type": "mousePressed", "x": 10.5, "y": 20.0,
            "button": "left", "buttons": 1, "clickCount": 1
        })) else {
            panic!("not a mouse message")
        };
        let command = mouse.command().unwrap();
        assert_eq!(command["type"], "mousePressed");
        assert_eq!(command["button"], "left");
        assert_eq!(command["clickCount"], 1);
        assert_eq!(command["pointerType"], "mouse");
        assert!(command.get("deltaX").is_none());
    }

    #[test]
    fn a_non_finite_coordinate_is_dropped() {
        let ViewerMessage::Mouse(mut mouse) = parse(json!({
            "t": "mouse", "type": "mouseMoved", "x": 1.0, "y": 1.0
        })) else {
            panic!("not a mouse message")
        };
        mouse.x = f64::NAN;
        assert!(mouse.command().is_none());
    }

    #[test]
    fn printable_keys_type_text_and_shortcuts_do_not() {
        let key = |key: &str, modifiers: u8| {
            let ViewerMessage::Key(key) = parse(json!({
                "t": "key", "type": "down", "key": key, "code": "KeyA",
                "keyCode": 65, "modifiers": modifiers
            })) else {
                panic!("not a key message")
            };
            key.command().unwrap()
        };
        let typed = key("a", 0);
        assert_eq!(typed["type"], "keyDown");
        assert_eq!(typed["text"], "a");
        let shortcut = key("a", 2);
        assert_eq!(shortcut["type"], "rawKeyDown");
        assert!(shortcut.get("text").is_none());
        assert_eq!(key("Enter", 0)["text"], "\r");
        assert_eq!(key("Tab", 0)["type"], "rawKeyDown");
    }

    #[test]
    fn paste_types_each_character_and_drops_control_characters() {
        let commands = paste_commands("ab\u{7}\nc");
        let typed: Vec<&str> = commands
            .iter()
            .filter(|command| command["type"] == "keyDown")
            .map(|command| command["text"].as_str().unwrap())
            .collect();
        assert_eq!(typed, ["a", "b", "\r", "c"]);
    }

    #[test]
    fn notes_are_trimmed_bounded_and_empty_notes_dropped() {
        assert_eq!(clean_note(Some("  ".into())), None);
        assert_eq!(clean_note(Some(" done ".into())).as_deref(), Some("done"));
        assert_eq!(
            clean_note(Some("x".repeat(5_000))).map(|note| note.len()),
            Some(MAX_NOTE_CHARS)
        );
    }
}
