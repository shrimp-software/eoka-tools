use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};
use eoka::{cdp::Session, FrameSession, Page};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::snapshot::{FrameRef, MAX_FRAMES};

const SCRIPT: &str = concat!(
    "(() => { const isOpenLayer = ",
    include_str!("js/open_layer.js"),
    "; return ",
    include_str!("js/controls.js"),
    "})()"
);
const DRAW_LABELS: &str = include_str!("js/annotate.js");
const PICK: &str = "function (indexes) { return indexes.map((index) => this.elements[index]); }";
const WORLD: &str = "eoka-view";
const CLOSED_ROUNDS: usize = 8;
const MAX_HOSTS: usize = 256;

const FOCUSED: u32 = 1;
const DISABLED: u32 = 2;
const READONLY: u32 = 4;
const EDITABLE: u32 = 8;
const REQUIRED: u32 = 16;
const INVALID: u32 = 32;
const CHECKED: u32 = 64;
const UNCHECKED: u32 = 128;
const EXPANDED: u32 = 256;
const COLLAPSED: u32 = 512;
const IN_SELECT: u32 = 1024;
const LAYER_SHIFT: u32 = 16;

#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    pub frame: Option<FrameRef>,
    pub role: String,
    pub name: String,
    pub disabled: bool,
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
    pub focused: bool,
    pub readonly: bool,
    pub editable: bool,
    pub required: bool,
    pub invalid: bool,
    pub validation_message: Option<String>,
    pub value: Option<String>,
    pub options: Vec<String>,
    pub in_select: bool,
    pub layer: u32,
    source: usize,
    index: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RowText {
    pub row: usize,
    pub lines: Vec<String>,
    pub has_more: bool,
}

#[derive(Deserialize)]
struct Raw(
    String,
    String,
    u32,
    #[serde(default)] Option<String>,
    #[serde(default)] Option<String>,
    #[serde(default)] Option<Vec<String>>,
);

impl Control {
    fn from_raw(raw: Raw, frame: Option<FrameRef>, source: usize, index: usize) -> Self {
        let Raw(role, name, flags, message, value, options) = raw;
        let has = |flag: u32| flags & flag != 0;
        let either = |yes: u32, no: u32| {
            if has(yes) {
                Some(true)
            } else if has(no) {
                Some(false)
            } else {
                None
            }
        };
        Self {
            frame,
            role,
            name,
            disabled: has(DISABLED),
            checked: either(CHECKED, UNCHECKED),
            expanded: either(EXPANDED, COLLAPSED),
            focused: has(FOCUSED),
            readonly: has(READONLY),
            editable: has(EDITABLE),
            required: has(REQUIRED),
            invalid: has(INVALID),
            validation_message: message
                .map(|message| message.chars().take(200).collect())
                .filter(|message: &String| !message.is_empty()),
            value: value.map(|value| value.chars().take(200).collect()),
            options: options
                .unwrap_or_default()
                .into_iter()
                .map(|option| option.chars().take(80).collect())
                .collect(),
            in_select: has(IN_SELECT),
            layer: flags >> LAYER_SHIFT,
            source,
            index,
        }
    }
}

#[cfg(test)]
impl Control {
    pub(crate) fn sample(role: &str, name: &str, editable: bool) -> Self {
        Self::from_raw(
            Raw(
                role.into(),
                name.into(),
                if editable { EDITABLE } else { 0 },
                None,
                None,
                None,
            ),
            None,
            0,
            0,
        )
    }
}

struct Source {
    session: Session,
    context: Value,
    capture: String,
    group: String,
    child: Option<FrameSession>,
}

struct Report {
    controls: Vec<Raw>,
    hosts: usize,
    closed_roots: Vec<i64>,
}

impl Report {
    fn read(reply: &Value) -> Result<Self> {
        let unreadable = || anyhow!("Control collection returned no report");
        let properties: HashMap<&str, &Value> = result(reply)?["deepSerializedValue"]["value"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|property| Some((property[0].as_str()?, &property[1])))
            .collect();
        let listed = properties
            .get("listed")
            .and_then(|listed| listed["value"].as_str())
            .ok_or_else(unreadable)?;
        let hosts = properties
            .get("hosts")
            .and_then(|hosts| hosts["value"].as_array())
            .ok_or_else(unreadable)?;
        Ok(Self {
            controls: serde_json::from_str(listed)?,
            hosts: hosts.len(),
            closed_roots: hosts
                .iter()
                .map(|host| &host["value"]["shadowRoot"]["value"])
                .filter(|root| root["mode"] == "closed")
                .filter_map(|root| root["backendNodeId"].as_i64())
                .collect(),
        })
    }
}

