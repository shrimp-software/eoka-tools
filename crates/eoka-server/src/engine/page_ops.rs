use std::future::{Future, IntoFuture as _};
use std::time::Duration;

use base64::Engine as _;
use eoka::{Expectation, LocatorSpec, MouseButton, Page};
use eoka_protocol::sidecar::{ErrorCode, ServerError};
use eoka_protocol::{
    Answer, AttributeValue, CaptchaTurnstileResult, EmulateArgs, Existence, FrameSummary,
    InlineScreenshot, PageInfo, Reply, Request, ScreenshotArgs, ScreenshotFile, ScreenshotResult,
    ShadowClick, Viewport, WaitArgs, WaitSelectorState,
};
use serde_json::{json, Value};

use crate::artifacts::StagedArtifact;

const REPLACED_DOCUMENT_LIMIT: Duration = Duration::from_secs(2);
const REPLACED_DOCUMENT_POLL: Duration = Duration::from_millis(10);

async fn from_one_document<T, F>(read: impl Fn() -> F) -> eoka::Result<T>
where
    F: Future<Output = eoka::Result<T>>,
{
    let started = tokio::time::Instant::now();
    loop {
        match read().await {
            Err(error)
                if started.elapsed() < REPLACED_DOCUMENT_LIMIT
                    && (error.code() == eoka::ErrorCode::TargetStale || navigated(&error)) => {}
            answer => return answer,
        }
        tokio::time::sleep(REPLACED_DOCUMENT_POLL).await;
    }
}

const LIGHT_MATCH: &str = include_str!("../js/light_match.js");
const LONGEST_LIGHT_VALUE: usize = 8 * 1024 * 1024;

async fn read_light_match(
    page: &Page,
    selector: &str,
    attribute: Option<&str>,
) -> eoka::Result<Option<AttributeValue>> {
    if LocatorSpec::from(selector) != LocatorSpec::css(selector) {
        return Ok(None);
    }
    let script = LIGHT_MATCH.trim_end();
    let arguments = json!([selector, attribute, LONGEST_LIGHT_VALUE]);
    let found = crate::page_context::evaluate_in_world(
        page.session(),
        page.target_id().as_str(),
        "eoka-read",
        &format!("{script}(...{arguments})"),
    )
    .await?;
    Ok(found.get("value").map(|value| AttributeValue {
        value: value.as_str().map(str::to_owned),
    }))
}

async fn element_text(page: &Page, selector: &str) -> eoka::Result<String> {
    if let Some(found) = read_light_match(page, selector, None).await? {
        return Ok(found.value.unwrap_or_default());
    }
    page.locator(selector).element().await?.text().await
}

async fn element_attribute(
    page: &Page,
    selector: &str,
    name: &str,
) -> eoka::Result<Option<String>> {
    if let Some(found) = read_light_match(page, selector, Some(name)).await? {
        return Ok(found.value);
    }
    let element = page.locator(selector).element().await?;
    element.get_attribute(name).await
}

async fn page_info(page: &Page) -> eoka::Result<PageInfo> {
    let (url, title) = tokio::try_join!(page.url(), page.title())?;
    Ok(PageInfo { url, title })
}

