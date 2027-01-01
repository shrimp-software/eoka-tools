use eoka_protocol::{ApiBody, ApiLocation, ApiPageKind, ApiTokenSource, ApiType};
use serde_json::{json, Map, Value};

use super::*;

const SITE: &str = "https://shop.test";

fn get(url: &str, response: Value) -> Exchange {
    Exchange {
        method: "GET".into(),
        url: format!("{SITE}{url}"),
        resource_type: Some("Fetch".into()),
        request_headers: vec![
            ("Accept".into(), "application/json".into()),
            ("User-Agent".into(), "Chrome".into()),
            ("Cookie".into(), "sid=abc".into()),
        ],
        request_body: None,
        status: Some(200),
        response_mime: Some("application/json".into()),
        response_body: Some(response.to_string()),
    }
}

fn post(url: &str, headers: &[(&str, &str)], body: &str, response: Value) -> Exchange {
    Exchange {
        method: "POST".into(),
        request_headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        request_body: Some(body.into()),
        ..get(url, response)
    }
}

fn clues() -> Clues {
    Clues {
        page: format!("{SITE}/shop"),
        typed: vec!["lamp".into()],
        cookies: vec![("XSRF-TOKEN".into(), "cookie-token-123".into())],
        metas: vec![("csrf-token".into(), "meta-token-456".into())],
        inputs: vec![],
        storage: vec![("auth".into(), "storage-token-789".into())],
    }
}

fn shop() -> Vec<Exchange> {
    vec![
        get(
            "/api/v1/search?q=lamp&page=1&limit=5",
            json!({"items": [{"id": 101, "name": "red lamp"}], "total": 9}),
        ),
        get(
            "/api/v1/products/101",
            json!({"id": 101, "name": "red lamp"}),
        ),
        get(
            "/api/v1/products/101/reviews",
            json!({"reviews": [{"stars": 4}], "next_cursor": "c3"}),
        ),
        get(
            "/api/v1/products/101/reviews?cursor=c3",
            json!({"reviews": [{"stars": 2}], "next_cursor": null}),
        ),
        post(
            "/api/v1/cart",
            &[
                ("Content-Type", "application/json"),
                ("X-CSRF-Token", "meta-token-456"),
                ("X-XSRF-TOKEN", "cookie-token-123"),
                ("Authorization", "Bearer storage-token-789"),
            ],
            r#"{"product_id":101,"quantity":1}"#,
            json!({"count": 1}),
        ),
    ]
}

#[test]
fn endpoints_are_named_and_templated_from_their_paths() {
    let (spec, warnings) = compile("Shop", &shop(), &clues());
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(spec.site, SITE);
    let names: Vec<&String> = spec.endpoints.keys().collect();
    assert_eq!(
        names,
        ["get_product", "post_cart", "product_reviews", "search"]
    );
    assert_eq!(
        spec.endpoints["get_product"].path,
        "/api/v1/products/{product_id}"
    );
    assert_eq!(
        spec.endpoints["product_reviews"].path,
        "/api/v1/products/{product_id}/reviews"
    );
}

#[test]
fn typed_text_and_ids_are_required_and_the_rest_default_to_what_was_sent() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let search = &spec.endpoints["search"];
    assert!(search.params["q"].required);
    assert_eq!(search.params["q"].example, None);
    assert_eq!(search.params["limit"].default, Some(json!(5)));
    assert_eq!(search.params["limit"].kind, ApiType::Integer);
    assert_eq!(
        search.headers.get("accept").map(String::as_str),
        Some("application/json")
    );
    assert!(!search.headers.contains_key("cookie"));
    assert!(!search.headers.contains_key("user-agent"));
    let cart = &spec.endpoints["post_cart"];
    assert!(cart.params["product_id"].required);
    assert_eq!(cart.params["quantity"].default, Some(json!(1)));
    assert_eq!(cart.body, Some(ApiBody::Json));
}

