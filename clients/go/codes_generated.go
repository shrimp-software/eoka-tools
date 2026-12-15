// Generated from the eoka schema bundle by scripts/generate-protocol.mjs. Do not edit.

package eoka

const (
	// ClassElementNotFound is the protocol error class "ElementNotFound". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassElementNotFound ErrorClass = "ElementNotFound"

	// ClassElementNotVisible is the protocol error class "ElementNotVisible". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassElementNotVisible ErrorClass = "ElementNotVisible"

	// ClassTimeout is the protocol error class "Timeout". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassTimeout ErrorClass = "Timeout"

	// ClassRetryExhausted is the protocol error class "RetryExhausted". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRetryExhausted ErrorClass = "RetryExhausted"

	// ClassCDP is the protocol error class "Cdp". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassCDP ErrorClass = "Cdp"

	// ClassInvalidPage is the protocol error class "InvalidPage". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassInvalidPage ErrorClass = "InvalidPage"

	// ClassInvalidParams is the protocol error class "InvalidParams". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassInvalidParams ErrorClass = "InvalidParams"

	// ClassUnknownMethod is the protocol error class "UnknownMethod". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassUnknownMethod ErrorClass = "UnknownMethod"

	// ClassInternal is the protocol error class "Internal". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassInternal ErrorClass = "Internal"

	// ClassProtocolMismatch is the protocol error class "ProtocolMismatch". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassProtocolMismatch ErrorClass = "ProtocolMismatch"

	// ClassMessageTooLarge is the protocol error class "MessageTooLarge". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassMessageTooLarge ErrorClass = "MessageTooLarge"

	// ClassServerBusy is the protocol error class "ServerBusy". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassServerBusy ErrorClass = "ServerBusy"

	// ClassShuttingDown is the protocol error class "ShuttingDown". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassShuttingDown ErrorClass = "ShuttingDown"

	// ClassCancelled is the protocol error class "Cancelled". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassCancelled ErrorClass = "Cancelled"

	// ClassAction is the protocol error class "Action". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassAction ErrorClass = "Action"

	// ClassOperation is the protocol error class "Operation". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassOperation ErrorClass = "Operation"

	// ClassScreenshotTooLarge is the protocol error class "ScreenshotTooLarge". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassScreenshotTooLarge ErrorClass = "ScreenshotTooLarge"

	// ClassFileOutput is the protocol error class "FileOutput". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassFileOutput ErrorClass = "FileOutput"

	// ClassRecordingUnsupported is the protocol error class "RecordingUnsupported". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRecordingUnsupported ErrorClass = "RecordingUnsupported"

	// ClassRecordingNotFound is the protocol error class "RecordingNotFound". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRecordingNotFound ErrorClass = "RecordingNotFound"

	// ClassRecordingConflict is the protocol error class "RecordingConflict". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRecordingConflict ErrorClass = "RecordingConflict"

	// ClassRecordingAlreadyActive is the protocol error class "RecordingAlreadyActive". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRecordingAlreadyActive ErrorClass = "RecordingAlreadyActive"

	// ClassRecordingInvalidState is the protocol error class "RecordingInvalidState". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRecordingInvalidState ErrorClass = "RecordingInvalidState"

	// ClassRecordingFailed is the protocol error class "RecordingFailed". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassRecordingFailed ErrorClass = "RecordingFailed"

	// ClassDialogOpen is the protocol error class "DialogOpen". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassDialogOpen ErrorClass = "DialogOpen"

	// ClassNavigationPending is the protocol error class "NavigationPending". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassNavigationPending ErrorClass = "NavigationPending"

	// ClassPageUnresponsive is the protocol error class "PageUnresponsive". Error.Class holds a
	// class; Error.Detail.Code holds the precise Code* reason.
	ClassPageUnresponsive ErrorClass = "PageUnresponsive"
)

