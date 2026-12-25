use std::{path::Path, time::Duration};

use eoka::{CapturedFrameResponse, FrameResponseCaptureOptions, Page};
use zeroize::Zeroizing;

pub fn enabled() -> bool {
    std::env::var_os("EOKA_TEST_PASSWORD_FILE").is_some()
}

pub fn validate_configuration() -> Result<(), &'static str> {
    if !enabled() {
        return Ok(());
    }
    if !cfg!(unix) {
        return Err("credential mode currently requires Unix file permission checks");
    }
    for name in [
        "EOKA_TEST_PASSWORD_FILE",
        "EOKA_TEST_PROFILE_URL",
        "EOKA_TEST_PROFILE_DIR",
        "EOKA_TEST_REQUIRE_PASSWORD_STAGE",
    ] {
        if std::env::var(name)
            .ok()
            .is_none_or(|value| value.trim().is_empty())
        {
            return Err("credential mode requires nonempty EOKA_TEST_PASSWORD_FILE, EOKA_TEST_PROFILE_URL, EOKA_TEST_PROFILE_DIR and EOKA_TEST_REQUIRE_PASSWORD_STAGE");
        }
    }
    Ok(())
}

#[expect(unsafe_code, reason = "geteuid has no preconditions")]
#[cfg(unix)]
fn read_secret(path: &Path) -> Result<Zeroizing<String>, &'static str> {
    use std::{
        io::Read,
        os::unix::fs::{MetadataExt, OpenOptionsExt},
    };
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| "cannot open credential file")?;
    let metadata = file
        .metadata()
        .map_err(|_| "cannot inspect credential file")?;
    if !metadata.is_file()
        || metadata.mode() & 0o7777 != 0o600
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.nlink() != 1
    {
        return Err("credential file must be an owned, regular, single-link mode-0600 file");
    }
    let mut bytes = Zeroizing::new(Vec::new());
    file.take(4097)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read credential file")?;
    if bytes.len() > 4096 {
        return Err("credential file exceeds the size limit");
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "credential file must be UTF-8")?;
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    if text.is_empty() || text.chars().any(char::is_control) {
        return Err("credential file must contain one nonempty password line");
    }
    Ok(Zeroizing::new(text.to_owned()))
}

#[cfg(not(unix))]
fn read_secret(_: &Path) -> Result<Zeroizing<String>, &'static str> {
    Err("credential file permission validation is currently Unix-only")
}

fn normalized_profile(profile: &str) -> Result<&str, &'static str> {
    let slug = super::profile::profile_name(profile);
    if slug.is_empty()
        || slug.len() > 200
        || !slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("credential mode requires an unambiguous SoundCloud profile slug or URL");
    }
    Ok(slug)
}

fn form_action_script(origin: &str, profile: &str, password: Option<&str>) -> Zeroizing<String> {
    let args = Zeroizing::new(
        serde_json::json!({"origin":origin,"profile":profile,"password":password}).to_string(),
    );
    Zeroizing::new(r#"(() => {
        const a=__ARGS__;
        if (location.origin!==a.origin || document.documentElement.dataset.eokaCredentialSubmitted==='true') return false;
        const identifiers=document.querySelectorAll('input[name=email]');
        const fields=document.querySelectorAll(a.password!==null ? '#enter_password_field[name=password][type=password][autocomplete="current-password"]' : '#enter_password_field[type=password][data-eoka-credential-filled="true"]');
        if (identifiers.length!==1 || fields.length!==1) return false;
        const identifier=identifiers[0], field=fields[0];
        if (!identifier.readOnly || ![a.profile,'https://soundcloud.com/'+a.profile].includes(identifier.value) || field.disabled || field.readOnly) return false;
        const visible=e=>{if(!e.checkVisibility({checkOpacity:true,checkVisibilityCSS:true}))return false;const r=e.getBoundingClientRect(),hit=document.elementFromPoint(r.left+r.width/2,r.top+r.height/2);return r.width>0&&r.height>0&&!!hit&&(hit===e||e.contains(hit));};
        if (!visible(field)) return false;
        if (a.password!==null) {
            if (field.value!=='') return false;
            Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(field,a.password);
            field.dispatchEvent(new Event('input',{bubbles:true}));
            field.dispatchEvent(new Event('change',{bubbles:true}));
            if (!field.isConnected || field.value!==a.password) return false;
            field.dataset.eokaCredentialFilled='true';
            return true;
        }
        if (field.value==='') return false;
        const buttons=[...document.querySelectorAll('button')].filter(b=>b.textContent.trim()==='Continue'&&!b.disabled&&visible(b));
        if(buttons.length!==1)return false;
        document.documentElement.dataset.eokaCredentialSubmitted='true';
        buttons[0].click();
        return true;
    })()"#.replace("__ARGS__", &args))
}

fn matching_identity(response: &CapturedFrameResponse, expected: &str, endpoint: &str) -> bool {
    if response.method != "GET"
        || response.status != Some(200)
        || response.body_truncated
        || response.metadata_truncated
        || response.body_error.is_some()
    {
        return false;
    }
    let Ok(url) = url::Url::parse(&response.url) else {
        return false;
    };
    if format!("{}{}", url.origin().ascii_serialization(), url.path()) != endpoint {
        return false;
    }
    let Some(body) = response.body.as_deref() else {
        return false;
    };
    let Ok(user) = serde_json::from_slice::<serde_json::Value>(body) else {
        return false;
    };
    user["kind"] == "user"
        && user["permalink"] == expected
        && user["id"].as_u64().is_some_and(|id| id > 0)
}