#[test]
fn typed_text_left_in_the_search_box_is_a_param_not_a_token() {
    let clues = Clues {
        typed: vec!["websocket".into()],
        inputs: vec![("q".into(), "websocket".into())],
        ..clues()
    };
    let exchanges = [get(
        "/api/v1/crates?page=1&q=websocket",
        json!({"crates": [{"id": "ws"}]}),
    )];
    let (spec, _) = compile("crates", &exchanges, &clues);
    let crates = &spec.endpoints["crates"];
    assert!(crates.tokens.is_empty(), "{:?}", crates.tokens);
    assert!(crates.params["q"].required);
}

#[test]
fn tokens_are_traced_to_their_source() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let cart = &spec.endpoints["post_cart"];
    let sources: Vec<(&str, &ApiTokenSource, &str)> = cart
        .tokens
        .iter()
        .map(|token| (token.name.as_str(), &token.from, token.prefix.as_str()))
        .collect();
    assert_eq!(
        sources,
        [
            (
                "authorization",
                &ApiTokenSource::Storage("auth".into()),
                "Bearer "
            ),
            (
                "x-csrf-token",
                &ApiTokenSource::Meta("csrf-token".into()),
                ""
            ),
            (
                "x-xsrf-token",
                &ApiTokenSource::Cookie("XSRF-TOKEN".into()),
                ""
            ),
        ]
    );
    assert!(cart.headers.keys().all(|name| name == "content-type"));
}

#[test]
fn a_cursor_that_stays_the_same_still_pages() {
    let answer = |key: &str, value: &str, id: u32| json!({ key: value, "hits": [{ "id": id }] });
    for (param, key, first) in [
        ("scroll_id", "_scroll_id", "DXF1"),
        ("since", "next_since", "t23"),
    ] {
        let exchanges = [
            get("/api/hits", answer(key, first, 1)),
            get(&format!("/api/hits?{param}={first}"), answer(key, first, 2)),
        ];
        let (spec, _) = compile("hits", &exchanges, &clues());
        let paging = spec.endpoints.values().next().unwrap().pagination.clone();
        let paging = paging.map(|paging| (paging.param, paging.next));
        assert_eq!(paging, Some((param.to_owned(), Some(format!("/{key}")))));
    }
}

#[test]
fn page_and_cursor_pagination_are_detected() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let page = spec.endpoints["search"].pagination.clone();
    assert_eq!(page.as_ref().map(|p| p.kind), Some(ApiPageKind::Page));
    assert_eq!(page.as_ref().map(|p| p.param.as_str()), Some("page"));
    let reviews = &spec.endpoints["product_reviews"];
    let cursor = reviews.pagination.clone();
    assert_eq!(cursor.as_ref().map(|p| p.kind), Some(ApiPageKind::Cursor));
    assert_eq!(cursor.and_then(|p| p.next).as_deref(), Some("/next_cursor"));
    assert!(!reviews.params["cursor"].required);
    assert_eq!(reviews.params["cursor"].default, None);
    assert_eq!(reviews.params["cursor"].kind, ApiType::String);
}

#[test]
fn other_sites_failures_and_documents_are_left_out() {
    let mut exchanges = shop();
    exchanges.push(Exchange {
        url: "https://tracker.example/collect".into(),
        ..get("/x", json!({}))
    });
    exchanges.push(Exchange {
        status: Some(500),
        ..get("/api/broken", json!({}))
    });
    exchanges.push(Exchange {
        resource_type: Some("Document".into()),
        ..get("/shop", json!({}))
    });
    exchanges.push(Exchange {
        response_mime: Some("text/html".into()),
        response_body: Some("<p>hi</p>".into()),
        ..get("/fragment", json!({}))
    });
    let (spec, warnings) = compile("shop", &exchanges, &clues());
    assert_eq!(spec.endpoints.len(), 4);
    assert_eq!(
        warnings,
        [
            "Left out 1 request with another site",
            "Left out 1 request with not JSON",
            "Left out 1 request with not a 2xx answer",
        ]
    );
}

