// Generated from the eoka schema bundle by scripts/generate-protocol.mjs. Do not edit.
import type { DetailCode, ErrorCode } from "./protocol.js";

export interface DetailCodeInfo { readonly class: ErrorCode; readonly retryable: boolean | null; readonly hint: string }

export const detailCodes: { readonly [C in DetailCode]: DetailCodeInfo } = {
  "element_not_found": {
    "class": "ElementNotFound",
    "retryable": true,
    "hint": "No element matched. Check the selector against a fresh observation of the page, or wait for the element before retrying."
  },
  "element_not_visible": {
    "class": "ElementNotVisible",
    "retryable": true,
    "hint": "The element exists but is not rendered. Wait for it to become visible, scroll it into view, or target a visible element."
  },
  "timeout": {
    "class": "Timeout",
    "retryable": true,
    "hint": "The condition did not hold before the deadline. Observe the page to see its state, then retry with a longer timeout or a different condition."
  },
  "retry_exhausted": {
    "class": "RetryExhausted",
    "retryable": false,
    "hint": "Every attempt already failed. Observe the page and change the request instead of retrying it unchanged."
  },
  "cdp_error": {
    "class": "Cdp",
    "retryable": true,
    "hint": "Chrome rejected the command. Wait for the page state the message names, then retry."
  },
  "javascript_error": {
    "class": "Cdp",
    "retryable": true,
    "hint": "The page's JavaScript threw. Fix the script or wait for the page state the message names, then retry."
  },
  "invalid_page": {
    "class": "InvalidPage",
    "retryable": false,
    "hint": "The page ID is unknown or its tab is closed. List the tabs and use a current page ID."
  },
  "invalid_params": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Fix the parameter the message names; the same request fails again unchanged."
  },
  "unknown_method": {
    "class": "UnknownMethod",
    "retryable": false,
    "hint": "Use a method the server lists in its hello reply or tool manifest."
  },
  "internal": {
    "class": "Internal",
    "retryable": null,
    "hint": "The server failed unexpectedly. Read the message, retry once, and report it if it repeats."
  },
  "protocol_mismatch": {
    "class": "ProtocolMismatch",
    "retryable": false,
    "hint": "Client and server speak different protocol versions. Upgrade one side so they match."
  },
  "message_too_large": {
    "class": "MessageTooLarge",
    "retryable": false,
    "hint": "Ask for less data: narrow the selector, lower the size limit, or write the output to a file."
  },
  "server_busy": {
    "class": "ServerBusy",
    "retryable": true,
    "hint": "Too many requests are in flight. Wait for one to finish, then send this one again."
  },
  "shutting_down": {
    "class": "ShuttingDown",
    "retryable": false,
    "hint": "The server is shutting down. Start a new session before sending more requests."
  },
  "cancelled": {
    "class": "Cancelled",
    "retryable": false,
    "hint": "The request was cancelled. Observe the page or inspect the operation before sending it again."
  },
  "action": {
    "class": "Action",
    "retryable": null,
    "hint": "Inspect the action receipt to see whether input was dispatched before repeating the action."
  },
  "operation": {
    "class": "Operation",
    "retryable": false,
    "hint": "Inspect the operation and the page before repeating the request."
  },
  "screenshot_too_large": {
    "class": "ScreenshotTooLarge",
    "retryable": false,
    "hint": "Write the screenshot to a file with output instead of returning it inline."
  },
  "file_output": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "Choose an output path in a writable directory where no file exists yet."
  },
  "recording_unsupported": {
    "class": "RecordingUnsupported",
    "retryable": false,
    "hint": "This browser or page cannot record natively. Continue without a recording."
  },
  "recording_not_found": {
    "class": "RecordingNotFound",
    "retryable": false,
    "hint": "Use the recording ID that starting the recording returned."
  },
  "recording_conflict": {
    "class": "RecordingConflict",
    "retryable": false,
    "hint": "Another recorder owns this page. Stop or cancel it before starting a new recording."
  },
  "recording_already_active": {
    "class": "RecordingAlreadyActive",
    "retryable": false,
    "hint": "A recording is already running on this page. Stop or cancel it first."
  },
  "recording_invalid_state": {
    "class": "RecordingInvalidState",
    "retryable": false,
    "hint": "The recording's state does not allow this. Get the recording to see its state."
  },
  "recording_failed": {
    "class": "RecordingFailed",
    "retryable": false,
    "hint": "Read the failure stage and partial path in the recording, then start a new recording if you still need one."
  },
  "dialog_open": {
    "class": "DialogOpen",
    "retryable": false,
    "hint": "Accept or dismiss the dialog, then observe the page."
  },
  "navigation_pending": {
    "class": "NavigationPending",
    "retryable": false,
    "hint": "Wait for the navigation to commit, or abandon it by reloading or opening another URL."
  },
  "page_unresponsive": {
    "class": "PageUnresponsive",
    "retryable": false,
    "hint": "Retry once the page settles. If it stays frozen, continue in a new tab."
  },
  "navigation_timeout": {
    "class": "Timeout",
    "retryable": false,
    "hint": "The load was stopped and the tab kept its page. Observe the page, then open the URL again or wait longer."
  },
  "no_dialog": {
    "class": "Cdp",
    "retryable": false,
    "hint": "No JavaScript dialog is open on this page, so there is nothing to accept or dismiss. Continue with the next command."
  },
  "action_timeout": {
    "class": "Timeout",
    "retryable": true,
    "hint": "The action missed its deadline. Check the receipt for dispatch and observe the page before retrying with a longer timeout."
  },
  "launch_failed": {
    "class": "Internal",
    "retryable": true,
    "hint": "Chrome did not start. Check the executable, sandbox and free disk space, then launch again."
  },
  "chrome_not_found": {
    "class": "Internal",
    "retryable": false,
    "hint": "Install Chrome or Chromium, or pass its executable path explicitly."
  },
  "invalid_url": {
    "class": "Internal",
    "retryable": false,
    "hint": "Pass an absolute URL with a scheme, such as https://example.com/."
  },
  "result_too_large": {
    "class": "MessageTooLarge",
    "retryable": false,
    "hint": "Return less data from the script, or raise its size limit."
  },
  "decode_failed": {
    "class": "Internal",
    "retryable": true,
    "hint": "Chrome returned data that could not be decoded. Retry the command."
  },
  "action_failed": {
    "class": "Action",
    "retryable": true,
    "hint": "Inspect the action receipt to see whether input landed before repeating the action."
  },
  "input_state": {
    "class": "Internal",
    "retryable": false,
    "hint": "Release all held inputs, observe the page, then retry."
  },
  "unsupported_input": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "The target does not accept this input. Choose a different element or action."
  },
  "invalid_input_value": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "The control cannot hold this value. Pass a value in the control's own format."
  },
  "target_unavailable": {
    "class": "Operation",
    "retryable": true,
    "hint": "No element matched within 5 s, or it is not rendered. Observe the page and retry with a target that matches; for an element that appears later, raise the action timeout."
  },
  "target_stale": {
    "class": "Operation",
    "retryable": false,
    "hint": "The element was replaced. Find it again before acting on it."
  },
  "target_crashed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The page's renderer crashed. Reload the page or open a URL to continue."
  },
  "target_closed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The tab or frame was closed. Switch to another tab or open a new one."
  },
  "unresponsive": {
    "class": "PageUnresponsive",
    "retryable": true,
    "hint": "The page did not answer: a script may be blocking it or a dialog may be open. Answer the dialog, wait and retry, or open a new tab."
  },
  "ambiguous_target": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "More than one element matched. Use a more specific selector or locator."
  },
  "actionability_changed": {
    "class": "Operation",
    "retryable": true,
    "hint": "The target moved, changed or became covered. Observe the page and retry."
  },
  "history_unavailable": {
    "class": "Operation",
    "retryable": false,
    "hint": "There is no history entry in that direction. Open a URL instead."
  },
  "expectation_required": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Nothing was sent to the page. Add an expectation that is false now and true after the action, or use explore mode for deliberate unverified input."
  },
  "expectation_already_satisfied": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Nothing was sent: the expectation already held, so it proves nothing. Use a condition that is false now, or omit it if the result is unknown."
  },
  "invalid_expectation": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Fix the expectation's kind and fields."
  },
  "invalid_timeout": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Pass a timeout between 1 millisecond and 24 hours."
  },
  "invalid_argument": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Fix the argument the message names; the same request fails again unchanged."
  },
  "ambiguous_destination": {
    "class": "Operation",
    "retryable": false,
    "hint": "More than one tab satisfied the expectation. List the tabs and pick the one you meant."
  },
  "navigation_failed": {
    "class": "Internal",
    "retryable": true,
    "hint": "Chrome could not load the URL. Check the address and the network, then retry."
  },
  "navigation_aborted": {
    "class": "Operation",
    "retryable": true,
    "hint": "The navigation was replaced or became a download. Observe the page and retry if the load is still needed."
  },
  "value_mismatch": {
    "class": "Internal",
    "retryable": false,
    "hint": "The control settled on a different value. Read it back, then fill it again or type instead."
  },
  "download_busy": {
    "class": "Operation",
    "retryable": true,
    "hint": "Another download owns this browser's downloads. Wait for it to finish, then start this one."
  },
  "download_unsupported": {
    "class": "Operation",
    "retryable": false,
    "hint": "This browser connection cannot observe downloads. Use a browser this session launched."
  },
  "unsupported": {
    "class": "Operation",
    "retryable": false,
    "hint": "The browser or connection does not support this operation. Use a launched browser or a different command."
  },
  "precondition_failed": {
    "class": "Operation",
    "retryable": true,
    "hint": "The page or frame is not in a state that allows this. List the frames or observe the page, then retry with a current target."
  },
  "busy": {
    "class": "Operation",
    "retryable": true,
    "hint": "Another owner holds this resource. Wait for it to finish, then retry."
  },
  "invalid_state": {
    "class": "Operation",
    "retryable": false,
    "hint": "The handle's state does not allow this. Get a fresh handle or record first."
  },
  "cleanup_uncertain": {
    "class": "Operation",
    "retryable": false,
    "hint": "Cleanup was not acknowledged. Release all held inputs and observe the page before more input."
  },
  "transport": {
    "class": "Internal",
    "retryable": true,
    "hint": "The connection to Chrome failed. Retry, and relaunch the browser if it repeats."
  },
  "serialization": {
    "class": "Internal",
    "retryable": false,
    "hint": "A value could not be converted to or from JSON. Check the arguments and the page's result."
  },
  "io": {
    "class": "Internal",
    "retryable": true,
    "hint": "A file or process operation failed. Check the path and its permissions, then retry."
  },
  "patching": {
    "class": "Internal",
    "retryable": true,
    "hint": "Binary patching failed. Launch without patching (unset EOKA_PATCH_BINARY), or set EOKA_CHROME_PATH to Chrome's real executable."
  },
  "no_browser_open": {
    "class": "Operation",
    "retryable": true,
    "hint": "Open a URL first (open in the CLI, navigate in MCP, a new page in an SDK), then run this command."
  },
  "browser_lost": {
    "class": "Operation",
    "retryable": true,
    "hint": "Launch a fresh browser: open a URL in the CLI or MCP, or start a new Browser in an SDK. Pages, logins held only in memory and in-page state are gone."
  },
  "no_active_tab": {
    "class": "Operation",
    "retryable": true,
    "hint": "Open a URL or switch to an existing tab before page commands."
  },
  "session_unavailable": {
    "class": "Operation",
    "retryable": false,
    "hint": "Start the session by opening a URL, then run this command."
  },
  "invalid_input": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Fix the input the message names; the same request fails again unchanged."
  },
  "unknown_command": {
    "class": "UnknownMethod",
    "retryable": false,
    "hint": "Use a command from the tool manifest."
  },
  "feature_unavailable": {
    "class": "UnknownMethod",
    "retryable": false,
    "hint": "This build does not include the feature. Install a build that includes it."
  },
  "unsupported_operation": {
    "class": "Operation",
    "retryable": false,
    "hint": "This session cannot run the operation. Use a session that supports it."
  },
  "transport_error": {
    "class": "Internal",
    "retryable": true,
    "hint": "The connection to the session failed. Retry, and restart the session if it repeats."
  },
  "eoka_error": {
    "class": "Internal",
    "retryable": null,
    "hint": "Read the message and observe the page before retrying."
  },
  "daemon_busy": {
    "class": "ServerBusy",
    "retryable": true,
    "hint": "Run it again once the running command returns."
  },
  "daemon_unresponsive": {
    "class": "Internal",
    "retryable": true,
    "hint": "The session did not answer. Retry, and restart the session if it repeats."
  },
  "reply_timeout": {
    "class": "Operation",
    "retryable": false,
    "hint": "The session did not reply in time. Check the session's status before repeating the command."
  },
  "frame_transport_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The session's reply could not be read. Check the session's status before repeating the command."
  },
  "session_mode_conflict": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "The session already runs in another mode. Use a different session name or close this one first."
  },
  "session_configuration_conflict": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "The session already runs with other launch options. Use a different session name or close this one first."
  },
  "caller_left": {
    "class": "Cancelled",
    "retryable": false,
    "hint": "The caller disconnected. Inspect the operation before repeating it."
  },
  "batch_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "Inspect each step's result and rerun only the steps that did not run."
  },
  "agent_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "Observe the page and choose the next step from the fresh observation."
  },
  "observation_transport_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The observation reply was lost. Observe the page again before acting."
  },
  "operation_pending": {
    "class": "Operation",
    "retryable": false,
    "hint": "Wait on the operation ID and inspect it; do not repeat the action."
  },
  "not_dispatched": {
    "class": "Operation",
    "retryable": false,
    "hint": "Nothing was dispatched. Fix the cause in the message, then run the action again."
  },
  "outcome_unknown": {
    "class": "Operation",
    "retryable": false,
    "hint": "Inspect the operation ID and the page before further input; do not repeat the action."
  },
  "operation_transport_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The reply was lost after the operation may have started. Inspect the operation ID before repeating it."
  },
  "operation_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "Inspect the operation record before repeating the action."
  },
  "operation_id_conflict": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "This operation ID already names an action with other arguments; nothing was dispatched. Inspect it, or use a new ID for a new action."
  },
  "invalid_action": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Fix the action description; nothing was dispatched."
  },
  "runtime_interrupted": {
    "class": "Operation",
    "retryable": false,
    "hint": "The runtime restarted while the operation ran. Inspect the page before repeating it."
  },
  "cleanup_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "Cleanup did not finish. Release all held inputs and observe the page before more input."
  },
  "network_recorder_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The network recorder could not apply the request. Check its status, then start recording again."
  },
  "network_recorder_idle": {
    "class": "Operation",
    "retryable": false,
    "hint": "No network recorder has been started. Start network recording first."
  },
  "network_entry_not_found": {
    "class": "Operation",
    "retryable": false,
    "hint": "No recorded network entry has this ID. List the network log to find current IDs."
  },
  "network_wait_timeout": {
    "class": "Timeout",
    "retryable": true,
    "hint": "No matching request was recorded before the deadline. Check the pattern against the network log, then wait again."
  },
  "intercept_rule_not_found": {
    "class": "Operation",
    "retryable": false,
    "hint": "No intercept rule has this ID. List the intercept rules to find current IDs."
  },
  "file_url_blocked": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Use an http(s) URL, or set EOKA_ALLOW_FILE_URLS=1 to allow file: URLs."
  },
  "state_file_unreadable": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "Pass the path of a state file that a save-state command wrote."
  },
  "wasm_memory_unavailable": {
    "class": "Operation",
    "retryable": false,
    "hint": "No WebAssembly memory was found, or the range is outside it. Inspect the page's modules with wasm info, or pass the memory expression explicitly."
  },
  "fetch_failed": {
    "class": "Operation",
    "retryable": true,
    "hint": "The request failed in the page. Check the URL and the page's network access, then retry."
  },
  "fetch_binary_body": {
    "class": "InvalidParams",
    "retryable": false,
    "hint": "The response body is binary. Request it as base64 or save it to a file."
  },
  "fetch_body_truncated": {
    "class": "MessageTooLarge",
    "retryable": false,
    "hint": "The body exceeded its limit. Raise the limit or save the body to a file."
  },
  "challenge_unresolved": {
    "class": "Operation",
    "retryable": false,
    "hint": "A bot challenge still answered after a browser tab tried to clear it. Open the URL, clear the challenge there, then retry."
  },
  "file_start": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The output file could not be created. Choose a path in a writable directory where no file exists yet."
  },
  "file_stop": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "Writing stopped before the file was complete. Check the partial path and free disk space."
  },
  "file_read": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The source data could not be read. Retry the capture."
  },
  "file_write": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The output could not be written. Check free disk space and permissions, then retry with a new path."
  },
  "file_flush": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The output could not be flushed to disk. Check free disk space, then retry with a new path."
  },
  "file_close": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The output file could not be closed. Check free disk space, then retry with a new path."
  },
  "file_publish": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The finished file could not be moved into place. Choose an output path where no file exists yet."
  },
  "file_cancel": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The output was cancelled. Remove the partial file if one remains."
  },
  "file_disconnect": {
    "class": "FileOutput",
    "retryable": false,
    "hint": "The browser disconnected while writing. Remove the partial file and capture again."
  },
  "download_admission_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download was not admitted. Inspect the page before choosing a target again."
  },
  "download_canceled": {
    "class": "Cancelled",
    "retryable": false,
    "hint": "The download was canceled. Start a new download if you still need the file."
  },
  "download_cleanup_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "Staged files could not be cleaned up. Inspect the job and remove leftover files."
  },
  "download_destination_exists": {
    "class": "Operation",
    "retryable": false,
    "hint": "A file already exists at the output path. Choose a new path or remove the file."
  },
  "download_event_loss": {
    "class": "Operation",
    "retryable": false,
    "hint": "Download events were lost, so completion cannot be proven. Inspect the job and its files."
  },
  "download_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "Chrome reported the download failed. Inspect the page and the job before starting it again."
  },
  "download_interrupted": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download was interrupted. Inspect the job and its retained files before starting again."
  },
  "download_invalid_event": {
    "class": "Operation",
    "retryable": false,
    "hint": "Chrome sent an unexpected download event. Inspect the job before starting again."
  },
  "download_invalid_file": {
    "class": "Operation",
    "retryable": false,
    "hint": "The downloaded file failed verification. Inspect the job and the file before using it."
  },
  "download_io_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "A file operation failed. Check the output directory, permissions and free disk space."
  },
  "download_multiple_files": {
    "class": "Operation",
    "retryable": false,
    "hint": "The trigger started several downloads. Choose a trigger that downloads one file."
  },
  "download_no_space": {
    "class": "Operation",
    "retryable": false,
    "hint": "There is not enough free disk space. Free space or choose another output directory."
  },
  "download_not_found": {
    "class": "Operation",
    "retryable": false,
    "hint": "No download job has this ID in this session. List the downloads to find it."
  },
  "download_not_started": {
    "class": "Operation",
    "retryable": false,
    "hint": "No download started before the deadline. Inspect the page before choosing a trigger again."
  },
  "download_owned_elsewhere": {
    "class": "Operation",
    "retryable": false,
    "hint": "Another session owns this download. Inspect it from that session."
  },
  "download_setup_canceled": {
    "class": "Cancelled",
    "retryable": false,
    "hint": "Download setup was canceled. Start the download again if you still need it."
  },
  "download_setup_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "Download setup failed. Check the output directory, then start again."
  },
  "download_size_mismatch": {
    "class": "Operation",
    "retryable": false,
    "hint": "The file size differs from what Chrome reported. Inspect the job before using the file."
  },
  "download_store_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download journal could not be written. Check the session's state directory."
  },
  "download_target_disabled": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download target is disabled. Observe the page and choose an enabled target."
  },
  "download_target_hidden": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download target is hidden. Observe the page and choose a visible target."
  },
  "download_target_not_found": {
    "class": "Operation",
    "retryable": false,
    "hint": "No element matched the download target. Observe the page and choose a target that exists."
  },
  "download_target_resolution_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download target could not be inspected. Observe the page before choosing it again."
  },
  "download_target_stale": {
    "class": "Operation",
    "retryable": false,
    "hint": "The download target was replaced. Observe the page and choose it again."
  },
  "download_transport_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The reply was lost. Inspect the download job before starting another."
  },
  "download_trigger_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The trigger failed before a download started. Inspect the page before choosing a target again."
  },
  "download_wait_busy": {
    "class": "Operation",
    "retryable": true,
    "hint": "Another wait is already watching this job. Get the job instead of waiting again."
  },
  "download_wait_timeout": {
    "class": "Timeout",
    "retryable": true,
    "hint": "The download is still running. Wait on the job again or get its state."
  },
  "datadome_blocked": {
    "class": "Operation",
    "retryable": false,
    "hint": "DataDome still blocks the page. Change the session's network identity before trying again."
  },
  "datadome_ip_banned": {
    "class": "Operation",
    "retryable": false,
    "hint": "DataDome banned this IP address. Use a different proxy before trying again."
  },
  "datadome_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "The DataDome challenge was not solved. Inspect the page before trying again."
  },
  "datadome_timeout": {
    "class": "Timeout",
    "retryable": false,
    "hint": "The DataDome challenge was not solved before the deadline. Inspect the page before trying again."
  },
  "datadome_browser_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The browser failed while solving DataDome. Observe the page before trying again."
  },
  "datadome_puzzle_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The DataDome puzzle could not be read. Observe the page before trying again."
  },
  "datadome_cleanup_failed": {
    "class": "Operation",
    "retryable": false,
    "hint": "Interception cleanup did not finish. Restart the session before more DataDome work."
  },
  "datadome_interception_unavailable": {
    "class": "Operation",
    "retryable": false,
    "hint": "Request interception is in use or unavailable. Remove other interception before solving DataDome."
  },
  "datadome_transport_error": {
    "class": "Operation",
    "retryable": false,
    "hint": "The reply was lost. Observe the page before trying again."
  }
};