pub(super) async fn execute(page: &Page, request: Request) -> Answer {
    match request {
        Request::Text => Ok(Reply::text(page.text().await?)),
        Request::Content => Ok(Reply::text(page.content().await?)),
        Request::Info => Reply::json(page_info(page).await?),
        Request::GetText(args) => Ok(Reply::text(
            from_one_document(|| element_text(page, &args.selector)).await?,
        )),
        Request::GetAttribute(args) => {
            let value =
                from_one_document(|| element_attribute(page, &args.selector, &args.name)).await?;
            Reply::json(AttributeValue { value })
        }
        Request::Exists(args) => Reply::json(Existence {
            exists: page
                .locator(LocatorSpec::css(&args.selector))
                .exists()
                .await?,
        }),
        Request::Frames => {
            let frames: Vec<FrameSummary> = page
                .frames()
                .await?
                .into_iter()
                .map(|frame| FrameSummary {
                    id: frame.info.id.into(),
                    url: frame.info.url,
                    name: frame.info.name,
                })
                .collect();
            Reply::json(frames)
        }
        Request::ClickShadow(args) => {
            let spec = match args.frame_id.as_deref() {
                Some(frame_id) => LocatorSpec::css(&args.selector).in_frame(frame_id),
                None => LocatorSpec::css(&args.selector),
            };
            let locator = page.locator(spec);
            crate::capture::painting(
                page,
                locator
                    .click()
                    .timeout(Duration::from_millis(args.timeout_ms.max(1)))
                    .into_future(),
            )
            .await?;
            let (x, y) = match locator.all().await?.first() {
                Some(element) => element
                    .bounding_box()
                    .await?
                    .map_or((0.0, 0.0), |bounds| bounds.center()),
                None => (0.0, 0.0),
            };
            let frame_id = match args.frame_id {
                Some(frame_id) => frame_id,
                None => page
                    .frames()
                    .await?
                    .into_iter()
                    .next()
                    .map(|frame| frame.info.id.into_string())
                    .unwrap_or_default(),
            };
            Reply::json(ShadowClick {
                frame_id,
                selector: args.selector,
                x,
                y,
            })
        }
        Request::MouseDown(args) => {
            page.mouse()
                .down(args.x, args.y, button(args.button))
                .await?;
            Ok(Reply::text("Mouse button held"))
        }
        Request::MouseMove(args) => {
            crate::capture::painting(page, page.mouse().move_to(args.x, args.y)).await?;
            Ok(Reply::text("Mouse moved"))
        }
        Request::MouseUp(args) => {
            page.mouse().up(args.x, args.y, button(args.button)).await?;
            Ok(Reply::text("Mouse button released"))
        }
        Request::KeyDown(args) => {
            page.keyboard().down(&args.key).await?;
            Ok(Reply::text(format!("Held {}", args.key)))
        }
        Request::KeyUp(args) => {
            page.keyboard().up(&args.key).await?;
            Ok(Reply::text(format!("Released {}", args.key)))
        }
        Request::ReleaseAllInputs => {
            page.release_all_inputs().await?;
            Ok(Reply::text("Released all held inputs"))
        }
        Request::CaptchaTurnstile(args) => {
            let receipt =
                crate::cloudflare::solve_turnstile(page, Duration::from_millis(args.timeout_ms))
                    .await?;
            Reply::json(CaptchaTurnstileResult {
                tab_id: page.target_id().to_string(),
                clicks: receipt.clicks,
                elapsed_ms: receipt.elapsed.as_millis() as u64,
            })
        }
        other => Err(ServerError::internal(format!(
            "{} does not run on a page alone",
            other.cmd()
        ))),
    }
}

pub(super) async fn screenshot(
    page: &Page,
    args: &ScreenshotArgs,
) -> Result<ScreenshotResult, ServerError> {
    args.validate()?;
    let options = args.options();
    publish_screenshot(args, async {
        Ok(crate::capture::screenshot(page, &options).await?)
    })
    .await
}

const SCREENSHOT_PREFIX: &str = "eoka-screenshot-";
const OLD_SCREENSHOT: std::time::Duration = std::time::Duration::from_hours(24);

fn default_screenshot_path(extension: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir();
    remove_old_screenshots(&directory, OLD_SCREENSHOT);
    directory.join(format!(
        "{SCREENSHOT_PREFIX}{}.{extension}",
        uuid::Uuid::new_v4()
    ))
}

