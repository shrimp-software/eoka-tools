use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{DetailCode, ExtractedGroup, PageExtract};
use serde_json::{Map, Number, Value};

const SYNONYMS: &[&[&str]] = &[
    &[
        "title",
        "name",
        "headline",
        "heading",
        "titleline",
        "label",
        "product",
    ],
    &["price", "cost", "amount", "fee", "pricecolor"],
    &[
        "author", "by", "user", "hnuser", "byline", "creator", "username", "poster",
    ],
    &[
        "date",
        "time",
        "age",
        "published",
        "datetime",
        "posted",
        "updated",
        "created",
    ],
    &["rating", "stars", "starrating", "review"],
    &["points", "score", "votes", "upvotes", "karma"],
    &["comments", "replies", "comment"],
    &["image", "img", "thumbnail", "photo", "picture"],
    &[
        "description",
        "summary",
        "snippet",
        "excerpt",
        "text",
        "body",
        "content",
        "blurb",
    ],
    &["rank", "position", "index", "number", "no"],
    &["site", "domain", "source", "host", "sitestr", "comhead"],
    &["stock", "availability", "instock", "available"],
    &["category", "tag", "tags", "genre", "section"],
    &["location", "place", "city", "address"],
    &[
        "company",
        "employer",
        "organization",
        "brand",
        "manufacturer",
    ],
];

const URL_WORDS: &[&str] = &["url", "link", "href", "website", "uri", "permalink"];

