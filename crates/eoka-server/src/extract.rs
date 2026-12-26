use std::collections::{BTreeMap, HashMap};

use eoka::{FrameSession, Page};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{DetailCode, ExtractArgs, ExtractedGroup, PageExtract, PageRead, ReadArgs};
use serde::Deserialize;
use serde_json::{json, Value};

mod schema;
mod state;

macro_rules! with_dom {
    ($script:literal) => {
        concat!(
            "function (...given) {\n",
            include_str!("js/dom.js"),
            "return (",
            include_str!($script),
            ")(...given);\n}"
        )
    };
}

const READ_JS: &str = with_dom!("js/read.js");
const EXTRACT_JS: &str = with_dom!("js/extract.js");
const STATE_JS: &str = include_str!("js/state.js");
const BUDGET_MS: u64 = 4000;
const FRAME_MARK: char = '\u{0}';

#[derive(Deserialize, Default)]
#[serde(default)]
struct FrameRead {
    markdown: String,
    found: bool,
    invalid_selector: bool,
    truncated: bool,
    hosts: usize,
    url: String,
    title: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FrameExtract {
    found: bool,
    invalid_selector: bool,
    groups: Vec<ExtractedGroup>,
    fields: BTreeMap<String, String>,
    structured: Vec<Value>,
    heading: String,
    truncated: bool,
    hosts: usize,
    #[serde(skip)]
    state: state::PageState,
}

struct World {
    frame: FrameSession,
    context: i64,
}

impl World {
    async fn open(frame: FrameSession, name: &str) -> Result<Self, ServerError> {
        let world: Value = frame
            .session()
            .send(
                "Page.createIsolatedWorld",
                &json!({"frameId": frame.info.id, "worldName": name}),
            )
            .await?;
        let context = world["executionContextId"].as_i64().ok_or_else(|| {
            ServerError::coded(DetailCode::CdpError, "Chrome returned no isolated world")
        })?;
        Ok(Self { frame, context })
    }

    async fn object(&self, backend_node_id: i64) -> Option<String> {
        let node: Value = self
            .frame
            .session()
            .send(
                "DOM.resolveNode",
                &json!({"backendNodeId": backend_node_id, "executionContextId": self.context}),
            )
            .await
            .ok()?;
        node["object"]["objectId"].as_str().map(str::to_owned)
    }

    async fn call<T: for<'de> Deserialize<'de>>(
        &self,
        script: &str,
        options: Value,
        objects: &[String],
    ) -> Result<T, ServerError> {
        let mut arguments = vec![json!({ "value": options })];
        arguments.extend(objects.iter().map(|id| json!({ "objectId": id })));
        let reply: Value = self
            .frame
            .session()
            .send(
                "Runtime.callFunctionOn",
                &json!({
                    "functionDeclaration": script,
                    "executionContextId": self.context,
                    "arguments": arguments,
                    "returnByValue": true,
                }),
            )
            .await?;
        if let Some(exception) = reply.get("exceptionDetails") {
            return Err(ServerError::coded(
                DetailCode::CdpError,
                exception["exception"]["description"]
                    .as_str()
                    .or_else(|| exception["text"].as_str())
                    .unwrap_or("page script failed")
                    .to_owned(),
            ));
        }
        serde_json::from_value(reply["result"]["value"].clone()).map_err(|error| {
            ServerError::coded(
                DetailCode::Serialization,
                format!("page script reply: {error}"),
            )
        })
    }

    async fn closed_roots(&self) -> Vec<String> {
        let Ok(document) = self
            .frame
            .session()
            .send::<_, Value>("DOM.getDocument", &json!({"depth": -1, "pierce": true}))
            .await
        else {
            return Vec::new();
        };
        let mut pairs = Vec::new();
        let root = &document["root"];
        let start = if self.frame.info.parent_id.is_none() || self.frame.is_out_of_process() {
            Some(root)
        } else {
            find_frame_document(root, self.frame.info.id.as_str())
        };
        if let Some(start) = start {
            collect_closed(start, &mut pairs);
        }
        let mut objects = Vec::new();
        for (host, shadow) in pairs {
            if let (Some(host), Some(shadow)) = (self.object(host).await, self.object(shadow).await)
            {
                objects.push(host);
                objects.push(shadow);
            }
        }
        objects
    }
}

fn find_frame_document<'a>(node: &'a Value, frame_id: &str) -> Option<&'a Value> {
    if node["frameId"].as_str() == Some(frame_id) && node.get("contentDocument").is_some() {
        return node.get("contentDocument");
    }
    let nested = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(node["shadowRoots"].as_array().into_iter().flatten())
        .chain(node.get("contentDocument"));
    for child in nested {
        if let Some(found) = find_frame_document(child, frame_id) {
            return Some(found);
        }
    }
    None
}

