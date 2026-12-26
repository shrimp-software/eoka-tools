use anyhow::{anyhow, bail, Result};
use eoka::{cdp::Session, FrameSession, Page};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::snapshot::{FrameRef, MAX_FRAMES};

const SCRIPT: &str = include_str!("js/controls.js");
const DRAW_LABELS: &str = include_str!("js/annotate.js");
const PICK: &str = "function (indexes) { return indexes.map((index) => this.elements[index]); }";
const WORLD: &str = "eoka-view";
const CLOSED_ROUNDS: usize = 8;
const CLOSED_HOSTS: usize = 256;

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
    source: usize,
    index: usize,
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
    frame: FrameSession,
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
    let frames = page.frames().await?;
    let mut frame_errors = Vec::new();
    let (main, children): (Vec<_>, Vec<_>) = frames
        .into_iter()
        .partition(|frame| frame.info.parent_id.is_none());
    let main = main
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("The page has no main frame"))?;
    if children.len() > MAX_FRAMES {
        frame_errors.push(format!(
            "{} embedded frames; only the first {MAX_FRAMES} were read",
            children.len()
        ));
    }
    let reads: Vec<_> = children
        .into_iter()
        .take(MAX_FRAMES)
        .map(|frame| tokio::spawn(collect(frame)))
        .collect();
    let mut nodes = Vec::new();
    let mut sources = Vec::new();
    let (source, raw) = collect(main).await?;
    append(&mut nodes, &mut sources, source, raw, None);
    for read in reads {
        match read
            .await
            .map_err(anyhow::Error::from)
            .and_then(|read| read)
        {
            Ok((source, raw)) => {
                let reference = FrameRef {
                    id: source.frame.info.id.to_string(),
                    url: source.frame.info.url.clone(),
                };
                append(&mut nodes, &mut sources, source, raw, Some(reference));
            }
            Err(error) => frame_errors.push(format!("Frame unreadable: {error:#}")),
        }
    }
    Ok(Controls {
        nodes,
        frame_errors,
        sources,
    })
}

fn append(
    nodes: &mut Vec<Control>,
    sources: &mut Vec<Source>,
    source: Source,
    raw: Vec<Raw>,
    frame: Option<FrameRef>,
) {
    let slot = sources.len();
    sources.push(source);
    nodes.extend(
        raw.into_iter()
            .enumerate()
            .map(|(index, raw)| Control::from_raw(raw, frame.clone(), slot, index)),
    );
}

async fn collect(frame: FrameSession) -> Result<(Source, Vec<Raw>)> {
    let session = frame.session().clone();
    let world: Value = session
        .send(
            "Page.createIsolatedWorld",
            &json!({ "frameId": frame.info.id, "worldName": WORLD }),
        )
        .await?;
    let group = format!("eoka-view-{}", uuid::Uuid::new_v4());
    let evaluated: Value = session
        .send(
            "Runtime.evaluate",
            &json!({
                "expression": SCRIPT,
                "contextId": world["executionContextId"],
                "objectGroup": group,
            }),
        )
        .await?;
    let source = Source {
        capture: object_id(&evaluated)?,
        context: world["executionContextId"].clone(),
        session,
        group,
        frame,
    };
    source.pierce_closed_roots().await?;
    let listed: Value = source
        .call(
            "function () { return JSON.stringify(this.controls); }",
            &[],
            true,
        )
        .await?;
    let raw = serde_json::from_str(listed["value"].as_str().unwrap_or("[]"))?;
    Ok((source, raw))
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

    async fn pierce_closed_roots(&self) -> Result<()> {
        let mut seen = 0;
        for _ in 0..CLOSED_ROUNDS {
            let hosts = self
                .call("function () { return this.takeHosts(); }", &[], false)
                .await?;
            let hosts = self.items(&hosts).await?;
            if hosts.is_empty() || seen >= CLOSED_HOSTS {
                return Ok(());
            }
            seen += hosts.len();
            let described = futures_util::future::join_all(hosts.iter().take(CLOSED_HOSTS).map(
                |host| async move {
                    self.session
                        .send::<_, Value>(
                            "DOM.describeNode",
                            &json!({ "objectId": host, "depth": 1, "pierce": true }),
                        )
                        .await
                },
            ))
            .await;
            let roots: Vec<i64> = described
                .into_iter()
                .filter_map(Result::ok)
                .flat_map(|described| {
                    described["node"]["shadowRoots"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                })
                .filter(|root| root["shadowRootType"] == "closed")
                .filter_map(|root| root["backendNodeId"].as_i64())
                .collect();
            for root in roots {
                let resolved: Value = self
                    .session
                    .send(
                        "DOM.resolveNode",
                        &json!({
                            "backendNodeId": root,
                            "executionContextId": self.context,
                            "objectGroup": self.group,
                        }),
                    )
                    .await?;
                let Some(root) = resolved["object"]["objectId"].as_str() else {
                    continue;
                };
                self.call_with(
                    "function (root) { this.scan(root); }",
                    vec![json!({ "objectId": root })],
                    true,
                )
                .await?;
            }
        }
        Ok(())
    }

    async fn index_of(&self, backend: i64) -> Result<Option<usize>> {
        let Ok(resolved) = self
            .session
            .send::<_, Value>(
                "DOM.resolveNode",
                &json!({
                    "backendNodeId": backend,
                    "executionContextId": self.context,
                    "objectGroup": self.group,
                }),
            )
            .await
        else {
            return Ok(None);
        };
        let Some(element) = resolved["object"]["objectId"].as_str() else {
            return Ok(None);
        };
        let found = self
            .call_with(
                "function (element) { return this.elements.indexOf(element); }",
                vec![json!({ "objectId": element })],
                true,
            )
            .await?;
        Ok(found["value"]
            .as_i64()
            .and_then(|index| usize::try_from(index).ok()))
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
                    "serializationOptions": {
                        "serialization": "deep",
                        "maxDepth": 1,
                        "additionalParameters": { "maxNodeDepth": 0, "includeShadowTree": "none" },
                    },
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
                let depth = usize::from(source.frame.info.parent_id.is_some());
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
                Err(error) if source.frame.info.parent_id.is_none() => return Err(error),
                Err(_) => continue,
            };
            if source.frame.info.parent_id.is_some() {
                tree.push_str(&format!(
                    "frame {}\n",
                    serde_json::to_string(&source.frame.info.url)?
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
            .position(|source| source.frame.info.parent_id.is_none())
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

    pub async fn position_of(&self, frame_id: Option<&str>, backend: i64) -> Result<Option<usize>> {
        let Some(source) = self.sources.iter().position(|source| {
            frame_id.map_or(source.frame.info.parent_id.is_none(), |id| {
                source.frame.info.id == id
            })
        }) else {
            return Ok(None);
        };
        let Some(index) = self.sources[source].index_of(backend).await? else {
            return Ok(None);
        };
        Ok(self
            .nodes
            .iter()
            .position(|node| node.source == source && node.index == index))
    }

    pub async fn backend_ids(&self, positions: &[usize]) -> Result<Vec<i64>> {
        let mut ids = vec![0; positions.len()];
        let mut by_source: Vec<Vec<(usize, usize)>> = vec![Vec::new(); self.sources.len()];
        for (slot, &position) in positions.iter().enumerate() {
            let node = self
                .nodes
                .get(position)
                .ok_or_else(|| anyhow!("Control {position} is not in this capture"))?;
            by_source[node.source].push((slot, node.index));
        }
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