#[test]
fn a_subdomain_api_keeps_its_origin_in_the_path() {
    let exchange = Exchange {
        url: "https://api.shop.test/v2/items?offset=0".into(),
        ..get("/", json!({"data": [1, 2, 3]}))
    };
    let (spec, _) = compile("shop", &[exchange], &clues());
    let items = &spec.endpoints["items"];
    assert_eq!(items.path, "https://api.shop.test/v2/items");
    assert_eq!(
        items.pagination.as_ref().map(|p| p.kind),
        Some(ApiPageKind::Offset)
    );
    assert_eq!(
        items.pagination.as_ref().and_then(|p| p.next.as_deref()),
        Some("/data")
    );
}

#[test]
fn graphql_calls_are_split_by_operation_and_forms_by_field() {
    let graphql = post(
        "/graphql",
        &[("content-type", "application/json")],
        r#"{"operationName":"SearchProducts","query":"query SearchProducts($q: String) { a }","variables":{"q":"lamp"}}"#,
        json!({"data": {}}),
    );
    let form = post(
        "/login",
        &[("content-type", "application/x-www-form-urlencoded")],
        "user=ada&remember=true",
        json!({"ok": true}),
    );
    let (spec, _) = compile("shop", &[graphql, form], &clues());
    let search = &spec.endpoints["search_products"];
    assert_eq!(search.params["variables"].kind, ApiType::Object);
    let login = &spec.endpoints["post_login"];
    assert_eq!(login.body, Some(ApiBody::Form));
    assert_eq!(login.params["remember"].default, Some(json!(true)));
}

fn args(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn a_call_fills_path_query_body_and_tokens() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let search = &spec.endpoints["search"];
    let filled = values(search, &args(json!({"q": "blue lamp", "page": "2"}))).unwrap_or_default();
    let prepared = prepare(&spec, search, &filled, &[]);
    assert_eq!(
        prepared.map(|p| p.url),
        Ok(format!("{SITE}/api/v1/search?limit=5&page=2&q=blue+lamp"))
    );
    let product = &spec.endpoints["get_product"];
    let filled = values(product, &args(json!({"product_id": "a/b"})));
    assert_eq!(
        filled.as_ref().err().map(String::as_str),
        Some("product_id must be an integer")
    );
    let cart = &spec.endpoints["post_cart"];
    let filled = values(cart, &args(json!({"product_id": 7}))).unwrap_or_default();
    let tokens: Vec<_> = cart
        .tokens
        .iter()
        .map(|token| (token, format!("v-{}", token.name)))
        .collect();
    let prepared = prepare(&spec, cart, &filled, &tokens).unwrap();
    assert_eq!(prepared.method, "POST");
    assert_eq!(
        prepared.body.as_deref(),
        Some(r#"{"product_id":7,"quantity":1}"#)
    );
    assert_eq!(
        prepared.headers.get("authorization").map(String::as_str),
        Some("Bearer v-authorization")
    );
    assert_eq!(
        prepared.headers.get("x-csrf-token").map(String::as_str),
        Some("v-x-csrf-token")
    );
}

#[test]
fn args_are_checked_against_the_params() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let search = &spec.endpoints["search"];
    assert_eq!(values(search, &Map::new()), Err("q is required".into()));
    assert_eq!(
        values(search, &args(json!({"q": "x", "sort": "price"}))),
        Err("Unknown param `sort`; this endpoint takes limit, page, q".into())
    );
    assert_eq!(
        values(search, &args(json!({"q": "x", "page": "two"}))),
        Err("page must be an integer".into())
    );
}

