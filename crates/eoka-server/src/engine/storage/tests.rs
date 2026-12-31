use super::*;

fn saved_state_with_storage(url: &str) -> SavedState {
    SavedState {
        url: url.into(),
        cookies: Vec::new(),
        local_storage: HashMap::from([("auth".into(), "ok".into())]),
        session_storage: HashMap::from([("flow".into(), "booking".into())]),
        user_agent: String::new(),
        saved_at: String::new(),
    }
}

#[test]
fn state_restore_reload_only_for_web_origins() {
    assert!(state_url_can_reload("https://www.recreation.gov/"));
    assert!(state_url_can_reload("http://127.0.0.1:3000/"));
    assert!(!state_url_can_reload(""));
    assert!(!state_url_can_reload("about:blank"));
    assert!(!state_url_can_reload("data:text/html,hello"));
}

#[test]
fn atomic_open_state_resolves_relative_url_to_saved_origin() {
    let saved = saved_state_with_storage("https://www.recreation.gov/");

    assert_eq!(
        resolve_open_url_for_state("/camping/campsites/71576", Some(&saved)).unwrap(),
        "https://www.recreation.gov/camping/campsites/71576"
    );
    assert_eq!(
        resolve_open_url_for_state("https://other.test/path", Some(&saved)).unwrap(),
        "https://other.test/path"
    );
}

#[test]
fn urls_chrome_cannot_open_are_refused_before_navigating() {
    for url in [
        "https://example.com/",
        "about:blank",
        "data:text/html,hi",
        "file:///tmp/a.html",
    ] {
        assert!(checked_navigation_url(url).is_ok(), "{url}");
    }
    for (url, says) in [
        ("notaurl", "is not a URL"),
        ("localhost:8811/x", "pass http://localhost:8811/x"),
        ("JavaScript:alert(1)", "javascript: URLs"),
    ] {
        let error = checked_navigation_url(url).unwrap_err();
        assert!(error.message.contains(says), "{url}: {}", error.message);
        let code = error
            .data
            .and_then(|data| data.detail)
            .map(|detail| detail.code);
        assert_eq!(code.as_deref(), Some("invalid_input"), "{url}");
    }
}

#[test]
fn atomic_open_state_rejects_relative_url_without_saved_origin() {
    let saved = saved_state_with_storage("about:blank");

    assert!(resolve_open_url_for_state("/deep", None).is_err());
    assert!(resolve_open_url_for_state("/deep", Some(&saved)).is_err());
}

#[test]
fn atomic_open_state_primes_only_same_origin_open() {
    let saved = saved_state_with_storage("https://www.recreation.gov/cart");

    assert!(state_should_prime_open(
        &saved,
        "https://www.recreation.gov/camping/campsites/71576"
    ));
    assert!(!state_should_prime_open(
        &saved,
        "https://www.example.com/camping/campsites/71576"
    ));
}

#[test]
fn storage_seed_js_sets_saved_storage_before_navigation_scripts() {
    let saved = saved_state_with_storage("https://www.recreation.gov/");
    let js = build_storage_seed_js(&saved).unwrap();

    assert!(js.contains("location.origin !== \"https://www.recreation.gov\""));
    assert!(js.contains("localStorage.setItem(k,v)"));
    assert!(js.contains("sessionStorage.setItem(k,v)"));
    assert!(js.contains(r#"JSON.parse("{\"auth\":\"ok\"}")"#), "{js}");
    assert!(
        js.contains(r#"JSON.parse("{\"flow\":\"booking\"}")"#),
        "{js}"
    );
}

#[test]
fn a_cookie_that_would_break_its_header_is_refused_before_chrome() {
    assert!(check_cookie("sid", "abc 123").is_ok());
    for (name, value) in [
        ("", "x"),
        ("a=b", "x"),
        ("a;b", "x"),
        ("sid", "a;b"),
        ("sid", "a\nb"),
    ] {
        assert!(check_cookie(name, value).is_err(), "{name:?}={value:?}");
    }
}

#[test]
fn storage_on_a_page_without_web_storage_says_so() {
    let denied = ServerError::new(
        eoka_protocol::sidecar::ErrorCode::Internal,
        "CDP error: JavaScript error: SecurityError: Failed to read the 'localStorage' property from 'Window': Access is denied for this document.",
    );
    let error = no_web_storage(denied);
    let code = error
        .data
        .and_then(|data| data.detail)
        .map(|detail| detail.code);
    assert_eq!(code.as_deref(), Some("precondition_failed"));
    assert!(error.message.contains("open an http(s) page"));
    let other = ServerError::new(eoka_protocol::sidecar::ErrorCode::Internal, "boom");
    assert_eq!(no_web_storage(other).message, "boom");
}
