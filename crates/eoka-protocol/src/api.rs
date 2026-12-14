use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(
    description = "A site's JSON API as api_compile wrote it from captured traffic: the endpoints the page called, their params, where their tokens come from and how they page."
)]
pub struct ApiSpec {
    #[schemars(description = "The name the API was kept under.")]
    pub name: String,
    #[schemars(description = "Origin every endpoint path is relative to.")]
    pub site: String,
    #[schemars(
        description = "Page the traffic was captured on. Calls are sent from a tab on the site; when tokens or cookies go stale this page is loaded once to refresh them."
    )]
    pub page: String,
    #[schemars(description = "Endpoints by tool name.")]
    pub endpoints: BTreeMap<String, ApiEndpoint>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ApiEndpoint {
    pub method: String,
    #[schemars(description = "Path on the site; {name} marks a path param.")]
    pub path: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, ApiParam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "How body params are encoded.")]
    pub body: Option<ApiBody>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(description = "Headers the page sent with the same value every time.")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(description = "Values read fresh on every call, such as CSRF tokens.")]
    pub tokens: Vec<ApiToken>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination: Option<ApiPagination>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "JSON Schema of the response, inferred from the captured responses.")]
    pub returns: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApiBody {
    Json,
    Form,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ApiParam {
    #[serde(rename = "in")]
    pub location: ApiLocation,
    #[serde(rename = "type")]
    pub kind: ApiType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Value sent when the call leaves the param out.")]
    pub default: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Value the page sent, for a param without a default.")]
    pub example: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApiLocation {
    Path,
    Query,
    Body,
    Header,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApiType {
    String,
    Integer,
    Number,
    Boolean,
    Object,
    Array,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ApiToken {
    #[serde(rename = "in")]
    pub location: ApiLocation,
    pub name: String,
    pub from: ApiTokenSource,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[schemars(description = "Text sent before the value, such as `Bearer `.")]
    pub prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "kind", content = "name")]
pub enum ApiTokenSource {
    #[schemars(description = "A cookie of the site, by name.")]
    Cookie(String),
    #[schemars(description = "The content of a <meta name> tag on the page.")]
    Meta(String),
    #[schemars(description = "The value of a named <input> on the page.")]
    Input(String),
    #[schemars(description = "A localStorage or sessionStorage key of the site.")]
    Storage(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ApiPagination {
    pub kind: ApiPageKind,
    #[schemars(description = "The param that selects the page.")]
    pub param: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "JSON pointer to the next cursor in a response, or to the list an offset counts."
    )]
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApiPageKind {
    Page,
    Offset,
    Cursor,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct ApiCompileArgs {
    #[cfg_attr(feature = "clap", arg(long, help = "Name to keep the API under"))]
    #[schemars(
        description = "Name to keep the API under, such as the site's name. Endpoints of a later compile with the same name are added to it."
    )]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApiCompileResult {
    #[schemars(description = "Library name; pass it to api_call as name.")]
    pub kept: String,
    pub spec: ApiSpec,
    #[schemars(description = "Requests left out, and values compile could not trace.")]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApiCallArgs {
    #[schemars(description = "Name of a kept API, as api_list shows it.")]
    pub name: String,
    #[schemars(description = "Endpoint name, as api_list shows it.")]
    pub endpoint: String,
    #[serde(default)]
    #[schemars(
        description = "Param values, for example {\"q\":\"lamp\",\"page\":2}. Params left out use their default."
    )]
    pub args: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApiCallResult {
    pub status: u16,
    #[schemars(description = "The response body: JSON when it parses, text otherwise.")]
    pub data: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Args for the next page, when the endpoint pages and there is one. Pass them to api_call as args."
    )]
    pub next: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(
        description = "The first attempt was refused, so the page was loaded to refresh cookies and tokens before this one."
    )]
    pub refreshed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct ApiListArgs {
    #[cfg_attr(feature = "clap", arg(long, help = "Only APIs of this URL's site"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Only APIs of this URL's site.")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ApiList {
    pub apis: Vec<ApiSpec>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "snake_case")]
pub enum ApiExportFormat {
    #[default]
    #[schemars(
        description = "An OpenAPI 3.1 document in JSON, for HTTP clients, docs and code generators."
    )]
    Openapi,
    #[schemars(
        description = "A TypeScript module with one typed function per endpoint, sent through the eoka Node SDK's api.call so cookies, tokens and refreshes still apply."
    )]
    Typescript,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct ApiExportArgs {
    #[cfg_attr(feature = "clap", arg(help = "Kept API name, as `api list` shows it"))]
    #[schemars(description = "Name of a kept API, as api_list shows it.")]
    pub name: String,
    #[cfg_attr(
        feature = "clap",
        arg(long, value_enum, default_value_t, help = "openapi or typescript")
    )]
    #[serde(default)]
    pub format: ApiExportFormat,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApiExport {
    #[schemars(description = "The exported file's text.")]
    pub text: String,
}