fn remove_old_screenshots(directory: &std::path::Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(SCREENSHOT_PREFIX));
        let old = entry.metadata().is_ok_and(|metadata| {
            metadata.is_file()
                && metadata
                    .modified()
                    .is_ok_and(|modified| modified.elapsed().is_ok_and(|elapsed| elapsed > age))
        });
        if ours && old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub(super) async fn publish_screenshot(
    args: &ScreenshotArgs,
    capture: impl Future<Output = Result<Vec<u8>, ServerError>>,
) -> Result<ScreenshotResult, ServerError> {
    if args.inline {
        return inline_screenshot(&capture.await?);
    }
    let output = if let Some(path) = args.output.as_deref() {
        std::path::absolute(path).map_err(|error| ServerError::invalid_params(error.to_string()))?
    } else {
        default_screenshot_path(args.extension())
    };
    let mut staging = StagedArtifact::prepare(&output.to_string_lossy())
        .await
        .map_err(super::super::artifacts::FileFailure::server_error)?;
    let bytes = match capture.await {
        Ok(bytes) => bytes,
        Err(mut error) => {
            error.data.get_or_insert_with(Default::default).partial_path =
                Some(staging.partial_path());
            if let Err(cleanup) = staging.abandon().await {
                error
                    .message
                    .push_str(&format!("; local file cleanup failed: {}", cleanup.message));
            }
            return Err(error);
        }
    };
    for chunk in bytes.chunks(65_536) {
        staging
            .write(chunk)
            .await
            .map_err(super::super::artifacts::FileFailure::server_error)?;
    }
    let size = bytes.len();
    drop(bytes);
    staging
        .seal()
        .await
        .map_err(super::super::artifacts::FileFailure::server_error)?;
    let mime_type = args.mime_type();
    let artifact = tokio::task::spawn_blocking(move || staging.publish(mime_type, None))
        .await
        .map_err(|error| ServerError::internal(error.to_string()))?
        .map_err(super::super::artifacts::FileFailure::server_error)?;
    Ok(ScreenshotResult::File(ScreenshotFile {
        path: artifact.path,
        size,
        mime_type: artifact.mime_type,
        bytes: artifact.bytes,
        elements: None,
    }))
}

fn inline_screenshot(bytes: &[u8]) -> Result<ScreenshotResult, ServerError> {
    if bytes.len() > eoka_protocol::sidecar::MAX_SCREENSHOT_BYTES {
        return Err(ServerError::new(
            ErrorCode::ScreenshotTooLarge,
            "screenshot exceeds the 16 MiB inline limit; write it to a file with output instead",
        ));
    }
    Ok(ScreenshotResult::Inline(InlineScreenshot {
        data_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        elements: None,
    }))
}

pub(super) async fn viewport(page: &Page, args: &EmulateArgs) -> Answer {
    if args.reset {
        page.set_viewport(None).await?;
        disable_touch(page).await;
        return Ok(Reply::text("Device emulation cleared"));
    }
    eoka_protocol::sidecar::validate_viewport(args.width, args.height, args.dpr)?;
    page.set_viewport(Some(
        eoka::Viewport::new(args.width, args.height).scaled(args.dpr),
    ))
    .await?;
    disable_touch(page).await;
    Reply::json(Viewport {
        width: args.width,
        height: args.height,
        dpr: args.dpr,
        mobile: false,
    })
}

async fn disable_touch(page: &Page) {
    let _ = page
        .session()
        .send::<_, Value>(
            "Emulation.setTouchEmulationEnabled",
            &json!({ "enabled": false }),
        )
        .await;
}

fn button(button: eoka_protocol::MouseButton) -> MouseButton {
    match button {
        eoka_protocol::MouseButton::Left => MouseButton::Left,
        eoka_protocol::MouseButton::Middle => MouseButton::Middle,
        eoka_protocol::MouseButton::Right => MouseButton::Right,
        eoka_protocol::MouseButton::Back => MouseButton::Back,
        eoka_protocol::MouseButton::Forward => MouseButton::Forward,
    }
}

fn check_wait(args: &WaitArgs) -> Result<(), ServerError> {
    let conditions = [
        args.ms.is_some(),
        args.expect.is_some(),
        args.text.is_some(),
        args.url.is_some(),
        args.selector.is_some(),
        args.load.is_some() || args.network_idle.is_some(),
    ];
    if conditions.into_iter().filter(|given| *given).count() > 1 {
        return Err(ServerError::invalid_params(
            "wait takes one condition: ms, expect, text, url, selector or load; run one wait per condition",
        ));
    }
    for (name, given) in [
        ("text", &args.text),
        ("url", &args.url),
        ("selector", &args.selector),
    ] {
        if given
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
        {
            return Err(ServerError::invalid_params(format!(
                "wait {name} is blank, which every page matches; give the {name} to wait for"
            )));
        }
    }
    if let Some(load) = args.load.as_deref() {
        if !matches!(
            load.to_ascii_lowercase().as_str(),
            "networkidle" | "network_idle" | "idle"
        ) {
            return Err(ServerError::invalid_params(format!(
                "load waits for network idle and takes networkidle, not {load:?}"
            )));
        }
    }
    Ok(())
}

