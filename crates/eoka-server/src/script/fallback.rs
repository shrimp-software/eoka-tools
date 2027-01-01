use eoka::{
    cdp::Session, BackendNodeId, FrameId, FrameSession, LocatorQuery, LocatorSpec, Page, TextMatch,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::page_context::WORLD;

const SEARCH: &str = include_str!("../js/spare_locators.js");
const MAX_FALLBACKS: usize = 3;
const TEST_IDS: &[&str] = &["data-testid", "data-test", "data-qa", "data-cy"];
const NAMED_TAGS: &[&str] = &["input", "select", "textarea", "button"];
const TEXT_ROLES: &[&str] = &["button", "link", "tab", "menuitem", "option"];
const LABELLED_ROLES: &[&str] = &[
    "textbox",
    "searchbox",
    "combobox",
    "listbox",
    "checkbox",
    "radio",
    "switch",
    "spinbutton",
    "slider",
];

fn stable(value: &str) -> bool {
    let mut digits = 0;
    let mut longest = 0;
    for c in value.chars() {
        digits = if c.is_ascii_digit() { digits + 1 } else { 0 };
        longest = longest.max(digits);
    }
    !value.is_empty()
        && value.len() <= 40
        && longest < 3
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn linkable(href: &str) -> bool {
    !href.trim().is_empty()
        && href.len() <= 200
        && !href.contains('?')
        && !href.to_ascii_lowercase().starts_with("javascript:")
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn css(selector: String) -> LocatorQuery {
    LocatorQuery::Css { selector }
}

pub fn candidates(
    tag: &str,
    attribute: impl Fn(&str) -> Option<String>,
    role: Option<(&str, &str)>,
    matching: TextMatch,
) -> Vec<LocatorQuery> {
    let mut found = Vec::new();
    for name in TEST_IDS {
        if let Some(value) = attribute(name).filter(|value| !value.trim().is_empty()) {
            found.push(css(format!("[{name}={}]", quoted(&value))));
        }
    }
    if let Some(id) = attribute("id").filter(|id| stable(id)) {
        found.push(css(format!("#{id}")));
    }
    if NAMED_TAGS.contains(&tag) {
        if let Some(name) = attribute("name").filter(|name| stable(name)) {
            found.push(css(format!("{tag}[name={}]", quoted(&name))));
        }
    }
    if tag == "a" {
        if let Some(href) = attribute("href").filter(|href| linkable(href)) {
            found.push(css(format!("a[href={}]", quoted(&href))));
        }
    }
    if let Some(text) = attribute("placeholder").filter(|text| !text.trim().is_empty()) {
        found.push(LocatorQuery::Placeholder { text });
    }
    if let Some((role, name)) = role.filter(|(_, name)| !name.trim().is_empty()) {
        let text = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if LABELLED_ROLES.contains(&role) {
            found.push(LocatorQuery::Label { text, matching });
        } else if TEXT_ROLES.contains(&role) {
            found.push(LocatorQuery::Text { text, matching });
        }
    }
    found
}

#[derive(Deserialize)]
struct Described {
    tag: String,
    attributes: Vec<(String, String)>,
    html: String,
}

impl Described {
    fn attribute(&self, name: &str) -> Option<String> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Search {
    Missed,
    Rejected,
    Confirmed,
    Described { element: Described },
}

struct World<'a> {
    session: &'a Session,
    context: Value,
}

impl<'a> World<'a> {
    async fn open(page: &'a Page, frame: Option<&FrameId>) -> Option<Self> {
        let session = page.session();
        let frame = frame.map_or(page.target_id().as_str(), FrameId::as_str);
        let world: Value = session
            .send(
                "Page.createIsolatedWorld",
                &json!({ "frameId": frame, "worldName": WORLD }),
            )
            .await
            .ok()?;
        Some(Self {
            session,
            context: world["executionContextId"].clone(),
        })
    }

    async fn search(&self, queries: &[&LocatorQuery], html: Option<&str>) -> Option<Vec<Search>> {
        let mut reply: Value = self
            .session
            .send(
                "Runtime.callFunctionOn",
                &json!({
                    "functionDeclaration": SEARCH,
                    "executionContextId": self.context,
                    "arguments": [{ "value": queries }, { "value": html }],
                    "returnByValue": true,
                }),
            )
            .await
            .ok()?;
        serde_json::from_value(reply["result"]["value"].take()).ok()
    }
}

struct Node {
    frame: Option<FrameSession>,
    id: BackendNodeId,
}

impl Node {
    async fn only_match(page: &Page, spec: &LocatorSpec) -> Option<Self> {
        let matches = page.locator(spec.clone()).all().await.ok()?;
        let [only] = matches.as_slice() else {
            return None;
        };
        let pinned = only.locator("*").specification().within?;
        let LocatorQuery::BackendNode { id } = pinned.query else {
            return None;
        };
        let frame = match pinned.frame_id {
            Some(wanted) => Some(
                page.frames()
                    .await
                    .ok()?
                    .into_iter()
                    .find(|frame| frame.info.id == wanted)?,
            ),
            None => None,
        };
        Some(Self { frame, id })
    }

    async fn read(&self, page: &Page, method: &str) -> Option<Value> {
        self.frame
            .as_ref()
            .map_or(page.session(), FrameSession::session)
            .send(method, &json!({ "backendNodeId": self.id }))
            .await
            .ok()
    }

    async fn html(&self, page: &Page) -> Option<String> {
        let reply = self.read(page, "DOM.getOuterHTML").await?;
        reply["outerHTML"].as_str().map(str::to_owned)
    }

    async fn describe(&self, page: &Page) -> Option<Described> {
        let (described, html) = tokio::join!(self.read(page, "DOM.describeNode"), self.html(page));
        let node = &described?["node"];
        let flat: Vec<String> = node["attributes"]
            .as_array()?
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        Some(Described {
            tag: node["localName"].as_str()?.to_owned(),
            attributes: flat
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[name, value]| (name.clone(), value.clone()))
                .collect(),
            html: html?,
        })
    }
}

fn in_page(element: &LocatorSpec) -> bool {
    let searchable = matches!(
        element.query,
        LocatorQuery::Css { .. } | LocatorQuery::Placeholder { .. }
    );
    searchable && element.within.is_none()
}

async fn on_page(page: &Page, element: &LocatorSpec) -> Option<Described> {
    if let LocatorQuery::BackendNode { id } = element.query {
        return Node { frame: None, id }.describe(page).await;
    }
    Node::only_match(page, element).await?.describe(page).await
}

async fn described(page: &Page, world: &World<'_>, element: &LocatorSpec) -> Option<Described> {
    match world.search(&[&element.query], None).await?.pop()? {
        Search::Described { element } => Some(element),
        Search::Missed => on_page(page, element).await,
        Search::Rejected | Search::Confirmed => None,
    }
}

pub async fn exact(page: &Page, element: &LocatorSpec, named: &LocatorSpec) -> Option<LocatorSpec> {
    let (LocatorQuery::BackendNode { id }, LocatorQuery::Role { role, name, .. }) =
        (&element.query, &named.query)
    else {
        return None;
    };
    let mut exact = LocatorSpec::new(LocatorQuery::Role {
        role: role.clone(),
        name: Some(name.clone()?),
        matching: TextMatch::Exact,
    });
    exact.frame_id.clone_from(&named.frame_id);
    let found = Node::only_match(page, &exact).await?;
    (found.id == *id).then_some(exact)
}

pub struct Known<'a> {
    world: World<'a>,
    described: Described,
    frame: Option<FrameId>,
}

pub async fn known<'a>(page: &'a Page, element: &LocatorSpec) -> Option<Known<'a>> {
    let world = World::open(page, element.frame_id.as_ref());
    let (world, described) = if in_page(element) {
        let world = world.await?;
        let described = described(page, &world, element).await?;
        (world, described)
    } else {
        tokio::try_join!(async { world.await.ok_or(()) }, async {
            on_page(page, element).await.ok_or(())
        },)
        .ok()?
    };
    Some(Known {
        world,
        described,
        frame: element.frame_id.clone(),
    })
}

