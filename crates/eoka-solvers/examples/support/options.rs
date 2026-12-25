use std::env;

pub struct Options {
    pub url: String,
    pub profile: Option<String>,
    pub require_solved: bool,
    pub success_selector: Option<String>,
    pub click_selector: Option<String>,
    chrome_path: Option<String>,
    profile_dir: Option<String>,
    visible: bool,
    native: bool,
    software_compositing: bool,
}

fn optional(name: &str) -> Result<Option<String>, &'static str> {
    match env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        _ => Err("example options must contain nonempty UTF-8 values"),
    }
}

fn validate_challenge_proof(required: bool, has_selector: bool) -> Result<(), &'static str> {
    if required != has_selector {
        return Err(
            "EOKA_TEST_REQUIRE_SOLVED and EOKA_TEST_SUCCESS_SELECTOR must be used together",
        );
    }
    Ok(())
}

impl Options {
    pub fn read() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let url = env::args()
            .nth(1)
            .ok_or("usage: datadome_solve TARGET_URL")?;
        let profile = optional("EOKA_TEST_PROFILE_URL")?;
        let require_solved = env::var_os("EOKA_TEST_REQUIRE_SOLVED").is_some();
        let success_selector = optional("EOKA_TEST_SUCCESS_SELECTOR")?;
        if env::var_os("EOKA_TEST_REQUIRE_PASSWORD_STAGE").is_some() && profile.is_none() {
            return Err("password-stage mode requires EOKA_TEST_PROFILE_URL".into());
        }
        if profile.is_some()
            && url::Url::parse(&url)?.origin().ascii_serialization() != "https://soundcloud.com"
        {
            return Err("SoundCloud profile checks require a SoundCloud target URL".into());
        }
        validate_challenge_proof(require_solved, success_selector.is_some())?;
        let click_selector = optional("EOKA_TEST_CLICK_SELECTOR")?
            .or_else(|| profile.as_ref().map(|_| "button.loginButton".into()));
        Ok(Self {
            url,
            profile,
            require_solved,
            success_selector,
            click_selector,
            chrome_path: optional("EOKA_TEST_CHROME_PATH")?,
            profile_dir: optional("EOKA_TEST_PROFILE_DIR")?,
            visible: env::var_os("EOKA_TEST_VISIBLE").is_some(),
            native: env::var_os("EOKA_TEST_NATIVE_LAUNCH").is_some(),
            software_compositing: env::var_os("EOKA_TEST_SOFTWARE_COMPOSITING").is_some(),
        })
    }

    pub async fn launch(&self) -> eoka::Result<eoka::Browser> {
        eoka::Browser::launch_with(|config| {
            config.launch.headless = !self.visible;
            config.launch.chrome_path = self.chrome_path.clone().map(Into::into);
            if let Some(dir) = &self.profile_dir {
                config.launch.profile = eoka::Profile::durable(dir);
            }
            if self.software_compositing {
                config.launch.extra_args.extend([
                    "--disable-gpu-compositing".into(),
                    "--use-angle=vulkan".into(),
                ]);
            }
            if self.native {
                config.mode = eoka::Mode::Plain;
                config.launch.extra_args.extend([
                    "--no-first-run".into(),
                    "--no-default-browser-check".into(),
                    "--window-size=1920,1080".into(),
                ]);
            }
        })
        .await
    }
}
