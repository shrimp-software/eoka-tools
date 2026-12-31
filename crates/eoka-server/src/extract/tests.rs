use super::schema::fill;
use super::{paginate, Piece};
use eoka_protocol::ReadArgs;
use eoka_protocol::{ExtractedGroup, PageExtract};
use serde_json::{json, Value};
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

fn filled(kind: &str, texts: &[&str]) -> Vec<Value> {
    let schema = json!({"type": "array", "items": {"type": "object", "properties": {"value": {"type": kind}}}});
    let rows: Vec<[&str; 1]> = texts.iter().map(|text| [*text]).collect();
    let rows: Vec<&[&str]> = rows.iter().map(<[&str; 1]>::as_slice).collect();
    let (data, _) = fill(&schema, &page(vec![group(&["value"], &rows)]), "").unwrap();
    data.as_array()
        .unwrap()
        .iter()
        .map(|row| row["value"].clone())
        .collect()
}

#[test]
fn numbers_are_read_as_each_country_writes_them() {
    for (text, value) in [
        ("14,24 EUR", 14.24),
        ("1.299,00 €", 1299.0),
        ("€ 1.299,-", 1299.0),
        ("3.713.898,52 EUR", 3_713_898.52),
        ("1 299,00 €", 1299.0),
        ("5 580 326,70 zł", 5_580_326.7),
        ("12 500 kr", 12500.0),
        ("Now 1 299 kr", 1299.0),
        ("1 234 avis", 1234.0),
        ("CHF 1'299.50", 1299.5),
        ("€1,299", 1299.0),
        ("1,29,900", 129_900.0),
        ("$1,234,567.89", 1_234_567.89),
        ("0,125", 0.125),
        ("1.299", 1.299),
        ("Version 1.2.3", 1.2),
        ("-$5.00", -5.0),
        ("−3 °C", -3.0),
        ("Model 15 128 GB", 15.0),
    ] {
        assert_eq!(filled("number", &[text]), [json!(value)], "{text}");
    }
}

#[test]
fn a_unit_is_not_a_factor() {
    assert_eq!(
        filled(
            "integer",
            &[
                "3 beds",
                "2 baths",
                "12 months",
                "30 kg",
                "500 ml",
                "14 m",
                "5 miles"
            ]
        ),
        [3, 2, 12, 30, 500, 14, 5]
    );
    assert_eq!(
        filled(
            "integer",
            &["5K", "12k views", "1.2M", "3m", "2 million", "1.5bn", "1 B"]
        ),
        [
            5000,
            12000,
            1_200_000,
            3_000_000,
            2_000_000,
            1_500_000_000,
            1_000_000_000
        ]
    );
}

