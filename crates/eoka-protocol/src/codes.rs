use crate::sidecar::ErrorCode;

macro_rules! detail_codes {
    ($($name:ident = $code:literal, $wire:ident, $retryable:expr, $exit:literal, $hint:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum DetailCode {
            $($name),*
        }

        impl DetailCode {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$name => $code),*
                }
            }

            pub const fn wire(self) -> ErrorCode {
                match self {
                    $(Self::$name => ErrorCode::$wire),*
                }
            }

            pub const fn retryable(self) -> Option<bool> {
                match self {
                    $(Self::$name => $retryable),*
                }
            }

            pub const fn exit_code(self) -> i32 {
                match self {
                    $(Self::$name => $exit),*
                }
            }

            pub const fn hint(self) -> &'static str {
                match self {
                    $(Self::$name => $hint),*
                }
            }

            pub fn parse(code: &str) -> Option<Self> {
                match code {
                    $($code => Some(Self::$name),)*
                    _ => None,
                }
            }
        }
    };
}

const YES: Option<bool> = Some(true);
const NO: Option<bool> = Some(false);
const UNSURE: Option<bool> = None;

pub const UNLISTED_HINT: &str =
    "Read the message, observe the page, and change the request before retrying it.";

detail_codes! {
    ElementNotFound = "element_not_found", ElementNotFound, YES, 1,
        "No element matched. Check the selector against a fresh observation of the page, or wait for the element before retrying.";
    ElementNotVisible = "element_not_visible", ElementNotVisible, YES, 1,
        "The element exists but is not rendered. Wait for it to become visible, scroll it into view, or target a visible element.";
    Timeout = "timeout", Timeout, YES, 1,
        "The condition did not hold before the deadline. Observe the page to see its state, then retry with a longer timeout or a different condition.";
    RetryExhausted = "retry_exhausted", RetryExhausted, NO, 1,
        "Every attempt already failed. Observe the page and change the request instead of retrying it unchanged.";
    CdpError = "cdp_error", Cdp, YES, 1,
        "Chrome rejected the command. Wait for the page state the message names, then retry.";
    JavaScriptError = "javascript_error", Cdp, YES, 1,
        "The page's JavaScript threw. Fix the script or wait for the page state the message names, then retry.";
    InvalidPage = "invalid_page", InvalidPage, NO, 1,
        "The page ID is unknown or its tab is closed. List the tabs and use a current page ID.";
    InvalidParams = "invalid_params", InvalidParams, NO, 1,
        "Fix the parameter the message names; the same request fails again unchanged.";
    UnknownMethod = "unknown_method", UnknownMethod, NO, 1,
        "Use a method the server lists in its hello reply or tool manifest.";
    Internal = "internal", Internal, UNSURE, 1,
        "The server failed unexpectedly. Read the message, retry once, and report it if it repeats.";
    ProtocolMismatch = "protocol_mismatch", ProtocolMismatch, NO, 1,
        "Client and server speak different protocol versions. Upgrade one side so they match.";
    MessageTooLarge = "message_too_large", MessageTooLarge, NO, 1,
        "Ask for less data: narrow the selector, lower the size limit, or write the output to a file.";
    ServerBusy = "server_busy", ServerBusy, YES, 1,
        "Too many requests are in flight. Wait for one to finish, then send this one again.";
    ShuttingDown = "shutting_down", ShuttingDown, NO, 1,
        "The server is shutting down. Start a new session before sending more requests.";
    Cancelled = "cancelled", Cancelled, NO, 1,
        "The request was cancelled. Observe the page or inspect the operation before sending it again.";
    Action = "action", Action, UNSURE, 1,
        "Inspect the action receipt to see whether input was dispatched before repeating the action.";
    Operation = "operation", Operation, NO, 1,
        "Inspect the operation and the page before repeating the request.";
    ScreenshotTooLarge = "screenshot_too_large", ScreenshotTooLarge, NO, 1,
        "Write the screenshot to a file with output instead of returning it inline.";
    FileOutput = "file_output", FileOutput, NO, 1,
        "Choose an output path in a writable directory where no file exists yet.";
    RecordingUnsupported = "recording_unsupported", RecordingUnsupported, NO, 1,
        "This browser or page cannot record natively. Continue without a recording.";
    RecordingNotFound = "recording_not_found", RecordingNotFound, NO, 1,
        "Use the recording ID that starting the recording returned.";
    RecordingConflict = "recording_conflict", RecordingConflict, NO, 1,
        "Another recorder owns this page. Stop or cancel it before starting a new recording.";
    RecordingAlreadyActive = "recording_already_active", RecordingAlreadyActive, NO, 1,
        "A recording is already running on this page. Stop or cancel it first.";
    RecordingInvalidState = "recording_invalid_state", RecordingInvalidState, NO, 1,
        "The recording's state does not allow this. Get the recording to see its state.";
    RecordingFailed = "recording_failed", RecordingFailed, NO, 1,
        "Read the failure stage and partial path in the recording, then start a new recording if you still need one.";
    DialogOpen = "dialog_open", DialogOpen, NO, 1,
        "Accept or dismiss the dialog, then observe the page.";
    NavigationPending = "navigation_pending", NavigationPending, NO, 1,
        "Wait for the navigation to commit, or abandon it by reloading or opening another URL.";
    PageUnresponsive = "page_unresponsive", PageUnresponsive, NO, 1,
        "Retry once the page settles. If it stays frozen, continue in a new tab.";
    NavigationTimeout = "navigation_timeout", Timeout, NO, 1,
        "The load was stopped and the tab kept its page. Observe the page, then open the URL again or wait longer.";
    NoDialog = "no_dialog", Cdp, NO, 1,
        "No JavaScript dialog is open on this page, so there is nothing to accept or dismiss. Continue with the next command.";

    ActionTimeout = "action_timeout", Timeout, YES, 1,
        "The action missed its deadline. Check the receipt for dispatch and observe the page before retrying with a longer timeout.";
    LaunchFailed = "launch_failed", Internal, YES, 1,
        "Chrome did not start. Check the executable, sandbox and free disk space, then launch again.";
    ChromeNotFound = "chrome_not_found", Internal, NO, 1,
        "Install Chrome or Chromium, or pass its executable path explicitly.";
    InvalidUrl = "invalid_url", Internal, NO, 1,
        "Pass an absolute URL with a scheme, such as https://example.com/.";
    ResultTooLarge = "result_too_large", MessageTooLarge, NO, 1,
        "Return less data from the script, or raise its size limit.";
    DecodeFailed = "decode_failed", Internal, YES, 1,
        "Chrome returned data that could not be decoded. Retry the command.";
    ActionFailed = "action_failed", Action, YES, 1,
        "Inspect the action receipt to see whether input landed before repeating the action.";
    InputState = "input_state", Internal, NO, 1,
        "Release all held inputs, observe the page, then retry.";
    UnsupportedInput = "unsupported_input", InvalidParams, NO, 1,
        "The target does not accept this input. Choose a different element or action.";
    InvalidInputValue = "invalid_input_value", InvalidParams, NO, 1,
        "The control cannot hold this value. Pass a value in the control's own format.";
    TargetUnavailable = "target_unavailable", Operation, YES, 1,
        "No element matched within 5 s, or it is not rendered. Observe the page and retry with a target that matches; for an element that appears later, raise the action timeout.";
    TargetStale = "target_stale", Operation, NO, 1,
        "The element was replaced. Find it again before acting on it.";
    TargetCrashed = "target_crashed", Operation, NO, 1,
        "The page's renderer crashed. Reload the page or open a URL to continue.";
    TargetClosed = "target_closed", Operation, NO, 1,
        "The tab or frame was closed. Switch to another tab or open a new one.";
    Unresponsive = "unresponsive", PageUnresponsive, YES, 1,
        "The page did not answer: a script may be blocking it or a dialog may be open. Answer the dialog, wait and retry, or open a new tab.";
    AmbiguousTarget = "ambiguous_target", InvalidParams, NO, 1,
        "More than one element matched. Use a more specific selector or locator.";
    ActionabilityChanged = "actionability_changed", Operation, YES, 1,
        "The target moved, changed or became covered. Observe the page and retry.";
    HistoryUnavailable = "history_unavailable", Operation, NO, 1,
        "There is no history entry in that direction. Open a URL instead.";
    ExpectationRequired = "expectation_required", InvalidParams, NO, 1,
        "Nothing was sent to the page. Add an expectation that is false now and true after the action, or use explore mode for deliberate unverified input.";
    ExpectationAlreadySatisfied = "expectation_already_satisfied", InvalidParams, NO, 1,
        "Nothing was sent: the expectation already held, so it proves nothing. Use a condition that is false now, or omit it if the result is unknown.";
    InvalidExpectation = "invalid_expectation", InvalidParams, NO, 1,
        "Fix the expectation's kind and fields.";
    InvalidTimeout = "invalid_timeout", InvalidParams, NO, 1,
        "Pass a timeout between 1 millisecond and 24 hours.";
    InvalidArgument = "invalid_argument", InvalidParams, NO, 1,
        "Fix the argument the message names; the same request fails again unchanged.";
    AmbiguousDestination = "ambiguous_destination", Operation, NO, 1,
        "More than one tab satisfied the expectation. List the tabs and pick the one you meant.";
    NavigationFailed = "navigation_failed", Internal, YES, 1,
        "Chrome could not load the URL. Check the address and the network, then retry.";
    NavigationAborted = "navigation_aborted", Operation, YES, 1,
        "The navigation was replaced or became a download. Observe the page and retry if the load is still needed.";
    ValueMismatch = "value_mismatch", Internal, NO, 1,
        "The control settled on a different value. Read it back, then fill it again or type instead.";
    DownloadBusy = "download_busy", Operation, YES, 1,
        "Another download owns this browser's downloads. Wait for it to finish, then start this one.";
    DownloadUnsupported = "download_unsupported", Operation, NO, 1,
        "This browser connection cannot observe downloads. Use a browser this session launched.";
    Unsupported = "unsupported", Operation, NO, 1,
        "The browser or connection does not support this operation. Use a launched browser or a different command.";
    PreconditionFailed = "precondition_failed", Operation, YES, 1,
        "The page or frame is not in a state that allows this. List the frames or observe the page, then retry with a current target.";
    Busy = "busy", Operation, YES, 1,
        "Another owner holds this resource. Wait for it to finish, then retry.";
    InvalidState = "invalid_state", Operation, NO, 1,
        "The handle's state does not allow this. Get a fresh handle or record first.";
    CleanupUncertain = "cleanup_uncertain", Operation, NO, 1,
        "Cleanup was not acknowledged. Release all held inputs and observe the page before more input.";
    Transport = "transport", Internal, YES, 1,
        "The connection to Chrome failed. Retry, and relaunch the browser if it repeats.";
    Serialization = "serialization", Internal, NO, 1,
        "A value could not be converted to or from JSON. Check the arguments and the page's result.";
    Io = "io", Internal, YES, 1,
        "A file or process operation failed. Check the path and its permissions, then retry.";
    Patching = "patching", Internal, YES, 1,
        "Binary patching failed. Launch without patching (unset EOKA_PATCH_BINARY), or set EOKA_CHROME_PATH to Chrome's real executable.";

    NoBrowserOpen = "no_browser_open", Operation, YES, 1,
        "Open a URL first (open in the CLI, navigate in MCP, a new page in an SDK), then run this command.";
    BrowserLost = "browser_lost", Operation, YES, 1,
        "Launch a fresh browser: open a URL in the CLI or MCP, or start a new Browser in an SDK. Pages, logins held only in memory and in-page state are gone.";
    NoActiveTab = "no_active_tab", Operation, YES, 1,
        "Open a URL or switch to an existing tab before page commands.";
    SessionUnavailable = "session_unavailable", Operation, NO, 1,
        "Start the session by opening a URL, then run this command.";
    InvalidInput = "invalid_input", InvalidParams, NO, 1,
        "Fix the input the message names; the same request fails again unchanged.";
    UnknownCommand = "unknown_command", UnknownMethod, NO, 1,
        "Use a command from the tool manifest.";
    FeatureUnavailable = "feature_unavailable", UnknownMethod, NO, 1,
        "This build does not include the feature. Install a build that includes it.";
    UnsupportedOperation = "unsupported_operation", Operation, NO, 1,
        "This session cannot run the operation. Use a session that supports it.";
    TransportError = "transport_error", Internal, YES, 1,
        "The connection to the session failed. Retry, and restart the session if it repeats.";
    EokaError = "eoka_error", Internal, UNSURE, 1,
        "Read the message and observe the page before retrying.";
    DaemonBusy = "daemon_busy", ServerBusy, YES, 1,
        "Run it again once the running command returns.";
    DaemonUnresponsive = "daemon_unresponsive", Internal, YES, 1,
        "The session did not answer. Retry, and restart the session if it repeats.";
    ReplyTimeout = "reply_timeout", Operation, NO, 1,
        "The session did not reply in time. Check the session's status before repeating the command.";
    FrameTransportError = "frame_transport_error", Operation, NO, 1,
        "The session's reply could not be read. Check the session's status before repeating the command.";
    SessionModeConflict = "session_mode_conflict", InvalidParams, NO, 1,
        "The session already runs in another mode. Use a different session name or close this one first.";
    SessionConfigurationConflict = "session_configuration_conflict", InvalidParams, NO, 1,
        "The session already runs with other launch options. Use a different session name or close this one first.";
    CallerLeft = "caller_left", Cancelled, NO, 1,
        "The caller disconnected. Inspect the operation before repeating it.";
    BatchError = "batch_error", Operation, NO, 1,
        "Inspect each step's result and rerun only the steps that did not run.";
    AgentError = "agent_error", Operation, NO, 1,
        "Observe the page and choose the next step from the fresh observation.";
    ObservationTransportError = "observation_transport_error", Operation, NO, 1,
        "The observation reply was lost. Observe the page again before acting.";

    OperationPending = "operation_pending", Operation, NO, 3,
        "Wait on the operation ID and inspect it; do not repeat the action.";
    NotDispatched = "not_dispatched", Operation, NO, 1,
        "Nothing was dispatched. Fix the cause in the message, then run the action again.";
    OutcomeUnknown = "outcome_unknown", Operation, NO, 4,
        "Inspect the operation ID and the page before further input; do not repeat the action.";
    OperationTransportError = "operation_transport_error", Operation, NO, 4,
        "The reply was lost after the operation may have started. Inspect the operation ID before repeating it.";
    OperationError = "operation_error", Operation, NO, 1,
        "Inspect the operation record before repeating the action.";
    OperationIdConflict = "operation_id_conflict", InvalidParams, NO, 1,
        "This operation ID already names an action with other arguments; nothing was dispatched. Inspect it, or use a new ID for a new action.";
    InvalidAction = "invalid_action", InvalidParams, NO, 1,
        "Fix the action description; nothing was dispatched.";
    RuntimeInterrupted = "runtime_interrupted", Operation, NO, 1,
        "The runtime restarted while the operation ran. Inspect the page before repeating it.";
    CleanupFailed = "cleanup_failed", Operation, NO, 1,
        "Cleanup did not finish. Release all held inputs and observe the page before more input.";

    NetworkRecorderFailed = "network_recorder_failed", Operation, NO, 1,
        "The network recorder could not apply the request. Check its status, then start recording again.";
    NetworkRecorderIdle = "network_recorder_idle", Operation, NO, 1,
        "No network recorder has been started. Start network recording first.";
    NetworkEntryNotFound = "network_entry_not_found", Operation, NO, 1,
        "No recorded network entry has this ID. List the network log to find current IDs.";
    NetworkWaitTimeout = "network_wait_timeout", Timeout, YES, 1,
        "No matching request was recorded before the deadline. Check the pattern against the network log, then wait again.";
    InterceptRuleNotFound = "intercept_rule_not_found", Operation, NO, 1,
        "No intercept rule has this ID. List the intercept rules to find current IDs.";
    FileUrlBlocked = "file_url_blocked", InvalidParams, NO, 1,
        "Use an http(s) URL, or set EOKA_ALLOW_FILE_URLS=1 to allow file: URLs.";
    StateFileUnreadable = "state_file_unreadable", InvalidParams, NO, 1,
        "Pass the path of a state file that a save-state command wrote.";
    WasmMemoryUnavailable = "wasm_memory_unavailable", Operation, NO, 1,
        "No WebAssembly memory was found, or the range is outside it. Inspect the page's modules with wasm info, or pass the memory expression explicitly.";
    FetchFailed = "fetch_failed", Operation, YES, 1,
        "The request failed in the page. Check the URL and the page's network access, then retry.";
    FetchBinaryBody = "fetch_binary_body", InvalidParams, NO, 1,
        "The response body is binary. Request it as base64 or save it to a file.";
    FetchBodyTruncated = "fetch_body_truncated", MessageTooLarge, NO, 1,
        "The body exceeded its limit. Raise the limit or save the body to a file.";
    ChallengeUnresolved = "challenge_unresolved", Operation, NO, 1,
        "A bot challenge still answered after a browser tab tried to clear it. Open the URL, clear the challenge there, then retry.";

    FileStart = "file_start", FileOutput, NO, 1,
        "The output file could not be created. Choose a path in a writable directory where no file exists yet.";
    FileStop = "file_stop", FileOutput, NO, 1,
        "Writing stopped before the file was complete. Check the partial path and free disk space.";
    FileRead = "file_read", FileOutput, NO, 1,
        "The source data could not be read. Retry the capture.";
    FileWrite = "file_write", FileOutput, NO, 1,
        "The output could not be written. Check free disk space and permissions, then retry with a new path.";
    FileFlush = "file_flush", FileOutput, NO, 1,
        "The output could not be flushed to disk. Check free disk space, then retry with a new path.";
    FileClose = "file_close", FileOutput, NO, 1,
        "The output file could not be closed. Check free disk space, then retry with a new path.";
    FilePublish = "file_publish", FileOutput, NO, 1,
        "The finished file could not be moved into place. Choose an output path where no file exists yet.";
    FileCancel = "file_cancel", FileOutput, NO, 1,
        "The output was cancelled. Remove the partial file if one remains.";
    FileDisconnect = "file_disconnect", FileOutput, NO, 1,
        "The browser disconnected while writing. Remove the partial file and capture again.";

    DownloadAdmissionFailed = "download_admission_failed", Operation, NO, 1,
        "The download was not admitted. Inspect the page before choosing a target again.";
    DownloadCanceled = "download_canceled", Cancelled, NO, 1,
        "The download was canceled. Start a new download if you still need the file.";
    DownloadCleanupFailed = "download_cleanup_failed", Operation, NO, 1,
        "Staged files could not be cleaned up. Inspect the job and remove leftover files.";
    DownloadDestinationExists = "download_destination_exists", Operation, NO, 1,
        "A file already exists at the output path. Choose a new path or remove the file.";
    DownloadEventLoss = "download_event_loss", Operation, NO, 1,
        "Download events were lost, so completion cannot be proven. Inspect the job and its files.";
    DownloadFailed = "download_failed", Operation, NO, 1,
        "Chrome reported the download failed. Inspect the page and the job before starting it again.";
    DownloadInterrupted = "download_interrupted", Operation, NO, 1,
        "The download was interrupted. Inspect the job and its retained files before starting again.";
    DownloadInvalidEvent = "download_invalid_event", Operation, NO, 1,
        "Chrome sent an unexpected download event. Inspect the job before starting again.";
    DownloadInvalidFile = "download_invalid_file", Operation, NO, 1,
        "The downloaded file failed verification. Inspect the job and the file before using it.";
    DownloadIoError = "download_io_error", Operation, NO, 1,
        "A file operation failed. Check the output directory, permissions and free disk space.";
    DownloadMultipleFiles = "download_multiple_files", Operation, NO, 1,
        "The trigger started several downloads. Choose a trigger that downloads one file.";
    DownloadNoSpace = "download_no_space", Operation, NO, 1,
        "There is not enough free disk space. Free space or choose another output directory.";
    DownloadNotFound = "download_not_found", Operation, NO, 1,
        "No download job has this ID in this session. List the downloads to find it.";
    DownloadNotStarted = "download_not_started", Operation, NO, 1,
        "No download started before the deadline. Inspect the page before choosing a trigger again.";
    DownloadOwnedElsewhere = "download_owned_elsewhere", Operation, NO, 1,
        "Another session owns this download. Inspect it from that session.";
    DownloadSetupCanceled = "download_setup_canceled", Cancelled, NO, 1,
        "Download setup was canceled. Start the download again if you still need it.";
    DownloadSetupFailed = "download_setup_failed", Operation, NO, 1,
        "Download setup failed. Check the output directory, then start again.";
    DownloadSizeMismatch = "download_size_mismatch", Operation, NO, 1,
        "The file size differs from what Chrome reported. Inspect the job before using the file.";
    DownloadStoreFailed = "download_store_failed", Operation, NO, 1,
        "The download journal could not be written. Check the session's state directory.";
    DownloadTargetDisabled = "download_target_disabled", Operation, NO, 1,
        "The download target is disabled. Observe the page and choose an enabled target.";
    DownloadTargetHidden = "download_target_hidden", Operation, NO, 1,
        "The download target is hidden. Observe the page and choose a visible target.";
    DownloadTargetNotFound = "download_target_not_found", Operation, NO, 1,
        "No element matched the download target. Observe the page and choose a target that exists.";
    DownloadTargetResolutionFailed = "download_target_resolution_failed", Operation, NO, 1,
        "The download target could not be inspected. Observe the page before choosing it again.";
    DownloadTargetStale = "download_target_stale", Operation, NO, 1,
        "The download target was replaced. Observe the page and choose it again.";
    DownloadTransportError = "download_transport_error", Operation, NO, 1,
        "The reply was lost. Inspect the download job before starting another.";
    DownloadTriggerFailed = "download_trigger_failed", Operation, NO, 1,
        "The trigger failed before a download started. Inspect the page before choosing a target again.";
    DownloadWaitBusy = "download_wait_busy", Operation, YES, 1,
        "Another wait is already watching this job. Get the job instead of waiting again.";
    DownloadWaitTimeout = "download_wait_timeout", Timeout, YES, 1,
        "The download is still running. Wait on the job again or get its state.";

    DatadomeBlocked = "datadome_blocked", Operation, NO, 1,
        "DataDome still blocks the page. Change the session's network identity before trying again.";
    DatadomeIpBanned = "datadome_ip_banned", Operation, NO, 1,
        "DataDome banned this IP address. Use a different proxy before trying again.";
    DatadomeFailed = "datadome_failed", Operation, NO, 1,
        "The DataDome challenge was not solved. Inspect the page before trying again.";
    DatadomeTimeout = "datadome_timeout", Timeout, NO, 1,
        "The DataDome challenge was not solved before the deadline. Inspect the page before trying again.";
    DatadomeBrowserError = "datadome_browser_error", Operation, NO, 1,
        "The browser failed while solving DataDome. Observe the page before trying again.";
    DatadomePuzzleError = "datadome_puzzle_error", Operation, NO, 1,
        "The DataDome puzzle could not be read. Observe the page before trying again.";
    DatadomeCleanupFailed = "datadome_cleanup_failed", Operation, NO, 1,
        "Interception cleanup did not finish. Restart the session before more DataDome work.";
    DatadomeInterceptionUnavailable = "datadome_interception_unavailable", Operation, NO, 1,
        "Request interception is in use or unavailable. Remove other interception before solving DataDome.";
    DatadomeTransportError = "datadome_transport_error", Operation, NO, 1,
        "The reply was lost. Observe the page before trying again.";
}