fn collect_closed(node: &Value, pairs: &mut Vec<(i64, i64)>) {
    for shadow in node["shadowRoots"].as_array().into_iter().flatten() {
        if shadow["shadowRootType"] == "closed" {
            if let (Some(host), Some(root)) = (
                node["backendNodeId"].as_i64(),
                shadow["backendNodeId"].as_i64(),
            ) {
                pairs.push((host, root));
            }
        }
        collect_closed(shadow, pairs);
    }
    for child in node["children"].as_array().into_iter().flatten() {
        collect_closed(child, pairs);
    }
}

async fn owners(world: &World, children: &[FrameSession]) -> (Vec<String>, Vec<String>) {
    let mut ids = Vec::new();
    let mut objects = Vec::new();
    for child in children {
        let Ok(owner) = world
            .frame
            .session()
            .send::<_, Value>("DOM.getFrameOwner", &json!({"frameId": child.info.id}))
            .await
        else {
            continue;
        };
        let Some(backend) = owner["backendNodeId"].as_i64() else {
            continue;
        };
        if let Some(object) = world.object(backend).await {
            ids.push(child.info.id.to_string());
            objects.push(object);
        }
    }
    (ids, objects)
}

async fn read_frame(
    frame: FrameSession,
    children: Vec<FrameSession>,
    args: ReadArgs,
    top: bool,
) -> Result<(FrameRead, Vec<String>), ServerError> {
    let world = World::open(frame, "eoka-read").await?;
    let (frames, mut objects) = owners(&world, &children).await;
    let options = json!({
        "frames": frames,
        "budget_ms": BUDGET_MS,
        "selector": args.selector,
        "full": args.full || (!top && args.selector.is_none()),
        "links": !args.no_links,
        "images": args.images,
        "title": top && args.selector.is_none(),
    });
    let mut read: FrameRead = world.call(READ_JS, options.clone(), &objects).await?;
    if read.hosts > 0 {
        let closed = world.closed_roots().await;
        if !closed.is_empty() {
            objects.extend(closed);
            read = world.call(READ_JS, options, &objects).await?;
        }
    }
    Ok((read, frames))
}

async fn gather<T>(
    tasks: Vec<tokio::task::JoinHandle<Result<T, ServerError>>>,
) -> Vec<Result<T, ServerError>> {
    let mut results = Vec::with_capacity(tasks.len());
    for task in tasks {
        results.push(task.await.unwrap_or_else(|error| {
            Err(ServerError::coded(
                DetailCode::Internal,
                format!("frame read stopped: {error}"),
            ))
        }));
    }
    results
}

fn children_of(sessions: &[FrameSession], id: &str) -> Vec<FrameSession> {
    sessions
        .iter()
        .filter(|frame| frame.info.parent_id.as_ref().map(eoka::FrameId::as_str) == Some(id))
        .cloned()
        .collect()
}

fn invalid_selector(selector: &str) -> ServerError {
    ServerError::coded(
        DetailCode::InvalidInput,
        format!("{selector} is not a valid CSS selector"),
    )
}

fn missing_selector(selector: &str) -> ServerError {
    ServerError::coded(
        DetailCode::ElementNotFound,
        format!("no element matches {selector} in the page or its iframes"),
    )
}

