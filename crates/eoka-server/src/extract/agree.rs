use super::state::{linkish, Listed};

const TIME_WORDS: &[&str] = &[
    "ago",
    "am",
    "april",
    "apr",
    "august",
    "aug",
    "d",
    "day",
    "days",
    "december",
    "dec",
    "february",
    "feb",
    "h",
    "hour",
    "hours",
    "hr",
    "hrs",
    "january",
    "jan",
    "july",
    "jul",
    "june",
    "jun",
    "march",
    "mar",
    "may",
    "min",
    "mins",
    "minute",
    "minutes",
    "mo",
    "month",
    "months",
    "november",
    "nov",
    "now",
    "october",
    "oct",
    "pm",
    "sec",
    "second",
    "seconds",
    "september",
    "sep",
    "sept",
    "today",
    "tomorrow",
    "w",
    "week",
    "weeks",
    "y",
    "year",
    "years",
    "yesterday",
];
const SHORT_CELL: usize = 40;

pub(super) fn words(text: &str) -> String {
    text.to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn holds(text: &str, part: &str) -> bool {
    !part.is_empty() && format!(" {text} ").contains(&format!(" {part} "))
}

pub(super) fn cut_short(cell: &str) -> bool {
    cell.ends_with('…') || cell.ends_with("...")
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

struct Number {
    value: f64,
    decimals: i32,
    rounded: bool,
}

fn whole(part: &str) -> Option<Number> {
    part.parse().ok().map(|value| Number {
        value,
        decimals: 0,
        rounded: false,
    })
}

fn read_number(run: &str) -> Vec<Number> {
    let parts: Vec<&str> = run.split([',', '.']).collect();
    let marks: Vec<char> = run
        .chars()
        .filter(|character| !character.is_ascii_digit())
        .collect();
    let Some((last, before)) = parts.split_last() else {
        return Vec::new();
    };
    let Some(mark) = marks.last() else {
        return whole(run).into_iter().collect();
    };
    let repeated = marks.iter().filter(|other| *other == mark).count() > 1;
    let grouped = (repeated || *mark == ',') && parts.iter().skip(1).all(|part| part.len() == 3);
    if grouped {
        return whole(&parts.concat()).into_iter().collect();
    }
    if repeated {
        return parts.iter().filter_map(|part| whole(part)).collect();
    }
    format!("{}.{last}", before.concat())
        .parse()
        .ok()
        .map(|value| Number {
            value,
            decimals: i32::try_from(last.len()).unwrap_or(i32::MAX),
            rounded: false,
        })
        .into_iter()
        .collect()
}

fn numbers(text: &str) -> Vec<Number> {
    let mut found = Vec::new();
    let mut run = String::new();
    let mut characters = text.chars().chain([' ']).peekable();
    while let Some(character) = characters.next() {
        let inside = character.is_ascii_digit()
            || (matches!(character, '.' | ',')
                && !run.is_empty()
                && characters.peek().is_some_and(char::is_ascii_digit));
        if inside {
            run.push(character);
            continue;
        }
        if run.is_empty() {
            continue;
        }
        let mut read = read_number(&run);
        run.clear();
        let suffixed = matches!(character.to_ascii_lowercase(), 'k' | 'm' | 'b')
            && !characters.peek().is_some_and(|next| next.is_alphanumeric());
        if let Some(last) = read.last_mut() {
            last.rounded = suffixed;
        }
        found.append(&mut read);
    }
    found
}

fn tells_time(cell: &str) -> bool {
    let clock = cell
        .split(':')
        .collect::<Vec<_>>()
        .windows(2)
        .any(|pair| match pair {
            [before, after] => {
                before.ends_with(|character: char| character.is_ascii_digit())
                    && after.starts_with(|character: char| character.is_ascii_digit())
            }
            _ => false,
        });
    clock
        || cell
            .to_lowercase()
            .split(|character: char| !character.is_alphabetic())
            .any(|word| TIME_WORDS.contains(&word))
}

struct Known {
    words: Vec<String>,
    digits: Vec<String>,
    numbers: Vec<f64>,
}

impl Known {
    fn of(values: &[&str]) -> Self {
        Self {
            words: values.iter().map(|value| words(value)).collect(),
            digits: values.iter().map(|value| digits(value)).collect(),
            numbers: values
                .iter()
                .flat_map(|value| numbers(value))
                .map(|number| number.value)
                .collect(),
        }
    }

    fn explains_numbers(&self, cell: &str, position: usize) -> bool {
        if cell.chars().count() > SHORT_CELL || tells_time(cell) {
            return true;
        }
        let shown = digits(cell);
        if shown.len() >= 4 && self.digits.iter().any(|value| value.contains(&shown)) {
            return true;
        }
        let percent = cell.contains('%');
        numbers(cell).iter().all(|number| {
            let near = 0.5 * 10_f64.powi(-number.decimals) + 1e-9;
            let same = |value: f64, within: f64| (value - number.value).abs() <= within;
            number.rounded
                || whole(&position.to_string()).is_some_and(|rank| same(rank.value, 1e-9))
                || self.numbers.iter().any(|value| {
                    same(*value, near)
                        || same(value / 100.0, 1e-9)
                        || (percent && same(value * 100.0, near))
                })
        })
    }

    fn explains_words(&self, cell: &str) -> bool {
        let shown = words(cell);
        self.words.iter().any(|value| {
            holds(value, &shown)
                || (value.chars().any(char::is_alphabetic) && holds(&shown, value))
                || (cut_short(cell) && value.starts_with(&shown))
        })
    }
}

fn column_agrees<'a>(cells: impl Iterator<Item = &'a str>, records: &[(usize, Known)]) -> bool {
    let mut explained = 0;
    let mut foreign = 0;
    for (cell, (position, known)) in cells.zip(records) {
        if !known.explains_numbers(cell, *position) {
            return false;
        }
        if !cell.chars().any(char::is_alphabetic) {
            continue;
        }
        if known.explains_words(cell) {
            explained += 1;
        } else {
            foreign += 1;
        }
    }
    foreign == 0 || explained * 5 < explained + foreign
}

pub(super) fn agrees(list: &Listed, records: &[(usize, Vec<&str>)]) -> bool {
    let known: Vec<(usize, Known)> = records
        .iter()
        .map(|(position, values)| (*position, Known::of(values)))
        .collect();
    let shown = list
        .group
        .columns
        .iter()
        .enumerate()
        .filter(|(_, name)| !linkish(name))
        .all(|(column, _)| {
            let cells = list
                .group
                .rows
                .iter()
                .map(|row| row.get(column).map_or("", String::as_str));
            column_agrees(cells, &known)
        });
    shown
        && list
            .constants
            .iter()
            .all(|value| column_agrees(std::iter::repeat_n(value.as_str(), known.len()), &known))
}
