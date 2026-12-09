use super::schema::fill;
use eoka_protocol::{ExtractedGroup, PageExtract};
use serde_json::json;
use std::collections::BTreeMap;

fn page(groups: Vec<ExtractedGroup>) -> PageExtract {
    PageExtract {
        url: "https://news.test/".into(),
        groups,
        fields: BTreeMap::new(),
        structured: Vec::new(),
        data: None,
        missing: Vec::new(),
        truncated: false,
    }
}

fn group(columns: &[&str], rows: &[&[&str]]) -> ExtractedGroup {
    ExtractedGroup {
        kind: "list".into(),
        name: String::new(),
        selector: "ol".into(),
        frame: None,
        count: rows.len(),
        columns: columns.iter().map(|column| (*column).to_owned()).collect(),
        rows: rows
            .iter()
            .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
            .collect(),
    }
}

fn stories() -> ExtractedGroup {
    group(
        &[
            "rank",
            "titleline",
            "titleline_url",
            "score",
            "hnuser",
            "age",
            "subline",
        ],
        &[
            &[
                "1.",
                "Rust 2",
                "https://a.test/1",
                "587 points",
                "ana",
                "3 hours ago",
                "130\u{a0}comments",
            ],
            &[
                "2.",
                "SQLite",
                "https://b.test/2",
                "1.2k points",
                "bo",
                "1 day ago",
                "41 comments",
            ],
        ],
    )
}

#[test]
fn array_schemas_map_columns_by_name_synonym_and_value() {
    let schema = json!({"type": "array", "items": {"type": "object", "properties": {
        "title": {"type": "string"},
        "url": {"type": "string"},
        "points": {"type": "integer"},
        "comments": {"type": "integer"},
        "author": {"type": "string"},
        "rating": {"type": "number"}
    }}});
    let (data, missing) = fill(&schema, &page(vec![stories()]), "News").unwrap();
    assert_eq!(
        data[0],
        json!({"title": "Rust 2", "url": "https://a.test/1", "points": 587, "comments": 130, "author": "ana"})
    );
    assert_eq!(data[1]["points"], 1200);
    assert_eq!(missing, ["[].rating"]);
}

#[test]
fn numbers_keep_signs_grouping_decimals_and_suffixes() {
    let schema = json!({"type": "array", "items": {"type": "object", "properties": {"price": {"type": "number"}}}});
    let prices = group(
        &["price"],
        &[
            &["£1,299.50"],
            &["-3 °C"],
            &["2.5k"],
            &["10 min"],
            &["n/a"],
            &["0.5 b"],
        ],
    );
    let (data, _) = fill(&schema, &page(vec![prices]), "").unwrap();
    let values: Vec<_> = data
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["price"].clone())
        .collect();
    assert_eq!(
        values,
        [
            json!(1299.5),
            json!(-3.0),
            json!(2500.0),
            json!(10.0),
            json!(null),
            json!(500_000_000.0)
        ]
    );
}

#[test]
fn object_schemas_read_fields_json_ld_and_nested_lists() {
    let mut product = page(vec![stories()]);
    product.fields.insert("Brand".into(), "Acme".into());
    product.structured.push(json!({"@type": "Product", "name": "Rocket", "offers": {"price": "19.99", "availability": "https://schema.org/InStock"}}));
    let schema = json!({"type": "object", "properties": {
        "name": {"type": "string"},
        "brand": {"type": "string"},
        "price": {"type": "number"},
        "stories": {"type": "array", "items": {"type": "object", "properties": {"title": {"type": "string"}}}},
        "sku": {"type": "string"}
    }});
    let (data, missing) = fill(&schema, &product, "Rocket | Shop").unwrap();
    assert_eq!(data["name"], "Rocket");
    assert_eq!(data["brand"], "Acme");
    assert_eq!(data["price"], 19.99);
    assert_eq!(data["stories"][1]["title"], "SQLite");
    assert_eq!(missing, ["sku"]);
}

#[test]
fn a_schema_without_properties_is_refused() {
    let refused = fill(&json!({"type": "string"}), &page(Vec::new()), "").unwrap_err();
    assert!(refused.message.contains("schema must be"));
}
