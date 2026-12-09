use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[cfg(feature = "clap")]
fn json_value(text: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))
}

fn read_limit() -> usize {
    40_000
}

fn group_limit() -> usize {
    5
}

fn row_limit() -> usize {
    50
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct ReadArgs {
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "Read only the first element matching this CSS selector")
    )]
    #[schemars(
        description = "CSS selector of one element to read instead of the main content, searched in the page and its iframes."
    )]
    #[serde(default)]
    pub selector: Option<String>,
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "Read the whole page, navigation and footers included")
    )]
    #[schemars(
        description = "Read the whole page instead of the detected main content (navigation, headers, footers and sidebars included)."
    )]
    #[serde(default)]
    pub full: bool,
    #[cfg_attr(feature = "clap", arg(long, help = "Leave link targets out"))]
    #[schemars(description = "Print links as plain text without their URLs.")]
    #[serde(default)]
    pub no_links: bool,
    #[cfg_attr(feature = "clap", arg(long, help = "Include images as ![alt](src)"))]
    #[schemars(description = "Include images as ![alt](src).")]
    #[serde(default)]
    pub images: bool,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 40_000,
            help = "Characters to return, 1 through 500000"
        )
    )]
    #[schemars(
        description = "Maximum characters of markdown to return. A longer page is cut and reports next_offset."
    )]
    #[schemars(range(min = 1, max = 500_000))]
    #[serde(default = "read_limit")]
    pub max_chars: usize,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 0,
            help = "Start at this character, from next_offset"
        )
    )]
    #[schemars(description = "Character offset to continue from, as next_offset reported.")]
    #[serde(default)]
    pub offset: usize,
}

impl Default for ReadArgs {
    fn default() -> Self {
        Self {
            selector: None,
            full: false,
            no_links: false,
            images: false,
            max_chars: read_limit(),
            offset: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PageRead {
    pub text: String,
    pub url: String,
    pub title: String,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct ExtractArgs {
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            help = "Extract only inside the first element matching this CSS selector"
        )
    )]
    #[schemars(
        description = "CSS selector of the element to extract from, such as a selector from an earlier extract. Searched in the page and its iframes."
    )]
    #[serde(default)]
    pub selector: Option<String>,
    #[cfg_attr(
        feature = "clap",
        arg(long, value_parser = json_value, help = "JSON Schema to fill from the rows, fields and JSON-LD")
    )]
    #[schemars(
        description = "Optional JSON Schema to fill by rules, without a model: an array of objects maps columns to properties by name, an object maps labelled fields and JSON-LD. Properties it cannot map are listed in missing; map those yourself from rows."
    )]
    #[serde(default)]
    pub schema: Option<serde_json::Value>,
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "Include lists in navigation, headers and footers")
    )]
    #[schemars(
        description = "Include lists and tables inside navigation, headers, footers and sidebars."
    )]
    #[serde(default)]
    pub full: bool,
    #[cfg_attr(feature = "clap", arg(long, help = "Add image URL columns"))]
    #[schemars(description = "Add image URL columns to lists.")]
    #[serde(default)]
    pub images: bool,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 5,
            help = "Tables and lists to return, 1 through 50"
        )
    )]
    #[schemars(description = "Maximum tables and lists to return, largest first.")]
    #[schemars(range(min = 1, max = 50))]
    #[serde(default = "group_limit")]
    pub max_groups: usize,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 50,
            help = "Rows per table or list, 1 through 2000"
        )
    )]
    #[schemars(description = "Maximum rows per table or list; count reports the full number.")]
    #[schemars(range(min = 1, max = 2000))]
    #[serde(default = "row_limit")]
    pub max_rows: usize,
}

impl Default for ExtractArgs {
    fn default() -> Self {
        Self {
            selector: None,
            schema: None,
            full: false,
            images: false,
            max_groups: group_limit(),
            max_rows: row_limit(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExtractedGroup {
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub selector: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    pub count: usize,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PageExtract {
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ExtractedGroup>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structured: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    pub truncated: bool,
}
