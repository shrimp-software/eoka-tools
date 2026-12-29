use std::collections::HashSet;
use std::time::Duration;

use eoka::{LocatorQuery, LocatorSpec, Page};
use tokio::time::Instant;

use crate::controls::{self, Control, Controls, RowText};

const POLL: Duration = Duration::from_millis(100);
const ROWS_NAMED: usize = 5;
const ROW_SHOWN: usize = 120;

#[derive(Debug, PartialEq)]
pub enum Place {
    In {
        row: Vec<String>,
        index: Option<usize>,
    },
    Alike(usize),
    Nowhere,
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn role_and_name(query: &LocatorQuery) -> Option<(&str, &str)> {
    match query {
        LocatorQuery::Role { role, name, .. } => {
            Some((role.as_str(), name.as_deref().unwrap_or_default()))
        }
        _ => None,
    }
}

fn alike(nodes: &[Control], frame: Option<&str>, role: &str, name: &str) -> Vec<usize> {
    let needle = squash(name).to_lowercase();
    nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| {
            node.role == role
                && node.frame.as_ref().map(|frame| frame.id.as_str()) == frame
                && if needle.is_empty() {
                    node.name.trim().is_empty()
                } else {
                    squash(&node.name).to_lowercase().contains(&needle)
                }
        })
        .map(|(position, _)| position)
        .collect()
}

fn holding(rows: &[RowText], wanted: &[String]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| wanted.iter().all(|line| row.lines.contains(line)))
        .map(|(slot, _)| slot)
        .collect()
}

fn rows_among(rows: &[RowText], slots: &[usize]) -> usize {
    slots
        .iter()
        .map(|&slot| rows[slot].row)
        .collect::<HashSet<_>>()
        .len()
}

fn ends_in_a_number(name: &str) -> bool {
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    digit(name.chars().next()) || digit(name.chars().last())
}

fn choose(rows: &[RowText], slot: usize, name: &str, typed: &[String]) -> Place {
    let Some(mine) = rows.get(slot).filter(|row| !row.lines.is_empty()) else {
        return Place::Nowhere;
    };
    let lowered = name.to_lowercase();
    let within_name = |line: &&String| lowered.contains(&line.to_lowercase());
    let named: Vec<String> = mine.lines.iter().filter(within_name).cloned().collect();
    let entered: Vec<String> = mine
        .lines
        .iter()
        .filter(|line| typed.contains(line))
        .cloned()
        .collect();
    let beside: Vec<String> = mine
        .lines
        .iter()
        .filter(|line| **line != name)
        .cloned()
        .collect();
    let only = rows.len() == 1;
    let telling = ends_in_a_number(name) || rows.iter().any(|row| row.row != mine.row);
    let named = if telling { named } else { Vec::new() };
    let choices = if only {
        vec![named]
    } else {
        vec![named, entered, beside]
    };
    for wanted in choices.into_iter().filter(|wanted| !wanted.is_empty()) {
        let held = holding(rows, &wanted);
        if rows_among(rows, &held) != 1 {
            continue;
        }
        let index = held.iter().position(|held| *held == slot).unwrap_or(0);
        if held.len() > 1 && name.is_empty() {
            return Place::Nowhere;
        }
        return Place::In {
            row: wanted,
            index: (held.len() > 1).then_some(index),
        };
    }
    if mine.has_more && !only {
        Place::Alike(rows.len())
    } else {
        Place::Nowhere
    }
}

pub async fn place(capture: &Controls, position: usize, typed: &[String]) -> Place {
    let Some(node) = capture.nodes.get(position) else {
        return Place::Nowhere;
    };
    let name = squash(&node.name);
    let frame = node.frame.as_ref().map(|frame| frame.id.as_str());
    let peers = alike(&capture.nodes, frame, &node.role, &name);
    if peers.len() < 2 && !ends_in_a_number(&name) {
        return Place::Nowhere;
    }
    let Some(slot) = peers.iter().position(|peer| *peer == position) else {
        return Place::Nowhere;
    };
    match capture.row_texts(&peers).await {
        Ok(rows) => choose(&rows, slot, &name, typed),
        Err(_) => Place::Nowhere,
    }
}

