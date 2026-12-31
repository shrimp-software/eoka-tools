#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_protocol::{ExtractArgs, PageExtract, ReadArgs};
use eoka_server::eoka::{Browser, Page};

const PINNED_GRID: &str = r#"
const names = ['Lamp', 'Chair', 'Table', 'Shelf', 'Stool'];
const row = (index, kind, cells) => `<div role=row class="${index === 2 ? 'row first-visible' : 'row'}" aria-rowindex=${index}>${cells.map(([column, text]) => `<div role=${kind} aria-colindex=${column} class=cell>${text}</div>`).join('')}</div>`;
const drawn = [3, 2, 4, 5, 6];
document.body.innerHTML = `<main><h1>Stock</h1><div role=grid aria-rowcount=41 aria-colcount=3>
<div role=rowgroup>${row(1, 'columnheader', [[1, 'Name']])}</div>
<div role=rowgroup>${row(1, 'columnheader', [[2, 'Colour'], [3, 'Price']])}</div>
<div role=rowgroup>${drawn.map((index) => row(index, 'gridcell', [[1, names[index - 2]]])).join('')}</div>
<div role=rowgroup>${drawn.map((index) => row(index, 'gridcell', [[2, 'blue'], [3, `$${index}.00`]])).join('')}</div>
<div aria-hidden=true><div role=row aria-rowindex=2><div role=gridcell>measure</div><div role=gridcell>measure</div></div></div>
</div></main>`;"#;

const SPLIT_TABLE: &str = r"
const table = (part) => `<table style='table-layout:fixed;width:600px;border-collapse:collapse'><colgroup><col><col><col></colgroup>${part}</table>`;
const head = '<thead><tr><th colspan=2>Person</th><th rowspan=2>Role</th></tr><tr><th>Name</th><th>Email</th></tr></thead>';
const people = ['Ava', 'Ben', 'Cara'].map((name) => `<tr><td>${name}</td><td>${name}@a.test</td><td>Admin</td></tr>`).join('');
const measure = '<tr aria-hidden=true><td>Name</td><td>Email</td><td>Role</td></tr>';
document.body.innerHTML = `<main><h1>People</h1><div><div class=header-wrapper>${table(head)}</div><div><div><div>${table(`<tbody>${measure}${people}</tbody>`)}</div></div></div></div></main>`;";

const UNRELATED_HEAD: &str = r"
document.body.innerHTML = `<main><table><thead><tr><th>A long heading of an empty table</th><th>B</th></tr></thead></table>
<table><tr><td>1</td><td>Some much longer text in the second column</td></tr><tr><td>2</td><td>two</td></tr><tr><td>3</td><td>three</td></tr></table></main>`;";

const FILTER_ROW: &str = r"
document.body.innerHTML = `<main><table><thead><tr><th>Name</th><th>Age</th></tr><tr><th><input></th><th><input></th></tr></thead>
<tbody><tr><td>Ava</td><td>31</td></tr><tr><td>Ben</td><td>42</td></tr><tr><td>Cara</td><td>53</td></tr></tbody></table></main>`;";

const CHAT_GRID: &str = r"
document.body.innerHTML = `<main><div role=grid>${['Ava', 'Ben', 'Cara'].map((name) => `<div role=row><div role=gridcell><b class=who>${name}</b><span class=message>Hello from ${name}</span></div></div>`).join('')}</div></main>`;";

async fn draw(script: &str) -> (Browser, Page) {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.eval(script).discard().await.unwrap();
    (browser, page)
}

