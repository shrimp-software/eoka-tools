#[derive(Debug, Clone)]
pub enum Target {
    Index(usize),
    Ref(String),
    Live(LivePattern),
}

#[derive(Debug, Clone)]
pub enum LivePattern {
    Text(String),
    Placeholder(String),
    Label(String),
    Role { role: String, name: Option<String> },
    Css(String),
    Id(String),
}

impl Target {
    pub fn parse(s: &str) -> Self {
        let s = s.trim();

        let index = s
            .strip_prefix("index:")
            .or_else(|| s.strip_prefix("idx:"))
            .unwrap_or(s)
            .trim();

        let index = index
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(index)
            .trim();
        if let Ok(idx) = index.parse::<usize>() {
            return Target::Index(idx);
        }

        if s.starts_with('@') {
            return Target::Ref(s.to_string());
        }

        Target::Live(LivePattern::parse(s))
    }
}

impl LivePattern {
    pub fn is_blank(&self) -> bool {
        match self {
            LivePattern::Text(v)
            | LivePattern::Placeholder(v)
            | LivePattern::Label(v)
            | LivePattern::Css(v)
            | LivePattern::Id(v) => v.trim().is_empty(),
            LivePattern::Role { role, .. } => role.is_empty(),
        }
    }

    pub fn parse(s: &str) -> Self {
        if let Some(v) = s.strip_prefix("text:") {
            return LivePattern::Text(v.into());
        }
        if let Some(v) = s.strip_prefix("placeholder:") {
            return LivePattern::Placeholder(v.into());
        }
        if let Some(v) = s.strip_prefix("label:") {
            return LivePattern::Label(v.into());
        }
        if let Some(v) = s.strip_prefix("role:") {
            let (role, name) = match v.split_once(':') {
                Some((role, name)) if !name.trim().is_empty() => (role, Some(name.trim().into())),
                Some((role, _)) => (role, None),
                None => (v, None),
            };
            return LivePattern::Role {
                role: role.trim().into(),
                name,
            };
        }
        if let Some(v) = s.strip_prefix("css:") {
            return LivePattern::Css(v.into());
        }
        if let Some(v) = s.strip_prefix("id:") {
            return LivePattern::Id(v.into());
        }
        LivePattern::Text(s.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_index() {
        assert!(matches!(Target::parse("0"), Target::Index(0)));
        assert!(matches!(Target::parse("15"), Target::Index(15)));
        assert!(matches!(Target::parse("  42  "), Target::Index(42)));
        assert!(matches!(Target::parse("[38]"), Target::Index(38)));
        assert!(matches!(Target::parse(" [ 38 ] "), Target::Index(38)));
        assert!(matches!(Target::parse("index:38"), Target::Index(38)));
        assert!(matches!(Target::parse("index: 38"), Target::Index(38)));
        assert!(matches!(Target::parse("idx:38"), Target::Index(38)));
    }

    #[test]
    fn blank_targets_are_recognised() {
        for blank in [
            "",
            "  ",
            "text:",
            "text: ",
            "css:",
            "label:",
            "placeholder:",
            "id:",
            "role:",
        ] {
            assert!(LivePattern::parse(blank.trim()).is_blank(), "{blank:?}");
        }
        assert!(!LivePattern::parse("text:Go").is_blank());
        assert!(!LivePattern::parse("role:button").is_blank());
    }

    #[test]
    fn parse_ref() {
        assert!(matches!(Target::parse("@e1"), Target::Ref(ref s) if s == "@e1"));
        assert!(matches!(Target::parse("@e42"), Target::Ref(ref s) if s == "@e42"));
        assert!(matches!(Target::parse("  @e5  "), Target::Ref(ref s) if s == "@e5"));
        assert!(matches!(Target::parse("@foo"), Target::Ref(ref s) if s == "@foo"));
    }

    #[test]
    fn parse_live_prefixed() {
        assert!(matches!(
            Target::parse("text:Submit"),
            Target::Live(LivePattern::Text(_))
        ));
        assert!(matches!(
            Target::parse("placeholder:Email"),
            Target::Live(LivePattern::Placeholder(_))
        ));
        assert!(matches!(
            Target::parse("css:button"),
            Target::Live(LivePattern::Css(_))
        ));
        assert!(matches!(
            Target::parse("id:btn"),
            Target::Live(LivePattern::Id(_))
        ));
        assert!(matches!(
            Target::parse("role:button"),
            Target::Live(LivePattern::Role { ref role, name: None }) if role == "button"
        ));
        assert!(matches!(
            Target::parse("role:link:Sign in: now"),
            Target::Live(LivePattern::Role { ref role, name: Some(ref name) }) if role == "link" && name == "Sign in: now"
        ));
        assert!(matches!(
            Target::parse("role:textbox:"),
            Target::Live(LivePattern::Role { name: None, .. })
        ));
        assert!(matches!(
            Target::parse("label:Email address"),
            Target::Live(LivePattern::Label(ref text)) if text == "Email address"
        ));
    }

    #[test]
    fn parse_live_unprefixed() {
        assert!(matches!(
            Target::parse("Submit"),
            Target::Live(LivePattern::Text(_))
        ));
        assert!(matches!(
            Target::parse("Click Me"),
            Target::Live(LivePattern::Text(_))
        ));
        assert!(matches!(
            Target::parse("[not-an-index]"),
            Target::Live(LivePattern::Text(_))
        ));
        assert!(matches!(
            Target::parse("index:abc"),
            Target::Live(LivePattern::Text(_))
        ));
        assert!(matches!(
            Target::parse("text:[38]"),
            Target::Live(LivePattern::Text(_))
        ));
    }

    #[test]
    fn parse_preserves_value() {
        if let Target::Live(LivePattern::Text(v)) = Target::parse("Submit Form") {
            assert_eq!(v, "Submit Form");
        } else {
            panic!("Expected Text");
        }

        if let Target::Live(LivePattern::Css(v)) = Target::parse("css:button.primary") {
            assert_eq!(v, "button.primary");
        } else {
            panic!("Expected Css");
        }

        if let Target::Live(LivePattern::Placeholder(v)) = Target::parse("placeholder:Enter email")
        {
            assert_eq!(v, "Enter email");
        } else {
            panic!("Expected Placeholder");
        }
    }
}