fn tokens(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut previous_lower = false;
    for character in text.chars() {
        if character.is_alphanumeric() {
            if character.is_uppercase() && previous_lower && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            previous_lower = character.is_lowercase() || character.is_numeric();
            word.extend(character.to_lowercase());
        } else {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            previous_lower = false;
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

fn canonical(word: &str) -> &str {
    SYNONYMS
        .iter()
        .find(|group| group.contains(&word))
        .map_or(word, |group| group[0])
}

struct Name {
    words: Vec<String>,
    url: bool,
}

impl Name {
    fn of(text: &str) -> Self {
        let all = tokens(text);
        let url = all.iter().any(|word| URL_WORDS.contains(&word.as_str()));
        let words = all
            .into_iter()
            .filter(|word| !URL_WORDS.contains(&word.as_str()))
            .collect();
        Self { words, url }
    }

    fn joined(&self) -> String {
        self.words.concat()
    }
}

fn wants_url(name: &str, schema: &Value) -> bool {
    Name::of(name).url || schema["format"] == "uri" || schema["format"] == "url"
}

fn similarity(property: &str, schema: &Value, column: &str) -> u32 {
    let wanted = Name::of(property);
    let url = wants_url(property, schema);
    let candidate = Name::of(column);
    if url != candidate.url {
        return 0;
    }
    if wanted.words.is_empty() {
        let main = candidate.words.is_empty()
            || candidate
                .words
                .iter()
                .any(|word| canonical(word) == "title" || word == "a");
        return if main { 6 } else { 1 };
    }
    if wanted.joined() == candidate.joined() {
        return 12;
    }
    let mut score = 0;
    for word in &wanted.words {
        if candidate.words.contains(word) {
            score += 4;
        } else if candidate
            .words
            .iter()
            .any(|other| canonical(other) == canonical(word))
        {
            score += 3;
        }
    }
    let named = candidate
        .words
        .iter()
        .any(|word| canonical(word) == "title" && !wanted.words.contains(word));
    if score > 0 && named {
        score += 1;
    }
    if score == 0 {
        let (left, right) = (wanted.joined(), candidate.joined());
        if left.len() >= 3 && right.len() >= 3 && (left.contains(&right) || right.contains(&left)) {
            score = 2;
        }
    }
    score
}

fn best<'a>(property: &str, schema: &Value, names: impl Iterator<Item = &'a str>) -> Option<usize> {
    let mut found = None;
    let mut top = 0;
    for (index, name) in names.enumerate() {
        let score = similarity(property, schema, name);
        if score > top {
            top = score;
            found = Some(index);
        }
    }
    found
}

fn primary_type(schema: &Value) -> &str {
    match &schema["type"] {
        Value::String(kind) => kind,
        Value::Array(kinds) => kinds
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null")
            .unwrap_or("string"),
        _ if schema.get("properties").is_some() => "object",
        _ => "string",
    }
}

const CURRENCY_SIGNS: &str = "$€£¥₽₴₸₹₩₺₪฿₫";
const CURRENCY_WORDS: &[&str] = &[
    "chf", "czk", "dkk", "eur", "ft", "huf", "kr", "kč", "nok", "pln", "rub", "sek", "uah", "usd",
    "zł", "грн", "руб",
];

fn first_word(text: &str) -> String {
    text.trim_start()
        .chars()
        .take_while(|character| character.is_alphabetic())
        .collect::<String>()
        .to_lowercase()
}

fn starts_with_currency(text: &str) -> bool {
    text.trim_start()
        .starts_with(|sign| CURRENCY_SIGNS.contains(sign))
        || CURRENCY_WORDS.contains(&first_word(text).as_str())
}

fn groups_thousands(before: &str, after: &[char]) -> bool {
    let digits = before
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .count();
    let spaced = before.contains(' ');
    !before.contains([',', '.'])
        && (digits == 3 || (digits < 3 && !spaced))
        && after.len() >= 3
        && after.iter().take(3).all(char::is_ascii_digit)
        && !after.get(3).is_some_and(char::is_ascii_digit)
}

fn plain_digits(run: &str, euro: bool) -> String {
    let run = run.replace([' ', '\'', '’'], "");
    let Some(mark) = run
        .chars()
        .rev()
        .find(|character| ",.".contains(*character))
    else {
        return run;
    };
    let other = if mark == ',' { '.' } else { ',' };
    let mixed = run.contains(other);
    let parts: Vec<String> = run
        .split(mark)
        .map(|part| part.replace(other, ""))
        .collect();
    let thousands = parts.iter().skip(1).all(|part| part.len() == 3);
    match parts.as_slice() {
        [whole, rest] => {
            let grouped = !mixed && thousands && whole != "0" && (mark == ',' || euro);
            format!("{whole}{}{rest}", if grouped { "" } else { "." })
        }
        [whole, rest, ..] if mark == '.' && !thousands => format!("{whole}.{rest}"),
        _ => parts.concat(),
    }
}

fn number(text: &str) -> Option<f64> {
    let characters: Vec<char> = text.chars().collect();
    let first = characters.iter().position(char::is_ascii_digit)?;
    let before: String = characters.iter().take(first).collect();
    let negative = before
        .trim_end_matches(|sign| CURRENCY_SIGNS.contains(sign))
        .ends_with(['-', '−']);
    let mut run = String::new();
    let mut end = first;
    while let Some(&character) = characters.get(end) {
        let after = characters.get(end + 1..).unwrap_or_default();
        let marks = matches!(character, ',' | '.' | '\'' | '’')
            && after.first().is_some_and(char::is_ascii_digit);
        if character.is_ascii_digit() || marks {
            run.push(character);
        } else if character.is_whitespace() && groups_thousands(&run, after) {
            run.push(' ');
        } else {
            break;
        }
        end += 1;
    }
    let mut rest: String = characters.get(end..).unwrap_or_default().iter().collect();
    let leads = before.trim().is_empty()
        || before
            .trim_end()
            .ends_with(|sign| CURRENCY_SIGNS.contains(sign));
    if !leads && !run.contains([',', '.']) && !starts_with_currency(&rest) {
        if let Some((head, tail)) = run.split_once(' ') {
            rest = format!(" {tail}{rest}");
            run = head.to_owned();
        }
    }
    let euro = text.contains('€') || first_word(&rest) == "eur";
    let value: f64 = plain_digits(&run, euro).parse().ok()?;
    let millions = rest.starts_with(['m', 'M']) || rest.trim_start().starts_with('M');
    let scale = match first_word(&rest).as_str() {
        "k" => 1e3,
        "m" if millions => 1e6,
        "mn" | "mio" | "million" | "millions" => 1e6,
        "b" | "bn" | "billion" | "billions" => 1e9,
        _ => 1.0,
    };
    Some(if negative { -value } else { value } * scale)
}

fn coerce(text: &str, schema: &Value) -> Value {
    match primary_type(schema) {
        "number" => number(text)
            .and_then(Number::from_f64)
            .map_or(Value::Null, Value::Number),
        "integer" => number(text).map_or(Value::Null, |value| {
            let rounded = value.round();
            if rounded.abs() < 9.0e15 {
                Value::Number(Number::from(rounded as i64))
            } else {
                Value::Null
            }
        }),
        "boolean" => {
            let lower = text.to_lowercase();
            let says = |phrases: &[&str], words: &[&str]| {
                phrases.iter().any(|phrase| lower.contains(phrase))
                    || lower
                        .split(|character: char| !character.is_alphanumeric())
                        .any(|word| words.contains(&word))
            };
            if says(
                &["out of stock", "sold out"],
                &["unavailable", "false", "no", "not"],
            ) {
                Value::Bool(false)
            } else if says(&["in stock"], &["available", "true", "yes"]) {
                Value::Bool(true)
            } else {
                Value::Null
            }
        }
        "array" => Value::Array(vec![Value::String(text.to_owned())]),
        _ => Value::String(text.to_owned()),
    }
}

fn properties(schema: &Value) -> Vec<(&String, &Value)> {
    schema["properties"]
        .as_object()
        .map(|properties| properties.iter().collect())
        .unwrap_or_default()
}

fn list_schema(schema: &Value) -> Option<&Value> {
    (primary_type(schema) == "array" && primary_type(&schema["items"]) == "object")
        .then(|| &schema["items"])
}

fn mentioned(property: &str, group: &ExtractedGroup, taken: &[Option<usize>]) -> Option<usize> {
    let wanted = Name::of(property);
    if wanted.url || wanted.words.is_empty() {
        return None;
    }
    let sample: Vec<&Vec<String>> = group.rows.iter().take(10).collect();
    (0..group.columns.len())
        .filter(|index| !taken.contains(&Some(*index)) && !Name::of(&group.columns[*index]).url)
        .find(|index| {
            let hits = sample
                .iter()
                .filter(|row| {
                    row.get(*index).is_some_and(|value| {
                        tokens(value).iter().any(|word| {
                            wanted.words.iter().any(|want| {
                                canonical(word) == canonical(want)
                                    || word.trim_end_matches('s') == want.trim_end_matches('s')
                            })
                        })
                    })
                })
                .count();
            hits * 2 > sample.len()
        })
}

fn fill_list(
    item: &Value,
    groups: &[ExtractedGroup],
    path: &str,
    missing: &mut Vec<String>,
) -> Value {
    let props = properties(item);
    let mut chosen: Option<(&ExtractedGroup, Vec<Option<usize>>, usize)> = None;
    for group in groups {
        let mut mapping: Vec<Option<usize>> = props
            .iter()
            .map(|(name, schema)| best(name, schema, group.columns.iter().map(String::as_str)))
            .collect();
        for (index, (name, _)) in props.iter().enumerate() {
            if mapping[index].is_none() {
                mapping[index] = mentioned(name, group, &mapping);
            }
        }
        let mapped = mapping.iter().flatten().count();
        let better = chosen.as_ref().is_none_or(|(other, _, count)| {
            mapped > *count || (mapped == *count && group.rows.len() > other.rows.len())
        });
        if mapped > 0 && better {
            chosen = Some((group, mapping, mapped));
        }
    }
    let Some((group, mapping, _)) = chosen else {
        missing.extend(props.iter().map(|(name, _)| format!("{path}[].{name}")));
        return Value::Array(Vec::new());
    };
    for ((name, _), column) in props.iter().zip(&mapping) {
        if column.is_none() {
            missing.push(format!("{path}[].{name}"));
        }
    }
    Value::Array(
        group
            .rows
            .iter()
            .map(|row| {
                let mut object = Map::new();
                for ((name, schema), column) in props.iter().zip(&mapping) {
                    if let Some(text) = column.and_then(|index| row.get(index)) {
                        if !text.is_empty() {
                            object.insert((*name).clone(), coerce(text, schema));
                        }
                    }
                }
                Value::Object(object)
            })
            .collect(),
    )
}

fn schema_org_words(text: &str) -> String {
    let Some(term) = ["https://schema.org/", "http://schema.org/"]
        .iter()
        .find_map(|base| text.strip_prefix(base))
        .filter(|term| !term.is_empty() && term.chars().all(char::is_alphanumeric))
    else {
        return text.to_owned();
    };
    let mut words = String::new();
    for (index, letter) in term.chars().enumerate() {
        if index > 0 && letter.is_uppercase() {
            words.push(' ');
            words.extend(letter.to_lowercase());
        } else {
            words.push(letter);
        }
    }
    words
}

fn flatten(value: &Value, prefix: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(object) => {
            let (scalars, nested): (Vec<_>, Vec<_>) = object
                .iter()
                .partition(|(_, inner)| !inner.is_object() && !inner.is_array());
            for (key, inner) in scalars.into_iter().chain(nested) {
                if key.starts_with('@') {
                    continue;
                }
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix} {key}")
                };
                flatten(inner, &path, out);
            }
        }
        Value::Array(items) => {
            if let Some(first) = items.first() {
                flatten(first, prefix, out);
            }
        }
        Value::String(text) => out.push((prefix.to_owned(), schema_org_words(text))),
        Value::Number(number) => out.push((prefix.to_owned(), number.to_string())),
        Value::Bool(flag) => out.push((prefix.to_owned(), flag.to_string())),
        Value::Null => {}
    }
}

