use std::collections::HashMap;

use super::agree::{agrees, cut_short, holds, words};
use eoka_protocol::ExtractedGroup;
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct PageState {
    groups: Vec<StateGroup>,
    entity: Option<StateEntity>,
    pub(super) truncated: bool,
}

#[derive(Deserialize)]
pub(super) struct Listed {
    #[serde(flatten)]
    pub(super) group: ExtractedGroup,
    #[serde(default)]
    pub(super) partial: bool,
    #[serde(default)]
    pub(super) constants: Vec<String>,
}

#[derive(Deserialize, Clone)]
struct StateGroup {
    name: String,
    count: usize,
    columns: Vec<String>,
    shown: Vec<bool>,
    rows: Vec<Vec<String>>,
    #[serde(default)]
    known: Vec<Vec<String>>,
    #[serde(default)]
    list: Option<usize>,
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
    pub(super) more: bool,
}

pub(super) fn linkish(column: &str) -> bool {
    let lower = column.to_lowercase();
    ["url", "href", "link", "permalink", "uri"]
        .iter()
        .any(|word| lower.ends_with(word))
}

impl StateGroup {
    fn names(&self) -> Vec<Vec<String>> {
        let candidates: Vec<usize> = (0..self.columns.len())
            .filter(|index| self.shown[*index] && !linkish(&self.columns[*index]))
            .collect();
        let telling: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|index| {
                let mut values: Vec<&str> =
                    self.rows.iter().map(|row| row[*index].as_str()).collect();
                values.sort_unstable();
                values.dedup();
                values.len() * 5 >= self.rows.len() * 4
            })
            .collect();
        let chosen = if telling.is_empty() {
            candidates
        } else {
            telling
        };
        self.rows
            .iter()
            .map(|row| {
                chosen
                    .iter()
                    .filter(|index| row[**index].chars().count() >= 4)
                    .map(|index| words(&row[*index]))
                    .filter(|name| !name.is_empty())
                    .collect()
            })
            .collect()
    }

    fn cells(&self) -> Vec<Vec<String>> {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .zip(&self.shown)
                    .filter(|(_, shown)| **shown)
                    .map(|(value, _)| value.clone())
                    .collect()
            })
            .collect()
    }

    fn records(&self, targets: &[usize]) -> Vec<(usize, Vec<&str>)> {
        targets
            .iter()
            .map(|target| {
                let rows = self.rows.get(*target).into_iter().flatten();
                let known = self.known.get(*target).into_iter().flatten();
                (*target + 1, rows.chain(known).map(String::as_str).collect())
            })
            .collect()
    }

    fn compare(&self, position: usize, list: &Listed) -> Option<Fit> {
        let names = self.names();
        let rows = &list.group.rows;
        let count = if list.partial {
            rows.len()
        } else {
            list.group.count
        };
        let from = |start: usize| -> Option<Vec<usize>> {
            let run: Vec<usize> = (start..start + rows.len()).collect();
            let fits = !rows.is_empty()
                && start + count <= self.count
                && rows
                    .iter()
                    .zip(&run)
                    .all(|(row, target)| names.get(*target).is_some_and(|names| named(row, names)));
            fits.then_some(run)
        };
        let leading = from(0);
        if let Some(run) = &leading {
            if agrees(list, &self.records(run)) {
                return Some(Fit::Same(run.iter().copied().map(Some).collect()));
            }
        }
        let matched = matches(rows, &names);
        let same = leading.is_some()
            || self.list == Some(position)
            || covered(&matched, matched.len())
            || covered(&matched, self.rows.len());
        if !same {
            return None;
        }
        let drawn_from = matched.first().copied().flatten().filter(|_| list.partial);
        if let Some(run) = drawn_from.and_then(from) {
            if agrees(list, &self.records(&run)) {
                return Some(Fit::Same(run.into_iter().map(Some).collect()));
            }
        }
        let targets: Option<Vec<usize>> = matched.iter().copied().collect();
        Some(match targets {
            Some(targets) if agrees(list, &self.records(&targets)) => Fit::Part(matched),
            _ => Fit::Differs {
                more: leading.is_some() && self.count > count,
            },
        })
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

enum Fit {
    Same(Vec<Option<usize>>),
    Part(Vec<Option<usize>>),
    Differs { more: bool },
}

fn named(row: &[String], names: &[String]) -> bool {
    row.iter().any(|cell| {
        let text = words(cell);
        names.iter().any(|name| {
            holds(&text, name) || (cut_short(cell) && !text.is_empty() && name.starts_with(&text))
        })
    })
}

fn matches(rows: &[Vec<String>], names: &[Vec<String>]) -> Vec<Option<usize>> {
    let mut exact: HashMap<&str, usize> = HashMap::new();
    for (index, names) in names.iter().enumerate() {
        for name in names {
            exact.entry(name).or_insert(index);
        }
    }
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|cell| words(cell)).collect();
            if let Some(index) = cells.iter().find_map(|cell| exact.get(cell.as_str())) {
                return Some(*index);
            }
            let text = cells.join(" ");
            let mut best = None;
            let mut longest = 0;
            for (index, names) in names.iter().enumerate() {
                let held = names
                    .iter()
                    .filter(|name| holds(&text, name))
                    .map(String::len)
                    .sum();
                if held > longest {
                    longest = held;
                    best = Some(index);
                }
            }
            best
        })
        .collect()
}