#[test]
fn a_boolean_reads_words_not_letters() {
    assert_eq!(
        filled(
            "boolean",
            &[
                "In stock now",
                "Available now",
                "Not available",
                "No",
                "Sold out",
                "Unknown"
            ]
        ),
        [
            json!(true),
            json!(true),
            json!(false),
            json!(false),
            json!(false),
            Value::Null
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

fn listed(group: ExtractedGroup) -> super::state::Listed {
    super::state::Listed {
        group,
        partial: false,
        constants: Vec::new(),
    }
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
    let merged = super::state::merge(
        vec![listed(dom), listed(other)],
        state(json!({"groups": [deals()]})),
        false,
    );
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

const TOWNS: [&str; 3] = ["Oslo", "Lima", "Rome"];

fn lamp(n: usize) -> [String; 4] {
    [
        format!("Lamp {n}"),
        format!("{}.5", n * 3),
        TOWNS[n % 3].to_owned(),
        (n * 100).to_string(),
    ]
}

fn lamps(count: usize) -> serde_json::Value {
    json!({
        "name": "props.lamps",
        "count": count,
        "columns": ["title", "price", "town", "stock"],
        "shown": [true, false, true, false],
        "rows": (1..=count).map(lamp).collect::<Vec<_>>()
    })
}

fn drawn(numbers: impl IntoIterator<Item = usize>) -> ExtractedGroup {
    let rows: Vec<Vec<String>> = numbers
        .into_iter()
        .map(|n| {
            vec![
                format!("Lamp {n}"),
                format!("${}.50", n * 3),
                TOWNS[n % 3].to_owned(),
            ]
        })
        .collect();
    ExtractedGroup {
        count: rows.len(),
        rows,
        ..group(&["title", "price", "city"], &[])
    }
}

fn seen_as(list: super::state::Listed, embedded: usize) -> (String, usize, bool) {
    let merged = super::state::merge(
        vec![list],
        state(json!({"groups": [lamps(embedded)]})),
        false,
    );
    assert_eq!(merged.groups.len(), 1);
    let shown = &merged.groups[0].shown;
    (shown.kind.clone(), shown.count, merged.more)
}

fn embedded(count: usize) -> (String, usize, bool) {
    ("state".into(), count, false)
}

fn on_page(count: usize) -> (String, usize, bool) {
    ("list".into(), count, false)
}

#[test]
fn embedded_records_stand_in_for_a_list_that_shows_the_first_of_them() {
    assert_eq!(seen_as(listed(drawn(1..=20)), 1_000), embedded(1_000));
    assert_eq!(seen_as(listed(drawn(1..=20)), 20), embedded(20));
    let mut cut = drawn(1..=20);
    cut.rows[4][0] = "Lam…".into();
    assert_eq!(seen_as(listed(cut), 1_000), embedded(1_000));
    let mut scrolled = listed(drawn(41..=60));
    scrolled.partial = true;
    assert_eq!(seen_as(scrolled, 1_000), embedded(1_000));
}

#[test]
fn a_list_the_visitor_changed_is_read_from_the_page() {
    let filtered = drawn((1..=200).filter(|n| n % 3 == 0));
    assert_eq!(seen_as(listed(filtered), 200), on_page(66));
    let sorted = drawn((1..=200).rev());
    assert_eq!(seen_as(listed(sorted), 200), on_page(200));
    let loaded = drawn(1..=60);
    assert_eq!(seen_as(listed(loaded), 20), on_page(60));
    let removed = drawn((1..=20).filter(|n| *n != 2));
    assert_eq!(seen_as(listed(removed), 20), on_page(19));
}

#[test]
fn a_sorted_list_cut_to_other_rows_is_still_known_by_its_place() {
    let mut top = lamps(200);
    top["rows"].as_array_mut().unwrap().truncate(50);
    top["list"] = json!(0);
    let mut sorted = drawn((151..=200).rev());
    sorted.count = 200;
    let merged = super::state::merge(
        vec![listed(sorted)],
        state(json!({ "groups": [top] })),
        false,
    );
    assert_eq!(merged.groups.len(), 1);
    assert_eq!(merged.groups[0].shown.rows[0][0], "Lamp 200");
}

#[test]
fn values_that_changed_on_the_page_win_over_embedded_ones() {
    let mut one = drawn(1..=20);
    one.rows[6][1] = "$1.23".into();
    assert_eq!(seen_as(listed(one), 20), on_page(20));
    let mut town = drawn(1..=20);
    town.rows[0][2] = "Paris".into();
    assert_eq!(seen_as(listed(town), 20), on_page(20));
    let mut same_price = drawn(1..=20);
    same_price.columns.remove(1);
    for row in &mut same_price.rows {
        row.remove(1);
    }
    let mut same_price = listed(same_price);
    same_price.constants.push("$1.23".into());
    assert_eq!(seen_as(same_price, 20), on_page(20));
    let mut first_page = drawn(1..=20);
    first_page.rows[6][1] = "$1.23".into();
    assert_eq!(
        seen_as(listed(first_page), 1_000),
        ("list".into(), 20, true)
    );
}

#[test]
fn numbers_the_page_words_differently_still_agree() {
    let records = json!({"groups": [{
        "name": "items",
        "count": 3,
        "columns": ["title", "cents", "votes", "rating", "off", "at", "phone"],
        "shown": [true, false, false, false, false, false, false],
        "rows": [
            ["Solar lamp", "1250", "1234", "4.53", "0.2", "2026-12-28T10:00:00Z", "5551234567"],
            ["Rain jacket", "129950", "15310", "3.98", "0.15", "2026-11-02T08:30:00Z", "5557654321"],
            ["Trail mix", "425", "87", "5", "0.5", "2025-01-09T23:10:00Z", "5550001111"]
        ],
        "known": [["7 left"], ["7 left"], ["7 left"]]
    }]});
    let page = |votes: &str| {
        let mut shop = listed(group(
            &[
                "rank", "title", "price", "votes", "rating", "off", "date", "phone",
            ],
            &[
                &[
                    "1.",
                    "Solar lamp",
                    "$12.50",
                    votes,
                    "4.5",
                    "-20%",
                    "28/12/2026",
                    "(555) 123-4567",
                ],
                &[
                    "2.",
                    "Rain jacket",
                    "1.299,50 €",
                    "15.3k votes",
                    "4.0",
                    "-15%",
                    "2 months ago",
                    "(555) 765-4321",
                ],
                &[
                    "3.",
                    "Trail mix",
                    "$4.25",
                    "87 votes",
                    "5",
                    "-50%",
                    "Jan 9",
                    "(555) 000-1111",
                ],
            ],
        ));
        shop.constants.push("Only 7 left".into());
        super::state::merge(vec![shop], state(records.clone()), false)
            .groups
            .remove(0)
            .shown
            .kind
    };
    assert_eq!(page("1,234 votes"), "state");
    assert_eq!(page("1,240 votes"), "list");
}