pub(crate) fn another_call_may_satisfy(args: &WaitArgs) -> bool {
    match &args.expect {
        Some(expect) => !matches!(expect, Expectation::NetworkIdle { .. }),
        None => args.text.is_some() || args.url.is_some() || args.selector.is_some(),
    }
}

async fn looked_at(page: &Page) -> bool {
    let _ = page.locator(LocatorSpec::css("html")).state().await;
    true
}

pub(super) async fn wait(page: &Page, args: &WaitArgs, turn: &crate::runtime::Turn) -> Answer {
    check_wait(args)?;
    let satisfied = until_satisfied(page, args);
    if another_call_may_satisfy(args) {
        turn.leave_once_wanted(satisfied, looked_at(page)).await
    } else {
        satisfied.await
    }
}

async fn until_satisfied(page: &Page, args: &WaitArgs) -> Answer {
    if let Some(ms) = args.ms {
        let ms = ms.min(30_000);
        tokio::time::sleep(Duration::from_millis(ms)).await;
        return Ok(Reply::text(format!("Waited {ms}ms")));
    }
    let timeout = args.timeout.unwrap_or(10_000);
    let timeout_duration = Duration::from_millis(timeout);
    if let Some(expect) = args.expect.as_ref() {
        page.wait_until(expect.clone())
            .timeout(timeout_duration)
            .await?;
        return Ok(Reply::text("Readiness condition satisfied"));
    }
    if let Some(text) = args.text.as_deref() {
        until_shown(page, &LocatorSpec::text(text), true, timeout, || {
            format!("Element with text '{text}' not found within {timeout}ms")
        })
        .await?;
        return Ok(Reply::text(format!("Text \"{text}\" appeared")));
    }
    if let Some(url) = args.url.as_deref() {
        page.wait_until(Expectation::url_contains(url))
            .timeout(timeout_duration)
            .await?;
        return Ok(Reply::text(format!("URL matched \"{url}\"")));
    }
    if let Some(selector) = args.selector.as_deref() {
        let outcome = match args.state.unwrap_or_default() {
            WaitSelectorState::Attached => {
                attached(page, selector, timeout).await?;
                "attached"
            }
            WaitSelectorState::Visible => {
                until_shown(page, &LocatorSpec::css(selector), true, timeout, || {
                    format!("Element '{selector}' not visible within {timeout}ms")
                })
                .await?;
                "visible"
            }
            WaitSelectorState::Hidden => {
                until_shown(page, &LocatorSpec::css(selector), false, timeout, || {
                    format!("Element '{selector}' still visible after {timeout}ms")
                })
                .await?;
                "hidden"
            }
        };
        return Ok(Reply::text(format!("\"{selector}\" is {outcome}")));
    }
    if let Some(quiet) = args.network_idle {
        page.wait_until(eoka::Expectation::network_idle(Duration::from_millis(
            quiet,
        )))
        .timeout(timeout_duration)
        .await?;
        return Ok(Reply::text("Network idle"));
    }
    if args.load.is_some() {
        crate::settle::quiet_or_settled(page, LOAD_QUIET, timeout_duration).await?;
        return Ok(Reply::text("Network idle"));
    }
    Err(ServerError::invalid_params(
        "wait needs a condition: ms, expect, text, url, selector or load",
    ))
}

const LOAD_QUIET: Duration = Duration::from_millis(500);
const NAVIGATION_RETRY: Duration = Duration::from_millis(100);
const ATTACHED_POLL: Duration = Duration::from_millis(50);

const MANY_MATCHES_POLL: Duration = Duration::from_millis(100);
const MATCHES_LOOKED_AT: usize = 50;