pub fn describe(row: &[String]) -> String {
    row.iter()
        .map(|line| format!("{line:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn unmatched(target: &LocatorSpec, wanted: &[String], rows: &[RowText], held: usize) -> String {
    let control = crate::script::describe(target);
    if held > 1 {
        return format!(
            "{held} rows with {control} say {}, so the step cannot tell which one was meant",
            describe(wanted)
        );
    }
    let mut seen = HashSet::new();
    let now: Vec<String> = rows
        .iter()
        .filter(|row| !row.lines.is_empty() && seen.insert(row.row))
        .take(ROWS_NAMED)
        .map(|row| describe(&row.lines).chars().take(ROW_SHOWN).collect())
        .collect();
    format!(
        "the page changed since recording: no row with {control} says {}; {}",
        describe(wanted),
        if now.is_empty() {
            "no such row is on the page now".to_owned()
        } else {
            format!("rows on the page now: {}", now.join(" | "))
        }
    )
}

async fn look(page: &Page, target: &LocatorSpec, wanted: &[String]) -> Result<LocatorSpec, String> {
    let (role, name) = role_and_name(&target.query)
        .filter(|_| target.within.is_none())
        .ok_or("row needs a role: target")?;
    let failed = |error: anyhow::Error| format!("the page could not be read: {error:#}");
    let capture = controls::capture(page).await.map_err(failed)?;
    let frame = target.frame_id.as_ref().map(eoka::FrameId::as_str);
    let peers = alike(&capture.nodes, frame, role, name);
    let rows = capture.row_texts(&peers).await.map_err(failed)?;
    let held = holding(&rows, wanted);
    let distinct = rows_among(&rows, &held);
    let slot = match (distinct, target.index) {
        (1, Some(index)) => held.get(index),
        (1, None) if held.len() == 1 => held.first(),
        _ => None,
    };
    let position = slot
        .map(|&slot| peers[slot])
        .ok_or_else(|| unmatched(target, wanted, &rows, distinct))?;
    let backend = capture.backend_ids(&[position]).await.map_err(failed)?[0];
    let found = LocatorSpec::new(LocatorQuery::BackendNode { id: backend.into() });
    Ok(match frame {
        Some(frame) => found.in_frame(frame),
        None => found,
    })
}

pub async fn find(
    page: &Page,
    target: &LocatorSpec,
    row: &[String],
    wait: Duration,
) -> Result<LocatorSpec, String> {
    let deadline = Instant::now() + wait;
    loop {
        match look(page, target, row).await {
            Err(_) if Instant::now() + POLL < deadline => tokio::time::sleep(POLL).await,
            looked => return looked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(lines: &[&[&str]]) -> Vec<RowText> {
        lines
            .iter()
            .enumerate()
            .map(|(row, lines)| RowText {
                row,
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
                has_more: true,
            })
            .collect()
    }

    fn chosen(place: Place) -> Vec<String> {
        match place {
            Place::In { row, .. } => row,
            other => panic!("no row: {other:?}"),
        }
    }

    #[test]
    fn a_repeated_control_is_found_by_everything_its_row_says() {
        let table = rows(&[
            &["Lamps", "Lamp 3", "$40", "Actions"],
            &["Chairs", "Chair 2", "$40", "Actions"],
        ]);
        let row = chosen(choose(&table, 0, "Actions", &[]));
        assert_eq!(row, ["Lamps", "Lamp 3", "$40"]);
        assert_eq!(holding(&table, &row), [0]);
        let without_it = rows(&[&["Lamps", "Lamp 30", "$40", "Actions"]]);
        assert!(holding(&without_it, &row).is_empty());
    }

    #[test]
    fn text_the_script_typed_or_the_control_names_is_enough() {
        let table = rows(&[
            &["Lamp 3", "2 min ago", "Open"],
            &["Lamp 30", "3 min ago", "Open"],
        ]);
        assert_eq!(
            chosen(choose(&table, 0, "Open", &["Lamp 3".into()])),
            ["Lamp 3"]
        );
        assert_eq!(chosen(choose(&table, 0, "Delete Lamp 3", &[])), ["Lamp 3"]);
        assert_eq!(
            chosen(choose(&table[..1], 0, "Delete Lamp 3", &[])),
            ["Lamp 3"]
        );
        assert_eq!(
            choose(&table[..1], 0, "Total 7", &[]),
            Place::Nowhere,
            "a lone control is not tied to a row its name does not mention"
        );
    }

    #[test]
    fn rows_that_read_the_same_are_not_told_apart() {
        let table = rows(&[&["Untitled", "Open"], &["Untitled", "Open"]]);
        assert_eq!(choose(&table, 1, "Open", &[]), Place::Alike(2));
        let mut single = rows(&[&["Pen", "Edit", "Edit"]]);
        single.push(single[0].clone());
        assert_eq!(
            choose(&single, 1, "Edit", &[]),
            Place::In {
                row: vec!["Pen".into()],
                index: Some(1)
            }
        );
        assert_eq!(choose(&single, 1, "", &[]), Place::Nowhere);
    }
}