async fn extract(page: &Page, selector: Option<String>) -> PageExtract {
    let args = ExtractArgs {
        selector,
        ..ExtractArgs::default()
    };
    eoka_server::extract::extract(page, args).await.unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn an_aria_grid_joins_its_pinned_parts_and_counts_the_rows_it_did_not_draw() {
    let (_browser, page) = draw(PINNED_GRID).await;
    let extracted = extract(&page, None).await;
    assert_eq!(extracted.groups.len(), 1, "{:?}", extracted.groups);
    let grid = &extracted.groups[0];
    assert_eq!(grid.kind, "table");
    assert_eq!(grid.name, "Stock");
    assert_eq!(grid.columns, ["Name", "Colour", "Price"]);
    assert_eq!(
        grid.rows,
        [
            ["Lamp", "blue", "$2.00"],
            ["Chair", "blue", "$3.00"],
            ["Table", "blue", "$4.00"],
            ["Shelf", "blue", "$5.00"],
            ["Stool", "blue", "$6.00"],
        ]
    );
    assert_eq!(grid.count, 40);
    assert!(extracted.truncated);
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_table_split_into_header_and_body_keeps_its_column_names() {
    let (_browser, page) = draw(SPLIT_TABLE).await;
    let extracted = extract(&page, None).await;
    assert_eq!(extracted.groups.len(), 1, "{:?}", extracted.groups);
    let people = &extracted.groups[0];
    assert_eq!(people.columns, ["Name", "Email", "Role"]);
    assert_eq!(people.rows[0], ["Ava", "Ava@a.test", "Admin"]);
    assert_eq!(people.count, 3);
    assert!(!extracted.truncated);
    let narrowed = extract(&page, Some(people.selector.clone())).await;
    assert_eq!(narrowed.groups, extracted.groups);

    let text = eoka_server::extract::read(&page, ReadArgs::default())
        .await
        .unwrap()
        .text;
    let names = text.find("| Name | Email | Role |").unwrap();
    let first = text.find("| Ava | Ava@a.test | Admin |").unwrap();
    assert!(names < first, "{text}");
    assert_eq!(text.matches("Person").count(), 1, "{text}");
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn columns_are_named_only_by_a_header_that_belongs_to_the_table() {
    let (browser, page) = draw(UNRELATED_HEAD).await;
    let unrelated = extract(&page, None).await;
    assert_eq!(unrelated.groups[0].columns, ["column_1", "column_2"]);
    let page = browser.new_blank_page().await.unwrap();
    page.eval(FILTER_ROW).discard().await.unwrap();
    let filtered = extract(&page, None).await;
    assert_eq!(filtered.groups[0].columns, ["Name", "Age"]);
    assert_eq!(filtered.groups[0].count, 3);
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_grid_with_one_cell_per_row_stays_a_list() {
    let (_browser, page) = draw(CHAT_GRID).await;
    let extracted = extract(&page, None).await;
    let chats = &extracted.groups[0];
    assert_eq!(chats.kind, "list");
    assert_eq!(chats.columns, ["who", "message"]);
    assert_eq!(chats.rows[0], ["Ava", "Hello from Ava"]);
}

const TWINS: &str = r"
const table = (names) => `<div class=panel><table class='t data'><tr><th>Name</th><th>Role</th></tr>${names.map((name) => `<tr><td>${name}</td><td>Role of ${name}</td></tr>`).join('')}</table></div>`;
document.body.innerHTML = `<main>${table(['Ava', 'Ben', 'Cara'])}${table(['Dan', 'Eve', 'Finn'])}</main>`;";

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn each_selector_finds_the_table_it_was_printed_for() {
    let (_browser, page) = draw(TWINS).await;
    let extracted = extract(&page, None).await;
    assert_eq!(extracted.groups.len(), 2, "{:?}", extracted.groups);
    for group in &extracted.groups {
        let narrowed = extract(&page, Some(group.selector.clone())).await;
        assert_eq!(narrowed.groups, std::slice::from_ref(group));
    }
}

const VARIED_CARDS: &str = r"
const card = (n) => `<div class='card ${n % 4 ? '' : 'sold-out'}'><h3>Lamp ${n}</h3><span class=price>$${n}.50</span></div>`;
const plain = (n) => `<li${n % 3 ? '' : ' class=featured'}><b>Chair ${n}</b> <i>$${n}.25</i></li>`;
const range = Array.from({ length: 12 }, (_, i) => i + 1);
document.body.innerHTML = `<main><div>${range.map(card).join('')}</div><ul>${range.map(plain).join('')}</ul></main>`;";

const HEADED_ROWS: &str = r"
const block = (n) => `<div class='row title'><h3>Room ${n}</h3></div><div class='row note'><p>Sleeps ${n}</p></div>`;
document.body.innerHTML = `<main><div>${[1, 2, 3, 4].map(block).join('')}</div></main>`;";

const COMPONENT_CARDS: &str = r"
customElements.define('x-card', class extends HTMLElement {
    connectedCallback() { this.attachShadow({ mode: 'open' }).innerHTML = `<h3>${this.dataset.name}</h3><span class=price>${this.dataset.price}</span>`; }
});
document.body.innerHTML = `<main><div>${[1, 2, 3, 4].map((n) => `<x-card data-name='Lamp ${n}' data-price='$${n}.50'></x-card>`).join('')}</div></main>`;";

const SPARSE_TABLE: &str = r"
const row = (n) => `<tr><td>Lamp ${n}</td>${[0, 1, 2, 3, 4, 5].map((k) => `<td>${n % 12 === k ? 'yes' : ''}</td>`).join('')}</tr>`;
document.body.innerHTML = `<main><table><thead><tr><th>Name</th>${['A', 'B', 'C', 'D', 'E', 'F'].map((name) => `<th>${name}</th>`).join('')}</tr></thead><tbody>${Array.from({ length: 24 }, (_, n) => row(n)).join('')}</tbody></table></main>`;";

const TALL_SPAN: &str = r"
const row = (n) => `<tr>${n % 70 ? '' : `<td rowspan=${n ? 0 : 70}>Group ${n / 70 + 1}</td>`}<td>Lamp ${n}</td><td>$${n}</td></tr>`;
document.body.innerHTML = `<main><table><thead><tr><th>Group</th><th>Name</th><th>Price</th></tr></thead><tbody>${Array.from({ length: 140 }, (_, n) => row(n)).join('')}</tbody><tfoot><tr><td>Total</td><td>140 lamps</td><td>$9</td></tr></tfoot></table></main>`;";

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_list_keeps_items_with_an_extra_class_and_joins_the_parts_of_an_item() {
    let (browser, page) = draw(VARIED_CARDS).await;
    let extracted = extract(&page, None).await;
    let first = |index: usize| -> Vec<String> {
        extracted.groups[index]
            .rows
            .iter()
            .map(|row| row[0].clone())
            .collect()
    };
    let named = |name: &str| -> Vec<String> { (1..=12).map(|n| format!("{name} {n}")).collect() };
    assert_eq!(first(0), named("Lamp"));
    assert_eq!(first(1), named("Chair"));

    let page = browser.new_blank_page().await.unwrap();
    page.eval(HEADED_ROWS).discard().await.unwrap();
    let rooms = &extract(&page, None).await.groups[0];
    assert_eq!(rooms.count, 4, "{rooms:?}");
    assert_eq!(rooms.rows[1], ["Room 2", "Sleeps 2"]);
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn cards_built_as_web_components_are_rows() {
    let (_browser, page) = draw(COMPONENT_CARDS).await;
    let extracted = extract(&page, None).await;
    assert_eq!(extracted.groups.len(), 1, "{:?}", extracted.groups);
    assert_eq!(extracted.groups[0].columns, ["title", "price"]);
    assert_eq!(extracted.groups[0].rows[3], ["Lamp 4", "$4.50"]);
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_table_keeps_sparse_columns_and_cells_that_span_many_rows() {
    let (browser, page) = draw(SPARSE_TABLE).await;
    let sparse = &extract(&page, None).await.groups[0];
    assert_eq!(sparse.columns, ["Name", "A", "B", "C", "D", "E", "F"]);
    assert_eq!(sparse.rows[14], ["Lamp 14", "", "", "yes", "", "", ""]);

    let page = browser.new_blank_page().await.unwrap();
    page.eval(TALL_SPAN).discard().await.unwrap();
    let args = ExtractArgs {
        max_rows: 200,
        ..ExtractArgs::default()
    };
    let spanned = eoka_server::extract::extract(&page, args).await.unwrap();
    let rows = &spanned.groups[0].rows;
    assert_eq!(rows.len(), 141);
    assert_eq!(rows[69], ["Group 1", "Lamp 69", "$69"]);
    assert_eq!(rows[139], ["Group 2", "Lamp 139", "$139"]);
    assert_eq!(rows[140], ["Total", "140 lamps", "$9"]);
    let text = eoka_server::extract::read(
        &page,
        ReadArgs {
            max_chars: 100_000,
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap()
    .text;
    assert!(text.contains("| Group 1 | Lamp 69 | $69 |"), "{text}");
    assert!(text.contains("| Group 2 | Lamp 139 | $139 |"), "{text}");
    assert!(text.contains("| Total | 140 lamps | $9 |"), "{text}");
}

const VIRTUAL_LISTS: &[(&str, &str)] = &[
    (
        "rows placed inside a tall box",
        "`<div style='height:500px;overflow:auto'><div style='height:12000px;position:relative'>${rows(24, (n) => `position:absolute;top:${n * 30 - 30}px;height:30px`)}</div></div>`",
    ),
    (
        "padding under the rows",
        "`<div style='height:500px;overflow:auto'><div style='padding-bottom:9000px'>${rows(24, () => 'height:30px')}</div></div>`",
    ),
    (
        "a spacer after the rows",
        "`<div style='height:500px;overflow:auto'><div>${rows(24, () => 'height:30px')}<div style='height:9000px'></div></div></div>`",
    ),
    (
        "a list that scrolls with the page",
        "`<div style='height:12000px;position:relative'>${rows(80, (n) => `position:absolute;top:${n * 30 - 30}px;height:30px`)}</div>`",
    ),
];

const WHOLE_LISTS: &[(&str, &str)] = &[
    (
        "a short list in a tall page",
        "`<div style='min-height:3000px'>${rows(5, () => '')}</div>`",
    ),
    (
        "room for a sticky footer",
        "`<div style='padding-bottom:120px'>${rows(80, () => 'height:30px')}</div><footer style='position:fixed;bottom:0;height:120px'>Total</footer>`",
    ),
    (
        "a section that loads later",
        "`<div>${rows(80, () => 'height:30px')}</div><div style='height:1500px'></div>`",
    ),
    (
        "a hero above the list",
        "`<div style='height:1200px'></div><div>${rows(12, () => 'height:30px')}</div>`",
    ),
    (
        "a scrolling box that holds every row",
        "`<div style='height:300px;overflow:auto'><div>${rows(40, () => 'height:30px')}</div></div>`",
    ),
    (
        "masonry",
        "`<div style='position:relative;height:3000px'>${rows(30, (n) => `position:absolute;left:${((n - 1) % 3) * 200}px;top:${Math.floor((n - 1) / 3) * 300}px;height:280px`)}</div>`",
    ),
];

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_list_with_room_for_rows_it_did_not_draw_is_truncated() {
    let browser = Browser::launch().await.unwrap();
    for (lists, truncated) in [(VIRTUAL_LISTS, true), (WHOLE_LISTS, false)] {
        for (name, html) in lists {
            let page = browser.new_blank_page().await.unwrap();
            let script = format!(
                "const rows = (count, style) => Array.from({{ length: count }}, (_, i) => `<div class=row style='${{style(i + 1)}}'><b>Lamp ${{i + 1}}</b> <i>$${{i + 1}}.50</i></div>`).join('');
                document.body.innerHTML = {html};"
            );
            page.eval(&script).discard().await.unwrap();
            let args = ExtractArgs {
                max_rows: 200,
                ..ExtractArgs::default()
            };
            let extracted = eoka_server::extract::extract(&page, args).await.unwrap();
            assert_eq!(extracted.groups.len(), 1, "{name}: {:?}", extracted.groups);
            assert_eq!(extracted.truncated, truncated, "{name}");
        }
    }
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_list_too_long_to_read_in_time_is_counted_in_full() {
    const CARDS: usize = 15_000;
    let (_browser, page) = draw(&format!(
        "document.body.innerHTML = `<div id=cards>${{Array.from({{ length: {CARDS} }}, (_, i) => `<div class=card><h3><a href=/item/${{i}}>Lamp ${{i}}</a></h3><p class=price>$${{i}}.50</p></div>`).join('')}}</div>`"
    ))
    .await;
    page.session()
        .send::<_, serde_json::Value>(
            "Emulation.setCPUThrottlingRate",
            &serde_json::json!({ "rate": 20 }),
        )
        .await
        .unwrap();
    let extracted = extract(&page, None).await;
    assert_eq!(extracted.groups.len(), 1);
    assert_eq!(extracted.groups[0].count, CARDS);
    assert_eq!(extracted.groups[0].rows.len(), 50);
    assert!(extracted.truncated);
}
