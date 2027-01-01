mod refs;

use std::{collections::HashMap, time::Duration};

use anyhow::{anyhow, bail, Context, Result};
use eoka::{Action, ActionOptions, Browser, LocatorQuery, LocatorSpec, Page};
use eoka_protocol::{
    AgentAction, AgentChanges, AgentControl, AgentMode, AgentObservation, AgentObserveArgs,
    AgentStepArgs, AgentStepResult, AgentTab, ErrorDetail, OperationRecord, OperationState,
    OperationStatus,
};
use tokio::time::{timeout_at, Instant};

use crate::controls::{self, Control, Controls};
use crate::engine::blockers::{self, Blocker, Remedies};
use crate::newer::{quiet_or_newer, Newer, Waited};
use crate::row::{self, Place};
use crate::settle;
use crate::target::LivePattern;
use crate::{
    operations::{Execution, OperationManager},
    page_context, script,
};

pub type SharedAgentSession = std::sync::Arc<AgentSession>;

pub trait AttachTab {
    fn attach_tab(&self, id: &str) -> impl std::future::Future<Output = Result<Page>> + Send;

    fn leaves_closed_tabs(&self) -> bool {
        false
    }

    fn opener_of(&self, _closed: &Page) -> Option<Page> {
        None
    }
}

pub trait ListTabs: Sync {
    fn list_tabs(
        &self,
    ) -> impl std::future::Future<Output = eoka::Result<Vec<eoka::TabInfo>>> + Send;
}

impl ListTabs for Browser {
    async fn list_tabs(&self) -> eoka::Result<Vec<eoka::TabInfo>> {
        self.tabs().await
    }
}

impl AttachTab for Browser {
    async fn attach_tab(&self, id: &str) -> Result<Page> {
        Ok(self.attach_page(&eoka::TargetId::from(id)).await?)
    }
}

#[derive(Default)]
pub struct AgentSession {
    views: std::sync::Mutex<HashMap<String, View>>,
    refs: refs::Refs,
    next_observation: std::sync::atomic::AtomicU64,
}

struct View {
    captured: Instant,
    document: String,
    ids: HashMap<Pinned, u64>,
    targets: HashMap<String, Pinned>,
    earlier: HashMap<String, Pinned>,
    capture: std::sync::Arc<Controls>,
    backends: Vec<Option<i64>>,
    shown: Vec<usize>,
    observation: AgentObservation,
    baseline: Option<AgentObservation>,
    role: Option<String>,
    name: Option<String>,
    newer: Option<std::sync::Arc<Newer>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Pinned {
    frame_id: Option<String>,
    backend_node_id: i64,
}

impl Pinned {
    fn new(node: &Control, backend_node_id: i64) -> Self {
        Self {
            frame_id: node.frame.as_ref().map(|frame| frame.id.clone()),
            backend_node_id,
        }
    }

    fn locator(self) -> LocatorSpec {
        let spec = LocatorSpec::new(LocatorQuery::BackendNode {
            id: self.backend_node_id.into(),
        });
        match self.frame_id {
            Some(frame_id) => spec.in_frame(frame_id),
            None => spec,
        }
    }
}

#[derive(Debug)]
struct RejectedAction(String);

enum StepOrigin {
    Explicit,
    Selected,
}
impl std::fmt::Display for RejectedAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for RejectedAction {}

#[derive(Debug)]
struct NewDocument;

impl std::fmt::Display for NewDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("document_changed: observe again after navigation")
    }
}
impl std::error::Error for NewDocument {}

#[derive(Clone, Copy, PartialEq)]
enum Quiet {
    Unknown,
    AlreadyAwaited,
    NewDocument,
}

struct Look {
    document: String,
    listed: Instant,
    capture: Controls,
    context: Option<page_context::Captured>,
    tabs: eoka::Result<Option<Vec<eoka::TabInfo>>>,
}

async fn look(
    browser: Option<&impl ListTabs>,
    page: &Page,
    accept: impl Fn(&str) -> bool,
) -> Result<Look> {
    let listed = Instant::now();
    let (document, capture, context, tabs) = tokio::try_join!(
        biased;
        async {
            let document = document_identity(page).await?;
            anyhow::ensure!(accept(&document), NewDocument);
            Ok(document)
        },
        controls::capture(page),
        async { Ok(page_context::capture(page).await) },
        async {
            Ok(match browser {
                Some(browser) => browser.list_tabs().await.map(Some),
                None => Ok(None),
            })
        },
    )?;
    Ok(Look {
        document,
        listed,
        capture,
        context,
        tabs,
    })
}

async fn still_fetching(page: &Page) -> bool {
    page.wait_until(eoka::Expectation::network_idle(Duration::ZERO))
        .timeout(FETCHING_CHECK)
        .await
        .is_err()
}

fn is_icon_glyph(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
}

pub(crate) async fn document_identity(page: &Page) -> Result<String> {
    let tree: serde_json::Value = page
        .session()
        .send("Page.getFrameTree", &serde_json::json!({}))
        .await?;
    let frame = &tree["frameTree"]["frame"];
    let id = frame["id"]
        .as_str()
        .ok_or_else(|| anyhow!("Frame identity unavailable"))?;
    let loader = frame["loaderId"]
        .as_str()
        .ok_or_else(|| anyhow!("Document identity unavailable"))?;
    Ok(format!("{id}:{loader}"))
}

pub(crate) fn pace(human: bool) -> Option<eoka::Pace> {
    human.then_some(eoka::Pace::Human)
}

fn script_controls(nodes: &[Control], backends: &[Option<i64>]) -> Vec<script::Control> {
    nodes
        .iter()
        .zip(backends)
        .filter(|(node, _)| control_role(&node.role))
        .map(|(node, backend)| script::Control {
            frame: node.frame.as_ref().map(|frame| frame.id.clone()),
            backend: backend.unwrap_or(0),
            role: node.role.clone(),
            name: node.name.clone(),
        })
        .collect()
}

fn toggled(role: &str, checked: bool, target: LocatorSpec) -> Option<eoka::Expectation> {
    let toggles = matches!(role, "checkbox" | "switch") || (role == "radio" && !checked);
    toggles.then_some(eoka::Expectation::Checked {
        target,
        checked: !checked,
    })
}

struct Referenced {
    pinned: Pinned,
    capture: std::sync::Arc<Controls>,
    backends: Vec<Option<i64>>,
}

impl Referenced {
    fn replayable(&self, target: &str) -> script::Replayable {
        let controls = script_controls(&self.capture.nodes, &self.backends);
        replayable(&controls, &self.pinned, target)
    }

    async fn recorded(&self, target: &str, typed: &[String]) -> script::Replayable {
        let mut replayable = self.replayable(target);
        let position = self
            .backends
            .iter()
            .zip(&self.capture.nodes)
            .position(|(backend, node)| {
                backend.is_some_and(|backend| Pinned::new(node, backend) == self.pinned)
            });
        let Some(position) = position else {
            return replayable;
        };
        match row::place(&self.capture, position, typed).await {
            Place::In { row, index } => {
                replayable.row = row;
                replayable.locator.index = index;
                replayable.unstable = None;
            }
            Place::Alike(count) if replayable.unstable.is_none() => {
                replayable.unstable = Some(format!(
                    "{target} is one of {count} controls like {} in rows that read the same, so replay could not tell which row was meant",
                    script::describe(&replayable.locator)
                ));
            }
            Place::Alike(_) | Place::Nowhere => {}
        }
        replayable
    }
}

fn names_one_thing(spec: &LocatorSpec) -> bool {
    matches!(&spec.query, LocatorQuery::Css { selector }
        if selector.starts_with("a[href=") || !selector.contains(|c: char| c.is_ascii_digit()))
}

fn replayable(controls: &[script::Control], pinned: &Pinned, target: &str) -> script::Replayable {
    let same_frame: Vec<script::Control> = controls
        .iter()
        .filter(|control| control.frame == pinned.frame_id)
        .cloned()
        .collect();
    let mut replayable = script::replayable(&same_frame, pinned.backend_node_id, target);
    replayable.locator.frame_id = pinned.frame_id.as_deref().map(eoka::FrameId::from);
    replayable
}

