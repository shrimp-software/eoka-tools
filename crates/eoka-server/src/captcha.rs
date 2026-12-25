#[derive(Debug, Clone)]
pub struct CaptchaInfo {
    pub captcha_type: String,
    pub sitekey: String,
}

pub async fn detect_captcha_on_page(page: &crate::eoka::Page) -> Option<CaptchaInfo> {
    let hcaptcha_script = r"
        (() => document.querySelector('[data-sitekey]')?.getAttribute('data-sitekey') || null)()
    ";
    let recaptcha_script = r#"
        (() => {
            if (![...document.scripts].some(s => s.src.includes('recaptcha'))) return null;
            return document.documentElement.innerHTML.match(/"sitekey"\s*:\s*"([^"]+)"/)?.[1] || null;
        })()
    "#;
    for (captcha_type, script) in [
        ("hcaptcha", hcaptcha_script),
        ("recaptcha", recaptcha_script),
    ] {
        if let Ok(result) = page.eval::<serde_json::Value>(script).await {
            if let Some(sitekey) = result.as_str().filter(|key| !key.is_empty()) {
                return Some(CaptchaInfo {
                    captcha_type: captcha_type.into(),
                    sitekey: sitekey.into(),
                });
            }
        }
    }
    None
}
