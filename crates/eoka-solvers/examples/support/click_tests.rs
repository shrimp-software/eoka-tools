use super::*;
use eoka::Browser;

async fn target_page(browser: &Browser) -> Page {
    let page = browser.new_blank_page().await.unwrap();
    page.eval(r#"document.body.innerHTML='<button id="target" class="pick" style="position:absolute;left:30.25px;top:40.25px;width:2px;height:2px;padding:0;border:0;font-size:0"><span>Continue</span></button>';window.clicks=[];window.downs=0;document.addEventListener('mousedown',()=>downs++);target.onclick=e=>clicks.push({x:e.clientX,y:e.clientY,trusted:e.isTrusted});"#).no_await().discard().await.unwrap();
    page
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn only_an_unambiguous_target_that_stays_put_is_clicked() {
    let browser = Browser::launch().await.unwrap();
    let page = target_page(&browser).await;
    click_visible(&page, None, "#target", Some("Continue"))
        .await
        .unwrap();
    let clicks: Vec<Value> = page.eval("clicks").no_await().await.unwrap();
    assert_eq!(clicks.len(), 1);
    assert_eq!(clicks[0]["trusted"], true);
    assert!((clicks[0]["x"].as_f64().unwrap() - 31.25).abs() < 0.5);
    assert!((clicks[0]["y"].as_f64().unwrap() - 41.25).abs() < 0.5);
    let cover = "const cover=document.createElement('div');cover.style='position:fixed;inset:0;z-index:10000';document.body.appendChild(cover)";
    let hovered = |change: &str| {
        format!("target.addEventListener('mouseenter',()=>{{{change}}},{{once:true}})")
    };
    for script in [
        "target.disabled=true".to_owned(),
        "target.style.display='none'".to_owned(),
        "target.setAttribute('aria-disabled','true')".to_owned(),
        "document.body.inert=true".to_owned(),
        "const other=target.cloneNode(true);other.style.left='100px';document.body.appendChild(other)".to_owned(),
        cover.to_owned(),
        hovered("target.style.left='80px'"),
        hovered("target.replaceWith(target.cloneNode(true))"),
        hovered(cover),
    ] {
        let page = target_page(&browser).await;
        page.mouse().move_to(0.0, 0.0).await.unwrap();
        page.eval(&script).no_await().discard().await.unwrap();
        let clicked = click_visible(&page, None, ".pick", None).await;
        assert!(clicked.is_err(), "{script}");
        assert_eq!(page.eval::<u32>("downs").no_await().await.unwrap(), 0);
    }
    browser.close().await.unwrap();
}