async fn until_shown(
    page: &Page,
    target: &LocatorSpec,
    shown: bool,
    timeout: u64,
    missed: impl Fn() -> String,
) -> Result<(), ServerError> {
    let expectation = if shown {
        Expectation::visible(target.clone())
    } else {
        Expectation::hidden(target.clone())
    };
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let waited = across_navigations(
            left.as_millis() as u64,
            &missed,
            || request_new_document(page),
            |left| {
                page.wait_until(expectation.clone())
                    .timeout(left)
                    .into_future()
            },
        )
        .await;
        match waited {
            Err(error) if error.detail().code == eoka::ErrorCode::AmbiguousTarget.as_str() => {
                if any_shown(page, target)
                    .await
                    .is_ok_and(|any| any == Some(shown))
                {
                    return Ok(());
                }
            }
            waited => return waited.map(drop),
        }
        tokio::time::sleep(MANY_MATCHES_POLL).await;
    }
}

async fn any_shown(page: &Page, target: &LocatorSpec) -> eoka::Result<Option<bool>> {
    let matches = page.locator(target.clone()).count().await?;
    for index in 0..matches.min(MATCHES_LOOKED_AT) {
        let state = page.locator(target.clone()).nth(index).state().await?;
        if state.is_some_and(|state| state.visible) {
            return Ok(Some(true));
        }
    }
    Ok((matches <= MATCHES_LOOKED_AT).then_some(false))
}

async fn attached(page: &Page, selector: &str, timeout: u64) -> Result<(), ServerError> {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout);
    loop {
        match page.locator(LocatorSpec::css(selector)).exists().await {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(error) if navigated(&error) => request_new_document(page).await,
            Err(error) => return Err(error.into()),
        }
        if tokio::time::Instant::now() + ATTACHED_POLL >= deadline {
            return Err(timed_out(format!(
                "Element '{selector}' not found within {timeout}ms"
            )));
        }
        tokio::time::sleep(ATTACHED_POLL).await;
    }
}

fn timed_out(message: String) -> ServerError {
    ServerError::coded(eoka_protocol::DetailCode::Timeout, message)
}

async fn across_navigations<T, Fut, Recovered>(
    timeout: u64,
    missed: impl FnOnce() -> String,
    recover: impl Fn() -> Recovered,
    wait: impl Fn(Duration) -> Fut,
) -> Result<T, ServerError>
where
    Fut: Future<Output = eoka::Result<T>>,
    Recovered: Future<Output = ()>,
{
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Err(timed_out(missed()));
        }
        match wait(left).await {
            Err(error) if navigated(&error) => {
                tokio::time::sleep(NAVIGATION_RETRY).await;
                recover().await;
            }
            Err(error) if error.receipt().is_none() && error.code() == eoka::ErrorCode::Timeout => {
                return Err(timed_out(missed()))
            }
            result => return result.map_err(ServerError::from),
        }
    }
}

async fn request_new_document(page: &Page) {
    let _ = page
        .session()
        .send::<_, Value>("DOM.getDocument", &json!({ "depth": 0 }))
        .await;
}