pub async fn read(page: &Page, args: ReadArgs) -> Result<PageRead, ServerError> {
    check_max_chars(args.max_chars)?;
    let sessions = page.frames().await?;
    let reads = gather(
        sessions
            .iter()
            .map(|frame| {
                let top = frame.info.parent_id.is_none();
                tokio::spawn(read_frame(
                    frame.clone(),
                    children_of(&sessions, frame.info.id.as_str()),
                    args.clone(),
                    top,
                ))
            })
            .collect(),
    )
    .await;
    let mut by_id: HashMap<String, (FrameRead, Vec<String>)> = HashMap::new();
    let mut order = Vec::new();
    for (frame, result) in sessions.iter().zip(reads) {
        match result {
            Ok(read) => {
                order.push(frame.info.id.to_string());
                by_id.insert(frame.info.id.to_string(), read);
            }
            Err(error) if frame.info.parent_id.is_none() => return Err(error),
            Err(_) => {}
        }
    }
    let main = sessions
        .iter()
        .find(|frame| frame.info.parent_id.is_none())
        .map(|frame| frame.info.id.to_string())
        .ok_or_else(|| ServerError::coded(DetailCode::CdpError, "the page has no main frame"))?;
    let (url, title, mut truncated) = by_id
        .get(&main)
        .map(|(read, _)| (read.url.clone(), read.title.clone(), read.truncated))
        .unwrap_or_default();
    let text = match &args.selector {
        Some(selector)
            if by_id
                .get(&main)
                .is_some_and(|(read, _)| read.invalid_selector) =>
        {
            return Err(invalid_selector(selector));
        }
        Some(selector) => {
            let found = order
                .iter()
                .find(|id| by_id.get(*id).is_some_and(|(read, _)| read.found))
                .cloned()
                .ok_or_else(|| missing_selector(selector))?;
            assemble(&found, &by_id, &mut truncated, 0)
        }
        None => assemble(&main, &by_id, &mut truncated, 0),
    };
    Ok(paginate(text, url, title, truncated, &args))
}

fn assemble(
    id: &str,
    frames: &HashMap<String, (FrameRead, Vec<String>)>,
    truncated: &mut bool,
    depth: usize,
) -> String {
    let Some((read, _)) = frames.get(id) else {
        return String::new();
    };
    *truncated |= read.truncated;
    let mut text = String::with_capacity(read.markdown.len());
    let mut parts = read.markdown.split(FRAME_MARK);
    if let Some(first) = parts.next() {
        text.push_str(first);
    }
    while let (Some(marker), Some(rest)) = (parts.next(), parts.next()) {
        if let Some(child) = marker.strip_prefix("frame:") {
            if depth < 8 {
                text.push_str(assemble(child, frames, truncated, depth + 1).trim());
            }
        }
        text.push_str(rest);
    }
    tidy(&text)
}

fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = true;
    for line in text.lines() {
        if line.trim().is_empty() {
            if !blank {
                out.push('\n');
            }
            blank = true;
            continue;
        }
        out.push_str(line);
        out.push('\n');
        blank = false;
    }
    out.trim_end().to_owned()
}

pub fn check_max_chars(max_chars: usize) -> Result<(), ServerError> {
    if max_chars == 0 {
        return Err(ServerError::invalid_params(
            "max_chars must be at least 1; a page is read in pieces of max_chars from offset",
        ));
    }
    Ok(())
}

pub struct Piece {
    pub text: String,
    pub end: usize,
    pub total: usize,
}

impl Piece {
    pub fn of(text: &str, offset: usize, max_chars: usize) -> Self {
        let total = text.chars().count();
        let start = offset.min(total);
        if offset > 0 && offset >= total {
            return Self {
                text: format!("[offset {offset} is past the end: the page has {total} characters]"),
                end: total,
                total,
            };
        }
        Self {
            text: text.chars().skip(start).take(max_chars).collect(),
            end: start.saturating_add(max_chars).min(total),
            total,
        }
    }

    pub fn next_offset(&self) -> Option<usize> {
        (self.end < self.total).then_some(self.end)
    }

    pub fn into_text(self) -> String {
        let rest = format!("; continue with offset {}", self.end);
        self.into_text_naming(&rest)
    }

    pub fn into_text_naming(self, rest: &str) -> String {
        if self.next_offset().is_none() {
            return self.text;
        }
        format!(
            "{}\n\n[cut at character {} of {}{rest}]",
            self.text, self.end, self.total
        )
    }
}

