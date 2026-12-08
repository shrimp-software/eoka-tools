use crate::cli::Cli;
use clap::{Command, CommandFactory};

const SECTIONS: &[(&str, &[&str])] = &[
    (
        "Agent loop",
        &["view", "step", "action", "operations", "script", "status"],
    ),
    (
        "Navigate",
        &["open", "back", "forward", "reload", "tab", "wait"],
    ),
    (
        "Interact",
        &[
            "click",
            "dblclick",
            "fill",
            "select",
            "hover",
            "key",
            "scroll",
            "dialog",
            "click-shadow",
            "captcha",
            "emulate",
            "mouse-down",
            "mouse-move",
            "mouse-up",
            "key-down",
            "key-up",
            "release-all-inputs",
        ],
    ),
    (
        "Read the page",
        &[
            "read",
            "extract",
            "info",
            "text",
            "find",
            "get-text",
            "get-attribute",
            "exists",
            "content",
            "snapshot",
            "observe",
            "screenshot",
            "frames",
            "console",
            "errors",
            "spa-info",
        ],
    ),
    (
        "JavaScript and scripting",
        &[
            "eval",
            "exec",
            "frame-eval",
            "batch",
            "tack",
            "js",
            "wasm",
            "spa-navigate",
        ],
    ),
    (
        "Network, files and media",
        &[
            "network",
            "fetch",
            "download",
            "headers",
            "recording",
            "live",
            "fake-camera",
        ],
    ),
    (
        "Cookies and storage",
        &[
            "cookies",
            "set-cookie",
            "delete-cookie",
            "clear-cookies",
            "storage",
            "set-storage",
            "dump-storage",
            "save-state",
            "load-state",
            "clone-from",
        ],
    ),
    (
        "Sessions and setup",
        &[
            "sessions", "close", "kill", "doctor", "cdp-url", "tools", "skill", "update",
        ],
    ),
];

pub fn command() -> Command {
    let command = Cli::command();
    let listing = listing(&command);
    command.help_template(format!(
        "{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{listing}Options:\n{{options}}{{after-help}}"
    ))
}

fn listing(command: &Command) -> String {
    let mut text = String::new();
    for (section, names) in SECTIONS {
        let rows: Vec<String> = names
            .iter()
            .filter_map(|name| command.find_subcommand(name))
            .filter(|sub| !sub.is_hide_set())
            .map(|sub| {
                format!(
                    "  {:<20}{}\n",
                    sub.get_name(),
                    sub.get_about()
                        .map_or_else(Default::default, ToString::to_string)
                )
            })
            .collect();
        if !rows.is_empty() {
            text.push_str(&format!("{section}:\n{}\n", rows.concat()));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::SECTIONS;
    use crate::cli::Cli;
    use clap::CommandFactory;

    #[test]
    fn every_command_appears_in_exactly_one_help_section() {
        let listed: Vec<&str> = SECTIONS
            .iter()
            .flat_map(|(_, names)| names.iter().copied())
            .collect();
        let command = Cli::command();
        for sub in command.get_subcommands().filter(|sub| !sub.is_hide_set()) {
            let count = listed
                .iter()
                .filter(|name| **name == sub.get_name())
                .count();
            assert_eq!(count, 1, "{} must be in one help section", sub.get_name());
        }
        for name in listed {
            assert!(
                command.find_subcommand(name).is_some() || name == "tack" || name == "captcha",
                "help section names {name}, which is not a command"
            );
        }
    }

    #[test]
    fn top_level_help_lists_sections() {
        let help = super::command().render_long_help().to_string();
        assert!(help.contains("Agent loop:\n  view"), "{help}");
        assert!(help.contains("Options:"), "{help}");
    }
}
