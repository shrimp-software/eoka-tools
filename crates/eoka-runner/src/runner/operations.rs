use super::executor::ExecutionContext;
use crate::{
    config::{
        actions::{Target, TryClickAnyAction},
        Action,
    },
    Error, Result,
};
use eoka::{Action as Core, ActionOptions, LocatorSpec, Page, TargetId};
use eoka_protocol::{
    ActionOutcome, ActionPerformArgs, ActionSettings, FrameSummary, OperationRecord,
    OperationState, ScriptFrame,
};
use eoka_server::script::{types_fast, Answers};
use futures_util::stream::{self, StreamExt};
use std::time::Duration;

const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const TARGET_UNAVAILABLE: &str = "target_unavailable";
const LOOKS_AT_ONCE: usize = 16;
const DISTANT_LOOK_ROUND_TRIPS: u32 = 10;

fn config_error(error: impl std::fmt::Display) -> Error {
    Error::Config(error.to_string())
}

fn locator(target: &Target) -> Result<LocatorSpec> {
    match (&target.selector, &target.text) {
        (Some(selector), None) => Ok(LocatorSpec::css(selector)),
        (None, Some(text)) => Ok(LocatorSpec::text(text)),
        _ => Err(Error::Config(
            "Exactly one selector or text target is required".into(),
        )),
    }
}