async fn with_fallbacks(
    page: &Page,
    action: &eoka::Action,
    replayable: Option<script::Replayable>,
) -> Option<script::Replayable> {
    let without = replayable.clone();
    tokio::select! {
        biased;
        found = find_fallbacks(page, action, replayable) => found,
        () = crate::engine::blockers::chrome_silent(page) => without,
    }
}

async fn find_fallbacks(
    page: &Page,
    action: &eoka::Action,
    replayable: Option<script::Replayable>,
) -> Option<script::Replayable> {
    let mut replayable = replayable?;
    let element = serde_json::to_value(action).ok().and_then(|action| {
        serde_json::from_value::<LocatorSpec>(action.get("target")?.clone()).ok()
    });
    let settled = replayable.unstable.is_some() || !replayable.row.is_empty();
    let Some(element) = element.filter(|_| !settled) else {
        return Some(replayable);
    };
    let (exact, known) = tokio::join!(
        script::exact(page, &element, &replayable.locator),
        script::known(page, &element),
    );
    if let Some(exact) = exact {
        replayable.locator = exact;
    }
    let role = match &replayable.locator.query {
        LocatorQuery::Role {
            role,
            name: Some(name),
            ..
        } => Some((role.as_str(), name.as_str())),
        _ => None,
    };
    replayable.fallback = match known {
        Some(known) => script::fallbacks(page, &known, &replayable.locator, role).await,
        None => Vec::new(),
    };
    if replayable.locator.index.is_some() {
        if let Some(better) = replayable.fallback.iter().position(names_one_thing) {
            replayable.locator = replayable.fallback.remove(better);
        }
    }
    Some(replayable)
}

fn typed_so_far(operations: &OperationManager) -> Vec<String> {
    crate::api::typed_values(&operations.script().steps())
}

fn named_field(nodes: &[Control], command: &str, text: &str) -> Result<Option<usize>> {
    let wanted = text.trim().to_lowercase();
    let fields: Vec<(usize, String)> = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| {
            !node.disabled
                && if command == "select" {
                    matches!(node.role.as_str(), "combobox" | "listbox")
                } else {
                    node.editable && !node.readonly
                }
        })
        .map(|(position, node)| (position, node.name.trim().to_lowercase()))
        .filter(|(_, name)| !name.is_empty())
        .collect();
    let exact: Vec<usize> = fields
        .iter()
        .filter(|(_, name)| *name == wanted)
        .map(|(position, _)| *position)
        .collect();
    let matched = if exact.is_empty() {
        fields
            .iter()
            .filter(|(_, name)| name.contains(&wanted))
            .map(|(position, _)| *position)
            .collect()
    } else {
        exact
    };
    match matched.as_slice() {
        [] => Ok(None),
        [position] => Ok(Some(*position)),
        many => bail!(
            "ambiguous_target: {} fields match {text:?}; use placeholder:, css:, or a ref from view",
            many.len()
        ),
    }
}

const MAX_EARLIER_TARGETS: usize = 20_000;
const FIRST_LOOK_QUIET: Duration = Duration::from_millis(300);
const FIRST_LOOK_BUDGET: Duration = Duration::from_millis(1500);
const AFTER_STEP_QUIET: Duration = Duration::from_millis(200);
const FETCHING_CHECK: Duration = Duration::from_millis(20);

fn control_role(role: &str) -> bool {
    matches!(
        role,
        "button"
            | "link"
            | "textbox"
            | "searchbox"
            | "combobox"
            | "listbox"
            | "checkbox"
            | "radio"
            | "switch"
            | "tab"
            | "menuitem"
            | "menuitemcheckbox"
            | "menuitemradio"
            | "option"
            | "slider"
            | "spinbutton"
            | "treeitem"
    )
}

fn shown(nodes: &[Control], args: &AgentObserveArgs) -> Vec<usize> {
    let name = args.name.as_ref().map(|name| name.to_lowercase());
    nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| {
            control_role(&node.role)
                && !node.in_select
                && args.role.as_ref().is_none_or(|role| &node.role == role)
                && name
                    .as_ref()
                    .is_none_or(|name| node.name.to_lowercase().contains(name))
        })
        .map(|(position, _)| position)
        .collect()
}

fn open_layers_first(mut shown: Vec<usize>, nodes: &[Control], limit: usize) -> Vec<usize> {
    if shown.len() > limit {
        shown.sort_by_key(|&position| std::cmp::Reverse(nodes[position].layer));
    }
    shown
}

fn clipped_rows(labels: Vec<Option<String>>) -> Vec<Option<String>> {
    let count = labels.iter().flatten().count().max(1);
    let width = (ROW_LABEL_BUDGET / count).clamp(16, 40);
    labels
        .into_iter()
        .map(|label| {
            label.map(|label| {
                if label.chars().count() <= width {
                    return label;
                }
                let cut: String = label.chars().take(width - 1).collect();
                format!("{}…", cut.trim_end())
            })
        })
        .collect()
}

fn same_control(before: &AgentControl, after: &AgentControl) -> bool {
    AgentControl {
        row: after.row.clone(),
        ..before.clone()
    } == *after
}

fn validate_limits(max_controls: usize, timeout_ms: u64) -> Result<()> {
    if !(1..=200).contains(&max_controls) {
        bail!("max_controls must be between 1 and 200");
    }
    if !(50..=60_000).contains(&timeout_ms) {
        bail!("timeout_ms must be between 50 and 60000");
    }
    Ok(())
}

impl AgentSession {
    pub fn in_directory(directory: std::path::PathBuf) -> Self {
        Self {
            refs: refs::Refs::in_directory(directory),
            ..Self::default()
        }
    }

