# eoka-sdk

Rust client for named eoka sessions.

The SDK talks to a session's daemon over its Unix socket using the eoka wire
protocol (see [docs/protocol.md](../../docs/protocol.md#session-socket)), and
starts the daemon when a command needs one. It is intended for Rust
integrations that need browser automation without shelling out to the CLI for
every command.

The daemon itself is the `eoka` CLI. The SDK starts it from `EOKA_BIN` when
set, otherwise from `eoka` on `PATH`, so install the CLI alongside your
program.

## Example

Open a page, read its controls, then click one and verify the result:

```rust,no_run
use eoka_sdk::{
    AgentAction, AgentObservation, AgentObserveArgs, AgentStepArgs, AgentStepResult, EokaClient,
    Expectation, LaunchSpec, OpenArgs, OperationStatus,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = EokaClient::new("demo", LaunchSpec::launch(true));

    let opened = client
        .open(OpenArgs { url: "https://example.com".into(), ..Default::default() })
        .await?;
    anyhow::ensure!(opened.ok, "open failed: {:?}", opened.error);

    let view: AgentObservation = serde_json::from_value(
        client.agent_observe(AgentObserveArgs::default()).await?.data.unwrap_or_default(),
    )?;
    for control in &view.controls {
        println!("{} {} {:?}", control.target, control.role, control.name);
    }

    let click = AgentStepArgs::new(AgentAction::Click { target: "text:Learn more".into(), human: true })
        .expecting(Expectation::Url { value: "iana.org".into(), contains: true });
    let step: AgentStepResult =
        serde_json::from_value(client.agent_step(click).await?.data.unwrap_or_default())?;
    anyhow::ensure!(
        step.status == OperationStatus::VerifiedComplete,
        "click not verified: {:?}",
        step.operation_error
    );

    client.close().await?;
    Ok(())
}
```

Each method sends one request and returns the daemon's `Response`; `ok`,
`error_detail` and `data` follow [docs/protocol.md](../../docs/protocol.md).
A target is a view reference (`@...`) or a one-line locator: `css:#id`,
`text:Save`, `role:button:Save`, `label:Email`, `placeholder:Search` or `id:q`.
`call(Request)` sends any request the CLI can.