fn nodes_by_id(depth: usize, shadow_tree: &str) -> Value {
    json!({
        "serialization": "deep",
        "maxDepth": depth,
        "additionalParameters": { "maxNodeDepth": 0, "includeShadowTree": shadow_tree },
    })
}

impl Drop for Source {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let session = self.session.clone();
        let group = std::mem::take(&mut self.group);
        runtime.spawn(async move {
            let _ = session
                .send::<_, Value>(
                    "Runtime.releaseObjectGroup",
                    &json!({ "objectGroup": group }),
                )
                .await;
        });
    }
}

pub struct Controls {
    pub nodes: Vec<Control>,
    pub frame_errors: Vec<String>,
    sources: Vec<Source>,
}

impl std::fmt::Debug for Controls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Controls")
            .field("nodes", &self.nodes)
            .field("frame_errors", &self.frame_errors)
            .finish_non_exhaustive()
    }
}

pub async fn capture(page: &Page) -> Result<Controls> {
    let ((source, raw), (children, mut frame_errors)) = tokio::try_join!(
        collect(page.session(), page.target_id().as_str(), None),
        children(page),
    )?;
    let mut nodes = Vec::new();
    let mut sources = Vec::new();
    append(&mut nodes, &mut sources, source, raw);
    for child in children {
        match child {
            Ok((source, raw)) => append(&mut nodes, &mut sources, source, raw),
            Err(error) => frame_errors.push(format!("Frame unreadable: {error:#}")),
        }
    }
    Ok(Controls {
        nodes,
        frame_errors,
        sources,
    })
}

type Collected = (Source, Vec<Raw>);

async fn children(page: &Page) -> Result<(Vec<Result<Collected>>, Vec<String>)> {
    let children: Vec<_> = page
        .frames()
        .await?
        .into_iter()
        .filter(|frame| frame.info.parent_id.is_some())
        .collect();
    let mut frame_errors = Vec::new();
    if children.len() > MAX_FRAMES {
        frame_errors.push(format!(
            "{} embedded frames; only the first {MAX_FRAMES} were read",
            children.len()
        ));
    }
    let reads: Vec<_> = children
        .into_iter()
        .take(MAX_FRAMES)
        .map(|frame| {
            tokio::spawn(async move {
                collect(frame.session(), frame.info.id.as_str(), Some(frame.clone())).await
            })
        })
        .collect();
    let mut collected = Vec::new();
    for read in reads {
        collected.push(
            read.await
                .map_err(anyhow::Error::from)
                .and_then(|read| read),
        );
    }
    Ok((collected, frame_errors))
}

fn append(nodes: &mut Vec<Control>, sources: &mut Vec<Source>, source: Source, raw: Vec<Raw>) {
    let slot = sources.len();
    let frame = source.child.as_ref().map(|child| FrameRef {
        id: child.info.id.to_string(),
        url: child.info.url.clone(),
    });
    sources.push(source);
    nodes.extend(
        raw.into_iter()
            .enumerate()
            .map(|(index, raw)| Control::from_raw(raw, frame.clone(), slot, index)),
    );
}

async fn collect(
    session: &Session,
    frame_id: &str,
    child: Option<FrameSession>,
) -> Result<Collected> {
    let world: Value = session
        .send(
            "Page.createIsolatedWorld",
            &json!({ "frameId": frame_id, "worldName": WORLD }),
        )
        .await?;
    let group = format!("eoka-view-{}", uuid::Uuid::new_v4());
    let evaluated: Value = session
        .send(
            "Runtime.evaluate",
            &json!({
                "expression": SCRIPT,
                "contextId": world["executionContextId"],
                "serializationOptions": nodes_by_id(2, "all"),
                "objectGroup": group,
            }),
        )
        .await?;
    let source = Source {
        capture: object_id(&evaluated)?,
        context: world["executionContextId"].clone(),
        session: session.clone(),
        group,
        child,
    };
    let report = source.pierce(Report::read(&evaluated)?).await?;
    Ok((source, report.controls))
}

