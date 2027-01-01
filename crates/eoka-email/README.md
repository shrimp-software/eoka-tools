# eoka-email

IMAP helpers for email-based automation (OTP codes, verification links).

## Install (workspace)

Add to your crate's `Cargo.toml`:

```toml
[dependencies]
eoka-email = { path = "../eoka-tools/crates/eoka-email" }
eoka = { path = "../eoka" }
regex = "1" # for code extraction patterns
```

## Example: verification link + eoka

```rust
use std::time::Duration;
use eoka::Browser;
use eoka_email::{
    extract_first_link, ImapClient, ImapConfig, LinkFilter, SearchCriteria, WaitOptions,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Launch browser
    let browser = Browser::launch().await?;
    let page = browser.new_page("https://example.com/signup").await?;

    // ... fill/signup steps here ...

    // Wait for the email
    let config = ImapConfig::new("imap.gmail.com", 993, "user@gmail.com", "app-password")
        .mailbox("INBOX")
        .tls(true);

    let criteria = SearchCriteria::new()
        .from("no-reply@example.com")
        .subject_contains("Confirm your email")
        .unseen_only(true)
        .since_minutes(10);

    let options = WaitOptions::new(Duration::from_secs(120), Duration::from_secs(2));

    let mut client = ImapClient::connect(&config)?;
    let msg = client.wait_for_message(&criteria, &options)?;

    let link = extract_first_link(&msg, &LinkFilter {
        allow_domains: Some(vec!["example.com".into()]),
    })
    .expect("no link found");

    page.goto(&link).await?;
    Ok(())
}
```

## Example: OTP code + eoka

```rust
use std::time::Duration;
use eoka::Browser;
use eoka_email::{extract_code, ImapClient, ImapConfig, SearchCriteria, WaitOptions};
use regex::Regex;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let browser = Browser::launch().await?;
    let page = browser.new_page("https://example.com/login").await?;

    // ... login steps ...

    let config = ImapConfig::new("imap.gmail.com", 993, "user@gmail.com", "app-password");
    let criteria = SearchCriteria::new()
        .subject_contains("Your verification code")
        .unseen_only(true)
        .since_minutes(10);
    let options = WaitOptions::new(Duration::from_secs(120), Duration::from_secs(2));

    let mut client = ImapClient::connect(&config)?;
    let msg = client.wait_for_message(&criteria, &options)?;

    let code = extract_code(&msg, &Regex::new(r"(\d{6})").unwrap())
        .expect("no code found");

    page.locator("input[name=code]").fill(&code).await?;
    Ok(())
}
```

## Async usage (Tokio)

Enable the async feature:

```toml
[dependencies]
eoka-email = { path = "../eoka-tools/crates/eoka-email", features = ["async"] }
```

```rust
use std::time::Duration;
use eoka_email::{AsyncImapClient, ImapConfig, SearchCriteria, WaitOptions};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = ImapConfig::new("imap.gmail.com", 993, "user@gmail.com", "app-password");
    let criteria = SearchCriteria::new()
        .subject_contains("Your verification code")
        .unseen_only(true)
        .since_minutes(10);
    let options = WaitOptions::new(Duration::from_secs(120), Duration::from_secs(2));

    let mut client = AsyncImapClient::connect(&config).await?;
    let msg = client.wait_for_message(&criteria, &options).await?;
    println!("Subject: {:?}", msg.subject);
    Ok(())
}
```

## Only mail that arrives after a point

`wait_for_message` returns the newest matching message, including one that was
already in the mailbox. For OTP and verification flows, take a mark before the
step that sends the email and wait for mail after it, so an older code that
still matches is never used:

```rust
let mut client = ImapClient::connect(&config)?;
let mark = client.mark()?;

// ... submit the form that sends the email ...

let msg = client.wait_for_message_after(&criteria, &options, mark)?;
```

The mark is the mailbox's next UID; only messages with a UID at or above it
count. `AsyncImapClient` has the same `mark` and `wait_for_message_after`.

## Timeouts

`connect` gives up after `DEFAULT_IO_TIMEOUT` (30s) covering TCP connect, TLS,
greeting, login and mailbox selection; `connect_with_timeout` sets a different
limit, which also bounds each later IMAP exchange. A wait never blocks past its
`WaitOptions::timeout`: socket reads and writes are limited to the time left,
and a stalled server yields `Error::Timeout`. A wait whose connection is cut or
stalls connects again and goes on, and gives up after the fourth failure in a
row; a refused login ends it at once. Outside a wait, a client refuses further
commands after a timeout or I/O failure; connect again.

Between two looks a wait listens for new mail if the server supports IMAP IDLE,
so a message is read as soon as the server announces it. Other servers are asked
every `poll_interval`.

## Notes

- Use app passwords when IMAP access is required (Gmail/Outlook).
- `SearchCriteria::mark_seen(true)` will set `\\Seen` after fetching.
- `since_minutes` is exact: the server's `SINCE` only narrows by date, and
  messages whose IMAP internal date is older than the window are dropped
  client-side.