fn paginate(
    text: String,
    url: String,
    title: String,
    truncated: bool,
    args: &ReadArgs,
) -> PageRead {
    let piece = Piece::of(&text, args.offset, args.max_chars);
    let next_offset = piece.next_offset();
    PageRead {
        text: piece.into_text(),
        url,
        title,
        truncated: truncated || next_offset.is_some(),
        next_offset,
    }
}

async fn extract_frame(
    frame: FrameSession,
    args: ExtractArgs,
) -> Result<FrameExtract, ServerError> {
    let world = World::open(frame, "eoka-extract").await?;
    let options = json!({
        "budget_ms": BUDGET_MS,
        "selector": args.selector,
        "full": args.full,
        "images": args.images,
        "max_groups": args.max_groups,
        "max_rows": args.max_rows,
    });
    let mut extracted: FrameExtract = world.call(EXTRACT_JS, options.clone(), &[]).await?;
    if extracted.hosts > 0 {
        let closed = world.closed_roots().await;
        if !closed.is_empty() {
            extracted = world.call(EXTRACT_JS, options, &closed).await?;
        }
    }
    if extracted.found {
        let options = json!({
            "budget_ms": BUDGET_MS,
            "full": args.full,
            "images": args.images,
            "max_rows": args.max_rows,
        });
        extracted.state = world.call(STATE_JS, options, &[]).await.unwrap_or_default();
    }
    Ok(extracted)
}

pub async fn extract(page: &Page, args: ExtractArgs) -> Result<PageExtract, ServerError> {
    if args.max_groups == 0 {
        return Err(ServerError::invalid_params("max_groups must be at least 1"));
    }
    let sessions = page.frames().await?;
    let results = gather(
        sessions
            .iter()
            .map(|frame| tokio::spawn(extract_frame(frame.clone(), args.clone())))
            .collect(),
    )
    .await;
    let mut result = PageExtract {
        url: page.url().await?,
        groups: Vec::new(),
        fields: BTreeMap::new(),
        structured: Vec::new(),
        data: None,
        missing: Vec::new(),
        truncated: false,
    };
    let mut full = Vec::new();
    let mut full_structured = Vec::new();
    let mut found = false;
    let mut heading = String::new();
    for (frame, extracted) in sessions.iter().zip(results) {
        let extracted = match extracted {
            Ok(extracted) => extracted,
            Err(error) if frame.info.parent_id.is_none() => return Err(error),
            Err(_) => continue,
        };
        if extracted.invalid_selector {
            return Err(invalid_selector(
                args.selector.as_deref().unwrap_or_default(),
            ));
        }
        if !extracted.found || (found && args.selector.is_some()) {
            continue;
        }
        found = true;
        if heading.is_empty() {
            heading.clone_from(&extracted.heading);
        }
        result.truncated |= extracted.truncated || extracted.state.truncated;
        let merged = state::merge(extracted.groups, extracted.state, args.selector.is_some());
        for mut pair in merged.groups {
            if frame.info.parent_id.is_some() {
                pair.shown.frame = Some(frame.info.url.clone());
                pair.full.frame = Some(frame.info.url.clone());
            }
            result.groups.push(pair.shown);
            full.push(pair.full);
        }
        for (key, value) in extracted.fields {
            result.fields.entry(key).or_insert(value);
        }
        full_structured.extend(extracted.structured.iter().cloned());
        result.structured.extend(extracted.structured);
        if let Some(entity) = merged.entity {
            result.structured.push(entity.shown);
            full_structured.push(entity.full);
        }
    }
    if !found {
        return Err(missing_selector(args.selector.as_deref().unwrap_or("body")));
    }
    if result.groups.len() > args.max_groups {
        result.groups.truncate(args.max_groups);
        full.truncate(args.max_groups);
        result.truncated = true;
    }
    if let Some(wanted) = &args.schema {
        let title = if heading.is_empty() {
            page.title().await.unwrap_or_default()
        } else {
            heading
        };
        let source = PageExtract {
            groups: full,
            structured: full_structured,
            ..result.clone()
        };
        let (data, missing) = schema::fill(wanted, &source, &title)?;
        result.data = Some(data);
        result.missing = missing;
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
