use super::Engine;
use crate::downloads::{failure, rejected, start_response, DownloadManager};
use eoka_protocol::{Answer, DownloadStartArgs};

impl Engine {
    pub fn download_manager(&self) -> DownloadManager {
        self.downloads.clone()
    }

    pub(super) async fn cmd_download_start(&mut self, args: DownloadStartArgs) -> Answer {
        args.validate()
            .map_err(|error| rejected(failure("invalid_input", error)))?;
        if let Some(record) = self.downloads.existing(&args).await.map_err(rejected)? {
            return start_response(Ok(record));
        }
        let unavailable = |message: String| rejected(failure("session_unavailable", message));
        let state = self
            .state
            .as_ref()
            .ok_or_else(|| unavailable("Open the intended page first".into()))?;
        if !state.browser.owns_process() {
            return Err(rejected(failure(
                "download_unsupported",
                "Only Eoka-owned Chrome supports downloads",
            )));
        }
        if self.downloads.is_active() {
            return Err(rejected(failure(
                "download_busy",
                "A download is already active",
            )));
        }
        let page = &state
            .current_tab()
            .ok_or_else(|| unavailable("No selected page".into()))?
            .page;
        let selector = match args.click.as_deref() {
            Some(target) => Some(
                crate::downloads::resolve_click(&self.agent, page, target)
                    .await
                    .map_err(rejected)?,
            ),
            None => None,
        };
        start_response(
            self.downloads
                .start(&state.browser, page, args, selector)
                .await,
        )
    }
}