const (
	// CodeElementNotFound is the "element_not_found" reason, reported in class ElementNotFound. No element matched. Check the selector against a fresh observation of the page, or wait for the element before retrying.
	CodeElementNotFound Code = "element_not_found"

	// CodeElementNotVisible is the "element_not_visible" reason, reported in class ElementNotVisible. The element exists but is not rendered. Wait for it to become visible, scroll it into view, or target a visible element.
	CodeElementNotVisible Code = "element_not_visible"

	// CodeTimeout is the "timeout" reason, reported in class Timeout. The condition did not hold before the deadline. Observe the page to see its state, then retry with a longer timeout or a different condition.
	CodeTimeout Code = "timeout"

	// CodeRetryExhausted is the "retry_exhausted" reason, reported in class RetryExhausted. Every attempt already failed. Observe the page and change the request instead of retrying it unchanged.
	CodeRetryExhausted Code = "retry_exhausted"

	// CodeCDPError is the "cdp_error" reason, reported in class Cdp. Chrome rejected the command. Wait for the page state the message names, then retry.
	CodeCDPError Code = "cdp_error"

	// CodeJavascriptError is the "javascript_error" reason, reported in class Cdp. The page's JavaScript threw. Fix the script or wait for the page state the message names, then retry.
	CodeJavascriptError Code = "javascript_error"

	// CodeInvalidPage is the "invalid_page" reason, reported in class InvalidPage. The page ID is unknown or its tab is closed. List the tabs and use a current page ID.
	CodeInvalidPage Code = "invalid_page"

	// CodeInvalidParams is the "invalid_params" reason, reported in class InvalidParams. Fix the parameter the message names; the same request fails again unchanged.
	CodeInvalidParams Code = "invalid_params"

	// CodeUnknownMethod is the "unknown_method" reason, reported in class UnknownMethod. Use a method the server lists in its hello reply or tool manifest.
	CodeUnknownMethod Code = "unknown_method"

	// CodeInternal is the "internal" reason, reported in class Internal. The server failed unexpectedly. Read the message, retry once, and report it if it repeats.
	CodeInternal Code = "internal"

	// CodeProtocolMismatch is the "protocol_mismatch" reason, reported in class ProtocolMismatch. Client and server speak different protocol versions. Upgrade one side so they match.
	CodeProtocolMismatch Code = "protocol_mismatch"

	// CodeMessageTooLarge is the "message_too_large" reason, reported in class MessageTooLarge. Ask for less data: narrow the selector, lower the size limit, or write the output to a file.
	CodeMessageTooLarge Code = "message_too_large"

	// CodeServerBusy is the "server_busy" reason, reported in class ServerBusy. Too many requests are in flight. Wait for one to finish, then send this one again.
	CodeServerBusy Code = "server_busy"

	// CodeShuttingDown is the "shutting_down" reason, reported in class ShuttingDown. The server is shutting down. Start a new session before sending more requests.
	CodeShuttingDown Code = "shutting_down"

	// CodeCancelled is the "cancelled" reason, reported in class Cancelled. The request was cancelled. Observe the page or inspect the operation before sending it again.
	CodeCancelled Code = "cancelled"

	// CodeAction is the "action" reason, reported in class Action. Inspect the action receipt to see whether input was dispatched before repeating the action.
	CodeAction Code = "action"

	// CodeOperation is the "operation" reason, reported in class Operation. Inspect the operation and the page before repeating the request.
	CodeOperation Code = "operation"

	// CodeScreenshotTooLarge is the "screenshot_too_large" reason, reported in class ScreenshotTooLarge. Write the screenshot to a file with output instead of returning it inline.
	CodeScreenshotTooLarge Code = "screenshot_too_large"

	// CodeFileOutput is the "file_output" reason, reported in class FileOutput. Choose an output path in a writable directory where no file exists yet.
	CodeFileOutput Code = "file_output"

	// CodeRecordingUnsupported is the "recording_unsupported" reason, reported in class RecordingUnsupported. This browser or page cannot record natively. Continue without a recording.
	CodeRecordingUnsupported Code = "recording_unsupported"

	// CodeRecordingNotFound is the "recording_not_found" reason, reported in class RecordingNotFound. Use the recording ID that starting the recording returned.
	CodeRecordingNotFound Code = "recording_not_found"

	// CodeRecordingConflict is the "recording_conflict" reason, reported in class RecordingConflict. Another recorder owns this page. Stop or cancel it before starting a new recording.
	CodeRecordingConflict Code = "recording_conflict"

	// CodeRecordingAlreadyActive is the "recording_already_active" reason, reported in class RecordingAlreadyActive. A recording is already running on this page. Stop or cancel it first.
	CodeRecordingAlreadyActive Code = "recording_already_active"

	// CodeRecordingInvalidState is the "recording_invalid_state" reason, reported in class RecordingInvalidState. The recording's state does not allow this. Get the recording to see its state.
	CodeRecordingInvalidState Code = "recording_invalid_state"

	// CodeRecordingFailed is the "recording_failed" reason, reported in class RecordingFailed. Read the failure stage and partial path in the recording, then start a new recording if you still need one.
	CodeRecordingFailed Code = "recording_failed"

	// CodeDialogOpen is the "dialog_open" reason, reported in class DialogOpen. Accept or dismiss the dialog, then observe the page.
	CodeDialogOpen Code = "dialog_open"

	// CodeNavigationPending is the "navigation_pending" reason, reported in class NavigationPending. Wait for the navigation to commit, or abandon it by reloading or opening another URL.
	CodeNavigationPending Code = "navigation_pending"

	// CodePageUnresponsive is the "page_unresponsive" reason, reported in class PageUnresponsive. Retry once the page settles. If it stays frozen, continue in a new tab.
	CodePageUnresponsive Code = "page_unresponsive"

	// CodeNavigationTimeout is the "navigation_timeout" reason, reported in class Timeout. The load was stopped and the tab kept its page. Observe the page, then open the URL again or wait longer.
	CodeNavigationTimeout Code = "navigation_timeout"

	// CodeNoDialog is the "no_dialog" reason, reported in class Cdp. No JavaScript dialog is open on this page, so there is nothing to accept or dismiss. Continue with the next command.
	CodeNoDialog Code = "no_dialog"

	// CodeActionTimeout is the "action_timeout" reason, reported in class Timeout. The action missed its deadline. Check the receipt for dispatch and observe the page before retrying with a longer timeout.
	CodeActionTimeout Code = "action_timeout"

	// CodeLaunchFailed is the "launch_failed" reason, reported in class Internal. Chrome did not start. Check the executable, sandbox and free disk space, then launch again.
	CodeLaunchFailed Code = "launch_failed"

	// CodeChromeNotFound is the "chrome_not_found" reason, reported in class Internal. Install Chrome or Chromium, or pass its executable path explicitly.
	CodeChromeNotFound Code = "chrome_not_found"

	// CodeInvalidURL is the "invalid_url" reason, reported in class Internal. Pass an absolute URL with a scheme, such as https://example.com/.
	CodeInvalidURL Code = "invalid_url"

	// CodeResultTooLarge is the "result_too_large" reason, reported in class MessageTooLarge. Return less data from the script, or raise its size limit.
	CodeResultTooLarge Code = "result_too_large"

	// CodeDecodeFailed is the "decode_failed" reason, reported in class Internal. Chrome returned data that could not be decoded. Retry the command.
	CodeDecodeFailed Code = "decode_failed"

	// CodeActionFailed is the "action_failed" reason, reported in class Action. Inspect the action receipt to see whether input landed before repeating the action.
	CodeActionFailed Code = "action_failed"

	// CodeInputState is the "input_state" reason, reported in class Internal. Release all held inputs, observe the page, then retry.
	CodeInputState Code = "input_state"

	// CodeUnsupportedInput is the "unsupported_input" reason, reported in class InvalidParams. The target does not accept this input. Choose a different element or action.
	CodeUnsupportedInput Code = "unsupported_input"

	// CodeInvalidInputValue is the "invalid_input_value" reason, reported in class InvalidParams. The control cannot hold this value. Pass a value in the control's own format.
	CodeInvalidInputValue Code = "invalid_input_value"

	// CodeTargetUnavailable is the "target_unavailable" reason, reported in class Operation. No element matched within 5 s, or it is not rendered. Observe the page and retry with a target that matches; for an element that appears later, raise the action timeout.
	CodeTargetUnavailable Code = "target_unavailable"

	// CodeTargetStale is the "target_stale" reason, reported in class Operation. The element was replaced. Find it again before acting on it.
	CodeTargetStale Code = "target_stale"

	// CodeTargetCrashed is the "target_crashed" reason, reported in class Operation. The page's renderer crashed. Reload the page or open a URL to continue.
	CodeTargetCrashed Code = "target_crashed"

	// CodeTargetClosed is the "target_closed" reason, reported in class Operation. The tab or frame was closed. Switch to another tab or open a new one.
	CodeTargetClosed Code = "target_closed"

	// CodeUnresponsive is the "unresponsive" reason, reported in class PageUnresponsive. The page did not answer: a script may be blocking it or a dialog may be open. Answer the dialog, wait and retry, or open a new tab.
	CodeUnresponsive Code = "unresponsive"

	// CodeAmbiguousTarget is the "ambiguous_target" reason, reported in class InvalidParams. More than one element matched. Use a more specific selector or locator.
	CodeAmbiguousTarget Code = "ambiguous_target"

	// CodeActionabilityChanged is the "actionability_changed" reason, reported in class Operation. The target moved, changed or became covered. Observe the page and retry.
	CodeActionabilityChanged Code = "actionability_changed"

	// CodeHistoryUnavailable is the "history_unavailable" reason, reported in class Operation. There is no history entry in that direction. Open a URL instead.
	CodeHistoryUnavailable Code = "history_unavailable"

	// CodeExpectationRequired is the "expectation_required" reason, reported in class InvalidParams. Nothing was sent to the page. Add an expectation that is false now and true after the action, or use explore mode for deliberate unverified input.
	CodeExpectationRequired Code = "expectation_required"

	// CodeExpectationAlreadySatisfied is the "expectation_already_satisfied" reason, reported in class InvalidParams. Nothing was sent: the expectation already held, so it proves nothing. Use a condition that is false now, or omit it if the result is unknown.
	CodeExpectationAlreadySatisfied Code = "expectation_already_satisfied"

	// CodeInvalidExpectation is the "invalid_expectation" reason, reported in class InvalidParams. Fix the expectation's kind and fields.
	CodeInvalidExpectation Code = "invalid_expectation"

	// CodeInvalidTimeout is the "invalid_timeout" reason, reported in class InvalidParams. Pass a timeout between 1 millisecond and 24 hours.
	CodeInvalidTimeout Code = "invalid_timeout"

	// CodeInvalidArgument is the "invalid_argument" reason, reported in class InvalidParams. Fix the argument the message names; the same request fails again unchanged.
	CodeInvalidArgument Code = "invalid_argument"

	// CodeAmbiguousDestination is the "ambiguous_destination" reason, reported in class Operation. More than one tab satisfied the expectation. List the tabs and pick the one you meant.
	CodeAmbiguousDestination Code = "ambiguous_destination"

	// CodeNavigationFailed is the "navigation_failed" reason, reported in class Internal. Chrome could not load the URL. Check the address and the network, then retry.
	CodeNavigationFailed Code = "navigation_failed"

	// CodeNavigationAborted is the "navigation_aborted" reason, reported in class Operation. The navigation was replaced or became a download. Observe the page and retry if the load is still needed.
	CodeNavigationAborted Code = "navigation_aborted"

	// CodeValueMismatch is the "value_mismatch" reason, reported in class Internal. The control settled on a different value. Read it back, then fill it again or type instead.
	CodeValueMismatch Code = "value_mismatch"

	// CodeDownloadBusy is the "download_busy" reason, reported in class Operation. Another download owns this browser's downloads. Wait for it to finish, then start this one.
	CodeDownloadBusy Code = "download_busy"

	// CodeDownloadUnsupported is the "download_unsupported" reason, reported in class Operation. This browser connection cannot observe downloads. Use a browser this session launched.
	CodeDownloadUnsupported Code = "download_unsupported"

	// CodeUnsupported is the "unsupported" reason, reported in class Operation. The browser or connection does not support this operation. Use a launched browser or a different command.
	CodeUnsupported Code = "unsupported"

	// CodePreconditionFailed is the "precondition_failed" reason, reported in class Operation. The page or frame is not in a state that allows this. List the frames or observe the page, then retry with a current target.
	CodePreconditionFailed Code = "precondition_failed"

	// CodeBusy is the "busy" reason, reported in class Operation. Another owner holds this resource. Wait for it to finish, then retry.
	CodeBusy Code = "busy"

	// CodeInvalidState is the "invalid_state" reason, reported in class Operation. The handle's state does not allow this. Get a fresh handle or record first.
	CodeInvalidState Code = "invalid_state"

	// CodeCleanupUncertain is the "cleanup_uncertain" reason, reported in class Operation. Cleanup was not acknowledged. Release all held inputs and observe the page before more input.
	CodeCleanupUncertain Code = "cleanup_uncertain"

	// CodeTransport is the "transport" reason, reported in class Internal. The connection to Chrome failed. Retry, and relaunch the browser if it repeats.
	CodeTransport Code = "transport"

	// CodeSerialization is the "serialization" reason, reported in class Internal. A value could not be converted to or from JSON. Check the arguments and the page's result.
	CodeSerialization Code = "serialization"

	// CodeIo is the "io" reason, reported in class Internal. A file or process operation failed. Check the path and its permissions, then retry.
	CodeIo Code = "io"

	// CodePatching is the "patching" reason, reported in class Internal. Binary patching failed. Launch without patching (unset EOKA_PATCH_BINARY), or set EOKA_CHROME_PATH to Chrome's real executable.
	CodePatching Code = "patching"

	// CodeNoBrowserOpen is the "no_browser_open" reason, reported in class Operation. Open a URL first (open in the CLI, navigate in MCP, a new page in an SDK), then run this command.
	CodeNoBrowserOpen Code = "no_browser_open"

	// CodeBrowserLost is the "browser_lost" reason, reported in class Operation. Launch a fresh browser: open a URL in the CLI or MCP, or start a new Browser in an SDK. Pages, logins held only in memory and in-page state are gone.
	CodeBrowserLost Code = "browser_lost"

	// CodeNoActiveTab is the "no_active_tab" reason, reported in class Operation. Open a URL or switch to an existing tab before page commands.
	CodeNoActiveTab Code = "no_active_tab"

	// CodeSessionUnavailable is the "session_unavailable" reason, reported in class Operation. Start the session by opening a URL, then run this command.
	CodeSessionUnavailable Code = "session_unavailable"

	// CodeInvalidInput is the "invalid_input" reason, reported in class InvalidParams. Fix the input the message names; the same request fails again unchanged.
	CodeInvalidInput Code = "invalid_input"

	// CodeUnknownCommand is the "unknown_command" reason, reported in class UnknownMethod. Use a command from the tool manifest.
	CodeUnknownCommand Code = "unknown_command"

	// CodeFeatureUnavailable is the "feature_unavailable" reason, reported in class UnknownMethod. This build does not include the feature. Install a build that includes it.
	CodeFeatureUnavailable Code = "feature_unavailable"

	// CodeUnsupportedOperation is the "unsupported_operation" reason, reported in class Operation. This session cannot run the operation. Use a session that supports it.
	CodeUnsupportedOperation Code = "unsupported_operation"

	// CodeTransportError is the "transport_error" reason, reported in class Internal. The connection to the session failed. Retry, and restart the session if it repeats.
	CodeTransportError Code = "transport_error"

	// CodeEokaError is the "eoka_error" reason, reported in class Internal. Read the message and observe the page before retrying.
	CodeEokaError Code = "eoka_error"

	// CodeDaemonBusy is the "daemon_busy" reason, reported in class ServerBusy. Run it again once the running command returns.
	CodeDaemonBusy Code = "daemon_busy"

	// CodeDaemonUnresponsive is the "daemon_unresponsive" reason, reported in class Internal. The session did not answer. Retry, and restart the session if it repeats.
	CodeDaemonUnresponsive Code = "daemon_unresponsive"

	// CodeReplyTimeout is the "reply_timeout" reason, reported in class Operation. The session did not reply in time. Check the session's status before repeating the command.
	CodeReplyTimeout Code = "reply_timeout"

	// CodeFrameTransportError is the "frame_transport_error" reason, reported in class Operation. The session's reply could not be read. Check the session's status before repeating the command.
	CodeFrameTransportError Code = "frame_transport_error"

	// CodeSessionModeConflict is the "session_mode_conflict" reason, reported in class InvalidParams. The session already runs in another mode. Use a different session name or close this one first.
	CodeSessionModeConflict Code = "session_mode_conflict"

	// CodeSessionConfigurationConflict is the "session_configuration_conflict" reason, reported in class InvalidParams. The session already runs with other launch options. Use a different session name or close this one first.
	CodeSessionConfigurationConflict Code = "session_configuration_conflict"

	// CodeCallerLeft is the "caller_left" reason, reported in class Cancelled. The caller disconnected. Inspect the operation before repeating it.
	CodeCallerLeft Code = "caller_left"

	// CodeBatchError is the "batch_error" reason, reported in class Operation. Inspect each step's result and rerun only the steps that did not run.
	CodeBatchError Code = "batch_error"

	// CodeAgentError is the "agent_error" reason, reported in class Operation. Observe the page and choose the next step from the fresh observation.
	CodeAgentError Code = "agent_error"

	// CodeObservationTransportError is the "observation_transport_error" reason, reported in class Operation. The observation reply was lost. Observe the page again before acting.
	CodeObservationTransportError Code = "observation_transport_error"

	// CodeOperationPending is the "operation_pending" reason, reported in class Operation. Wait on the operation ID and inspect it; do not repeat the action.
	CodeOperationPending Code = "operation_pending"

	// CodeNotDispatched is the "not_dispatched" reason, reported in class Operation. Nothing was dispatched. Fix the cause in the message, then run the action again.
	CodeNotDispatched Code = "not_dispatched"

	// CodeOutcomeUnknown is the "outcome_unknown" reason, reported in class Operation. Inspect the operation ID and the page before further input; do not repeat the action.
	CodeOutcomeUnknown Code = "outcome_unknown"

	// CodeOperationTransportError is the "operation_transport_error" reason, reported in class Operation. The reply was lost after the operation may have started. Inspect the operation ID before repeating it.
	CodeOperationTransportError Code = "operation_transport_error"

	// CodeOperationError is the "operation_error" reason, reported in class Operation. Inspect the operation record before repeating the action.
	CodeOperationError Code = "operation_error"

	// CodeOperationIDConflict is the "operation_id_conflict" reason, reported in class InvalidParams. This operation ID already names an action with other arguments; nothing was dispatched. Inspect it, or use a new ID for a new action.
	CodeOperationIDConflict Code = "operation_id_conflict"

	// CodeInvalidAction is the "invalid_action" reason, reported in class InvalidParams. Fix the action description; nothing was dispatched.
	CodeInvalidAction Code = "invalid_action"

	// CodeRuntimeInterrupted is the "runtime_interrupted" reason, reported in class Operation. The runtime restarted while the operation ran. Inspect the page before repeating it.
	CodeRuntimeInterrupted Code = "runtime_interrupted"

	// CodeCleanupFailed is the "cleanup_failed" reason, reported in class Operation. Cleanup did not finish. Release all held inputs and observe the page before more input.
	CodeCleanupFailed Code = "cleanup_failed"

	// CodeNetworkRecorderFailed is the "network_recorder_failed" reason, reported in class Operation. The network recorder could not apply the request. Check its status, then start recording again.
	CodeNetworkRecorderFailed Code = "network_recorder_failed"

	// CodeNetworkRecorderIdle is the "network_recorder_idle" reason, reported in class Operation. No network recorder has been started. Start network recording first.
	CodeNetworkRecorderIdle Code = "network_recorder_idle"

	// CodeNetworkEntryNotFound is the "network_entry_not_found" reason, reported in class Operation. No recorded network entry has this ID. List the network log to find current IDs.
	CodeNetworkEntryNotFound Code = "network_entry_not_found"

	// CodeNetworkWaitTimeout is the "network_wait_timeout" reason, reported in class Timeout. No matching request was recorded before the deadline. Check the pattern against the network log, then wait again.
	CodeNetworkWaitTimeout Code = "network_wait_timeout"

	// CodeInterceptRuleNotFound is the "intercept_rule_not_found" reason, reported in class Operation. No intercept rule has this ID. List the intercept rules to find current IDs.
	CodeInterceptRuleNotFound Code = "intercept_rule_not_found"

	// CodeFileURLBlocked is the "file_url_blocked" reason, reported in class InvalidParams. Use an http(s) URL, or set EOKA_ALLOW_FILE_URLS=1 to allow file: URLs.
	CodeFileURLBlocked Code = "file_url_blocked"

	// CodeStateFileUnreadable is the "state_file_unreadable" reason, reported in class InvalidParams. Pass the path of a state file that a save-state command wrote.
	CodeStateFileUnreadable Code = "state_file_unreadable"

	// CodeWasmMemoryUnavailable is the "wasm_memory_unavailable" reason, reported in class Operation. No WebAssembly memory was found, or the range is outside it. Inspect the page's modules with wasm info, or pass the memory expression explicitly.
	CodeWasmMemoryUnavailable Code = "wasm_memory_unavailable"

	// CodeFetchFailed is the "fetch_failed" reason, reported in class Operation. The request failed in the page. Check the URL and the page's network access, then retry.
	CodeFetchFailed Code = "fetch_failed"

	// CodeFetchBinaryBody is the "fetch_binary_body" reason, reported in class InvalidParams. The response body is binary. Request it as base64 or save it to a file.
	CodeFetchBinaryBody Code = "fetch_binary_body"

	// CodeFetchBodyTruncated is the "fetch_body_truncated" reason, reported in class MessageTooLarge. The body exceeded its limit. Raise the limit or save the body to a file.
	CodeFetchBodyTruncated Code = "fetch_body_truncated"

	// CodeChallengeUnresolved is the "challenge_unresolved" reason, reported in class Operation. A bot challenge still answered after a browser tab tried to clear it. Open the URL, clear the challenge there, then retry.
	CodeChallengeUnresolved Code = "challenge_unresolved"

	// CodeFileStart is the "file_start" reason, reported in class FileOutput. The output file could not be created. Choose a path in a writable directory where no file exists yet.
	CodeFileStart Code = "file_start"

	// CodeFileStop is the "file_stop" reason, reported in class FileOutput. Writing stopped before the file was complete. Check the partial path and free disk space.
	CodeFileStop Code = "file_stop"

	// CodeFileRead is the "file_read" reason, reported in class FileOutput. The source data could not be read. Retry the capture.
	CodeFileRead Code = "file_read"

	// CodeFileWrite is the "file_write" reason, reported in class FileOutput. The output could not be written. Check free disk space and permissions, then retry with a new path.
	CodeFileWrite Code = "file_write"

	// CodeFileFlush is the "file_flush" reason, reported in class FileOutput. The output could not be flushed to disk. Check free disk space, then retry with a new path.
	CodeFileFlush Code = "file_flush"

	// CodeFileClose is the "file_close" reason, reported in class FileOutput. The output file could not be closed. Check free disk space, then retry with a new path.
	CodeFileClose Code = "file_close"

	// CodeFilePublish is the "file_publish" reason, reported in class FileOutput. The finished file could not be moved into place. Choose an output path where no file exists yet.
	CodeFilePublish Code = "file_publish"

	// CodeFileCancel is the "file_cancel" reason, reported in class FileOutput. The output was cancelled. Remove the partial file if one remains.
	CodeFileCancel Code = "file_cancel"

	// CodeFileDisconnect is the "file_disconnect" reason, reported in class FileOutput. The browser disconnected while writing. Remove the partial file and capture again.
	CodeFileDisconnect Code = "file_disconnect"

	// CodeDownloadAdmissionFailed is the "download_admission_failed" reason, reported in class Operation. The download was not admitted. Inspect the page before choosing a target again.
	CodeDownloadAdmissionFailed Code = "download_admission_failed"

	// CodeDownloadCanceled is the "download_canceled" reason, reported in class Cancelled. The download was canceled. Start a new download if you still need the file.
	CodeDownloadCanceled Code = "download_canceled"

	// CodeDownloadCleanupFailed is the "download_cleanup_failed" reason, reported in class Operation. Staged files could not be cleaned up. Inspect the job and remove leftover files.
	CodeDownloadCleanupFailed Code = "download_cleanup_failed"

	// CodeDownloadDestinationExists is the "download_destination_exists" reason, reported in class Operation. A file already exists at the output path. Choose a new path or remove the file.
	CodeDownloadDestinationExists Code = "download_destination_exists"

	// CodeDownloadEventLoss is the "download_event_loss" reason, reported in class Operation. Download events were lost, so completion cannot be proven. Inspect the job and its files.
	CodeDownloadEventLoss Code = "download_event_loss"

	// CodeDownloadFailed is the "download_failed" reason, reported in class Operation. Chrome reported the download failed. Inspect the page and the job before starting it again.
	CodeDownloadFailed Code = "download_failed"

	// CodeDownloadInterrupted is the "download_interrupted" reason, reported in class Operation. The download was interrupted. Inspect the job and its retained files before starting again.
	CodeDownloadInterrupted Code = "download_interrupted"

	// CodeDownloadInvalidEvent is the "download_invalid_event" reason, reported in class Operation. Chrome sent an unexpected download event. Inspect the job before starting again.
	CodeDownloadInvalidEvent Code = "download_invalid_event"

	// CodeDownloadInvalidFile is the "download_invalid_file" reason, reported in class Operation. The downloaded file failed verification. Inspect the job and the file before using it.
	CodeDownloadInvalidFile Code = "download_invalid_file"

	// CodeDownloadIoError is the "download_io_error" reason, reported in class Operation. A file operation failed. Check the output directory, permissions and free disk space.
	CodeDownloadIoError Code = "download_io_error"

	// CodeDownloadMultipleFiles is the "download_multiple_files" reason, reported in class Operation. The trigger started several downloads. Choose a trigger that downloads one file.
	CodeDownloadMultipleFiles Code = "download_multiple_files"

	// CodeDownloadNoSpace is the "download_no_space" reason, reported in class Operation. There is not enough free disk space. Free space or choose another output directory.
	CodeDownloadNoSpace Code = "download_no_space"

	// CodeDownloadNotFound is the "download_not_found" reason, reported in class Operation. No download job has this ID in this session. List the downloads to find it.
	CodeDownloadNotFound Code = "download_not_found"

	// CodeDownloadNotStarted is the "download_not_started" reason, reported in class Operation. No download started before the deadline. Inspect the page before choosing a trigger again.
	CodeDownloadNotStarted Code = "download_not_started"

	// CodeDownloadOwnedElsewhere is the "download_owned_elsewhere" reason, reported in class Operation. Another session owns this download. Inspect it from that session.
	CodeDownloadOwnedElsewhere Code = "download_owned_elsewhere"

	// CodeDownloadSetupCanceled is the "download_setup_canceled" reason, reported in class Cancelled. Download setup was canceled. Start the download again if you still need it.
	CodeDownloadSetupCanceled Code = "download_setup_canceled"

	// CodeDownloadSetupFailed is the "download_setup_failed" reason, reported in class Operation. Download setup failed. Check the output directory, then start again.
	CodeDownloadSetupFailed Code = "download_setup_failed"

	// CodeDownloadSizeMismatch is the "download_size_mismatch" reason, reported in class Operation. The file size differs from what Chrome reported. Inspect the job before using the file.
	CodeDownloadSizeMismatch Code = "download_size_mismatch"

	// CodeDownloadStoreFailed is the "download_store_failed" reason, reported in class Operation. The download journal could not be written. Check the session's state directory.
	CodeDownloadStoreFailed Code = "download_store_failed"

	// CodeDownloadTargetDisabled is the "download_target_disabled" reason, reported in class Operation. The download target is disabled. Observe the page and choose an enabled target.
	CodeDownloadTargetDisabled Code = "download_target_disabled"

	// CodeDownloadTargetHidden is the "download_target_hidden" reason, reported in class Operation. The download target is hidden. Observe the page and choose a visible target.
	CodeDownloadTargetHidden Code = "download_target_hidden"

	// CodeDownloadTargetNotFound is the "download_target_not_found" reason, reported in class Operation. No element matched the download target. Observe the page and choose a target that exists.
	CodeDownloadTargetNotFound Code = "download_target_not_found"

	// CodeDownloadTargetResolutionFailed is the "download_target_resolution_failed" reason, reported in class Operation. The download target could not be inspected. Observe the page before choosing it again.
	CodeDownloadTargetResolutionFailed Code = "download_target_resolution_failed"

	// CodeDownloadTargetStale is the "download_target_stale" reason, reported in class Operation. The download target was replaced. Observe the page and choose it again.
	CodeDownloadTargetStale Code = "download_target_stale"

	// CodeDownloadTransportError is the "download_transport_error" reason, reported in class Operation. The reply was lost. Inspect the download job before starting another.
	CodeDownloadTransportError Code = "download_transport_error"

	// CodeDownloadTriggerFailed is the "download_trigger_failed" reason, reported in class Operation. The trigger failed before a download started. Inspect the page before choosing a target again.
	CodeDownloadTriggerFailed Code = "download_trigger_failed"

	// CodeDownloadWaitBusy is the "download_wait_busy" reason, reported in class Operation. Another wait is already watching this job. Get the job instead of waiting again.
	CodeDownloadWaitBusy Code = "download_wait_busy"

	// CodeDownloadWaitTimeout is the "download_wait_timeout" reason, reported in class Timeout. The download is still running. Wait on the job again or get its state.
	CodeDownloadWaitTimeout Code = "download_wait_timeout"

	// CodeDatadomeBlocked is the "datadome_blocked" reason, reported in class Operation. DataDome still blocks the page. Change the session's network identity before trying again.
	CodeDatadomeBlocked Code = "datadome_blocked"

	// CodeDatadomeIPBanned is the "datadome_ip_banned" reason, reported in class Operation. DataDome banned this IP address. Use a different proxy before trying again.
	CodeDatadomeIPBanned Code = "datadome_ip_banned"

	// CodeDatadomeFailed is the "datadome_failed" reason, reported in class Operation. The DataDome challenge was not solved. Inspect the page before trying again.
	CodeDatadomeFailed Code = "datadome_failed"

	// CodeDatadomeTimeout is the "datadome_timeout" reason, reported in class Timeout. The DataDome challenge was not solved before the deadline. Inspect the page before trying again.
	CodeDatadomeTimeout Code = "datadome_timeout"

	// CodeDatadomeBrowserError is the "datadome_browser_error" reason, reported in class Operation. The browser failed while solving DataDome. Observe the page before trying again.
	CodeDatadomeBrowserError Code = "datadome_browser_error"

	// CodeDatadomePuzzleError is the "datadome_puzzle_error" reason, reported in class Operation. The DataDome puzzle could not be read. Observe the page before trying again.
	CodeDatadomePuzzleError Code = "datadome_puzzle_error"

	// CodeDatadomeCleanupFailed is the "datadome_cleanup_failed" reason, reported in class Operation. Interception cleanup did not finish. Restart the session before more DataDome work.
	CodeDatadomeCleanupFailed Code = "datadome_cleanup_failed"

	// CodeDatadomeInterceptionUnavailable is the "datadome_interception_unavailable" reason, reported in class Operation. Request interception is in use or unavailable. Remove other interception before solving DataDome.
	CodeDatadomeInterceptionUnavailable Code = "datadome_interception_unavailable"

	// CodeDatadomeTransportError is the "datadome_transport_error" reason, reported in class Operation. The reply was lost. Observe the page before trying again.
	CodeDatadomeTransportError Code = "datadome_transport_error"
)