#[test]
fn next_follows_each_kind_of_pagination() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let search = &spec.endpoints["search"];
    let filled = values(search, &args(json!({"q": "lamp", "page": 2}))).unwrap_or_default();
    assert_eq!(
        next(search, &filled, &json!({"items": [1]})),
        Some(args(json!({"q": "lamp", "page": 3})))
    );
    assert_eq!(next(search, &filled, &json!({"items": []})), None);
    let reviews = &spec.endpoints["product_reviews"];
    let filled = values(reviews, &args(json!({"product_id": 101}))).unwrap_or_default();
    assert_eq!(
        next(
            reviews,
            &filled,
            &json!({"reviews": [], "next_cursor": "c6"})
        ),
        Some(args(json!({"product_id": 101, "cursor": "c6"})))
    );
    assert_eq!(next(reviews, &filled, &json!({"next_cursor": null})), None);
    let exchange = Exchange {
        url: "https://shop.test/items?offset=10&size=2".into(),
        ..get("/", json!({"data": [1, 2]}))
    };
    let (spec, _) = compile("shop", &[exchange], &clues());
    let items = &spec.endpoints["items"];
    let filled = values(items, &Map::new()).unwrap_or_default();
    assert_eq!(
        next(items, &filled, &json!({"data": [1, 2]})),
        Some(args(json!({"offset": 12})))
    );
}

#[test]
fn kept_apis_round_trip_and_merge() {
    let directory = tempfile::tempdir().unwrap();
    let (spec, _) = compile("My Shop", &shop(), &clues());
    assert_eq!(
        library::keep_spec_in(directory.path(), &spec),
        Ok("my-shop".into())
    );
    let loaded = library::load_from(directory.path(), "my shop");
    assert_eq!(loaded.as_ref().ok().and_then(Option::as_ref), Some(&spec));
    let listed = library::list_in(directory.path(), Some("https://www.shop.test/x"));
    assert_eq!(listed.apis.len(), 1);
    assert!(
        library::list_in(directory.path(), Some("https://other.test"))
            .apis
            .is_empty()
    );
    let (extra, _) = compile(
        "My Shop",
        &[get("/api/v1/categories", json!([{"name": "lamps"}]))],
        &clues(),
    );
    let merged = merged(spec, extra);
    assert_eq!(merged.endpoints.len(), 5);
    assert_eq!(
        merged.endpoints["categories"]
            .params
            .values()
            .map(|p| p.location)
            .collect::<Vec<_>>(),
        Vec::<ApiLocation>::new()
    );
}

#[test]
fn page_tokens_come_from_meta_and_input_tags() {
    let html = r#"<html><head><META property="og:x" content='a'><meta name="csrf-token" content="t&amp;k&#x21;"/></head>
<body><form><input type=hidden name=_token value=abc123><input name="q"></form></body></html>"#;
    let meta = |name: &str| ApiTokenSource::Meta(name.to_owned());
    let input = |name: &str| ApiTokenSource::Input(name.to_owned());
    assert_eq!(
        super::page_token(html, &meta("csrf-token")).as_deref(),
        Some("t&k!")
    );
    assert_eq!(super::page_token(html, &meta("og:x")).as_deref(), Some("a"));
    assert_eq!(
        super::page_token(html, &input("_token")).as_deref(),
        Some("abc123")
    );
    assert_eq!(super::page_token(html, &input("q")).as_deref(), Some(""));
    assert_eq!(super::page_token(html, &meta("missing")), None);
}