fn navigated(error: &eoka::Error) -> bool {
    error.cdp_context().is_some()
        && [
            "Cannot find context with specified id",
            "Execution context was destroyed",
            "Inspected target navigated or closed",
        ]
        .iter()
        .any(|text| error.message().contains(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_day_old_default_screenshots_are_removed() {
        let directory =
            std::env::temp_dir().join(format!("eoka-shots-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let shot = directory.join(format!("{SCREENSHOT_PREFIX}a.png"));
        let mine = directory.join("mine.png");
        std::fs::write(&shot, b"png").unwrap();
        std::fs::write(&mine, b"png").unwrap();
        remove_old_screenshots(&directory, std::time::Duration::from_hours(1));
        assert!(shot.exists());
        remove_old_screenshots(&directory, std::time::Duration::ZERO);
        assert!(!shot.exists());
        assert!(mine.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_wait_takes_one_known_condition() {
        let args = |text: Option<&str>, url: Option<&str>, load: Option<&str>| WaitArgs {
            text: text.map(Into::into),
            url: url.map(Into::into),
            load: load.map(Into::into),
            ..WaitArgs::default()
        };
        assert!(check_wait(&args(Some("Done"), None, None)).is_ok());
        assert!(check_wait(&args(None, None, Some("networkidle"))).is_ok());
        assert!(check_wait(&args(None, None, Some("NetworkIdle"))).is_ok());
        let both = check_wait(&args(Some("Done"), Some("/next"), None)).unwrap_err();
        assert!(both.message.contains("one condition"), "{}", both.message);
        for blank in [args(Some(" "), None, None), args(None, Some(""), None)] {
            let refused = check_wait(&blank).unwrap_err();
            assert!(refused.message.contains("blank"), "{}", refused.message);
        }
        let unknown = check_wait(&args(None, None, Some("domcontentloaded"))).unwrap_err();
        assert!(
            unknown.message.contains("networkidle"),
            "{}",
            unknown.message
        );
    }

    #[test]
    fn an_inline_screenshot_is_bounded_before_base64_expansion() {
        let bytes = vec![0; eoka_protocol::sidecar::MAX_SCREENSHOT_BYTES + 1];
        let error = inline_screenshot(&bytes).unwrap_err();
        assert_eq!(error.code, ErrorCode::ScreenshotTooLarge);
        assert!(error.message.contains("output"));
        let ScreenshotResult::Inline(value) =
            inline_screenshot(&bytes[..eoka_protocol::sidecar::MAX_SCREENSHOT_BYTES]).unwrap()
        else {
            panic!("an inline screenshot is inline");
        };
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(value.data_base64)
            .unwrap();
        assert_eq!(decoded.len(), eoka_protocol::sidecar::MAX_SCREENSHOT_BYTES);
    }

    #[tokio::test]
    async fn a_dom_wait_retries_a_poll_the_navigation_raced_until_its_deadline() {
        let raced = || {
            eoka::testing::cdp_error(
                "DOM.requestNode",
                -32000,
                "Cannot find context with specified id",
            )
        };
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let recovered = std::sync::atomic::AtomicUsize::new(0);
        let found = across_navigations(
            5000,
            || "missed".into(),
            || async {
                recovered.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            },
            |_| {
                let call = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                async move {
                    match call {
                        0 => Err(raced()),
                        _ => Ok(call),
                    }
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(found, 1);
        assert_eq!(recovered.load(std::sync::atomic::Ordering::SeqCst), 1);

        let started = std::time::Instant::now();
        let error = across_navigations(
            300,
            || "Element 'h1' not found within 300ms".into(),
            || async {},
            |_| async { Err::<(), _>(raced()) },
        )
        .await
        .unwrap_err();
        assert!(started.elapsed() >= Duration::from_millis(300));
        assert!(
            error.detail().code == "timeout"
                && error.message == "Element 'h1' not found within 300ms",
            "{error}"
        );

        let error = across_navigations(
            5000,
            || "missed".into(),
            || async {},
            |_| async {
                Err::<(), _>(eoka::testing::error(
                    eoka::ErrorCode::CdpError,
                    "SyntaxError: bad selector",
                ))
            },
        )
        .await
        .unwrap_err();
        assert_eq!(
            error.code,
            eoka_protocol::sidecar::ErrorCode::Cdp,
            "{error}"
        );
        assert!(!navigated(&eoka::testing::error(
            eoka::ErrorCode::ElementNotFound,
            "h1"
        )));
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_cut_off_by_a_new_document_runs_again_and_other_failures_do_not() {
        let gone = eoka::testing::cdp_error(
            "DOM.describeNode",
            -32000,
            "Cannot find context with specified id",
        );
        let stale = eoka::testing::error(eoka::ErrorCode::TargetStale, "replaced");
        let answers = std::cell::RefCell::new(vec![Ok("read"), Err(stale), Err(gone)]);
        let read = from_one_document(|| async { answers.borrow_mut().pop().unwrap() });
        assert_eq!(read.await.unwrap(), "read");

        let missing = eoka::testing::error(eoka::ErrorCode::ElementNotFound, "#p");
        let answers = std::cell::RefCell::new(vec![Ok("late"), Err(missing)]);
        let read = from_one_document(|| async { answers.borrow_mut().pop().unwrap() });
        assert_eq!(
            read.await.unwrap_err().code(),
            eoka::ErrorCode::ElementNotFound
        );
        assert_eq!(answers.borrow().len(), 1);
    }
}