var codeHints = map[Code]string{
	CodeElementNotFound:                 "No element matched. Check the selector against a fresh observation of the page, or wait for the element before retrying.",
	CodeElementNotVisible:               "The element exists but is not rendered. Wait for it to become visible, scroll it into view, or target a visible element.",
	CodeTimeout:                         "The condition did not hold before the deadline. Observe the page to see its state, then retry with a longer timeout or a different condition.",
	CodeRetryExhausted:                  "Every attempt already failed. Observe the page and change the request instead of retrying it unchanged.",
	CodeCDPError:                        "Chrome rejected the command. Wait for the page state the message names, then retry.",
	CodeJavascriptError:                 "The page's JavaScript threw. Fix the script or wait for the page state the message names, then retry.",
	CodeInvalidPage:                     "The page ID is unknown or its tab is closed. List the tabs and use a current page ID.",
	CodeInvalidParams:                   "Fix the parameter the message names; the same request fails again unchanged.",
	CodeUnknownMethod:                   "Use a method the server lists in its hello reply or tool manifest.",
	CodeInternal:                        "The server failed unexpectedly. Read the message, retry once, and report it if it repeats.",
	CodeProtocolMismatch:                "Client and server speak different protocol versions. Upgrade one side so they match.",
	CodeMessageTooLarge:                 "Ask for less data: narrow the selector, lower the size limit, or write the output to a file.",
	CodeServerBusy:                      "Too many requests are in flight. Wait for one to finish, then send this one again.",
	CodeShuttingDown:                    "The server is shutting down. Start a new session before sending more requests.",
	CodeCancelled:                       "The request was cancelled. Observe the page or inspect the operation before sending it again.",
	CodeAction:                          "Inspect the action receipt to see whether input was dispatched before repeating the action.",
	CodeOperation:                       "Inspect the operation and the page before repeating the request.",
	CodeScreenshotTooLarge:              "Write the screenshot to a file with output instead of returning it inline.",
	CodeFileOutput:                      "Choose an output path in a writable directory where no file exists yet.",
	CodeRecordingUnsupported:            "This browser or page cannot record natively. Continue without a recording.",
	CodeRecordingNotFound:               "Use the recording ID that starting the recording returned.",
	CodeRecordingConflict:               "Another recorder owns this page. Stop or cancel it before starting a new recording.",
	CodeRecordingAlreadyActive:          "A recording is already running on this page. Stop or cancel it first.",
	CodeRecordingInvalidState:           "The recording's state does not allow this. Get the recording to see its state.",
	CodeRecordingFailed:                 "Read the failure stage and partial path in the recording, then start a new recording if you still need one.",
	CodeDialogOpen:                      "Accept or dismiss the dialog, then observe the page.",
	CodeNavigationPending:               "Wait for the navigation to commit, or abandon it by reloading or opening another URL.",
	CodePageUnresponsive:                "Retry once the page settles. If it stays frozen, continue in a new tab.",
	CodeNavigationTimeout:               "The load was stopped and the tab kept its page. Observe the page, then open the URL again or wait longer.",
	CodeNoDialog:                        "No JavaScript dialog is open on this page, so there is nothing to accept or dismiss. Continue with the next command.",
	CodeActionTimeout:                   "The action missed its deadline. Check the receipt for dispatch and observe the page before retrying with a longer timeout.",
	CodeLaunchFailed:                    "Chrome did not start. Check the executable, sandbox and free disk space, then launch again.",
	CodeChromeNotFound:                  "Install Chrome or Chromium, or pass its executable path explicitly.",
	CodeInvalidURL:                      "Pass an absolute URL with a scheme, such as https://example.com/.",
	CodeResultTooLarge:                  "Return less data from the script, or raise its size limit.",
	CodeDecodeFailed:                    "Chrome returned data that could not be decoded. Retry the command.",
	CodeActionFailed:                    "Inspect the action receipt to see whether input landed before repeating the action.",
	CodeInputState:                      "Release all held inputs, observe the page, then retry.",
	CodeUnsupportedInput:                "The target does not accept this input. Choose a different element or action.",
	CodeInvalidInputValue:               "The control cannot hold this value. Pass a value in the control's own format.",
	CodeTargetUnavailable:               "No element matched within 5 s, or it is not rendered. Observe the page and retry with a target that matches; for an element that appears later, raise the action timeout.",
	CodeTargetStale:                     "The element was replaced. Find it again before acting on it.",
	CodeTargetCrashed:                   "The page's renderer crashed. Reload the page or open a URL to continue.",
	CodeTargetClosed:                    "The tab or frame was closed. Switch to another tab or open a new one.",
	CodeUnresponsive:                    "The page did not answer: a script may be blocking it or a dialog may be open. Answer the dialog, wait and retry, or open a new tab.",
	CodeAmbiguousTarget:                 "More than one element matched. Use a more specific selector or locator.",
	CodeActionabilityChanged:            "The target moved, changed or became covered. Observe the page and retry.",
	CodeHistoryUnavailable:              "There is no history entry in that direction. Open a URL instead.",
	CodeExpectationRequired:             "Nothing was sent to the page. Add an expectation that is false now and true after the action, or use explore mode for deliberate unverified input.",
	CodeExpectationAlreadySatisfied:     "Nothing was sent: the expectation already held, so it proves nothing. Use a condition that is false now, or omit it if the result is unknown.",
	CodeInvalidExpectation:              "Fix the expectation's kind and fields.",
	CodeInvalidTimeout:                  "Pass a timeout between 1 millisecond and 24 hours.",
	CodeInvalidArgument:                 "Fix the argument the message names; the same request fails again unchanged.",
	CodeAmbiguousDestination:            "More than one tab satisfied the expectation. List the tabs and pick the one you meant.",
	CodeNavigationFailed:                "Chrome could not load the URL. Check the address and the network, then retry.",
	CodeNavigationAborted:               "The navigation was replaced or became a download. Observe the page and retry if the load is still needed.",
	CodeValueMismatch:                   "The control settled on a different value. Read it back, then fill it again or type instead.",
	CodeDownloadBusy:                    "Another download owns this browser's downloads. Wait for it to finish, then start this one.",
	CodeDownloadUnsupported:             "This browser connection cannot observe downloads. Use a browser this session launched.",
	CodeUnsupported:                     "The browser or connection does not support this operation. Use a launched browser or a different command.",
	CodePreconditionFailed:              "The page or frame is not in a state that allows this. List the frames or observe the page, then retry with a current target.",
	CodeBusy:                            "Another owner holds this resource. Wait for it to finish, then retry.",
	CodeInvalidState:                    "The handle's state does not allow this. Get a fresh handle or record first.",
	CodeCleanupUncertain:                "Cleanup was not acknowledged. Release all held inputs and observe the page before more input.",
	CodeTransport:                       "The connection to Chrome failed. Retry, and relaunch the browser if it repeats.",
	CodeSerialization:                   "A value could not be converted to or from JSON. Check the arguments and the page's result.",
	CodeIo:                              "A file or process operation failed. Check the path and its permissions, then retry.",
	CodePatching:                        "Binary patching failed. Launch without patching (unset EOKA_PATCH_BINARY), or set EOKA_CHROME_PATH to Chrome's real executable.",
	CodeNoBrowserOpen:                   "Open a URL first (open in the CLI, navigate in MCP, a new page in an SDK), then run this command.",
	CodeBrowserLost:                     "Launch a fresh browser: open a URL in the CLI or MCP, or start a new Browser in an SDK. Pages, logins held only in memory and in-page state are gone.",
	CodeNoActiveTab:                     "Open a URL or switch to an existing tab before page commands.",
	CodeSessionUnavailable:              "Start the session by opening a URL, then run this command.",
	CodeInvalidInput:                    "Fix the input the message names; the same request fails again unchanged.",
	CodeUnknownCommand:                  "Use a command from the tool manifest.",
	CodeFeatureUnavailable:              "This build does not include the feature. Install a build that includes it.",
	CodeUnsupportedOperation:            "This session cannot run the operation. Use a session that supports it.",
	CodeTransportError:                  "The connection to the session failed. Retry, and restart the session if it repeats.",
	CodeEokaError:                       "Read the message and observe the page before retrying.",
	CodeDaemonBusy:                      "Run it again once the running command returns.",
	CodeDaemonUnresponsive:              "The session did not answer. Retry, and restart the session if it repeats.",
	CodeReplyTimeout:                    "The session did not reply in time. Check the session's status before repeating the command.",
	CodeFrameTransportError:             "The session's reply could not be read. Check the session's status before repeating the command.",
	CodeSessionModeConflict:             "The session already runs in another mode. Use a different session name or close this one first.",
	CodeSessionConfigurationConflict:    "The session already runs with other launch options. Use a different session name or close this one first.",
	CodeCallerLeft:                      "The caller disconnected. Inspect the operation before repeating it.",
	CodeBatchError:                      "Inspect each step's result and rerun only the steps that did not run.",
	CodeAgentError:                      "Observe the page and choose the next step from the fresh observation.",
	CodeObservationTransportError:       "The observation reply was lost. Observe the page again before acting.",
	CodeOperationPending:                "Wait on the operation ID and inspect it; do not repeat the action.",
	CodeNotDispatched:                   "Nothing was dispatched. Fix the cause in the message, then run the action again.",
	CodeOutcomeUnknown:                  "Inspect the operation ID and the page before further input; do not repeat the action.",
	CodeOperationTransportError:         "The reply was lost after the operation may have started. Inspect the operation ID before repeating it.",
	CodeOperationError:                  "Inspect the operation record before repeating the action.",
	CodeOperationIDConflict:             "This operation ID already names an action with other arguments; nothing was dispatched. Inspect it, or use a new ID for a new action.",
	CodeInvalidAction:                   "Fix the action description; nothing was dispatched.",
	CodeRuntimeInterrupted:              "The runtime restarted while the operation ran. Inspect the page before repeating it.",
	CodeCleanupFailed:                   "Cleanup did not finish. Release all held inputs and observe the page before more input.",
	CodeNetworkRecorderFailed:           "The network recorder could not apply the request. Check its status, then start recording again.",
	CodeNetworkRecorderIdle:             "No network recorder has been started. Start network recording first.",
	CodeNetworkEntryNotFound:            "No recorded network entry has this ID. List the network log to find current IDs.",
	CodeNetworkWaitTimeout:              "No matching request was recorded before the deadline. Check the pattern against the network log, then wait again.",
	CodeInterceptRuleNotFound:           "No intercept rule has this ID. List the intercept rules to find current IDs.",
	CodeFileURLBlocked:                  "Use an http(s) URL, or set EOKA_ALLOW_FILE_URLS=1 to allow file: URLs.",
	CodeStateFileUnreadable:             "Pass the path of a state file that a save-state command wrote.",
	CodeWasmMemoryUnavailable:           "No WebAssembly memory was found, or the range is outside it. Inspect the page's modules with wasm info, or pass the memory expression explicitly.",
	CodeFetchFailed:                     "The request failed in the page. Check the URL and the page's network access, then retry.",
	CodeFetchBinaryBody:                 "The response body is binary. Request it as base64 or save it to a file.",
	CodeFetchBodyTruncated:              "The body exceeded its limit. Raise the limit or save the body to a file.",
	CodeChallengeUnresolved:             "A bot challenge still answered after a browser tab tried to clear it. Open the URL, clear the challenge there, then retry.",
	CodeFileStart:                       "The output file could not be created. Choose a path in a writable directory where no file exists yet.",
	CodeFileStop:                        "Writing stopped before the file was complete. Check the partial path and free disk space.",
	CodeFileRead:                        "The source data could not be read. Retry the capture.",
	CodeFileWrite:                       "The output could not be written. Check free disk space and permissions, then retry with a new path.",
	CodeFileFlush:                       "The output could not be flushed to disk. Check free disk space, then retry with a new path.",
	CodeFileClose:                       "The output file could not be closed. Check free disk space, then retry with a new path.",
	CodeFilePublish:                     "The finished file could not be moved into place. Choose an output path where no file exists yet.",
	CodeFileCancel:                      "The output was cancelled. Remove the partial file if one remains.",
	CodeFileDisconnect:                  "The browser disconnected while writing. Remove the partial file and capture again.",
	CodeDownloadAdmissionFailed:         "The download was not admitted. Inspect the page before choosing a target again.",
	CodeDownloadCanceled:                "The download was canceled. Start a new download if you still need the file.",
	CodeDownloadCleanupFailed:           "Staged files could not be cleaned up. Inspect the job and remove leftover files.",
	CodeDownloadDestinationExists:       "A file already exists at the output path. Choose a new path or remove the file.",
	CodeDownloadEventLoss:               "Download events were lost, so completion cannot be proven. Inspect the job and its files.",
	CodeDownloadFailed:                  "Chrome reported the download failed. Inspect the page and the job before starting it again.",
	CodeDownloadInterrupted:             "The download was interrupted. Inspect the job and its retained files before starting again.",
	CodeDownloadInvalidEvent:            "Chrome sent an unexpected download event. Inspect the job before starting again.",
	CodeDownloadInvalidFile:             "The downloaded file failed verification. Inspect the job and the file before using it.",
	CodeDownloadIoError:                 "A file operation failed. Check the output directory, permissions and free disk space.",
	CodeDownloadMultipleFiles:           "The trigger started several downloads. Choose a trigger that downloads one file.",
	CodeDownloadNoSpace:                 "There is not enough free disk space. Free space or choose another output directory.",
	CodeDownloadNotFound:                "No download job has this ID in this session. List the downloads to find it.",
	CodeDownloadNotStarted:              "No download started before the deadline. Inspect the page before choosing a trigger again.",
	CodeDownloadOwnedElsewhere:          "Another session owns this download. Inspect it from that session.",
	CodeDownloadSetupCanceled:           "Download setup was canceled. Start the download again if you still need it.",
	CodeDownloadSetupFailed:             "Download setup failed. Check the output directory, then start again.",
	CodeDownloadSizeMismatch:            "The file size differs from what Chrome reported. Inspect the job before using the file.",
	CodeDownloadStoreFailed:             "The download journal could not be written. Check the session's state directory.",
	CodeDownloadTargetDisabled:          "The download target is disabled. Observe the page and choose an enabled target.",
	CodeDownloadTargetHidden:            "The download target is hidden. Observe the page and choose a visible target.",
	CodeDownloadTargetNotFound:          "No element matched the download target. Observe the page and choose a target that exists.",
	CodeDownloadTargetResolutionFailed:  "The download target could not be inspected. Observe the page before choosing it again.",
	CodeDownloadTargetStale:             "The download target was replaced. Observe the page and choose it again.",
	CodeDownloadTransportError:          "The reply was lost. Inspect the download job before starting another.",
	CodeDownloadTriggerFailed:           "The trigger failed before a download started. Inspect the page before choosing a target again.",
	CodeDownloadWaitBusy:                "Another wait is already watching this job. Get the job instead of waiting again.",
	CodeDownloadWaitTimeout:             "The download is still running. Wait on the job again or get its state.",
	CodeDatadomeBlocked:                 "DataDome still blocks the page. Change the session's network identity before trying again.",
	CodeDatadomeIPBanned:                "DataDome banned this IP address. Use a different proxy before trying again.",
	CodeDatadomeFailed:                  "The DataDome challenge was not solved. Inspect the page before trying again.",
	CodeDatadomeTimeout:                 "The DataDome challenge was not solved before the deadline. Inspect the page before trying again.",
	CodeDatadomeBrowserError:            "The browser failed while solving DataDome. Observe the page before trying again.",
	CodeDatadomePuzzleError:             "The DataDome puzzle could not be read. Observe the page before trying again.",
	CodeDatadomeCleanupFailed:           "Interception cleanup did not finish. Restart the session before more DataDome work.",
	CodeDatadomeInterceptionUnavailable: "Request interception is in use or unavailable. Remove other interception before solving DataDome.",
	CodeDatadomeTransportError:          "The reply was lost. Observe the page before trying again.",
}

