use crate::eoka::{Page, Result};
use crate::snapshot::Labels;

const ANNOTATE_JS: &str = include_str!("js/annotate.js");

pub struct Labelled {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub async fn boxes(page: &Page, labels: &Labels) -> Vec<Labelled> {
    let mut boxes = Vec::new();
    for ((frame, backend), label) in labels {
        if frame.is_some() {
            continue;
        }
        let Ok(model) = page
            .session()
            .send::<_, serde_json::Value>(
                "DOM.getBoxModel",
                &serde_json::json!({"backendNodeId": backend}),
            )
            .await
        else {
            continue;
        };
        let Some(quad) = model["model"]["border"].as_array() else {
            continue;
        };
        let points: Vec<f64> = quad.iter().filter_map(serde_json::Value::as_f64).collect();
        let xs = points.iter().step_by(2).copied();
        let ys = points.iter().skip(1).step_by(2).copied();
        let (left, right) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        let (top, bottom) = ys.fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        if points.len() == 8 && right - left >= 2.0 && bottom - top >= 2.0 {
            boxes.push(Labelled {
                label: label.clone(),
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            });
        }
    }
    boxes.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    boxes
}

pub async fn annotated_screenshot(page: &Page, boxes: &[Labelled]) -> Result<Vec<u8>> {
    if boxes.is_empty() {
        return crate::capture::screenshot(page, &Default::default()).await;
    }

    let elem_data: Vec<serde_json::Value> = boxes
        .iter()
        .map(|labelled| {
            serde_json::json!({
                "i": labelled.label,
                "x": labelled.x as i32,
                "y": labelled.y as i32,
                "w": labelled.width as i32,
                "h": labelled.height as i32,
            })
        })
        .collect();

    let json = serde_json::to_string(&elem_data).unwrap_or_default();
    let inject_js = ANNOTATE_JS.replace("/*ELEM_DATA*/", &json);

    page.eval(&inject_js).discard().await?;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let png = crate::capture::screenshot(page, &Default::default()).await?;
    page.eval("document.getElementById('__eoka_overlay')?.remove()")
        .discard()
        .await?;

    Ok(png)
}