fn result(reply: &Value) -> Result<&Value> {
    if let Some(exception) = reply.get("exceptionDetails") {
        bail!(
            "Control collection failed: {}",
            exception["exception"]["description"]
                .as_str()
                .or_else(|| exception["text"].as_str())
                .unwrap_or("script exception")
        );
    }
    Ok(&reply["result"])
}

fn serialized_ids(array: &Value) -> Option<Vec<i64>> {
    array["deepSerializedValue"]["value"]
        .as_array()?
        .iter()
        .map(|node| node["value"]["backendNodeId"].as_i64().filter(|id| *id > 0))
        .collect()
}

fn object_id(reply: &Value) -> Result<String> {
    result(reply)?["objectId"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| anyhow!("Control collection returned no object"))
}

impl Source {
    async fn call(&self, function: &str, arguments: &[Value], by_value: bool) -> Result<Value> {
        let arguments: Vec<Value> = arguments
            .iter()
            .map(|value| json!({ "value": value }))
            .collect();
        self.call_with(function, arguments, by_value).await
    }

    async fn call_with(
        &self,
        function: &str,
        arguments: Vec<Value>,
        by_value: bool,
    ) -> Result<Value> {
        let reply: Value = self
            .session
            .send(
                "Runtime.callFunctionOn",
                &json!({
                    "objectId": self.capture,
                    "functionDeclaration": function,
                    "arguments": arguments,
                    "returnByValue": by_value,
                    "objectGroup": self.group,
                }),
            )
            .await?;
        result(&reply).cloned()
    }

    async fn pierce(&self, mut report: Report) -> Result<Report> {
        let mut seen = 0;
        for _ in 0..CLOSED_ROUNDS {
            if report.closed_roots.is_empty() || seen >= MAX_HOSTS {
                break;
            }
            seen += report.hosts;
            let resolved = futures_util::future::try_join_all(
                report.closed_roots.iter().map(|root| self.resolve(*root)),
            )
            .await?;
            let roots: Vec<Value> = resolved
                .iter()
                .filter_map(|resolved| resolved["object"]["objectId"].as_str())
                .map(|root| json!({ "objectId": root }))
                .collect();
            let scanned: Value = self
                .session
                .send(
                    "Runtime.callFunctionOn",
                    &json!({
                        "objectId": self.capture,
                        "functionDeclaration": "function (...roots) { return this.scan(...roots); }",
                        "arguments": roots,
                        "serializationOptions": nodes_by_id(2, "all"),
                        "objectGroup": self.group,
                    }),
                )
                .await?;
            report = Report::read(&scanned)?;
        }
        Ok(report)
    }

    async fn resolve(&self, backend: i64) -> eoka::Result<Value> {
        self.session
            .send(
                "DOM.resolveNode",
                &json!({
                    "backendNodeId": backend,
                    "executionContextId": self.context,
                    "objectGroup": self.group,
                }),
            )
            .await
    }

    async fn indexes_of(&self, backends: &[i64]) -> Result<Vec<Option<usize>>> {
        let resolved =
            futures_util::future::join_all(backends.iter().map(|backend| self.resolve(*backend)))
                .await;
        let elements: Vec<Value> = resolved
            .into_iter()
            .map(|resolved| match resolved {
                Ok(resolved) => json!({ "objectId": resolved["object"]["objectId"] }),
                Err(_) => json!({ "value": null }),
            })
            .collect();
        if elements
            .iter()
            .all(|element| element.get("value").is_some())
        {
            return Ok(vec![None; backends.len()]);
        }
        let found = self
            .call_with(
                "function (...elements) { return elements.map((element) => this.elements.indexOf(element)); }",
                elements,
                true,
            )
            .await?;
        let indexes: Vec<i64> = serde_json::from_value(found["value"].clone())?;
        Ok(indexes
            .into_iter()
            .map(|index| usize::try_from(index).ok())
            .collect())
    }