var codeClasses = map[Code]ErrorClass{
	CodeElementNotFound:                 ClassElementNotFound,
	CodeElementNotVisible:               ClassElementNotVisible,
	CodeTimeout:                         ClassTimeout,
	CodeRetryExhausted:                  ClassRetryExhausted,
	CodeCDPError:                        ClassCDP,
	CodeJavascriptError:                 ClassCDP,
	CodeInvalidPage:                     ClassInvalidPage,
	CodeInvalidParams:                   ClassInvalidParams,
	CodeUnknownMethod:                   ClassUnknownMethod,
	CodeInternal:                        ClassInternal,
	CodeProtocolMismatch:                ClassProtocolMismatch,
	CodeMessageTooLarge:                 ClassMessageTooLarge,
	CodeServerBusy:                      ClassServerBusy,
	CodeShuttingDown:                    ClassShuttingDown,
	CodeCancelled:                       ClassCancelled,
	CodeAction:                          ClassAction,
	CodeOperation:                       ClassOperation,
	CodeScreenshotTooLarge:              ClassScreenshotTooLarge,
	CodeFileOutput:                      ClassFileOutput,
	CodeRecordingUnsupported:            ClassRecordingUnsupported,
	CodeRecordingNotFound:               ClassRecordingNotFound,
	CodeRecordingConflict:               ClassRecordingConflict,
	CodeRecordingAlreadyActive:          ClassRecordingAlreadyActive,
	CodeRecordingInvalidState:           ClassRecordingInvalidState,
	CodeRecordingFailed:                 ClassRecordingFailed,
	CodeDialogOpen:                      ClassDialogOpen,
	CodeNavigationPending:               ClassNavigationPending,
	CodePageUnresponsive:                ClassPageUnresponsive,
	CodeNavigationTimeout:               ClassTimeout,
	CodeNoDialog:                        ClassCDP,
	CodeActionTimeout:                   ClassTimeout,
	CodeLaunchFailed:                    ClassInternal,
	CodeChromeNotFound:                  ClassInternal,
	CodeInvalidURL:                      ClassInternal,
	CodeResultTooLarge:                  ClassMessageTooLarge,
	CodeDecodeFailed:                    ClassInternal,
	CodeActionFailed:                    ClassAction,
	CodeInputState:                      ClassInternal,
	CodeUnsupportedInput:                ClassInvalidParams,
	CodeInvalidInputValue:               ClassInvalidParams,
	CodeTargetUnavailable:               ClassOperation,
	CodeTargetStale:                     ClassOperation,
	CodeTargetCrashed:                   ClassOperation,
	CodeTargetClosed:                    ClassOperation,
	CodeUnresponsive:                    ClassPageUnresponsive,
	CodeAmbiguousTarget:                 ClassInvalidParams,
	CodeActionabilityChanged:            ClassOperation,
	CodeHistoryUnavailable:              ClassOperation,
	CodeExpectationRequired:             ClassInvalidParams,
	CodeExpectationAlreadySatisfied:     ClassInvalidParams,
	CodeInvalidExpectation:              ClassInvalidParams,
	CodeInvalidTimeout:                  ClassInvalidParams,
	CodeInvalidArgument:                 ClassInvalidParams,
	CodeAmbiguousDestination:            ClassOperation,
	CodeNavigationFailed:                ClassInternal,
	CodeNavigationAborted:               ClassOperation,
	CodeValueMismatch:                   ClassInternal,
	CodeDownloadBusy:                    ClassOperation,
	CodeDownloadUnsupported:             ClassOperation,
	CodeUnsupported:                     ClassOperation,
	CodePreconditionFailed:              ClassOperation,
	CodeBusy:                            ClassOperation,
	CodeInvalidState:                    ClassOperation,
	CodeCleanupUncertain:                ClassOperation,
	CodeTransport:                       ClassInternal,
	CodeSerialization:                   ClassInternal,
	CodeIo:                              ClassInternal,
	CodePatching:                        ClassInternal,
	CodeNoBrowserOpen:                   ClassOperation,
	CodeBrowserLost:                     ClassOperation,
	CodeNoActiveTab:                     ClassOperation,
	CodeSessionUnavailable:              ClassOperation,
	CodeInvalidInput:                    ClassInvalidParams,
	CodeUnknownCommand:                  ClassUnknownMethod,
	CodeFeatureUnavailable:              ClassUnknownMethod,
	CodeUnsupportedOperation:            ClassOperation,
	CodeTransportError:                  ClassInternal,
	CodeEokaError:                       ClassInternal,
	CodeDaemonBusy:                      ClassServerBusy,
	CodeDaemonUnresponsive:              ClassInternal,
	CodeReplyTimeout:                    ClassOperation,
	CodeFrameTransportError:             ClassOperation,
	CodeSessionModeConflict:             ClassInvalidParams,
	CodeSessionConfigurationConflict:    ClassInvalidParams,
	CodeCallerLeft:                      ClassCancelled,
	CodeBatchError:                      ClassOperation,
	CodeAgentError:                      ClassOperation,
	CodeObservationTransportError:       ClassOperation,
	CodeOperationPending:                ClassOperation,
	CodeNotDispatched:                   ClassOperation,
	CodeOutcomeUnknown:                  ClassOperation,
	CodeOperationTransportError:         ClassOperation,
	CodeOperationError:                  ClassOperation,
	CodeOperationIDConflict:             ClassInvalidParams,
	CodeInvalidAction:                   ClassInvalidParams,
	CodeRuntimeInterrupted:              ClassOperation,
	CodeCleanupFailed:                   ClassOperation,
	CodeNetworkRecorderFailed:           ClassOperation,
	CodeNetworkRecorderIdle:             ClassOperation,
	CodeNetworkEntryNotFound:            ClassOperation,
	CodeNetworkWaitTimeout:              ClassTimeout,
	CodeInterceptRuleNotFound:           ClassOperation,
	CodeFileURLBlocked:                  ClassInvalidParams,
	CodeStateFileUnreadable:             ClassInvalidParams,
	CodeWasmMemoryUnavailable:           ClassOperation,
	CodeFetchFailed:                     ClassOperation,
	CodeFetchBinaryBody:                 ClassInvalidParams,
	CodeFetchBodyTruncated:              ClassMessageTooLarge,
	CodeChallengeUnresolved:             ClassOperation,
	CodeFileStart:                       ClassFileOutput,
	CodeFileStop:                        ClassFileOutput,
	CodeFileRead:                        ClassFileOutput,
	CodeFileWrite:                       ClassFileOutput,
	CodeFileFlush:                       ClassFileOutput,
	CodeFileClose:                       ClassFileOutput,
	CodeFilePublish:                     ClassFileOutput,
	CodeFileCancel:                      ClassFileOutput,
	CodeFileDisconnect:                  ClassFileOutput,
	CodeDownloadAdmissionFailed:         ClassOperation,
	CodeDownloadCanceled:                ClassCancelled,
	CodeDownloadCleanupFailed:           ClassOperation,
	CodeDownloadDestinationExists:       ClassOperation,
	CodeDownloadEventLoss:               ClassOperation,
	CodeDownloadFailed:                  ClassOperation,
	CodeDownloadInterrupted:             ClassOperation,
	CodeDownloadInvalidEvent:            ClassOperation,
	CodeDownloadInvalidFile:             ClassOperation,
	CodeDownloadIoError:                 ClassOperation,
	CodeDownloadMultipleFiles:           ClassOperation,
	CodeDownloadNoSpace:                 ClassOperation,
	CodeDownloadNotFound:                ClassOperation,
	CodeDownloadNotStarted:              ClassOperation,
	CodeDownloadOwnedElsewhere:          ClassOperation,
	CodeDownloadSetupCanceled:           ClassCancelled,
	CodeDownloadSetupFailed:             ClassOperation,
	CodeDownloadSizeMismatch:            ClassOperation,
	CodeDownloadStoreFailed:             ClassOperation,
	CodeDownloadTargetDisabled:          ClassOperation,
	CodeDownloadTargetHidden:            ClassOperation,
	CodeDownloadTargetNotFound:          ClassOperation,
	CodeDownloadTargetResolutionFailed:  ClassOperation,
	CodeDownloadTargetStale:             ClassOperation,
	CodeDownloadTransportError:          ClassOperation,
	CodeDownloadTriggerFailed:           ClassOperation,
	CodeDownloadWaitBusy:                ClassOperation,
	CodeDownloadWaitTimeout:             ClassTimeout,
	CodeDatadomeBlocked:                 ClassOperation,
	CodeDatadomeIPBanned:                ClassOperation,
	CodeDatadomeFailed:                  ClassOperation,
	CodeDatadomeTimeout:                 ClassTimeout,
	CodeDatadomeBrowserError:            ClassOperation,
	CodeDatadomePuzzleError:             ClassOperation,
	CodeDatadomeCleanupFailed:           ClassOperation,
	CodeDatadomeInterceptionUnavailable: ClassOperation,
	CodeDatadomeTransportError:          ClassOperation,
}