    fn views(&self) -> std::sync::MutexGuard<'_, HashMap<String, View>> {
        crate::sync::lock(&self.views)
    }

    pub async fn observe(
        &self,
        browser: &impl ListTabs,
        page: &Page,
        args: AgentObserveArgs,
    ) -> Result<AgentObservation> {
        validate_limits(args.max_controls, args.timeout_ms)?;
        let deadline = Instant::now() + Duration::from_millis(args.timeout_ms);
        let capture = timeout_at(deadline, async {
            if let Some(cursor) = &args.cursor {
                let (id, offset) = cursor
                    .rsplit_once(':')
                    .ok_or_else(|| anyhow!("invalid_cursor"))?;
                let offset: usize = offset.parse().context("invalid_cursor")?;
                let (observation_id, document, role, name) = self
                    .views()
                    .get(page.target_id().as_str())
                    .map(|view| {
                        (
                            view.observation.observation_id.clone(),
                            view.document.clone(),
                            view.role.clone(),
                            view.name.clone(),
                        )
                    })
                    .ok_or_else(|| anyhow!("stale_cursor: observe again"))?;
                if observation_id != id
                    || document != document_identity(page).await?
                    || args.role.as_ref().is_some_and(|v| Some(v) != role.as_ref())
                    || args.name.as_ref().is_some_and(|v| Some(v) != name.as_ref())
                {
                    bail!("stale_cursor: document, capture, or filters changed");
                }
                let observation = self
                    .reveal(page.target_id().as_str(), id, offset, args.max_controls)
                    .await?;
                return paginate(&observation, offset, args.max_controls);
            }
            Ok(self
                .capture(Some(browser), page, &args, Quiet::Unknown)
                .await?
                .0)
        });
        tokio::select! {
            biased;
            captured = capture => {
                captured.context("observation_timeout: no fresh targets were issued")?
            }
            blocker = blockers::interrupted(page, true) => {
                bail!("{}: {}; no fresh targets were issued", blocker.code(), blocker.describe())
            }
            () = blockers::abandoned() => bail!("caller_left: no fresh targets were issued"),
        }
    }

    fn viewed(&self, page: &Page) -> bool {
        self.views().contains_key(page.target_id().as_str())
    }

    async fn settled_look(
        &self,
        browser: Option<&impl ListTabs>,
        page: &Page,
        args: &AgentObserveArgs,
        quiet: Quiet,
    ) -> Result<Look> {
        if quiet != Quiet::NewDocument && self.viewed(page) {
            let (looked, was_fetching) = tokio::join!(
                look(browser, page, |document| self.seen(page, document)),
                still_fetching(page),
            );
            match looked {
                Err(error) if error.is::<NewDocument>() => {}
                Ok(looked)
                    if quiet == Quiet::Unknown
                        && self.shows_the_route_before(page, &looked)
                        && (was_fetching || still_fetching(page).await) =>
                {
                    let budget = Duration::from_millis(args.timeout_ms / 2);
                    if self.quieted(page, budget).await == Waited::NothingNew {
                        return Ok(looked);
                    }
                    match look(browser, page, |document| self.seen(page, document)).await {
                        Err(error) if error.is::<NewDocument>() => {}
                        looked => return looked,
                    }
                }
                looked => {
                    if !was_fetching {
                        self.follow_newer(page, None);
                    }
                    return looked;
                }
            }
        }
        let budget = FIRST_LOOK_BUDGET.min(Duration::from_millis(args.timeout_ms / 2));
        let _ = settle::quiet_or_settled(page, FIRST_LOOK_QUIET, budget).await;
        look(browser, page, |_| true).await
    }

    fn shows_the_route_before(&self, page: &Page, looked: &Look) -> bool {
        let Some(now) = &looked.context else {
            return false;
        };
        self.views()
            .get(page.target_id().as_str())
            .and_then(|view| view.observation.page.as_ref())
            .is_some_and(|before| {
                before.url != now.page.url
                    && before.headings == now.page.headings
                    && before.text_excerpt == now.page.text_excerpt
            })
    }

    fn follow_newer(&self, page: &Page, newer: Option<Newer>) {
        if let Some(view) = self.views().get_mut(page.target_id().as_str()) {
            view.newer = newer.map(std::sync::Arc::new);
        }
    }

    async fn quieted(&self, page: &Page, budget: Duration) -> Waited {
        let budget = budget.min(FIRST_LOOK_BUDGET);
        let learn = budget == FIRST_LOOK_BUDGET;
        let known = self
            .views()
            .get(page.target_id().as_str())
            .and_then(|view| view.newer.clone());
        if let Some(newer) = known {
            if let Some(waited) = newer.ended(AFTER_STEP_QUIET, budget, learn).await {
                return waited;
            }
        }
        let (waited, newer) = quiet_or_newer(page, AFTER_STEP_QUIET, budget, learn).await;
        self.follow_newer(page, newer);
        waited
    }

    fn seen(&self, page: &Page, document: &str) -> bool {
        self.views()
            .get(page.target_id().as_str())
            .is_some_and(|view| view.document == document)
    }

    async fn capture(
        &self,
        browser: Option<&impl ListTabs>,
        page: &Page,
        args: &AgentObserveArgs,
        quiet: Quiet,
    ) -> Result<(AgentObservation, Option<AgentObservation>)> {
        let Look {
            document,
            listed,
            capture,
            context,
            tabs,
        } = self.settled_look(browser, page, args, quiet).await?;
        let shown = open_layers_first(
            shown(&capture.nodes, args),
            &capture.nodes,
            args.max_controls,
        );
        let first = &shown[..shown.len().min(args.max_controls)];
        let (current, found, rows) = tokio::join!(
            document_identity(page),
            capture.backend_ids(first),
            row_labels(&capture, first),
        );
        anyhow::ensure!(document == current?, NewDocument);
        let mut backends = vec![None; capture.nodes.len()];
        for (&position, backend) in first.iter().zip(found?) {
            backends[position] = Some(backend);
        }
        let id = format!(
            "o{}",
            self.next_observation
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                + 1
        );
        let (ids, earlier, newer, before) = {
            let views = self.views();
            let previous = views
                .get(page.target_id().as_str())
                .filter(|view| view.document == document);
            (
                previous.map_or_else(Default::default, |view| view.ids.clone()),
                previous.map_or_else(Default::default, |view| {
                    let mut earlier = if view.earlier.len() > MAX_EARLIER_TARGETS {
                        HashMap::new()
                    } else {
                        view.earlier.clone()
                    };
                    earlier.extend(view.targets.clone());
                    earlier
                }),
                previous.and_then(|view| view.newer.clone()),
                previous.and_then(|view| {
                    if view.role.is_none() && view.name.is_none() {
                        Some(view.observation.clone())
                    } else {
                        view.baseline.clone()
                    }
                }),
            )
        };
        let mut controls = Vec::new();
        let mut rows = rows.into_iter();
        for node in shown.iter().map(|&position| &capture.nodes[position]) {
            controls.push(AgentControl {
                focused: node.focused,
                readonly: node.readonly,
                editable: node.editable && !node.readonly && !node.disabled,
                required: node.required,
                invalid: node.invalid,
                validation_message: if node.invalid {
                    node.validation_message.clone()
                } else {
                    None
                },
                target: String::new(),
                row: rows.next().flatten(),
                role: node.role.clone(),
                name: node
                    .name
                    .chars()
                    .filter(|c| !is_icon_glyph(*c))
                    .take(200)
                    .collect::<String>()
                    .trim()
                    .to_owned(),
                value: node.value.clone().filter(|_| {
                    node.role != "listbox" || eoka_protocol::is_long_list(&node.options)
                }),
                options: node.options.clone(),
                disabled: node.disabled,
                checked: node.checked,
                expanded: node.expanded,
                frame: node
                    .frame
                    .as_ref()
                    .map(|frame| frame.url.chars().take(200).collect()),
            });
        }
        let mut warnings = capture.frame_errors.clone();
        if context.is_none() {
            warnings.push("Page context unavailable; controls remain usable.".into());
        }
        if let Some(status) = context.as_ref().and_then(|context| context.http_error) {
            warnings.push(format!("The server answered this page with HTTP {status}."));
        }
        let tabs = match tabs {
            Ok(None) => Vec::new(),
            Ok(Some(tabs)) => tabs
                .into_iter()
                .map(|tab| AgentTab {
                    selected: tab.id == page.target_id(),
                    id: tab.id.into(),
                    url: tab.url,
                    title: tab.title,
                })
                .collect(),
            Err(error) => {
                warnings.push(format!("Tab list unavailable: {error}"));
                Vec::new()
            }
        };
        if !tabs.is_empty() {
            self.views().retain(|target, view| {
                view.captured > listed || tabs.iter().any(|tab: &AgentTab| &tab.id == target)
            });
        }
        let observation = AgentObservation {
            observation_id: id,
            tab_id: page.target_id().into(),
            page: context.map(|context| context.page),
            tabs,
            total_controls: controls.len(),
            controls,
            truncated: false,
            next_cursor: None,
            warnings,
        };
        let observation_id = observation.observation_id.clone();
        self.views().insert(
            page.target_id().into(),
            View {
                captured: Instant::now(),
                document,
                ids,
                targets: HashMap::new(),
                earlier,
                capture: std::sync::Arc::new(capture),
                backends,
                shown,
                observation,
                baseline: if args.role.is_some() || args.name.is_some() {
                    before.clone()
                } else {
                    None
                },
                role: args.role.clone(),
                name: args.name.clone(),
                newer,
            },
        );
        let observation = self
            .reveal(
                page.target_id().as_str(),
                &observation_id,
                0,
                args.max_controls,
            )
            .await?;
        Ok((paginate(&observation, 0, args.max_controls)?, before))
    }

    pub async fn list(&self, page: &Page) -> Result<AgentObservation> {
        let args = AgentObserveArgs {
            max_controls: MAX_LABELS,
            ..Default::default()
        };
        Ok(self
            .capture(None::<&Browser>, page, &args, Quiet::Unknown)
            .await?
            .0)
    }

    pub async fn labelled(
        &self,
        page: &Page,
    ) -> Result<(
        std::sync::Arc<Controls>,
        Vec<(usize, String)>,
        AgentObservation,
    )> {
        let observation = self.list(page).await?;
        let views = self.views();
        let view = views
            .get(page.target_id().as_str())
            .filter(|view| view.observation.observation_id == observation.observation_id)
            .ok_or_else(|| anyhow!("Page view unavailable; observe again"))?;
        let labels = observation
            .controls
            .iter()
            .zip(&view.shown)
            .map(|(control, &position)| (position, control.target.clone()))
            .collect();
        Ok((view.capture.clone(), labels, observation))
    }

    pub async fn snapshot(&self, page: &Page, include_all: bool) -> Result<String> {
        let (capture, refs, _) = self.labelled(page).await?;
        capture.snapshot(&refs, include_all).await
    }

    async fn listed_again(
        &self,
        tab: &str,
        before: &AgentObservation,
        after: &AgentObservation,
    ) -> Result<AgentObservation> {
        let seen = before
            .controls
            .iter()
            .rposition(|control| !control.target.is_empty())
            .map_or(0, |last| last + 1);
        let grown = if seen == before.total_controls {
            after.total_controls.saturating_sub(seen)
        } else {
            0
        };
        let limit = (seen + grown).min(MAX_FOLLOWED);
        if limit <= after.controls.len() {
            return Ok(after.clone());
        }
        let whole = self.reveal(tab, &after.observation_id, 0, limit).await?;
        paginate(&whole, 0, limit)
    }

    async fn changes(
        &self,
        tab: &str,
        before: &AgentObservation,
        after: &AgentObservation,
    ) -> Option<Box<AgentChanges>> {
        let earlier: HashMap<&str, &AgentControl> = before
            .controls
            .iter()
            .filter(|control| !control.target.is_empty())
            .map(|control| (control.target.as_str(), control))
            .collect();
        if before.total_controls > earlier.len() && earlier.len() < after.controls.len() {
            return None;
        }
        let now: std::collections::HashSet<&str> = after
            .controls
            .iter()
            .map(|control| control.target.as_str())
            .collect();
        let mut changes = AgentChanges::default();
        let mut unlisted: HashMap<(&str, &str), usize> = HashMap::new();
        for control in before.controls.iter().filter(|c| c.target.is_empty()) {
            *unlisted.entry((&control.role, &control.name)).or_default() += 1;
        }
        let known: std::collections::HashSet<String> = {
            let views = self.views();
            let view = views.get(tab)?;
            view.earlier.keys().cloned().collect()
        };
        for control in &after.controls {
            match earlier.get(control.target.as_str()) {
                None if known.contains(&control.target)
                    && take_one(&mut unlisted, (&control.role, &control.name)) => {}
                None => changes.added.push(control.clone()),
                Some(previous) if !same_control(previous, control) => {
                    changes.changed.push(control.clone());
                }
                Some(_) => {}
            }
        }
        let gone: Vec<&AgentControl> = before
            .controls
            .iter()
            .filter(|control| !control.target.is_empty() && !now.contains(control.target.as_str()))
            .take(MAX_REMOVED_CHECKS)
            .collect();
        let (capture, pins) = {
            let views = self.views();
            let view = views.get(tab)?;
            let pins: Vec<(&str, Pinned)> = gone
                .iter()
                .filter_map(|control| {
                    let pinned = view.earlier.get(&control.target)?;
                    Some((control.target.as_str(), pinned.clone()))
                })
                .collect();
            (view.capture.clone(), pins)
        };
        let elements: Vec<(Option<&str>, i64)> = pins
            .iter()
            .map(|(_, pinned)| (pinned.frame_id.as_deref(), pinned.backend_node_id))
            .collect();
        let still_there: std::collections::HashSet<&str> = pins
            .iter()
            .zip(capture.contains(&elements).await)
            .filter(|(_, present)| *present)
            .map(|((target, _), _)| *target)
            .collect();
        changes.removed = gone
            .iter()
            .filter(|control| !still_there.contains(control.target.as_str()))
            .map(|control| control.target.clone())
            .collect();
        if changes.added.len() + changes.changed.len() + changes.removed.len()
            > after.controls.len().max(1)
        {
            return None;
        }
        if before.total_controls != after.total_controls {
            changes.total_controls = Some(after.total_controls);
        }
        if let (Some(old), Some(new)) = (&before.page, &after.page) {
            if old.url != new.url {
                changes.url = Some(new.url.clone());
            }
            if old.title != new.title {
                changes.title = Some(new.title.clone());
            }
            changes.headings = new
                .headings
                .iter()
                .filter(|heading| !old.headings.contains(heading))
                .cloned()
                .collect();
            changes.messages = new
                .messages
                .iter()
                .filter(|message| !old.messages.contains(message))
                .cloned()
                .collect();
            changes.text = changed_text(&old.text_excerpt, &new.text_excerpt);
        }
        if before.tabs != after.tabs && !before.tabs.is_empty() && !after.tabs.is_empty() {
            changes.tabs = Some(after.tabs.clone());
        }
        let text =
            |seen: &AgentObservation| seen.page.as_ref().map(|page| page.text_excerpt.clone());
        if changes == AgentChanges::default() && text(before) != text(after) {
            return None;
        }
        Some(Box::new(changes))
    }

    async fn reveal(
        &self,
        tab: &str,
        observation_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<AgentObservation> {
        let (capture, wanted) = {
            let views = self.views();
            let view = views
                .get(tab)
                .filter(|view| view.observation.observation_id == observation_id)
                .ok_or_else(|| anyhow!("stale_cursor: observe again"))?;
            let end = offset.saturating_add(limit).min(view.shown.len());
            let wanted: Vec<usize> = view
                .shown
                .get(offset..end)
                .unwrap_or_default()
                .iter()
                .copied()
                .filter(|position| view.backends[*position].is_none())
                .collect();
            (view.capture.clone(), wanted)
        };
        let (found, rows) =
            tokio::join!(capture.backend_ids(&wanted), row_labels(&capture, &wanted));
        let found = found?;
        let rows: HashMap<usize, Option<String>> = wanted.iter().copied().zip(rows).collect();
        let mut views = self.views();
        let view = views
            .get_mut(tab)
            .filter(|view| view.observation.observation_id == observation_id)
            .ok_or_else(|| anyhow!("stale_cursor: observe again"))?;
        for (position, backend) in wanted.into_iter().zip(found) {
            view.backends[position] = Some(backend);
        }
        let View {
            shown,
            backends,
            ids,
            capture,
            targets,
            observation,
            ..
        } = view;
        for (control, &position) in observation.controls.iter_mut().zip(shown.iter()) {
            if !control.target.is_empty() {
                continue;
            }
            let Some(backend) = backends[position] else {
                continue;
            };
            let pinned = Pinned::new(&capture.nodes[position], backend);
            let number = *ids
                .entry(pinned.clone())
                .or_insert_with(|| self.refs.issue());
            control.target = format!("@e{number}");
            if let Some(row) = rows.get(&position) {
                control.row.clone_from(row);
            }
            targets.insert(control.target.clone(), pinned);
        }
        Ok(observation.clone())
    }

    pub async fn command(
        &self,
        operations: &OperationManager,
        page: &Page,
        command: &str,
        arguments: serde_json::Value,
    ) -> Result<OperationRecord> {
        if command == "action_perform" {
            let mut arguments = arguments;
            self.resolve_css_references(page, &mut arguments).await?;
            let request: eoka_protocol::ActionPerformArgs = serde_json::from_value(arguments)?;
            return operations
                .submit_with(
                    page.clone(),
                    request.operation_id,
                    request.action,
                    request.options,
                    Execution {
                        exploratory: request.exploratory,
                        origin: Some(script::Origin::new("action")),
                        ..Default::default()
                    },
                )
                .await;
        }
        let id = arguments["operation_id"]
            .as_str()
            .ok_or_else(|| anyhow!("operation_id is required"))?
            .to_owned();
        let options = crate::operations::commands::options(&arguments)?;
        let input_mode: Option<eoka::InputMode> =
            serde_json::from_value(arguments.get("input_mode").cloned().unwrap_or_default())?;
        let canonical = command_key(
            command,
            page.target_id().as_str(),
            &arguments,
            input_mode,
            &options,
        )?;
        let store = operations
            .store()
            .await
            .map_err(crate::operations::commands::uncertain)?;
        store
            .recover()
            .await
            .map_err(crate::operations::commands::uncertain)?;
        if let Some(record) = store
            .lookup(id.clone(), canonical.clone())
            .await
            .map_err(crate::operations::commands::uncertain)?
        {
            return Ok(record);
        }
        let typed = &typed_so_far(operations);
        let (target, replayable) = match arguments["target"].as_str() {
            Some(target) => {
                let (locator, replayable) = self
                    .resolve_command_target(page, command, target, typed)
                    .await?;
                (Some(locator), Some(replayable))
            }
            None => (None, None),
        };
        let action = crate::operations::commands::action(command, &arguments, target)?;
        let replayable = with_fallbacks(page, &action, replayable).await;
        operations
            .submit_with(
                page.clone(),
                id,
                action,
                options,
                Execution {
                    canonical: Some(canonical),
                    exploratory: arguments["exploratory"].as_bool().unwrap_or(false),
                    origin: Some(script::Origin::new(command).with_target(replayable)),
                },
            )
            .await
    }

    pub(crate) async fn resolve_css_references(
        &self,
        page: &Page,
        value: &mut serde_json::Value,
    ) -> Result<()> {
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            if value["kind"] == "hidden" {
                if let Some(reference) = css_reference(&value["target"]) {
                    let referenced = self.reference(page, &reference).await?;
                    let live = referenced.replayable(&reference);
                    let locator = if live.unstable.is_none() {
                        live.locator
                    } else {
                        referenced.pinned.locator()
                    };
                    value["target"] = serde_json::to_value(locator)?;
                    continue;
                }
            }
            if let Some(reference) = css_reference(value) {
                let locator = self.resolve_reference(page, &reference).await?;
                *value = serde_json::to_value(locator)?;
                continue;
            }
            match value {
                serde_json::Value::Object(object) => pending.extend(object.values_mut()),
                serde_json::Value::Array(items) => pending.extend(items.iter_mut()),
                _ => {}
            }
        }
        Ok(())
    }

    async fn resolve_command_target(
        &self,
        page: &Page,
        command: &str,
        target: &str,
        typed: &[String],
    ) -> Result<(LocatorSpec, script::Replayable)> {
        if matches!(crate::Target::parse(target), crate::Target::Live(pattern) if pattern.is_blank())
        {
            bail!(crate::operations::commands::BLANK_TARGET);
        }
        if matches!(command, "fill" | "select") {
            if let crate::Target::Live(LivePattern::Text(text)) = crate::Target::parse(target) {
                if let Ok(capture) = controls::capture(page).await {
                    if let Some(position) = named_field(&capture.nodes, command, &text)? {
                        let backend = capture.backend_ids(&[position]).await?[0];
                        let field = Pinned::new(&capture.nodes[position], backend);
                        let mut backends = vec![None; capture.nodes.len()];
                        backends[position] = Some(backend);
                        let referenced = Referenced {
                            pinned: field.clone(),
                            capture: std::sync::Arc::new(capture),
                            backends,
                        };
                        let replayable = referenced.recorded(target, typed).await;
                        return Ok((field.locator(), replayable));
                    }
                }
            }
        }
        if let crate::Target::Ref(label) = crate::Target::parse(target) {
            let referenced = self.reference(page, &label).await?;
            let replayable = referenced.recorded(&label, typed).await;
            Ok((referenced.pinned.locator(), replayable))
        } else {
            let locator = self.resolve_target(page, target).await?;
            Ok((locator.clone(), script::Replayable::live(locator)))
        }
    }

    pub async fn resolve_target(&self, page: &Page, target: &str) -> Result<LocatorSpec> {
        match crate::Target::parse(target) {
            crate::Target::Ref(label) => self.resolve_reference(page, &label).await,
            crate::Target::Index(_) => {
                bail!("Numeric action indices were removed; use a scoped target from view")
            }
            crate::Target::Live(_) => crate::operations::commands::live_locator(target),
        }
    }

    pub async fn resolve_reference(&self, page: &Page, target: &str) -> Result<LocatorSpec> {
        Ok(self.reference(page, target).await?.pinned.locator())
    }

    async fn reference(&self, page: &Page, target: &str) -> Result<Referenced> {
        let missing = || {
            anyhow!("stale_reference: target not present in this document; observe again and copy a current target, or use a live locator such as text:Submit or css:#id")
        };
        let (current, earlier, document, capture, observation_id) = {
            let views = self.views();
            let view = views
                .get(page.target_id().as_str())
                .ok_or_else(|| anyhow!("stale_reference: call view first"))?;
            (
                view.targets.get(target).cloned(),
                view.earlier.get(target).cloned(),
                view.document.clone(),
                view.capture.clone(),
                view.observation.observation_id.clone(),
            )
        };
        if document != document_identity(page).await? {
            bail!("stale_reference: document navigated; call view again");
        }
        let pinned = match (current, earlier) {
            (Some(pinned), _) => pinned,
            (None, Some(pinned)) => {
                let position = capture
                    .position_of(pinned.frame_id.as_deref(), pinned.backend_node_id)
                    .await?
                    .ok_or_else(missing)?;
                let mut views = self.views();
                let view = views
                    .get_mut(page.target_id().as_str())
                    .filter(|view| view.observation.observation_id == observation_id)
                    .ok_or_else(missing)?;
                view.backends[position] = Some(pinned.backend_node_id);
                view.targets.insert(target.to_owned(), pinned.clone());
                pinned
            }
            (None, None) => return Err(missing()),
        };
        let views = self.views();
        let view = views.get(page.target_id().as_str()).ok_or_else(missing)?;
        Ok(Referenced {
            pinned,
            capture: view.capture.clone(),
            backends: view.backends.clone(),
        })
    }

    fn viewed_toggle(&self, page: &Page, label: &str) -> Option<eoka::Expectation> {
        let views = self.views();
        let view = views.get(page.target_id().as_str())?;
        let pinned = view.targets.get(label)?;
        let position = view
            .backends
            .iter()
            .position(|backend| *backend == Some(pinned.backend_node_id))?;
        let control = view.capture.nodes.get(position)?;
        toggled(&control.role, control.checked?, pinned.clone().locator())
    }

    async fn toggle(
        &self,
        page: &Page,
        step: &AgentAction,
        action: &Action,
    ) -> Option<eoka::Expectation> {
        if let AgentAction::Click { target, .. } = step {
            if let crate::Target::Ref(label) = crate::Target::parse(target) {
                return self.viewed_toggle(page, &label);
            }
        }
        let Action::Click {
            target,
            count: eoka::ClickCount::Single,
            ..
        } = action
        else {
            return None;
        };
        let elements = page.locator(target.clone()).all().await.ok()?;
        let [element] = elements.as_slice() else {
            return None;
        };
        let attribute =
            |name: &'static str| async move { element.get_attribute(name).await.ok().flatten() };
        let role = match attribute("role").await {
            Some(role) => role,
            None if element.tag_name().await.ok()?.eq_ignore_ascii_case("input") => {
                attribute("type").await?
            }
            None => return None,
        };
        let checked = element.is_checked().await.ok()?;
        toggled(&role.trim().to_ascii_lowercase(), checked, target.clone())
    }

    async fn action(
        &self,
        page: &Page,
        action: &AgentAction,
        typed: &[String],
    ) -> Result<(Action, Option<script::Replayable>)> {
        let target = match action {
            AgentAction::Click { target, .. }
            | AgentAction::Fill { target, .. }
            | AgentAction::Type { target, .. }
            | AgentAction::Focus { target }
            | AgentAction::Select { target, .. }
            | AgentAction::Hover { target, .. }
            | AgentAction::ScrollIntoView { target } => Some(target),
            _ => None,
        };
        let command = match action {
            AgentAction::Fill { .. } | AgentAction::Type { .. } => "fill",
            AgentAction::Select { .. } => "select",
            _ => "click",
        };
        let (locator, replayable) = match target {
            Some(target) => {
                let (locator, replayable) = self
                    .resolve_command_target(page, command, target, typed)
                    .await?;
                (Some(locator), Some(replayable))
            }
            None => (None, None),
        };
        let locator = || {
            locator
                .clone()
                .ok_or_else(|| anyhow!("Action target missing"))
        };
        let action = match action {
            AgentAction::Click { human, .. } => Action::Click {
                target: locator()?,
                pace: pace(*human),
                count: eoka::ClickCount::Single,
            },
            AgentAction::Fill {
                value, input_mode, ..
            } => Action::Fill {
                target: locator()?,
                value: value.clone(),
                input_mode: *input_mode,
            },
            AgentAction::Type {
                text, input_mode, ..
            } => Action::Type {
                target: Some(locator()?),
                text: text.clone(),
                input_mode: *input_mode,
            },
            AgentAction::Focus { .. } => Action::Focus { target: locator()? },
            AgentAction::Select { value, .. } => Action::Select {
                target: locator()?,
                values: vec![value.clone()],
                by: eoka::OptionMatch::ValueOrLabel,
            },
            AgentAction::Hover { human, .. } => Action::Hover {
                target: locator()?,
                pace: pace(*human),
            },
            AgentAction::ScrollIntoView { .. } => Action::ScrollIntoView { target: locator()? },
            AgentAction::PressKey { key } => Action::PressKey { key: key.clone() },
            AgentAction::Navigate { url } => Action::navigate(url.clone()),
            AgentAction::Back => Action::back(),
            AgentAction::Forward => Action::forward(),
        };
        Ok((action, replayable))
    }

    pub async fn step(
        &self,
        browser: &impl ListTabs,
        tabs: &impl AttachTab,
        page: &Page,
        operations: &OperationManager,
        args: AgentStepArgs,
    ) -> Result<AgentStepResult> {
        self.step_with_origin(browser, tabs, page, operations, args, StepOrigin::Explicit)
            .await
    }

    pub async fn step_selected(
        &self,
        browser: &impl ListTabs,
        tabs: &impl AttachTab,
        page: &Page,
        operations: &OperationManager,
        args: AgentStepArgs,
    ) -> Result<AgentStepResult> {
        self.step_with_origin(browser, tabs, page, operations, args, StepOrigin::Selected)
            .await
    }

    async fn step_with_origin(
        &self,
        browser: &impl ListTabs,
        tabs: &impl AttachTab,
        page: &Page,
        operations: &OperationManager,
        args: AgentStepArgs,
        origin: StepOrigin,
    ) -> Result<AgentStepResult> {
        validate_limits(args.max_controls, args.timeout_ms)?;
        if args
            .action_timeout_ms
            .is_some_and(|timeout| !(1..=300_000).contains(&timeout))
        {
            bail!("action_timeout_ms must be between 1 and 300000");
        }
        let id = args
            .operation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        if uuid::Uuid::parse_str(&id)
            .context("operation_id must be a UUID")?
            .to_string()
            != id
        {
            bail!("operation_id must be a canonical lowercase UUID");
        }
        let deadline = Instant::now() + Duration::from_millis(args.timeout_ms);
        let reserve = Duration::from_millis((args.timeout_ms / 3).min(2000));
        let operation_deadline = deadline - reserve;
        let execution = async {
            let store = operations.store().await?;
            store.recover().await?;
            let bound = match origin {
                StepOrigin::Selected => store.find(id.clone()).await?,
                StepOrigin::Explicit => None,
            };
            let target_id = bound.as_ref().map_or(page.target_id().as_str(), |record| {
                record.target_id.as_str()
            });
            let canonical = serde_json::to_vec(&serde_json::json!({
                "agent_step": { "action":args.action, "mode":args.mode, "expect":args.expect,
                    "action_timeout_ms":args.action_timeout_ms, "destination":args.destination, "target_id":target_id }
            }))?;
            let mut record =
                if let Some(record) = store.lookup(id.clone(), canonical.clone()).await? {
                    record
                } else {
                    let (action, replayable) = self
                        .action(page, &args.action, &typed_so_far(operations))
                        .await
                        .map_err(|error| RejectedAction(error.to_string()))?;
                    let replayable = with_fallbacks(page, &action, replayable).await;
                    let expect = match (&args.expect, args.mode) {
                        (None, AgentMode::Verify) => self.toggle(page, &args.action, &action).await,
                        (expect, _) => expect.clone(),
                    };
                    let action_timeout_ms = args.action_timeout_ms.unwrap_or_else(|| {
                        let settle = Duration::from_millis(250);
                        let remaining = operation_deadline
                            .saturating_duration_since(Instant::now())
                            .saturating_sub(settle);
                        u64::try_from(remaining.as_millis())
                            .unwrap_or(u64::MAX)
                            .max(1)
                    });
                    operations
                        .submit_with(
                            page.clone(),
                            id.clone(),
                            action,
                            missing_target_wait(
                                ActionOptions::default()
                                    .with_destination(args.destination)
                                    .with_timeout(Duration::from_millis(action_timeout_ms))
                                    .with_expect(expect),
                                &args.action,
                                args.action_timeout_ms,
                            ),
                            Execution {
                                canonical: Some(canonical),
                                exploratory: matches!(args.mode, AgentMode::Explore),
                                origin: Some(script::Origin::new("step").with_target(replayable)),
                            },
                        )
                        .await?
                };
            if matches!(record.state, OperationState::Running) {
                let remaining = operation_deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as u64;
                record = operations.wait(&id, remaining).await?;
            }
            Ok::<_, anyhow::Error>(record)
        };
        let waited = tokio::select! {
            biased;
            waited = timeout_at(operation_deadline, execution) => Some(waited),
            _ = blockers::interrupted(page, false) => None,
            () = blockers::closed_for_good(page), if tabs.leaves_closed_tabs() => None,
            () = blockers::abandoned() => None,
        };
        let pending = || {
            ErrorDetail::new("operation_pending", "Response budget reached; inspect this operation ID. Admission or execution may still be running; do not repeat the action.").retryable(false)
        };
        let (operation, operation_error, status) = match waited {
            None => {
                let record = operations.get(&id).await.ok();
                let status = record
                    .as_ref()
                    .map_or(OperationStatus::Running, OperationRecord::status);
                let detail = blockers::current(page).map_or_else(pending, |blocker| {
                    blocker.detail(
                        &Remedies::new(None),
                        "step",
                        blockers::Stage::ActionInterrupted,
                    )
                });
                (record, Some(detail), status)
            }
            Some(Ok(Ok(record))) => {
                let error = record.error_detail();
                let status = record.status();
                (Some(record), error, status)
            }
            Some(Ok(Err(error))) => {
                let status = if error.downcast_ref::<RejectedAction>().is_some() {
                    OperationStatus::NotDispatched
                } else {
                    OperationStatus::OutcomeUnknown
                };
                (
                    None,
                    Some(
                        ErrorDetail::new("operation_error", format!("{error:#}")).retryable(false),
                    ),
                    status,
                )
            }
            Some(Err(_)) => (None, Some(pending()), OperationStatus::Running),
        };
        let destination_id = operation
            .as_ref()
            .and_then(|record: &OperationRecord| record.receipt.as_ref())
            .and_then(|receipt| receipt.destination_target_id.as_ref())
            .map(eoka::TargetId::as_str);
        let opener = || {
            blockers::closed(page)
                .then(|| tabs.opener_of(page))
                .flatten()
        };
        let shown = || opener().unwrap_or_else(|| page.clone());
        let observation_page = if status == OperationStatus::VerifiedComplete {
            if let Some(id) = destination_id.filter(|id| *id != page.target_id()) {
                timeout_at(deadline, tabs.attach_tab(id))
                    .await
                    .ok()
                    .and_then(Result::ok)
            } else {
                Some(shown())
            }
        } else {
            Some(shown())
        };
        let observe_args = AgentObserveArgs {
            max_controls: args.max_controls,
            ..Default::default()
        };
        let look = timeout_at(deadline, async {
            let page = observation_page.as_ref().ok_or_else(|| {
                anyhow!("Verified destination could not be attached; select its tab explicitly")
            })?;
            if let Some(blocker) = blockers::dialog(page).await.map(Blocker::Dialog) {
                return Err(unseen_behind(&blocker));
            }
            let quiet = if status == OperationStatus::NotDispatched
                || self.seen(page, &document_identity(page).await?)
            {
                Quiet::AlreadyAwaited
            } else {
                Quiet::NewDocument
            };
            if status != OperationStatus::NotDispatched && quiet == Quiet::AlreadyAwaited {
                let budget = deadline.saturating_duration_since(Instant::now()) / 2;
                let _ = page
                    .wait_until(eoka::Expectation::network_idle(AFTER_STEP_QUIET))
                    .timeout(budget.min(FIRST_LOOK_BUDGET))
                    .await;
            }
            let (view, before) = self
                .capture(Some(browser), page, &observe_args, quiet)
                .await?;
            let changes = match before {
                Some(before) => {
                    let tab = page.target_id().as_str();
                    let listed = self.listed_again(tab, &before, &view).await?;
                    self.changes(tab, &before, &listed).await
                }
                None => None,
            };
            anyhow::Ok((view, changes))
        });
        let dialog = async {
            match observation_page.as_ref() {
                Some(page) => blockers::interrupted(page, false).await,
                None => std::future::pending().await,
            }
        };
        let looked = tokio::select! {
            biased;
            looked = look => looked.unwrap_or_else(|_| {
                Err(anyhow!("observation_timeout: call agent.observe for fresh page state"))
            }),
            blocker = dialog => Err(unseen_behind(&blocker)),
        };
        let (observation, changes, observation_error) = match looked {
            Ok((view, changes)) => (Some(view), changes, None),
            Err(error) => (None, None, Some(format!("{error:#}"))),
        };
        Ok(AgentStepResult {
            status,
            operation_id: id,
            operation,
            operation_error,
            observation,
            changes,
            observation_error,
        })
    }
}