    async fn items(&self, array: &Value) -> Result<Vec<String>> {
        let properties: Value = self
            .session
            .send(
                "Runtime.getProperties",
                &json!({ "objectId": array["objectId"], "ownProperties": true }),
            )
            .await?;
        let mut items: Vec<(usize, String)> = properties["result"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|property| {
                let position = property["name"].as_str()?.parse().ok()?;
                let object = property["value"]["objectId"].as_str()?.to_owned();
                Some((position, object))
            })
            .collect();
        items.sort_unstable_by_key(|(position, _)| *position);
        Ok(items.into_iter().map(|(_, object)| object).collect())
    }

    async fn backend_ids(&self, indexes: &[usize]) -> Result<Vec<i64>> {
        let reply: Value = self
            .session
            .send(
                "Runtime.callFunctionOn",
                &json!({
                    "objectId": self.capture,
                    "functionDeclaration": PICK,
                    "arguments": [{ "value": indexes }],
                    "serializationOptions": nodes_by_id(1, "none"),
                    "objectGroup": self.group,
                }),
            )
            .await?;
        let picked = result(&reply)?;
        if let Some(ids) = serialized_ids(picked).filter(|ids| ids.len() == indexes.len()) {
            return Ok(ids);
        }
        let elements = self.items(picked).await?;
        if elements.len() != indexes.len() {
            bail!("stale_reference: page elements changed; observe again");
        }
        let described = futures_util::future::join_all(elements.iter().map(|object| async move {
            self.session
                .send::<_, Value>("DOM.describeNode", &json!({ "objectId": object }))
                .await
        }))
        .await;
        described
            .into_iter()
            .map(|node| {
                node?["node"]["backendNodeId"]
                    .as_i64()
                    .filter(|id| *id > 0)
                    .ok_or_else(|| anyhow!("stale_reference: page element has no node id"))
            })
            .collect()
    }
}

impl Controls {
    pub async fn snapshot(&self, refs: &[(usize, String)], include_all: bool) -> Result<String> {
        let mut by_source: Vec<Vec<(usize, &str)>> = vec![Vec::new(); self.sources.len()];
        for (position, label) in refs {
            if let Some(node) = self.nodes.get(*position) {
                by_source[node.source].push((node.index, label));
            }
        }
        let reads = self
            .sources
            .iter()
            .zip(&by_source)
            .map(|(source, refs)| async move {
                let depth = usize::from(source.child.is_some());
                let text = source
                    .call(
                        "function (refs, all, depth) { return this.snapshot(refs, all, depth); }",
                        &[json!(refs), json!(include_all), json!(depth)],
                        true,
                    )
                    .await?;
                Ok::<_, anyhow::Error>(text["value"].as_str().unwrap_or_default().to_owned())
            });
        let mut tree = String::new();
        for (source, text) in self
            .sources
            .iter()
            .zip(futures_util::future::join_all(reads).await)
        {
            let text = match text {
                Ok(text) => text,
                Err(error) if source.child.is_none() => return Err(error),
                Err(_) => continue,
            };
            if let Some(child) = &source.child {
                tree.push_str(&format!(
                    "frame {}\n",
                    serde_json::to_string(&child.info.url)?
                ));
            }
            tree.push_str(&text);
            tree.push('\n');
        }
        Ok(tree)
    }

    pub async fn draw_labels(&self, labels: &[(usize, String)]) -> Result<bool> {
        let Some(main) = self
            .sources
            .iter()
            .position(|source| source.child.is_none())
        else {
            return Ok(false);
        };
        let labels: Vec<(usize, &str)> = labels
            .iter()
            .filter_map(|(position, label)| Some((self.nodes.get(*position)?, label)))
            .filter(|(node, _)| node.source == main)
            .map(|(node, label)| (node.index, label.as_str()))
            .collect();
        let drawn = self.sources[main]
            .call(DRAW_LABELS, &[json!(labels)], true)
            .await?;
        Ok(drawn["value"] == true)
    }

    fn source_of(&self, frame_id: Option<&str>) -> Option<usize> {
        self.sources.iter().position(|source| {
            source.child.as_ref().map(|child| child.info.id.as_str()) == frame_id
        })
    }