fn fill_object(
    schema: &Value,
    page: &PageExtract,
    sources: &[(String, String)],
    path: &str,
    missing: &mut Vec<String>,
) -> Value {
    let mut object = Map::new();
    for (name, property) in properties(schema) {
        let here = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}.{name}")
        };
        if let Some(item) = list_schema(property) {
            object.insert(name.clone(), fill_list(item, &page.groups, &here, missing));
            continue;
        }
        if primary_type(property) == "object" {
            object.insert(
                name.clone(),
                fill_object(property, page, sources, &here, missing),
            );
            continue;
        }
        let keys = sources
            .iter()
            .map(|(key, _)| key.rsplit(' ').next().unwrap_or(key.as_str()));
        let index = best(name, property, keys)
            .or_else(|| best(name, property, sources.iter().map(|(key, _)| key.as_str())));
        match index {
            Some(index) => {
                object.insert(name.clone(), coerce(&sources[index].1, property));
            }
            None => missing.push(here),
        }
    }
    Value::Object(object)
}

pub(super) fn fill(
    schema: &Value,
    page: &PageExtract,
    title: &str,
) -> Result<(Value, Vec<String>), ServerError> {
    let mut missing = Vec::new();
    if let Some(item) = list_schema(schema) {
        let data = fill_list(item, &page.groups, "", &mut missing);
        return Ok((data, missing));
    }
    if primary_type(schema) != "object" || properties(schema).is_empty() {
        return Err(ServerError::coded(
            DetailCode::InvalidArgument,
            "schema must be an object with properties, or an array whose items are such an object",
        ));
    }
    let mut sources: Vec<(String, String)> = page
        .fields
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for entry in &page.structured {
        flatten(entry, "", &mut sources);
    }
    sources.push(("title".into(), title.to_owned()));
    sources.push(("page url".into(), page.url.clone()));
    let data = fill_object(schema, page, &sources, "", &mut missing);
    Ok((data, missing))
}