fn unseen_behind(blocker: &Blocker) -> anyhow::Error {
    anyhow!(
        "{}: {}; handle the dialog, then observe again",
        blocker.code(),
        blocker.describe()
    )
}

fn changed_text(before: &str, after: &str) -> Option<String> {
    let old: Vec<&str> = before.split_whitespace().collect();
    let new: Vec<&str> = after.split_whitespace().collect();
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count()
        .min(old.len().min(new.len()) - prefix);
    let middle = new.get(prefix..new.len() - suffix)?;
    if middle.is_empty() {
        return None;
    }
    let text = middle.join(" ");
    Some(if text.chars().count() > CHANGED_TEXT {
        let mut clipped: String = text.chars().take(CHANGED_TEXT).collect();
        clipped.push('…');
        clipped
    } else {
        text
    })
}

fn take_one<'a>(
    unlisted: &mut HashMap<(&'a str, &'a str), usize>,
    control: (&'a str, &'a str),
) -> bool {
    unlisted
        .get_mut(&control)
        .and_then(|left| left.checked_sub(1).map(|fewer| *left = fewer))
        .is_some()
}

async fn row_labels(capture: &Controls, positions: &[usize]) -> Vec<Option<String>> {
    if positions.is_empty() || positions.len() > MAX_LISTED {
        return Vec::new();
    }
    clipped_rows(capture.row_labels(positions).await.unwrap_or_default())
}

