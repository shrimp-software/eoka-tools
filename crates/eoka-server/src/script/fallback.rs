use eoka::{LocatorQuery, LocatorSpec, Page};
use serde_json::{json, Value};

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
            found.push(LocatorQuery::Label {
                text,
                matching: eoka::TextMatch::Contains,
            });
        } else if TEXT_ROLES.contains(&role) {
            found.push(LocatorQuery::Text {
                text,
                matching: eoka::TextMatch::Contains,
            });
        }
    }
    found
}

fn backend(element: &LocatorSpec) -> Option<i64> {
    match element.query {
        LocatorQuery::BackendNode { id } => Some(id.into()),
        _ => None,
    }
}

async fn described(
    page: &Page,
    element: &LocatorSpec,
) -> Option<(String, Vec<(String, String)>, String)> {
    if let Some(id) = backend(element) {
        let node: Value = page
            .session()
            .send("DOM.describeNode", &json!({ "backendNodeId": id }))
            .await
            .ok()?;
        let html: Value = page
            .session()
            .send("DOM.getOuterHTML", &json!({ "backendNodeId": id }))
            .await
            .ok()?;
        let flat: Vec<String> = node["node"]["attributes"]
            .as_array()?
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        let attributes = flat
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[name, value]| (name.clone(), value.clone()))
            .collect();
        return Some((
            node["node"]["localName"].as_str()?.to_owned(),
            attributes,
            html["outerHTML"].as_str()?.to_owned(),
        ));
    }
    let elements = page.locator(element.clone()).all().await.ok()?;
    let [element] = elements.as_slice() else {
        return None;
    };
    let mut attributes = Vec::new();
    for name in TEST_IDS
        .iter()
        .chain(&["id", "name", "href", "placeholder"])
    {
        if let Ok(Some(value)) = element.get_attribute(name).await {
            attributes.push(((*name).to_owned(), value));
        }
    }
    Some((
        element.tag_name().await.ok()?,
        attributes,
        element.outer_html().await.ok()?,
    ))
}

pub async fn collect(
    page: &Page,
    element: &LocatorSpec,
    primary: &LocatorSpec,
    role: Option<(&str, &str)>,
) -> Vec<LocatorSpec> {
    let Some((tag, attributes, html)) = described(page, element).await else {
        return Vec::new();
    };
    let attribute = |name: &str| {
        attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    let mut kept = Vec::new();
    for query in candidates(&tag, attribute, role) {
        if kept.len() == MAX_FALLBACKS {
            break;
        }
        let mut spec = LocatorSpec::new(query);
        spec.frame_id.clone_from(&element.frame_id);
        if spec.query == primary.query || kept.contains(&spec) {
            continue;
        }
        let Ok(matches) = page.locator(spec.clone()).all().await else {
            continue;
        };
        if let [only] = matches.as_slice() {
            if only.outer_html().await.ok().as_ref() == Some(&html) {
                kept.push(spec);
            }
        }
    }
    kept
}