impl std::fmt::Display for DetailCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<DetailCode> for String {
    fn from(code: DetailCode) -> Self {
        code.as_str().to_owned()
    }
}

impl ErrorCode {
    pub const fn detail_code(self) -> DetailCode {
        match self {
            Self::ElementNotFound => DetailCode::ElementNotFound,
            Self::ElementNotVisible => DetailCode::ElementNotVisible,
            Self::Timeout => DetailCode::Timeout,
            Self::RetryExhausted => DetailCode::RetryExhausted,
            Self::Cdp => DetailCode::CdpError,
            Self::InvalidPage => DetailCode::InvalidPage,
            Self::InvalidParams => DetailCode::InvalidParams,
            Self::UnknownMethod => DetailCode::UnknownMethod,
            Self::Internal => DetailCode::Internal,
            Self::ProtocolMismatch => DetailCode::ProtocolMismatch,
            Self::MessageTooLarge => DetailCode::MessageTooLarge,
            Self::ServerBusy => DetailCode::ServerBusy,
            Self::ShuttingDown => DetailCode::ShuttingDown,
            Self::Cancelled => DetailCode::Cancelled,
            Self::Action => DetailCode::Action,
            Self::Operation => DetailCode::Operation,
            Self::ScreenshotTooLarge => DetailCode::ScreenshotTooLarge,
            Self::FileOutput => DetailCode::FileOutput,
            Self::RecordingUnsupported => DetailCode::RecordingUnsupported,
            Self::RecordingNotFound => DetailCode::RecordingNotFound,
            Self::RecordingConflict => DetailCode::RecordingConflict,
            Self::RecordingAlreadyActive => DetailCode::RecordingAlreadyActive,
            Self::RecordingInvalidState => DetailCode::RecordingInvalidState,
            Self::RecordingFailed => DetailCode::RecordingFailed,
            Self::DialogOpen => DetailCode::DialogOpen,
            Self::NavigationPending => DetailCode::NavigationPending,
            Self::PageUnresponsive => DetailCode::PageUnresponsive,
        }
    }

    pub fn for_detail(detail_code: &str) -> ErrorCode {
        DetailCode::parse(detail_code).map_or(ErrorCode::Operation, DetailCode::wire)
    }
}

pub fn hint_for(detail_code: &str) -> &'static str {
    DetailCode::parse(detail_code).map_or(UNLISTED_HINT, DetailCode::hint)
}

pub fn exit_code_for(detail_code: &str) -> i32 {
    DetailCode::parse(detail_code).map_or(1, DetailCode::exit_code)
}

#[cfg(test)]
mod tests;
