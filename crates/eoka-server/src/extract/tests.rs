use super::schema::fill;
use super::{paginate, Piece};
use eoka_protocol::ReadArgs;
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
    let stock = json!({"type": "object", "properties": {"availability": {"type": "string"}, "in_stock": {"type": "boolean"}}});
    let (data, _) = fill(&stock, &product, "").unwrap();
    assert_eq!(data["availability"], "In stock");
    assert_eq!(data["in_stock"], true);
    let mut group = page(Vec::new());
    group.structured.push(json!({"@type": "ProductGroup", "name": "Fleece", "hasVariant": [{"name": "Fleece - S", "offers": {"price": "169.00"}}]}));
    let product = json!({"type": "object", "properties": {"name": {"type": "string"}, "price": {"type": "number"}}});
    let (data, _) = fill(&product, &group, "").unwrap();
    assert_eq!(data, json!({"name": "Fleece", "price": 169.0}));
    assert_eq!(missing, ["sku"]);
}

#[test]
fn a_schema_without_properties_is_refused() {
    let refused = fill(&json!({"type": "string"}), &page(Vec::new()), "").unwrap_err();
    assert!(refused.message.contains("schema must be"));
}

fn state(value: serde_json::Value) -> super::state::PageState {
    serde_json::from_value(value).unwrap()
}

fn deals() -> serde_json::Value {
    json!({
        "name": "props.pageProps.deals",
        "count": 4,
        "columns": ["id", "title", "price.formatted", "inStock"],
        "shown": [false, true, true, false],
        "rows": [
            ["1", "Solar lamp", "$12.50", "true"],
            ["2", "Rain jacket", "$80.00", "false"],
            ["3", "Trail mix", "$4.25", "true"],
            ["4", "Camp stove", "$45.00", "true"]
        ]
    })
}

#[test]
fn page_state_replaces_the_list_it_matches_and_keeps_its_links() {
    let dom = group(
        &["a", "a_url", "span"],
        &[
            &["Solar lamp", "/d/1", "$12.50"],
            &["Rain jacket", "/d/2", "$80.00"],
            &["Trail mix", "/d/3", "$4.25"],
        ],
    );
    let other = group(&["text"], &[&["Help"], &["About"], &["Careers"]]);
    let merged = super::state::merge(vec![dom, other], state(json!({"groups": [deals()]})), false);
    let shown: Vec<_> = merged.groups.iter().map(|pair| &pair.shown).collect();
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].kind, "state");
    assert_eq!(shown[0].selector, "ol");
    assert_eq!(shown[0].columns, ["title", "price.formatted", "a_url"]);
    assert_eq!(shown[0].rows[1], ["Rain jacket", "$80.00", "/d/2"]);
    assert_eq!(shown[0].rows[3], ["Camp stove", "$45.00", ""]);
    assert_eq!(shown[1].rows[0], ["Help"]);
    assert_eq!(
        merged.groups[0].full.columns,
        ["id", "title", "price.formatted", "inStock", "a_url"]
    );
}

#[test]
fn page_state_drops_records_another_state_list_already_holds() {
    let authors = json!({
        "name": "User:*",
        "count": 2,
        "columns": ["name"],
        "shown": [true],
        "rows": [["Solar lamp"], ["Trail mix"]]
    });
    let merged = super::state::merge(
        Vec::new(),
        state(json!({"groups": [deals(), deals(), authors]})),
        false,
    );
    assert_eq!(merged.groups.len(), 1);
    assert_eq!(merged.groups[0].shown.name, "props.pageProps.deals");
    assert_eq!(merged.groups[0].shown.selector, "");
}

#[test]
fn a_selector_keeps_only_page_state_that_matches_a_list_inside_it() {
    let merged = super::state::merge(
        Vec::new(),
        state(
            json!({"groups": [deals()], "entity": {"fields": {"name": "Lamp"}, "shown": ["name"]}}),
        ),
        true,
    );
    assert!(merged.groups.is_empty());
    assert!(merged.entity.is_none());
}

#[test]
fn schemas_fill_from_hidden_page_state_columns() {
    let merged = super::state::merge(Vec::new(), state(json!({"groups": [deals()]})), false);
    let full = merged.groups.into_iter().map(|pair| pair.full).collect();
    let schema = json!({"type": "array", "items": {"type": "object", "properties": {
        "title": {"type": "string"},
        "price": {"type": "number"},
        "in_stock": {"type": "boolean"}
    }}});
    let (data, missing) = fill(&schema, &page(full), "").unwrap();
    assert_eq!(
        data[1],
        json!({"title": "Rain jacket", "price": 80.0, "in_stock": false})
    );
    assert!(missing.is_empty());
}

#[test]
fn an_offset_past_the_end_says_so_instead_of_returning_nothing() {
    let args = ReadArgs {
        offset: 50,
        ..ReadArgs::default()
    };
    let read = paginate("short page".into(), "u".into(), "t".into(), false, &args);
    assert!(read.text.contains("past the end"), "{}", read.text);
    assert_eq!(read.next_offset, None);
    let args = ReadArgs {
        offset: 5,
        max_chars: 3,
        ..ReadArgs::default()
    };
    let read = paginate("short page".into(), "u".into(), "t".into(), false, &args);
    assert!(read.text.starts_with(" pa"), "{}", read.text);
    assert_eq!(read.next_offset, Some(8));
}

#[test]
fn pieces_join_back_into_the_whole_text() {
    let whole = "é😀 line\n".repeat(1_000);
    let mut joined = String::new();
    let mut offset = 0;
    loop {
        let piece = Piece::of(&whole, offset, 777);
        joined.push_str(&piece.text);
        match piece.next_offset() {
            Some(next) => {
                let shown = piece.into_text();
                assert!(
                    shown.ends_with(&format!(
                        "\n\n[cut at character {next} of 8000; continue with offset {next}]"
                    )),
                    "{shown}"
                );
                offset = next;
            }
            None => break,
        }
    }
    assert_eq!(joined, whole);
    assert_eq!(Piece::of(&whole, 0, 8_000).into_text(), whole);
    assert_eq!(Piece::of("", 0, 1).into_text(), "");
}