const ROW_LABEL_BUDGET: usize = 1000;
const MAX_LISTED: usize = 200;
const CHANGED_TEXT: usize = 400;
const MAX_REMOVED_CHECKS: usize = 200;
const MAX_LABELS: usize = 5000;
const MAX_FOLLOWED: usize = 1000;

fn paginate(
    observation: &AgentObservation,
    offset: usize,
    limit: usize,
) -> Result<AgentObservation> {
    if offset > observation.controls.len() {
        bail!("invalid_cursor: offset exceeds capture");
    }
    let mut page = observation.clone();
    let end = offset.saturating_add(limit).min(page.controls.len());
    page.controls = page.controls[offset..end].to_vec();
    page.truncated = end < observation.controls.len();
    page.next_cursor = page
        .truncated
        .then(|| format!("{}:{end}", observation.observation_id));
    Ok(page)
}

fn command_key(
    command: &str,
    target_id: &str,
    arguments: &serde_json::Value,
    input_mode: Option<eoka::InputMode>,
    options: &eoka::ActionOptions,
) -> Result<Vec<u8>> {
    let input_mode = input_mode.unwrap_or(eoka::InputMode::Sequential);
    let mut key = serde_json::json!({"command":command,"target_id":target_id,"target":arguments["target"],"text":arguments["text"],"value":arguments["value"],"key":arguments["key"],"input_mode":input_mode,"options":options});
    if !arguments["delta"].is_null() {
        key["delta"] = arguments["delta"].clone();
    }
    if arguments["human"] == true {
        key["human"] = serde_json::Value::Bool(true);
    }
    Ok(serde_json::to_vec(&key)?)
}