pub async fn attempt(page: &Page, profile: &str) -> Result<(), &'static str> {
    let slug = normalized_profile(profile)?;
    let location = page.url().await.map_err(|_| "cannot verify login page")?;
    let location = url::Url::parse(&location).map_err(|_| "invalid login page URL")?;
    if location.origin().ascii_serialization() != "https://soundcloud.com" {
        return Err("credential mode requires the SoundCloud top-level origin");
    }
    let frame = super::profile::auth_frame(page)
        .await
        .map_err(|_| "cannot resolve an unambiguous auth frame")?
        .ok_or("missing SoundCloud auth frame")?;
    let auth = &frame.id;
    if !super::profile::at_password_stage(page, auth, profile)
        .await
        .map_err(|_| "cannot verify password form")?
    {
        return Err("password form verification failed before credential entry");
    }
    let tree: serde_json::Value = page
        .session()
        .send("Page.getFrameTree", &serde_json::json!({}))
        .await
        .map_err(|_| "cannot resolve main frame")?;
    let root: eoka::FrameId = tree["frameTree"]["frame"]["id"]
        .as_str()
        .ok_or("missing main frame")?
        .into();
    let capture = page
        .capture_frame_responses(&root, {
            let mut capture = FrameResponseCaptureOptions::default();
            capture.url_patterns = vec![
                "https://api-v2.soundcloud.com/me".into(),
                "https://api-v2.soundcloud.com/me?*".into(),
            ];
            capture.capture_bodies = true;
            capture.max_responses = 8;
            capture.max_body_bytes = 65536;
            capture.max_total_body_bytes = 131072;
            capture
        })
        .await
        .map_err(|_| "cannot arm authenticated identity check")?;
    let result = async {
        let path = std::env::var_os("EOKA_TEST_PASSWORD_FILE")
            .ok_or("missing credential file configuration")?;
        let password = read_secret(Path::new(&path))?;
        let script = form_action_script("https://secure.soundcloud.com", slug, Some(&password));
        let filled: bool = page
            .eval(&script)
            .frame(eoka::Frame::Id(auth.into()))
            .await
            .map_err(|_| "credential entry failed; details suppressed")?;
        drop(script);
        drop(password);
        if !filled {
            return Err("credential entry was rejected by the form guard");
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        if capture
            .snapshot()
            .responses
            .iter()
            .any(|r| matching_identity(r, slug, "https://api-v2.soundcloud.com/me"))
        {
            return Err("account identity was observed before submission; not a fresh login proof");
        }
        let submitted_at = std::time::SystemTime::now();
        let submitted: bool = page
            .eval(&form_action_script(
                "https://secure.soundcloud.com",
                slug,
                None,
            ))
            .frame(eoka::Frame::Id(auth.into()))
            .await
            .map_err(|_| "credential submission failed; no retry will be made")?;
        if !submitted {
            return Err("credential submit guard failed; no retry will be made");
        }
        for _ in 0..80 {
            let receipt = capture.snapshot().responses.iter().any(|r| {
                r.captured_at >= submitted_at
                    && matching_identity(r, slug, "https://api-v2.soundcloud.com/me")
            });
            if receipt {
                let frames = page
                    .frames()
                    .await
                    .map_err(|_| "cannot verify auth dialog closure")?;
                if !frames
                    .iter()
                    .any(|f| f.info.id == *auth || super::profile::is_datadome(&f.info.url))
                {
                    let current = page
                        .url()
                        .await
                        .map_err(|_| "cannot verify post-login application origin")?;
                    if !url::Url::parse(&current)
                        .is_ok_and(|u| u.origin().ascii_serialization() == "https://soundcloud.com")
                    {
                        return Err("unexpected application origin after credential submission");
                    }
                    return Ok(());
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Err("login unverified: no matching authenticated identity receipt; no retry will be made")
    }
    .await;
    let report = capture.stop().await;
    if report.worker_failed
        || report.continuation_errors > 0
        || report.dropped_events > 0
        || report.dropped_responses > 0
    {
        return Err("login identity capture was incomplete; no success claim");
    }
    result
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    #[expect(unsafe_code, reason = "mkfifo on a valid C string")]
    #[test]
    fn credential_files_are_private_bounded_and_never_guessed() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("secret");
        let create = |bytes: &[u8]| {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap();
            file.write_all(bytes).unwrap();
        };
        create(b" fixture-password \r\n");
        assert_eq!(&**read_secret(&path).unwrap(), " fixture-password ");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_secret(&path).is_err());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = directory.path().join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(read_secret(&link).is_err());
        let hard_link = directory.path().join("hard-link");
        std::fs::hard_link(&path, &hard_link).unwrap();
        assert!(read_secret(&path).is_err());
        std::fs::remove_file(&hard_link).unwrap();
        let fifo = directory.path().join("fifo");
        let fifo_c =
            std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(fifo.as_os_str()))
                .unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo_c.as_ptr(), 0o600) }, 0);
        assert!(read_secret(&fifo).is_err());
        std::fs::remove_file(&path).unwrap();
        for bytes in [
            b"".to_vec(),
            vec![b'x'; 4097],
            b"two\nlines".to_vec(),
            vec![0xff],
            b"nul\0byte".to_vec(),
        ] {
            create(&bytes);
            assert!(read_secret(&path).is_err());
            std::fs::remove_file(&path).unwrap();
        }
        assert!(read_secret(directory.path()).is_err());
        assert!(normalized_profile("https://soundcloud.com.evil/fixture").is_err());
    }
}
