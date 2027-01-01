use eoka::{cdp::Session, FrameSession, Page};
use eoka_protocol::{FrameContext, PageContext};
use serde_json::json;
use std::{fmt::Write, time::Duration};

const SCRIPT: &str = concat!(
    "(() => { const isOpenLayer = ",
    include_str!("js/open_layer.js"),
    "; return ",
    include_str!("js/page_context.js"),
    "})()"
);
pub(crate) const WORLD: &str = "eoka-context";
const MAX_FRAMES: usize = 8;
const FRAME_TEXT: usize = 1000;

pub struct Captured {
    pub page: PageContext,
    pub http_error: Option<u16>,
}

pub async fn capture(page: &Page) -> Option<Captured> {
    let (context, frames) = tokio::join!(
        tokio::time::timeout(Duration::from_secs(2), top_context(page)),
        tokio::time::timeout(Duration::from_secs(2), frames(page)),
    );
    let (mut context, http_error) = context.ok()??;
    context.tab_id = page.target_id().to_string();
    if let Ok((frames, more)) = frames {
        context.truncated |= more;
        context.frames = frames;
    }
    Some(Captured {
        page: context,
        http_error,
    })
}

async fn frames(page: &Page) -> (Vec<FrameContext>, bool) {
    let Ok(sessions) = page.frames().await else {
        return (Vec::new(), false);
    };
    let reads: Vec<_> = sessions
        .into_iter()
        .filter(|frame| frame.info.parent_id.is_some())
        .map(|frame| tokio::spawn(frame_context(frame)))
        .collect();
    let mut contexts = Vec::new();
    let mut more = false;
    for read in reads {
        let Ok(Some(context)) = read.await else {
            continue;
        };
        if context.headings.is_empty()
            && context.messages.is_empty()
            && context.text_excerpt.is_empty()
        {
            continue;
        }
        if contexts.len() == MAX_FRAMES {
            more = true;
            break;
        }
        contexts.push(context);
    }
    (contexts, more)
}

async fn top_context(page: &Page) -> Option<(PageContext, Option<u16>)> {
    let context = evaluate_in_world(page.session(), page.target_id().as_str(), WORLD, SCRIPT)
        .await
        .ok()?;
    let http_error = context["http_status"]
        .as_u64()
        .and_then(|status| u16::try_from(status).ok())
        .filter(|status| *status >= 400);
    Some((serde_json::from_value(context).ok()?, http_error))
}

pub(crate) async fn isolated_eval(
    frame: &FrameSession,
    world_name: &str,
    expression: &str,
) -> eoka::Result<serde_json::Value> {
    evaluate_in_world(
        frame.session(),
        frame.info.id.as_str(),
        world_name,
        expression,
    )
    .await
}

pub(crate) async fn evaluate_in_world(
    session: &Session,
    frame_id: &str,
    world_name: &str,
    expression: &str,
) -> eoka::Result<serde_json::Value> {
    let world = open_world(session, frame_id, world_name).await?;
    evaluate_in(session, &world, expression).await
}

pub(crate) async fn open_world(
    session: &Session,
    frame_id: &str,
    world_name: &str,
) -> eoka::Result<serde_json::Value> {
    let mut world: serde_json::Value = session
        .send(
            "Page.createIsolatedWorld",
            &json!({"frameId": frame_id, "worldName": world_name}),
        )
        .await?;
    Ok(world["executionContextId"].take())
}

pub(crate) async fn evaluate_in(
    session: &Session,
    world: &serde_json::Value,
    expression: &str,
) -> eoka::Result<serde_json::Value> {
    let reply: serde_json::Value = session
        .send(
            "Runtime.evaluate",
            &json!({
                "expression": expression,
                "contextId": world,
                "returnByValue": true,
            }),
        )
        .await?;
    if reply.get("exceptionDetails").is_some() {
        return Ok(serde_json::Value::Null);
    }
    Ok(reply["result"]["value"].clone())
}

async fn frame_context(frame: FrameSession) -> Option<FrameContext> {
    let mut context: FrameContext =
        serde_json::from_value(isolated_eval(&frame, WORLD, SCRIPT).await.ok()?).ok()?;
    if context.text_excerpt.chars().count() > FRAME_TEXT {
        context.text_excerpt = context.text_excerpt.chars().take(FRAME_TEXT).collect();
        context.truncated = true;
    }
    Some(context)
}

pub fn format(context: &PageContext) -> String {
    let mut text = format!(
        "URL: {}\nTitle: {}\nDocument: {} (application readiness not inferred)\n",
        context.url, context.title, context.ready_state
    );
    write_content(
        &mut text,
        "",
        &context.headings,
        &context.messages,
        &context.text_excerpt,
    );
    for frame in &context.frames {
        let _ = writeln!(text, "Frame: {}", frame.url);
        write_content(
            &mut text,
            "  ",
            &frame.headings,
            &frame.messages,
            &frame.text_excerpt,
        );
    }
    if context.truncated {
        text.push_str("Page context truncated.\n");
    }
    text
}

fn write_content(
    text: &mut String,
    indent: &str,
    headings: &[String],
    messages: &[String],
    excerpt: &str,
) {
    for heading in headings {
        let _ = writeln!(text, "{indent}Heading: {heading}");
    }
    for message in messages {
        let _ = writeln!(text, "{indent}Page message: {message}");
    }
    if !excerpt.is_empty() {
        let _ = writeln!(text, "{indent}Page text: {excerpt}");
    }
}