fn css_reference(value: &serde_json::Value) -> Option<String> {
    let query = value.get("query")?;
    if query.get("kind")?.as_str()? != "css"
        || value.get("frame_id").is_some_and(|frame| !frame.is_null())
    {
        return None;
    }
    let selector = query.get("selector")?.as_str()?.trim();
    let number = selector.strip_prefix("@e")?;
    (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| selector.to_owned())
}

#[cfg(test)]
mod command_key_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn observed_refs_sent_as_css_are_recognised() {
        let css = |selector: &str| json!({"query": {"kind": "css", "selector": selector}});
        assert_eq!(css_reference(&css("@e12")).as_deref(), Some("@e12"));
        assert_eq!(css_reference(&css("#e12")), None);
        assert_eq!(css_reference(&css("@e")), None);
        assert_eq!(
            css_reference(&json!({"query": {"kind": "text", "text": "@e1"}})),
            None
        );
        assert_eq!(
            css_reference(&json!({"query": {"kind": "css", "selector": "@e1"}, "frame_id": "F"})),
            None
        );
    }

    fn key(command: &str, arguments: serde_json::Value) -> String {
        let options = crate::operations::commands::options(&arguments).unwrap();
        let input_mode =
            serde_json::from_value(arguments.get("input_mode").cloned().unwrap_or_default())
                .unwrap();
        String::from_utf8(command_key(command, "TAB", &arguments, input_mode, &options).unwrap())
            .unwrap()
    }

    fn options(expect: &str, timeout_ms: u64) -> String {
        format!(
            r#""options":{{"destination":"current_or_new","expect":{expect},"timeout_ms":{timeout_ms},"wait_for_target":true}}"#
        )
    }

    #[test]
    fn the_idempotency_key_of_every_action_command_is_stable() {
        let id = "11111111-1111-4111-8111-111111111111";
        let plain = options("null", 30000);
        let cases = [
            (
                "click",
                json!({"operation_id":id,"target":"css:#save"}),
                format!(
                    r#"{{"command":"click","input_mode":"sequential","key":null,{plain},"target":"css:#save","target_id":"TAB","text":null,"value":null}}"#
                ),
            ),
            (
                "click",
                json!({"operation_id":id,"target":"css:#save","expect":{"kind":"url","value":"/next","contains":true},"timeout_ms":5000}),
                format!(
                    r#"{{"command":"click","input_mode":"sequential","key":null,{},"target":"css:#save","target_id":"TAB","text":null,"value":null}}"#,
                    options(r#"{"contains":true,"kind":"url","value":"/next"}"#, 5000)
                ),
            ),
            (
                "click",
                json!({"operation_id":id,"target":"css:#save","options":{"timeout_ms":900},"exploratory":true}),
                format!(
                    r#"{{"command":"click","input_mode":"sequential","key":null,{},"target":"css:#save","target_id":"TAB","text":null,"value":null}}"#,
                    options("null", 900)
                ),
            ),
            (
                "dblclick",
                json!({"operation_id":id,"target":"text:Open"}),
                format!(
                    r#"{{"command":"dblclick","input_mode":"sequential","key":null,{plain},"target":"text:Open","target_id":"TAB","text":null,"value":null}}"#
                ),
            ),
            (
                "fill",
                json!({"operation_id":id,"target":"placeholder:Name","text":"Ada"}),
                format!(
                    r#"{{"command":"fill","input_mode":"sequential","key":null,{plain},"target":"placeholder:Name","target_id":"TAB","text":"Ada","value":null}}"#
                ),
            ),
            (
                "fill",
                json!({"operation_id":id,"target":"placeholder:Name","text":"Ada","input_mode":"bulk"}),
                format!(
                    r#"{{"command":"fill","input_mode":"bulk","key":null,{plain},"target":"placeholder:Name","target_id":"TAB","text":"Ada","value":null}}"#
                ),
            ),
            (
                "select",
                json!({"operation_id":id,"target":"css:select","value":"b"}),
                format!(
                    r#"{{"command":"select","input_mode":"sequential","key":null,{plain},"target":"css:select","target_id":"TAB","text":null,"value":"b"}}"#
                ),
            ),
            (
                "hover",
                json!({"operation_id":id,"target":"role:button"}),
                format!(
                    r#"{{"command":"hover","input_mode":"sequential","key":null,{plain},"target":"role:button","target_id":"TAB","text":null,"value":null}}"#
                ),
            ),
            (
                "key",
                json!({"operation_id":id,"key":"Enter"}),
                format!(
                    r#"{{"command":"key","input_mode":"sequential","key":"Enter",{plain},"target":null,"target_id":"TAB","text":null,"value":null}}"#
                ),
            ),
            (
                "back",
                json!({"operation_id":id}),
                format!(
                    r#"{{"command":"back","input_mode":"sequential","key":null,{plain},"target":null,"target_id":"TAB","text":null,"value":null}}"#
                ),
            ),
            (
                "forward",
                json!({"operation_id":id,"expect":null,"timeout_ms":null}),
                format!(
                    r#"{{"command":"forward","input_mode":"sequential","key":null,{plain},"target":null,"target_id":"TAB","text":null,"value":null}}"#
                ),
            ),
            (
                "reload",
                json!({"operation_id":id,"timeout_ms":1500}),
                format!(
                    r#"{{"command":"reload","input_mode":"sequential","key":null,{},"target":null,"target_id":"TAB","text":null,"value":null}}"#,
                    options("null", 1500)
                ),
            ),
        ];
        for (command, arguments, expected) in cases {
            assert_eq!(
                key(command, arguments),
                expected,
                "a retried `{command}` must hash to the record an older version stored"
            );
        }
    }
}