pub(crate) fn prepare(action: &Action) -> Result<(ActionPerformArgs, bool)> {
    let defaults = ActionSettings::default();
    let (action, settings, optional) = match action {
        Action::Perform(perform) => {
            if perform.dialog.is_some() {
                return Err(Error::Config(
                    "This perform step answers a JavaScript dialog (`dialog`), which only `eoka script run` replays; eoka-runner cannot answer dialogs".into(),
                ));
            }
            let mut request = perform.request.clone();
            if request.operation_id.is_empty() {
                request.operation_id = uuid::Uuid::new_v4().to_string();
            }
            return Ok((request, false));
        }
        Action::Goto(a) => (Core::navigate(a.url.clone()), &a.operation, false),
        Action::Back => (Core::back(), &defaults, false),
        Action::Forward => (Core::forward(), &defaults, false),
        Action::Reload => (Core::reload(), &defaults, false),
        Action::Click(a) => (
            Core::Click {
                target: locator(&a.target)?,
                pace: a.human.then_some(eoka::Pace::Human),
                count: eoka::ClickCount::Single,
            },
            &a.operation,
            false,
        ),
        Action::TryClick(a) => (Core::click(locator(&a.target)?), &a.operation, true),
        Action::Fill(a) => (
            Core::Fill {
                target: locator(&a.target)?,
                value: a.value.clone(),
                input_mode: a.input_mode,
            },
            &a.operation,
            false,
        ),
        Action::Type(a) => (
            Core::Type {
                target: Some(locator(&a.target)?),
                text: a.value.clone(),
                input_mode: a.input_mode,
            },
            &a.operation,
            false,
        ),
        Action::Clear(a) => (
            Core::Fill {
                target: locator(&a.target)?,
                value: String::new(),
                input_mode: None,
            },
            &a.operation,
            false,
        ),
        Action::Select(a) => (
            Core::Select {
                target: locator(&a.target)?,
                values: vec![a.value.clone()],
                by: eoka::OptionMatch::ValueOrLabel,
            },
            &a.operation,
            false,
        ),
        Action::PressKey(a) => (Core::PressKey { key: a.key.clone() }, &a.operation, false),
        Action::Hover(a) => (Core::hover(locator(&a.target)?), &a.operation, false),
        Action::ScrollTo(a) => (
            Core::ScrollIntoView {
                target: locator(&a.target)?,
            },
            &a.operation,
            false,
        ),
        _ => {
            return Err(Error::Config(format!(
                "{} is not a durable action",
                action.name()
            )))
        }
    };
    let mut options = ActionOptions::default()
        .with_timeout(Duration::from_millis(
            settings.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS),
        ))
        .with_expect(settings.expect.clone());
    if optional {
        options = options.fail_fast();
    }
    if let Some(timeout) = settings.timeout_ms {
        options.missing_target_ms = options.missing_target_ms.max(timeout);
    }
    Ok((
        ActionPerformArgs {
            operation_id: settings
                .operation_id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            action,
            options,
            exploratory: false,
        },
        optional,
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Verified,
    Sent,
}

enum Settled {
    Done { destination: Option<TargetId> },
    Missing(Box<OperationRecord>),
}

async fn settle(
    page: &Page,
    ctx: &ExecutionContext,
    id: &str,
    (mut action, options): (Core, ActionOptions),
    check: Check,
    wait_ms: u64,
) -> Result<Settled> {
    let (page, id) = (page.clone(), id.to_owned());
    if ctx.fast {
        eoka_server::script::hasten(&mut action);
    }
    let types_fast = ctx.fast && types_fast(&action);
    let record = match check {
        Check::Verified => {
            ctx.operations
                .submit(page, id.clone(), action, options)
                .await
        }
        Check::Sent => {
            ctx.operations
                .explore(page, id.clone(), action, options)
                .await
        }
    }
    .map_err(config_error)?;
    let id = id.as_str();
    let record = if matches!(record.state, OperationState::Running) {
        ctx.operations
            .wait(id, wait_ms)
            .await
            .map_err(config_error)?
    } else {
        record
    };
    if types_fast && record.dispatch_intent {
        tokio::time::sleep(eoka_server::script::AFTER_TYPING).await;
    }
    match record.outcome {
        ActionOutcome::VerifiedComplete => Ok(Settled::Done {
            destination: record
                .receipt
                .and_then(|receipt| receipt.destination_target_id),
        }),
        ActionOutcome::OutcomeUnknown
            if check == Check::Sent && record.dispatch_intent && record.error_code.is_none() =>
        {
            Ok(Settled::Done { destination: None })
        }
        ActionOutcome::NotDispatched
            if record.error_code.as_deref() == Some(TARGET_UNAVAILABLE) =>
        {
            Ok(Settled::Missing(Box::new(record)))
        }
        _ => Err(Error::Operation(Box::new(record))),
    }
}

const FRAME_POLL: std::time::Duration = std::time::Duration::from_millis(100);

const FALLBACK_WAIT_MS: u64 = 500;

fn target_missing(error: &Error) -> bool {
    matches!(error, Error::Operation(record)
        if record.outcome == ActionOutcome::NotDispatched
            && record.error_code.as_deref() == Some(TARGET_UNAVAILABLE))
}

pub(super) async fn perform(
    page: &Page,
    ctx: &ExecutionContext,
    request: ActionPerformArgs,
    frame: Option<&ScriptFrame>,
    fallback: &[LocatorSpec],
    row: &[String],
) -> Result<()> {
    let limit = Duration::from_millis(request.options.timeout_ms);
    let mut answers = ctx.answers.lock().await;
    answers.before(&request.action, limit).await;
    let frame_id = match frame {
        Some(frame) => Some(framed(page, frame, request.options.timeout_ms).await?),
        None => None,
    };
    answers.begin(Some(page), frame_id.as_deref()).await;
    let bind = |request: ActionPerformArgs| match &frame_id {
        Some(frame_id) => eoka_protocol::bind_script_frame(request, frame_id).map_err(config_error),
        None => Ok(request),
    };
    if !row.is_empty() {
        let request = bind(request)?;
        let target = request
            .action
            .target()
            .cloned()
            .ok_or_else(|| config_error("row needs a step with a target"))?;
        let wait = Duration::from_millis(request.options.missing_target_ms);
        let found = eoka_server::row::find(page, &target, row, wait)
            .await
            .map_err(Error::ActionFailed)?;
        let pinned = eoka_server::script::pin_script_step(&request, &target, &found)
            .map_err(config_error)?;
        let destination = run(page, ctx, pinned, false).await?;
        return move_on(page, ctx, &mut answers, &request, destination).await;
    }
    if fallback.is_empty() {
        let destination = run(page, ctx, bind(request.clone())?, false).await?;
        return move_on(page, ctx, &mut answers, &request, destination).await;
    }
    let budget = std::time::Duration::from_millis(request.options.missing_target_ms);
    let started = tokio::time::Instant::now();
    let candidates: Vec<Option<&LocatorSpec>> = std::iter::once(None)
        .chain(fallback.iter().map(Some))
        .collect();
    let mut round = candidates.iter().copied().cycle();
    let mut untried = candidates.len();
    let mut looked = false;
    while let Some(candidate) = round.next() {
        let mut attempt = match candidate {
            Some(target) => {
                eoka_protocol::retarget_script_step(&request, target).map_err(config_error)?
            }
            None => request.clone(),
        };
        attempt.options.missing_target_ms = FALLBACK_WAIT_MS;
        attempt.operation_id = uuid::Uuid::new_v4().to_string();
        match run(page, ctx, bind(attempt)?, false).await {
            Err(error) if target_missing(&error) => {
                untried = untried.saturating_sub(1);
                let spent = started.elapsed();
                if spent >= budget && untried == 0 {
                    return Err(error);
                }
                if !looked {
                    looked = true;
                    if answers.outstanding(budget.saturating_sub(spent)).await {
                        untried = candidates.len();
                        round = candidates.iter().copied().cycle();
                    }
                }
            }
            Ok(destination) => {
                if let Some(target) = candidate {
                    tracing::warn!(fallback = %target, "The recorded target matched nothing; the step ran on a fallback target. Update the script.");
                }
                return move_on(page, ctx, &mut answers, &request, destination).await;
            }
            Err(error) => return Err(error),
        }
    }
    Err(Error::Config("a step has no target to try".into()))
}

async fn move_on(
    page: &Page,
    ctx: &ExecutionContext,
    answers: &mut Answers,
    request: &ActionPerformArgs,
    destination: Option<TargetId>,
) -> Result<()> {
    match (destination, &ctx.browser) {
        (Some(tab), Some(browser)) if tab != *page.target_id() => {
            *ctx.moved_to.lock().await = Some(browser.attach_page(&tab).await?);
        }
        _ => {
            let limit = Duration::from_millis(request.options.timeout_ms);
            let paused = ctx.fast && types_fast(&request.action);
            answers.sent(request, paused, limit).await;
        }
    }
    Ok(())
}

async fn framed(page: &Page, frame: &ScriptFrame, timeout_ms: u64) -> Result<String> {
    let started = tokio::time::Instant::now();
    let deadline = started + std::time::Duration::from_millis(timeout_ms);
    loop {
        let frames: Vec<FrameSummary> = page.frames().await.map_or_else(
            |_| Default::default(),
            |frames| {
                frames
                    .into_iter()
                    .map(|frame| FrameSummary {
                        id: frame.info.id.into(),
                        url: frame.info.url,
                        name: frame.info.name,
                    })
                    .collect()
            },
        );
        if let Some(found) = frame.find(&frames) {
            return Ok(found.id.clone());
        }
        if tokio::time::Instant::now() + FRAME_POLL > deadline {
            return Err(Error::ActionFailed(format!(
                "No {} appeared within {} ms",
                frame.describe(),
                started.elapsed().as_millis()
            )));
        }
        tokio::time::sleep(FRAME_POLL).await;
    }
}

pub(super) async fn run(
    page: &Page,
    ctx: &ExecutionContext,
    request: ActionPerformArgs,
    optional: bool,
) -> Result<Option<TargetId>> {
    super::policy::ensure_perform_allowed(&request)?;
    let id = request.operation_id;
    tracing::info!(operation_id=%id,"Executing durable action");
    let check = if request.exploratory {
        Check::Sent
    } else {
        Check::Verified
    };
    let performed = (request.action, request.options);
    match settle(page, ctx, &id, performed, check, 86_400_000).await? {
        Settled::Done { destination } => Ok(destination),
        Settled::Missing(_) if optional => Ok(None),
        Settled::Missing(missing) => Err(Error::Operation(missing)),
    }
}

async fn may_match(page: &Page, target: LocatorSpec) -> bool {
    !matches!(page.locator(target).exists().await, Ok(false))
}

async fn round_trip(page: &Page) -> Option<Duration> {
    let started = tokio::time::Instant::now();
    let browser = page.session().transport();
    browser
        .send::<_, serde_json::Value>("Browser.getVersion", &serde_json::json!({}))
        .await
        .ok()?;
    Some(started.elapsed())
}

async fn first_present(page: &Page, targets: &[LocatorSpec]) -> Option<usize> {
    let (first, rest) = targets.split_first()?;
    if page.dialog().is_some() {
        return Some(0);
    }
    let started = tokio::time::Instant::now();
    let look = async { (may_match(page, first.clone()).await, started.elapsed()) };
    let (round_trip, (present, took)) = tokio::join!(round_trip(page), look);
    if present {
        return Some(0);
    }
    let distant = round_trip.is_some_and(|trip| took < trip * DISTANT_LOOK_ROUND_TRIPS);
    let looks = stream::iter(rest.to_vec())
        .map(|target| may_match(page, target))
        .buffered(if distant { LOOKS_AT_ONCE } else { 1 });
    let mut looks = std::pin::pin!(looks.enumerate());
    while let Some((index, present)) = looks.next().await {
        if present {
            return Some(index + 1);
        }
    }
    None
}

pub(super) async fn try_click_any(
    page: &Page,
    action: &TryClickAnyAction,
    ctx: &ExecutionContext,
) -> Result<()> {
    let group = match &action.operation.operation_id {
        Some(id) => uuid::Uuid::parse_str(&ctx.operation_id(id)).map_err(config_error)?,
        None => uuid::Uuid::new_v4(),
    };
    let targets: Vec<LocatorSpec> = action
        .selectors
        .iter()
        .flatten()
        .map(LocatorSpec::css)
        .chain(action.texts.iter().flatten().map(LocatorSpec::text))
        .collect();
    let timeout = Duration::from_millis(action.operation.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS));
    let deadline = tokio::time::Instant::now() + timeout;
    let out_of_time = || Error::Config("try_click_any deadline exceeded".into());
    let mut next = 0;
    while let Some(found) = tokio::time::timeout_at(deadline, first_present(page, &targets[next..]))
        .await
        .map_err(|_| out_of_time())?
    {
        let index = next + found;
        next = index + 1;
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let remaining = u64::try_from(left.as_millis()).unwrap_or(u64::MAX);
        if remaining == 0 {
            return Err(out_of_time());
        }
        let id = uuid::Uuid::new_v5(&group, &index.to_be_bytes()).to_string();
        tracing::info!(operation_id=%id,group_id=%group,"Trying durable click candidate");
        let click = Core::click(targets[index].clone());
        let options = ActionOptions::default()
            .with_timeout(Duration::from_millis(remaining))
            .with_expect(action.operation.expect.clone())
            .fail_fast();
        let settled = settle(
            page,
            ctx,
            &id,
            (click, options),
            Check::Verified,
            remaining.saturating_add(1000),
        )
        .await?;
        if matches!(settled, Settled::Done { .. }) {
            return Ok(());
        }
    }
    Ok(())
}