fn covered(matched: &[Option<usize>], wanted: usize) -> bool {
    let mut distinct: Vec<usize> = matched.iter().flatten().copied().collect();
    distinct.sort_unstable();
    distinct.dedup();
    wanted > 0 && distinct.len() * 5 >= wanted * 3
}

fn distinct(groups: Vec<StateGroup>) -> Vec<StateGroup> {
    let mut kept: Vec<StateGroup> = Vec::new();
    for group in groups {
        let width = group.columns.len();
        if group.shown.len() != width || group.rows.iter().any(|row| row.len() != width) {
            continue;
        }
        let cells = group.cells();
        if !kept
            .iter()
            .any(|other| covered(&matches(&cells, &other.names()), cells.len()))
        {
            kept.push(group);
        }
    }
    kept
}

#[derive(Default)]
struct Placement {
    home: Option<(String, String)>,
    listed: bool,
}

pub(super) fn merge(dom: Vec<Listed>, state: PageState, scoped: bool) -> Merged {
    let mut kept = distinct(state.groups);
    let mut placed: Vec<Placement> = kept.iter().map(|_| Placement::default()).collect();
    let mut lists: Vec<(Listed, Option<(usize, Fit)>)> = Vec::new();
    for (position, list) in dom.into_iter().enumerate() {
        let mut found: Option<(usize, Fit)> = None;
        for (index, group) in kept.iter().enumerate() {
            match group.compare(position, &list) {
                Some(fit @ Fit::Same(_)) => {
                    found = Some((index, fit));
                    break;
                }
                Some(fit) if found.is_none() => found = Some((index, fit)),
                _ => {}
            }
        }
        if let Some((index, fit)) = &found {
            let place = &mut placed[*index];
            place.listed = true;
            if matches!(fit, Fit::Same(_)) && place.home.is_none() {
                place.home = Some((list.group.selector.clone(), list.group.name.clone()));
            }
        }
        lists.push((list, found));
    }
    let mut rest = Vec::new();
    let mut more = false;
    for (list, found) in lists {
        match found {
            Some((index, Fit::Same(matched) | Fit::Part(matched)))
                if placed[index].home.is_some() =>
            {
                kept[index].carry(&list.group, &matched);
            }
            Some((_, Fit::Differs { more: hidden })) => {
                more |= hidden;
                rest.push(list.group);
            }
            _ => rest.push(list.group),
        }
    }
    let mut groups = Vec::new();
    for (mut group, place) in kept.into_iter().zip(placed) {
        let selector = match place.home {
            Some((selector, name)) => {
                if !name.is_empty() {
                    group.name = name;
                }
                selector
            }
            None if scoped || place.listed => continue,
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
    Merged {
        groups,
        entity,
        more,
    }
}