#[cfg(test)]
mod named_field_tests {
    use super::*;
    use crate::snapshot::FrameRef;

    fn node(role: &str, name: &str, editable: bool) -> Control {
        Control::sample(role, name, editable)
    }

    #[test]
    fn a_label_finds_the_input_and_ignores_buttons() {
        let nodes = [node("button", "Name", false), node("textbox", "Name", true)];
        assert_eq!(named_field(&nodes, "fill", "name").unwrap(), Some(1));
    }

    #[test]
    fn an_exact_name_beats_a_partial_one() {
        let nodes = [
            node("textbox", "Name", true),
            node("textbox", "Company name", true),
        ];
        assert_eq!(named_field(&nodes, "fill", "Name").unwrap(), Some(0));
        assert_eq!(named_field(&nodes, "fill", "Company").unwrap(), Some(1));
    }

    #[test]
    fn several_matches_are_an_error_instead_of_a_guess() {
        let nodes = [
            node("textbox", "First name", true),
            node("textbox", "Last name", true),
        ];
        let error = named_field(&nodes, "fill", "name").unwrap_err();
        assert!(error.to_string().contains("ambiguous_target"));
    }

    #[test]
    fn locked_fields_and_unknown_names_do_not_match() {
        let mut readonly = node("textbox", "Name", true);
        readonly.readonly = true;
        let mut disabled = node("textbox", "Name", true);
        disabled.disabled = true;
        assert_eq!(
            named_field(&[readonly, disabled], "fill", "Name").unwrap(),
            None
        );
        let nodes = [node("textbox", "Email", true)];
        assert_eq!(named_field(&nodes, "fill", "Name").unwrap(), None);
    }

