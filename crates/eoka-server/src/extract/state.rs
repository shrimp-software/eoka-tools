use eoka_protocol::ExtractedGroup;
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize, Default)]
pub(super) struct PageState {
    #[serde(default)]
    groups: Vec<StateGroup>,
    #[serde(default)]
    entity: Option<StateEntity>,
    #[serde(default)]
    pub(super) truncated: bool,
}

#[derive(Deserialize, Clone)]
struct StateGroup {
    name: String,
    count: usize,
    columns: Vec<String>,
    shown: Vec<bool>,
    rows: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct StateEntity {
    fields: Map<String, Value>,
    shown: Vec<String>,
}

pub(super) struct Pair<T> {
    pub(super) shown: T,
    pub(super) full: T,
}

pub(super) struct Merged {
    pub(super) groups: Vec<Pair<ExtractedGroup>>,
    pub(super) entity: Option<Pair<Value>>,
}

fn linkish(column: &str) -> bool {
    let lower = column.to_lowercase();
    ["url", "href", "link", "permalink", "uri"]
        .iter()
        .any(|word| lower.ends_with(word))
}

impl StateGroup {
    fn keys(&self) -> Vec<Vec<String>> {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .zip(&self.columns)
                    .zip(&self.shown)
                    .filter(|((value, column), shown)| {
                        **shown && !linkish(column) && value.chars().count() >= 4
                    })
                    .map(|((value, _), _)| value.to_lowercase())
                    .collect()
            })
            .collect()
    }

    fn texts(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .zip(&self.shown)
                    .filter(|(_, shown)| **shown)
                    .map(|(value, _)| value.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
            .collect()
    }

    fn project(&self, kind: &str, selector: &str, full: bool) -> ExtractedGroup {
        let keep: Vec<usize> = (0..self.columns.len())
            .filter(|index| full || self.shown[*index])
            .collect();
        ExtractedGroup {
            kind: kind.to_owned(),
            name: self.name.clone(),
            selector: selector.to_owned(),
            frame: None,
            count: self.count,
            columns: keep
                .iter()
                .map(|index| self.columns[*index].clone())
                .collect(),
            rows: self
                .rows
                .iter()
                .map(|row| keep.iter().map(|index| row[*index].clone()).collect())
                .collect(),
        }
    }

    fn carry(&mut self, dom: &ExtractedGroup, matches: &[Option<usize>]) {
        for (column, name) in dom.columns.iter().enumerate() {
            if !linkish(name) {
                continue;
            }
            let mut values = vec![String::new(); self.rows.len()];
            for (row, target) in dom.rows.iter().zip(matches) {
                if let (Some(target), Some(value)) = (target, row.get(column)) {
                    if values[*target].is_empty() {
                        values[*target].clone_from(value);
                    }
                }
            }
            let known = (0..self.columns.len()).any(|existing| {
                values.iter().zip(&self.rows).all(|(value, row)| {
                    value.is_empty() || row.get(existing).is_some_and(|other| other == value)
                })
            });
            if known || values.iter().all(String::is_empty) {
                continue;
            }
            self.columns.push(name.clone());
            self.shown.push(true);
            for (row, value) in self.rows.iter_mut().zip(values) {
                row.push(value);
            }
        }
    }
}

fn matches(texts: &[String], target: &[Vec<String>]) -> Vec<Option<usize>> {
    texts
        .iter()
        .map(|text| {
            let mut best = None;
            let mut top = 0;
            for (index, keys) in target.iter().enumerate() {
                let hits = keys
                    .iter()
                    .filter(|key| text.contains(key.as_str()))
                    .count();
                if hits > top {
                    top = hits;
                    best = Some(index);
                }
            }
            best
        })
        .collect()
}

fn covered(matched: &[Option<usize>]) -> bool {
    let mut distinct: Vec<usize> = matched.iter().flatten().copied().collect();
    distinct.sort_unstable();
    distinct.dedup();
    !matched.is_empty() && distinct.len() * 5 >= matched.len() * 3
}

fn dom_texts(group: &ExtractedGroup) -> Vec<String> {
    group
        .rows
        .iter()
        .map(|row| row.join(" ").to_lowercase())
        .collect()
}

pub(super) fn merge(dom: Vec<ExtractedGroup>, state: PageState, scoped: bool) -> Merged {
    let mut kept: Vec<StateGroup> = Vec::new();
    for group in state.groups {
        if group.shown.len() != group.columns.len()
            || group
                .rows
                .iter()
                .any(|row| row.len() != group.columns.len())
        {
            continue;
        }
        let texts = group.texts();
        if !kept
            .iter()
            .any(|other| covered(&matches(&texts, &other.keys())))
        {
            kept.push(group);
        }
    }
    let mut placed: Vec<Option<(String, String)>> = vec![None; kept.len()];
    let mut rest = Vec::new();
    for group in dom {
        let texts = dom_texts(&group);
        let found = kept.iter().enumerate().find_map(|(index, state)| {
            let matched = matches(&texts, &state.keys());
            covered(&matched).then_some((index, matched))
        });
        match found {
            Some((index, matched)) => {
                kept[index].carry(&group, &matched);
                if placed[index].is_none() {
                    placed[index] = Some((group.selector.clone(), group.name.clone()));
                }
            }
            None => rest.push(group),
        }
    }
    let mut groups = Vec::new();
    for (mut group, place) in kept.into_iter().zip(placed) {
        let selector = match place {
            Some((selector, name)) => {
                if !name.is_empty() {
                    group.name = name;
                }
                selector
            }
            None if scoped => continue,
            None => String::new(),
        };
        groups.push(Pair {
            shown: group.project("state", &selector, false),
            full: group.project("state", &selector, true),
        });
    }
    groups.extend(rest.into_iter().map(|group| Pair {
        shown: group.clone(),
        full: group,
    }));
    let entity = state.entity.filter(|_| !scoped).map(|entity| {
        let shown = entity
            .fields
            .iter()
            .filter(|(key, _)| entity.shown.contains(key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        Pair {
            shown: Value::Object(shown),
            full: Value::Object(entity.fields),
        }
    });
    Merged { groups, entity }
}