    pub async fn position_of(&self, frame_id: Option<&str>, backend: i64) -> Result<Option<usize>> {
        let Some(source) = self.source_of(frame_id) else {
            return Ok(None);
        };
        let Some(index) = self.sources[source].indexes_of(&[backend]).await?[0] else {
            return Ok(None);
        };
        Ok(self
            .nodes
            .iter()
            .position(|node| node.source == source && node.index == index))
    }

    pub async fn contains(&self, elements: &[(Option<&str>, i64)]) -> Vec<bool> {
        let mut found = vec![false; elements.len()];
        let mut by_source: Vec<(Vec<usize>, Vec<i64>)> =
            vec![Default::default(); self.sources.len()];
        for (slot, &(frame_id, backend)) in elements.iter().enumerate() {
            if let Some(source) = self.source_of(frame_id) {
                by_source[source].0.push(slot);
                by_source[source].1.push(backend);
            }
        }
        let reads = self
            .sources
            .iter()
            .zip(&by_source)
            .filter(|(_, (slots, _))| !slots.is_empty())
            .map(|(source, (slots, backends))| async move {
                (slots, source.indexes_of(backends).await.unwrap_or_default())
            });
        for (slots, indexes) in futures_util::future::join_all(reads).await {
            for (&slot, index) in slots.iter().zip(indexes) {
                found[slot] = index.is_some();
            }
        }
        found
    }

    pub async fn row_texts(&self, positions: &[usize]) -> Result<Vec<RowText>> {
        self.per_control(
            positions,
            "function (indexes) { return this.rowTexts(indexes); }",
        )
        .await
    }

    pub async fn row_labels(&self, positions: &[usize]) -> Result<Vec<Option<String>>> {
        self.per_control(
            positions,
            "function (indexes) { return this.rowLabels(indexes); }",
        )
        .await
    }

    fn by_source(&self, positions: &[usize]) -> Result<Vec<Vec<(usize, usize)>>> {
        let mut by_source: Vec<Vec<(usize, usize)>> = vec![Vec::new(); self.sources.len()];
        for (slot, &position) in positions.iter().enumerate() {
            let node = self
                .nodes
                .get(position)
                .ok_or_else(|| anyhow!("Control {position} is not in this capture"))?;
            by_source[node.source].push((slot, node.index));
        }
        Ok(by_source)
    }

    async fn per_control<T: serde::de::DeserializeOwned>(
        &self,
        positions: &[usize],
        function: &str,
    ) -> Result<Vec<T>> {
        let by_source = self.by_source(positions)?;
        let reads = by_source
            .iter()
            .enumerate()
            .filter(|(_, wanted)| !wanted.is_empty())
            .map(|(source, wanted)| async move {
                let indexes: Vec<usize> = wanted.iter().map(|(_, index)| *index).collect();
                let mut read = self.sources[source]
                    .call(function, &[json!(indexes)], true)
                    .await?;
                let values: Vec<T> = serde_json::from_value(read["value"].take())?;
                Ok::<_, anyhow::Error>((wanted, values))
            });
        let mut found: Vec<(usize, T)> = Vec::with_capacity(positions.len());
        for read in futures_util::future::join_all(reads).await {
            let (wanted, values) = read?;
            found.extend(wanted.iter().map(|(slot, _)| *slot).zip(values));
        }
        anyhow::ensure!(found.len() == positions.len(), "Rows returned no report");
        found.sort_unstable_by_key(|(slot, _)| *slot);
        Ok(found.into_iter().map(|(_, value)| value).collect())
    }

    pub async fn backend_ids(&self, positions: &[usize]) -> Result<Vec<i64>> {
        let mut ids = vec![0; positions.len()];
        let by_source = self.by_source(positions)?;
        let reads = by_source
            .iter()
            .enumerate()
            .filter(|(_, wanted)| !wanted.is_empty())
            .map(|(source, wanted)| async move {
                let indexes: Vec<usize> = wanted.iter().map(|(_, index)| *index).collect();
                let found = self.sources[source].backend_ids(&indexes).await?;
                Ok::<_, anyhow::Error>(
                    wanted
                        .iter()
                        .map(|(slot, _)| *slot)
                        .zip(found)
                        .collect::<Vec<_>>(),
                )
            });
        for resolved in futures_util::future::join_all(reads).await {
            for (slot, id) in resolved? {
                ids[slot] = id;
            }
        }
        Ok(ids)
    }
}