    #[test]
    fn a_field_inside_an_iframe_keeps_its_frame() {
        let mut framed = node("textbox", "Card number", true);
        framed.frame = Some(FrameRef {
            id: "F1".into(),
            url: "https://pay.example/card".into(),
        });
        let nodes = [node("button", "Pay", false), framed];
        let position = named_field(&nodes, "fill", "card").unwrap().unwrap();
        let locator = Pinned::new(&nodes[position], 7).locator();
        assert_eq!(
            locator.frame_id.as_ref().map(eoka::FrameId::as_str),
            Some("F1")
        );
        assert!(matches!(locator.query, LocatorQuery::BackendNode { id } if id == 7));
    }

    #[test]
    fn select_only_matches_dropdowns() {
        let nodes = [
            node("textbox", "Country", true),
            node("combobox", "Country", false),
        ];
        assert_eq!(named_field(&nodes, "select", "Country").unwrap(), Some(1));
    }

    #[test]
    fn unresolved_controls_never_match_a_pinned_ref() {
        let nodes = [node("button", "Save", false), node("button", "Save", false)];
        let controls = script_controls(&nodes, &[None, Some(9)]);
        let pinned = Pinned::new(&nodes[1], 9);
        let replayable = replayable(&controls, &pinned, "@a:9");
        assert_eq!(
            script::describe(&replayable.locator),
            "role:button:Save [match 2]"
        );
    }
}

#[cfg(test)]
mod replayable_tests {
    use super::*;

    fn control(backend: i64, name: &str) -> script::Control {
        script::Control {
            frame: None,
            backend,
            role: "button".into(),
            name: name.into(),
        }
    }

    #[test]
    fn a_top_frame_ref_becomes_a_role_locator() {
        let pinned = Pinned {
            frame_id: None,
            backend_node_id: 7,
        };
        let replayable = replayable(&[control(7, "Save")], &pinned, "@a:7");
        assert!(replayable.unstable.is_none());
        assert_eq!(script::describe(&replayable.locator), "role:button:Save");
    }

    #[test]
    fn a_ref_inside_an_iframe_uses_the_controls_of_its_own_frame() {
        let in_frame = |frame: &str, backend: i64, name: &str| script::Control {
            frame: Some(frame.into()),
            ..control(backend, name)
        };
        let controls = [
            control(7, "Pay"),
            in_frame("F", 7, "Pay"),
            in_frame("G", 8, "Pay"),
        ];
        let pinned = Pinned {
            frame_id: Some("F".into()),
            backend_node_id: 7,
        };
        let replayable = replayable(&controls, &pinned, "@a:f1:7");
        assert!(replayable.unstable.is_none());
        assert_eq!(script::describe(&replayable.locator), "role:button:Pay");
        assert_eq!(
            replayable
                .locator
                .frame_id
                .as_ref()
                .map(eoka::FrameId::as_str),
            Some("F")
        );
    }
}

pub(crate) const LATE_OPTION_WAIT: Duration = Duration::from_secs(1);

fn missing_target_wait(
    options: ActionOptions,
    action: &AgentAction,
    explicit_timeout_ms: Option<u64>,
) -> ActionOptions {
    if matches!(action, AgentAction::Select { target, .. } if target.starts_with('@')) {
        return options.with_missing_target(LATE_OPTION_WAIT);
    }
    match explicit_timeout_ms {
        Some(timeout) => {
            let wait = options.missing_target_ms.max(timeout);
            options.with_missing_target(Duration::from_millis(wait))
        }
        None => options,
    }
}

#[cfg(test)]
mod changed_text_tests {
    use super::changed_text;

    #[test]
    fn only_the_new_words_are_reported() {
        assert_eq!(
            changed_text(
                "Cart Total $10 Checkout",
                "Cart Coupon applied Total $9 Checkout"
            ),
            Some("Coupon applied Total $9".into())
        );
    }

    #[test]
    fn unchanged_or_shrunk_text_reports_nothing() {
        assert_eq!(changed_text("a b c", "a b c"), None);
        assert_eq!(changed_text("a b c", "a c"), None);
    }

    #[test]
    fn long_changes_are_clipped() {
        let long = "word ".repeat(200);
        let changed = changed_text("", &long).unwrap();
        assert!(changed.ends_with('…'));
        assert_eq!(changed.chars().count(), 401);
    }
}