pub async fn collect(
    page: &Page,
    known: &Known<'_>,
    primary: &LocatorSpec,
    role: Option<(&str, &str)>,
) -> Vec<LocatorSpec> {
    spares(page, known, primary, role).await.unwrap_or_default()
}

async fn spares(
    page: &Page,
    Known {
        world,
        described,
        frame,
    }: &Known<'_>,
    primary: &LocatorSpec,
    role: Option<(&str, &str)>,
) -> Option<Vec<LocatorSpec>> {
    let mut wanted: Vec<LocatorSpec> = Vec::new();
    let matching = match &primary.query {
        LocatorQuery::Role { matching, .. } => *matching,
        _ => TextMatch::Contains,
    };
    let attribute = |name: &str| described.attribute(name);
    for query in candidates(&described.tag, attribute, role, matching) {
        let mut spec = LocatorSpec::new(query);
        spec.frame_id.clone_from(frame);
        if spec.query != primary.query && !wanted.contains(&spec) {
            wanted.push(spec);
        }
    }
    if wanted.is_empty() {
        return None;
    }
    let queries: Vec<&LocatorQuery> = wanted.iter().map(|spec| &spec.query).collect();
    let searches = world.search(&queries, Some(&described.html)).await?;
    let mut kept = Vec::new();
    for (spec, search) in wanted.into_iter().zip(searches) {
        if kept.len() == MAX_FALLBACKS {
            break;
        }
        let confirmed = match search {
            Search::Confirmed => true,
            Search::Rejected | Search::Described { .. } => false,
            Search::Missed => match Node::only_match(page, &spec).await {
                Some(node) => node.html(page).await.as_ref() == Some(&described.html),
                None => false,
            },
        };
        if confirmed {
            kept.push(spec);
        }
    }
    Some(kept)
}