fn exported() -> eoka_protocol::ApiSpec {
    let mut exchanges = shop();
    for (operation, body) in [("SearchProducts", r#"{"q":"lamp"}"#), ("Cart", "{}")] {
        exchanges.push(post(
            "/graphql",
            &[("content-type", "application/json")],
            &format!(r#"{{"operationName":"{operation}","query":"query {operation} {{ a }}","variables":{body}}}"#),
            json!({"data": {"products": [{"id": 1, "note": null}]}}),
        ));
    }
    exchanges.push(Exchange {
        url: "https://api.shop.test/v2/items?offset=0".into(),
        ..get("/", json!({"data": [1, 2, 3]}))
    });
    compile("shop", &exchanges, &clues()).0
}

#[test]
fn openapi_export_keeps_params_tokens_bodies_and_other_origins() {
    let document: Value = serde_json::from_str(&render(
        &exported(),
        eoka_protocol::ApiExportFormat::Openapi,
    ))
    .unwrap_or_default();
    assert_eq!(document["openapi"], "3.1.0");
    assert_eq!(document["servers"][0]["url"], SITE);
    let paths = &document["paths"];
    assert_eq!(paths["/graphql"]["post"]["operationId"], "cart");
    assert_eq!(
        paths["/graphql#search_products"]["post"]["operationId"],
        "search_products"
    );
    assert_eq!(
        paths["/v2/items"]["servers"][0]["url"],
        "https://api.shop.test"
    );
    let search = &paths["/api/v1/search"]["get"];
    let params: Vec<(&str, bool)> = search["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|param| {
            (
                param["name"].as_str().unwrap_or_default(),
                param["required"] == true,
            )
        })
        .collect();
    assert_eq!(params, [("limit", false), ("page", false), ("q", true)]);
    assert_eq!(search["parameters"][0]["schema"]["default"], 5);
    assert_eq!(search["security"], json!([]));
    assert_eq!(
        search["responses"]["200"]["content"]["application/json"]["schema"]["required"],
        json!(["items", "total"])
    );
    let cart = &paths["/api/v1/cart"]["post"];
    assert_eq!(
        cart["requestBody"]["content"]["application/json"]["schema"]["required"],
        json!(["product_id"])
    );
    assert_eq!(
        cart["security"],
        json!([{"header_authorization": [], "header_x-csrf-token": [], "header_x-xsrf-token": []}])
    );
    let schemes = &document["components"]["securitySchemes"];
    assert_eq!(schemes["header_authorization"]["scheme"], "bearer");
    assert_eq!(
        schemes["header_x-xsrf-token"],
        json!({"type": "apiKey", "in": "header", "name": "x-xsrf-token", "description": "Read from the site's `XSRF-TOKEN` cookie."})
    );
}

#[test]
fn typescript_export_types_each_endpoint_and_calls_it_through_eoka() {
    let module = render(&exported(), eoka_protocol::ApiExportFormat::Typescript);
    for line in [
        "import type { CallOptions, CatalogOperations } from \"@cbxss/eoka\";",
        "export type SearchArgs = { limit?: number; page?: number; q: string };",
        "export type PostCartArgs = { product_id: number; quantity?: number };",
        "export type ProductReviewsData = {\n  next_cursor: string | null;\n  reviews: Array<{\n    stars: number;\n  }>;\n};",
        "export function shopApi(ops: Pick<CatalogOperations, \"apiCall\">) {",
        "    const result = await ops.apiCall({ name: \"shop\", endpoint, args }, options);",
        "    search: (args: SearchArgs, options?: CallOptions) => call<SearchData, SearchArgs>(\"search\", args, options),",
        "    cart: (args: CartArgs = {}, options?: CallOptions) => call<CartData, CartArgs>(\"cart\", args, options),",
    ] {
        assert!(module.contains(line), "missing {line:?} in\n{module}");
    }
}

#[test]
fn typescript_names_survive_odd_endpoint_and_param_names() {
    let mut spec = exported();
    let mut endpoint = spec.endpoints["search"].clone();
    endpoint.params = [(
        "filter[size]".to_owned(),
        eoka_protocol::ApiParam {
            location: ApiLocation::Query,
            kind: ApiType::String,
            required: true,
            default: None,
            example: None,
        },
    )]
    .into();
    spec.endpoints = [("2fa_check".to_owned(), endpoint)].into();
    spec.name = "my-shop".into();
    let module = render(&spec, eoka_protocol::ApiExportFormat::Typescript);
    assert!(module.contains("export type Endpoint2faCheckArgs = { \"filter[size]\": string };"));
    assert!(module.contains("export function myShopApi("));
    assert!(module.contains("    endpoint2faCheck: (args: Endpoint2faCheckArgs, "));
}

fn sent(exchange: &Exchange, given: Value) -> (Prepared, Vec<String>) {
    let (spec, warnings) = compile("shop", std::slice::from_ref(exchange), &clues());
    let endpoint = spec.endpoints.values().next().unwrap();
    let filled = values(endpoint, &args(given)).unwrap();
    (prepare(&spec, endpoint, &filled, &[]).unwrap(), warnings)
}

#[test]
fn a_call_keeps_the_path_as_the_page_wrote_it() {
    for (path, given) in [
        ("/api/items/", json!({})),
        ("/api/items/7/", json!({"item_id": 7})),
        ("/projects/group%2Fproject/issues", json!({})),
        ("/npm/a%3Fb%23c/100%25", json!({})),
        (
            "/projects/group%2Fproject/12",
            json!({"group_project_id": 12}),
        ),
        ("/", json!({})),
    ] {
        let (prepared, _) = sent(&get(path, json!({})), given);
        assert_eq!(prepared.url, format!("{SITE}{path}"));
    }
    let (spec, _) = compile("shop", &[get("/api/items/7/", json!({}))], &clues());
    assert_eq!(spec.endpoints["get_item"].path, "/api/items/{item_id}/");
}

#[test]
fn a_param_sent_several_times_is_a_list() {
    let exchanges = [
        get("/api/items?tag=a&tag=2&sort=up", json!({})),
        get("/api/items?tag=c&sort=up", json!({})),
    ];
    let (spec, _) = compile("shop", &exchanges, &clues());
    let items = &spec.endpoints["items"];
    assert_eq!(items.params["tag"].kind, ApiType::Array);
    let url = |given: Value| {
        let filled = values(items, &args(given)).unwrap();
        prepare(&spec, items, &filled, &[]).unwrap().url
    };
    let all = format!("{SITE}/api/items?sort=up&tag=a&tag=2");
    assert_eq!(url(json!({})), all);
    let one = format!("{SITE}/api/items?sort=up&tag=x");
    assert_eq!(url(json!({"tag": ["x"]})), one);

    let form = post(
        "/save",
        &[("content-type", "application/x-www-form-urlencoded")],
        "color=red&color=blue&name=x",
        json!({}),
    );
    let (prepared, _) = sent(&form, json!({}));
    let body = "color=red&color=blue&name=x";
    assert_eq!(prepared.body.as_deref(), Some(body));
}

#[test]
fn an_id_in_the_path_and_in_the_body_are_two_params() {
    let json_type = [("content-type", "application/json")];
    let update = post(
        "/api/orders/7",
        &json_type,
        r#"{"order_id":7,"note":"x"}"#,
        json!({}),
    );
    let (prepared, _) = sent(&update, json!({"path_order_id": 8, "order_id": 9}));
    assert_eq!(prepared.url, format!("{SITE}/api/orders/8"));
    let body = r#"{"note":"x","order_id":9}"#;
    assert_eq!(prepared.body.as_deref(), Some(body));

    let twice = post("/api/save?draft=1", &json_type, r#"{"draft":2}"#, json!({}));
    let (prepared, warnings) = sent(&twice, json!({}));
    assert_eq!(prepared.url, format!("{SITE}/api/save?draft=1"));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn a_field_that_was_null_once_keeps_its_type() {
    let json_type = [("content-type", "application/json")];
    let save = |body| post("/api/save", &json_type, body, json!({}));
    let exchanges = [save(r#"{"parent":null}"#), save(r#"{"parent":5}"#)];
    let (spec, _) = compile("shop", &exchanges, &clues());
    let parent = &spec.endpoints["post_save"].params["parent"];
    assert_eq!(parent.kind, ApiType::Integer);
}

#[test]
fn an_echoed_page_size_or_total_is_not_a_cursor() {
    let page = |n: u64| {
        get(
            &format!("/api/items?page={n}&per_page=2&q=lamp"),
            json!({"page": n, "per_page": 2, "q": "lamp", "total_pages": 3,
                "facets": ["a", "b", "c"], "items": [n * 10, n * 10 + 1]}),
        )
    };
    for captured in [vec![page(1), page(2), page(3)], vec![page(1)]] {
        let (spec, _) = compile("shop", &captured, &clues());
        let paging = spec.endpoints["items"].pagination.clone().unwrap();
        assert_eq!(paging.kind, ApiPageKind::Page);
        assert_eq!(paging.param, "page");
        assert_eq!(paging.next.as_deref(), Some("/items"));
    }
    let (spec, _) = compile("shop", &[page(1)], &clues());
    let items = &spec.endpoints["items"];
    let filled = values(items, &args(json!({"q": "lamp"}))).unwrap();
    let last = json!({"facets": ["a", "b", "c"], "items": []});
    assert_eq!(next(items, &filled, &last), None);
}

#[test]
fn paging_follows_the_items_rather_than_a_longer_list_of_facets() {
    let facets = json!([{"name": "red", "count": 3}, {"name": "blue", "count": 1}, {"name": "oak", "count": 2}]);
    let listed = Exchange {
        url: "https://shop.test/items?page=1".into(),
        ..get(
            "/",
            json!({"facets": facets, "items": [{"id": 1}, {"id": 2}]}),
        )
    };
    let (spec, _) = compile("shop", &[listed], &clues());
    let items = &spec.endpoints["items"];
    let filled = values(items, &Map::new()).unwrap_or_default();
    let page = json!({"facets": facets, "items": [{"id": 3}]});
    assert_eq!(next(items, &filled, &page), Some(args(json!({"page": 2}))));
    let last = json!({"facets": facets, "items": []});
    assert_eq!(next(items, &filled, &last), None);
}

#[test]
fn paging_ends_when_a_page_repeats_the_one_before_whatever_list_it_follows() {
    let listed = Exchange {
        url: "https://shop.test/items?page=1".into(),
        ..get(
            "/",
            json!({"brands": [{"name": "a"}, {"name": "b"}], "rows": [{"sku": 1}]}),
        )
    };
    let (spec, _) = compile("shop", &[listed], &clues());
    let items = &spec.endpoints["items"];
    let walks = super::request::Walks::default();
    let page = |number: u64| {
        let rows = (number <= 3).then(|| json!({ "sku": number }));
        let brands = json!([{"name": "a"}, {"name": "b"}]);
        let data = json!({"brands": brands, "rows": Vec::from_iter(rows), "page": number});
        let filled = values(items, &args(json!({ "page": number }))).unwrap();
        walks.next("shop", items, &filled, &data)
    };
    for number in 1..=4 {
        assert_eq!(page(number), Some(args(json!({"page": number + 1}))));
    }
    assert_eq!(page(4), Some(args(json!({"page": 5}))), "asked again");
    assert_eq!(page(5), None);
}

#[test]
fn a_cursor_that_names_its_own_page_ends_the_paging() {
    let (spec, _) = compile("shop", &shop(), &clues());
    let reviews = &spec.endpoints["product_reviews"];
    let walks = super::request::Walks::default();
    let after = |cursor: &str| {
        let filled = args(json!({"product_id": 101, "cursor": "c6"}));
        let filled = values(reviews, &filled).unwrap();
        walks.next(
            "shop",
            reviews,
            &filled,
            &json!({"reviews": [], "next_cursor": cursor}),
        )
    };
    assert!(after("c7").is_some());
    assert_eq!(after("c6"), None);
}

#[test]
fn a_misspelled_api_is_answered_without_reading_the_others() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("shop.yaml"), "name: [").unwrap();
    std::fs::write(directory.path().join("notes.txt"), "").unwrap();
    let missing = library::load_named(directory.path(), "shpo").unwrap_err();
    assert!(missing.ends_with("kept APIs: shop"), "{missing}");
}
