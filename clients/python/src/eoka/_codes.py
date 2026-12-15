# Generated from the eoka schema bundle by clients/node/scripts/generate-protocol.mjs. Do not edit.
from __future__ import annotations

from enum import StrEnum


class ErrorClass(StrEnum):
    """The protocol's coarse error class, such as `ErrorClass.DIALOG_OPEN`.

    `EokaError.error_class` holds one. Match the precise `Code` when you can.
    """

    ELEMENT_NOT_FOUND = "ElementNotFound"
    """The protocol error class "ElementNotFound"."""
    ELEMENT_NOT_VISIBLE = "ElementNotVisible"
    """The protocol error class "ElementNotVisible"."""
    TIMEOUT = "Timeout"
    """The protocol error class "Timeout"."""
    RETRY_EXHAUSTED = "RetryExhausted"
    """The protocol error class "RetryExhausted"."""
    CDP = "Cdp"
    """The protocol error class "Cdp"."""
    INVALID_PAGE = "InvalidPage"
    """The protocol error class "InvalidPage"."""
    INVALID_PARAMS = "InvalidParams"
    """The protocol error class "InvalidParams"."""
    UNKNOWN_METHOD = "UnknownMethod"
    """The protocol error class "UnknownMethod"."""
    INTERNAL = "Internal"
    """The protocol error class "Internal"."""
    PROTOCOL_MISMATCH = "ProtocolMismatch"
    """The protocol error class "ProtocolMismatch"."""
    MESSAGE_TOO_LARGE = "MessageTooLarge"
    """The protocol error class "MessageTooLarge"."""
    SERVER_BUSY = "ServerBusy"
    """The protocol error class "ServerBusy"."""
    SHUTTING_DOWN = "ShuttingDown"
    """The protocol error class "ShuttingDown"."""
    CANCELLED = "Cancelled"
    """The protocol error class "Cancelled"."""
    ACTION = "Action"
    """The protocol error class "Action"."""
    OPERATION = "Operation"
    """The protocol error class "Operation"."""
    SCREENSHOT_TOO_LARGE = "ScreenshotTooLarge"
    """The protocol error class "ScreenshotTooLarge"."""
    FILE_OUTPUT = "FileOutput"
    """The protocol error class "FileOutput"."""
    RECORDING_UNSUPPORTED = "RecordingUnsupported"
    """The protocol error class "RecordingUnsupported"."""
    RECORDING_NOT_FOUND = "RecordingNotFound"
    """The protocol error class "RecordingNotFound"."""
    RECORDING_CONFLICT = "RecordingConflict"
    """The protocol error class "RecordingConflict"."""
    RECORDING_ALREADY_ACTIVE = "RecordingAlreadyActive"
    """The protocol error class "RecordingAlreadyActive"."""
    RECORDING_INVALID_STATE = "RecordingInvalidState"
    """The protocol error class "RecordingInvalidState"."""
    RECORDING_FAILED = "RecordingFailed"
    """The protocol error class "RecordingFailed"."""
    DIALOG_OPEN = "DialogOpen"
    """The protocol error class "DialogOpen"."""
    NAVIGATION_PENDING = "NavigationPending"
    """The protocol error class "NavigationPending"."""
    PAGE_UNRESPONSIVE = "PageUnresponsive"
    """The protocol error class "PageUnresponsive"."""
    CAPABILITY_UNAVAILABLE = "CapabilityUnavailable"
    """The server does not offer a capability the call needs."""
    EVALUATION = "Evaluation"
    """A page script's result could not be decoded."""
    PROTOCOL = "Protocol"
    """eoka-server's reply broke the protocol."""
    TRANSPORT = "Transport"
    """The connection to eoka-server failed or the session ended."""
    DEADLINE_EXCEEDED = "DeadlineExceeded"
    """A timeout or the SDK's default deadline ended the call."""


class Code(StrEnum):
    """The precise reason for a failure, such as `Code.DIALOG_OPEN` (`"dialog_open"`).

    `EokaError.code` holds one; `Code.hint` gives the protocol's recovery advice and
    `Code.error_class` the class the server reports it in.
    """

    ELEMENT_NOT_FOUND = "element_not_found"
    """Reported in class ElementNotFound. No element matched. Check the selector
    against a fresh observation of the page, or wait for the element before
    retrying.
    """
    ELEMENT_NOT_VISIBLE = "element_not_visible"
    """Reported in class ElementNotVisible. The element exists but is not rendered.
    Wait for it to become visible, scroll it into view, or target a visible element.
    """
    TIMEOUT = "timeout"
    """Reported in class Timeout. The condition did not hold before the deadline.
    Observe the page to see its state, then retry with a longer timeout or a
    different condition.
    """
    RETRY_EXHAUSTED = "retry_exhausted"
    """Reported in class RetryExhausted. Every attempt already failed. Observe the page
    and change the request instead of retrying it unchanged.
    """
    CDP_ERROR = "cdp_error"
    """Reported in class Cdp. Chrome rejected the command. Wait for the page state the
    message names, then retry.
    """
    JAVASCRIPT_ERROR = "javascript_error"
    """Reported in class Cdp. The page's JavaScript threw. Fix the script or wait for
    the page state the message names, then retry.
    """
    INVALID_PAGE = "invalid_page"
    """Reported in class InvalidPage. The page ID is unknown or its tab is closed. List
    the tabs and use a current page ID.
    """
    INVALID_PARAMS = "invalid_params"
    """Reported in class InvalidParams. Fix the parameter the message names; the same
    request fails again unchanged.
    """
    UNKNOWN_METHOD = "unknown_method"
    """Reported in class UnknownMethod. Use a method the server lists in its hello
    reply or tool manifest.
    """
    INTERNAL = "internal"
    """Reported in class Internal. The server failed unexpectedly. Read the message,
    retry once, and report it if it repeats.
    """
    PROTOCOL_MISMATCH = "protocol_mismatch"
    """Reported in class ProtocolMismatch. Client and server speak different protocol
    versions. Upgrade one side so they match.
    """
    MESSAGE_TOO_LARGE = "message_too_large"
    """Reported in class MessageTooLarge. Ask for less data: narrow the selector, lower
    the size limit, or write the output to a file.
    """
    SERVER_BUSY = "server_busy"
    """Reported in class ServerBusy. Too many requests are in flight. Wait for one to
    finish, then send this one again.
    """
    SHUTTING_DOWN = "shutting_down"
    """Reported in class ShuttingDown. The server is shutting down. Start a new session
    before sending more requests.
    """
    CANCELLED = "cancelled"
    """Reported in class Cancelled. The request was cancelled. Observe the page or
    inspect the operation before sending it again.
    """
    ACTION = "action"
    """Reported in class Action. Inspect the action receipt to see whether input was
    dispatched before repeating the action.
    """
    OPERATION = "operation"
    """Reported in class Operation. Inspect the operation and the page before repeating
    the request.
    """
    SCREENSHOT_TOO_LARGE = "screenshot_too_large"
    """Reported in class ScreenshotTooLarge. Write the screenshot to a file with output
    instead of returning it inline.
    """
    FILE_OUTPUT = "file_output"
    """Reported in class FileOutput. Choose an output path in a writable directory
    where no file exists yet.
    """
    RECORDING_UNSUPPORTED = "recording_unsupported"
    """Reported in class RecordingUnsupported. This browser or page cannot record
    natively. Continue without a recording.
    """
    RECORDING_NOT_FOUND = "recording_not_found"
    """Reported in class RecordingNotFound. Use the recording ID that starting the
    recording returned.
    """
    RECORDING_CONFLICT = "recording_conflict"
    """Reported in class RecordingConflict. Another recorder owns this page. Stop or
    cancel it before starting a new recording.
    """
    RECORDING_ALREADY_ACTIVE = "recording_already_active"
    """Reported in class RecordingAlreadyActive. A recording is already running on this
    page. Stop or cancel it first.
    """
    RECORDING_INVALID_STATE = "recording_invalid_state"
    """Reported in class RecordingInvalidState. The recording's state does not allow
    this. Get the recording to see its state.
    """
    RECORDING_FAILED = "recording_failed"
    """Reported in class RecordingFailed. Read the failure stage and partial path in
    the recording, then start a new recording if you still need one.
    """
    DIALOG_OPEN = "dialog_open"
    """Reported in class DialogOpen. Accept or dismiss the dialog, then observe the
    page.
    """
    NAVIGATION_PENDING = "navigation_pending"
    """Reported in class NavigationPending. Wait for the navigation to commit, or
    abandon it by reloading or opening another URL.
    """
    PAGE_UNRESPONSIVE = "page_unresponsive"
    """Reported in class PageUnresponsive. Retry once the page settles. If it stays
    frozen, continue in a new tab.
    """
    NAVIGATION_TIMEOUT = "navigation_timeout"
    """Reported in class Timeout. The load was stopped and the tab kept its page.
    Observe the page, then open the URL again or wait longer.
    """
    NO_DIALOG = "no_dialog"
    """Reported in class Cdp. No JavaScript dialog is open on this page, so there is
    nothing to accept or dismiss. Continue with the next command.
    """
    ACTION_TIMEOUT = "action_timeout"
    """Reported in class Timeout. The action missed its deadline. Check the receipt for
    dispatch and observe the page before retrying with a longer timeout.
    """
    LAUNCH_FAILED = "launch_failed"
    """Reported in class Internal. Chrome did not start. Check the executable, sandbox
    and free disk space, then launch again.
    """
    CHROME_NOT_FOUND = "chrome_not_found"
    """Reported in class Internal. Install Chrome or Chromium, or pass its executable
    path explicitly.
    """
    INVALID_URL = "invalid_url"
    """Reported in class Internal. Pass an absolute URL with a scheme, such as
    https://example.com/.
    """
    RESULT_TOO_LARGE = "result_too_large"
    """Reported in class MessageTooLarge. Return less data from the script, or raise
    its size limit.
    """
    DECODE_FAILED = "decode_failed"
    """Reported in class Internal. Chrome returned data that could not be decoded.
    Retry the command.
    """
    ACTION_FAILED = "action_failed"
    """Reported in class Action. Inspect the action receipt to see whether input landed
    before repeating the action.
    """
    INPUT_STATE = "input_state"
    """Reported in class Internal. Release all held inputs, observe the page, then
    retry.
    """
    UNSUPPORTED_INPUT = "unsupported_input"
    """Reported in class InvalidParams. The target does not accept this input. Choose a
    different element or action.
    """
    INVALID_INPUT_VALUE = "invalid_input_value"
    """Reported in class InvalidParams. The control cannot hold this value. Pass a
    value in the control's own format.
    """
    TARGET_UNAVAILABLE = "target_unavailable"
    """Reported in class Operation. No element matched within 5 s, or it is not
    rendered. Observe the page and retry with a target that matches; for an element
    that appears later, raise the action timeout.
    """
    TARGET_STALE = "target_stale"
    """Reported in class Operation. The element was replaced. Find it again before
    acting on it.
    """
    TARGET_CRASHED = "target_crashed"
    """Reported in class Operation. The page's renderer crashed. Reload the page or
    open a URL to continue.
    """
    TARGET_CLOSED = "target_closed"
    """Reported in class Operation. The tab or frame was closed. Switch to another tab
    or open a new one.
    """
    UNRESPONSIVE = "unresponsive"
    """Reported in class PageUnresponsive. The page did not answer: a script may be
    blocking it or a dialog may be open. Answer the dialog, wait and retry, or open
    a new tab.
    """
    AMBIGUOUS_TARGET = "ambiguous_target"
    """Reported in class InvalidParams. More than one element matched. Use a more
    specific selector or locator.
    """
    ACTIONABILITY_CHANGED = "actionability_changed"
    """Reported in class Operation. The target moved, changed or became covered.
    Observe the page and retry.
    """
    HISTORY_UNAVAILABLE = "history_unavailable"
    """Reported in class Operation. There is no history entry in that direction. Open a
    URL instead.
    """
    EXPECTATION_REQUIRED = "expectation_required"
    """Reported in class InvalidParams. Nothing was sent to the page. Add an
    expectation that is false now and true after the action, or use explore mode for
    deliberate unverified input.
    """
    EXPECTATION_ALREADY_SATISFIED = "expectation_already_satisfied"
    """Reported in class InvalidParams. Nothing was sent: the expectation already held,
    so it proves nothing. Use a condition that is false now, or omit it if the
    result is unknown.
    """
    INVALID_EXPECTATION = "invalid_expectation"
    """Reported in class InvalidParams. Fix the expectation's kind and fields."""
    INVALID_TIMEOUT = "invalid_timeout"
    """Reported in class InvalidParams. Pass a timeout between 1 millisecond and 24
    hours.
    """
    INVALID_ARGUMENT = "invalid_argument"
    """Reported in class InvalidParams. Fix the argument the message names; the same
    request fails again unchanged.
    """
    AMBIGUOUS_DESTINATION = "ambiguous_destination"
    """Reported in class Operation. More than one tab satisfied the expectation. List
    the tabs and pick the one you meant.
    """
    NAVIGATION_FAILED = "navigation_failed"
    """Reported in class Internal. Chrome could not load the URL. Check the address and
    the network, then retry.
    """
    NAVIGATION_ABORTED = "navigation_aborted"
    """Reported in class Operation. The navigation was replaced or became a download.
    Observe the page and retry if the load is still needed.
    """
    VALUE_MISMATCH = "value_mismatch"
    """Reported in class Internal. The control settled on a different value. Read it
    back, then fill it again or type instead.
    """
    DOWNLOAD_BUSY = "download_busy"
    """Reported in class Operation. Another download owns this browser's downloads.
    Wait for it to finish, then start this one.
    """
    DOWNLOAD_UNSUPPORTED = "download_unsupported"
    """Reported in class Operation. This browser connection cannot observe downloads.
    Use a browser this session launched.
    """
    UNSUPPORTED = "unsupported"
    """Reported in class Operation. The browser or connection does not support this
    operation. Use a launched browser or a different command.
    """
    PRECONDITION_FAILED = "precondition_failed"
    """Reported in class Operation. The page or frame is not in a state that allows
    this. List the frames or observe the page, then retry with a current target.
    """
    BUSY = "busy"
    """Reported in class Operation. Another owner holds this resource. Wait for it to
    finish, then retry.
    """
    INVALID_STATE = "invalid_state"
    """Reported in class Operation. The handle's state does not allow this. Get a fresh
    handle or record first.
    """
    CLEANUP_UNCERTAIN = "cleanup_uncertain"
    """Reported in class Operation. Cleanup was not acknowledged. Release all held
    inputs and observe the page before more input.
    """
    TRANSPORT = "transport"
    """Reported in class Internal. The connection to Chrome failed. Retry, and relaunch
    the browser if it repeats.
    """
    SERIALIZATION = "serialization"
    """Reported in class Internal. A value could not be converted to or from JSON.
    Check the arguments and the page's result.
    """
    IO = "io"
    """Reported in class Internal. A file or process operation failed. Check the path
    and its permissions, then retry.
    """
    PATCHING = "patching"
    """Reported in class Internal. Binary patching failed. Launch without patching
    (unset EOKA_PATCH_BINARY), or set EOKA_CHROME_PATH to Chrome's real executable.
    """
    NO_BROWSER_OPEN = "no_browser_open"
    """Reported in class Operation. Open a URL first (open in the CLI, navigate in MCP,
    a new page in an SDK), then run this command.
    """
    BROWSER_LOST = "browser_lost"
    """Reported in class Operation. Launch a fresh browser: open a URL in the CLI or
    MCP, or start a new Browser in an SDK. Pages, logins held only in memory and
    in-page state are gone.
    """
    NO_ACTIVE_TAB = "no_active_tab"
    """Reported in class Operation. Open a URL or switch to an existing tab before page
    commands.
    """
    SESSION_UNAVAILABLE = "session_unavailable"
    """Reported in class Operation. Start the session by opening a URL, then run this
    command.
    """
    INVALID_INPUT = "invalid_input"
    """Reported in class InvalidParams. Fix the input the message names; the same
    request fails again unchanged.
    """
    UNKNOWN_COMMAND = "unknown_command"
    """Reported in class UnknownMethod. Use a command from the tool manifest."""
    FEATURE_UNAVAILABLE = "feature_unavailable"
    """Reported in class UnknownMethod. This build does not include the feature.
    Install a build that includes it.
    """
    UNSUPPORTED_OPERATION = "unsupported_operation"
    """Reported in class Operation. This session cannot run the operation. Use a
    session that supports it.
    """
    TRANSPORT_ERROR = "transport_error"
    """Reported in class Internal. The connection to the session failed. Retry, and
    restart the session if it repeats.
    """
    EOKA_ERROR = "eoka_error"
    """Reported in class Internal. Read the message and observe the page before
    retrying.
    """
    DAEMON_BUSY = "daemon_busy"
    """Reported in class ServerBusy. Run it again once the running command returns."""
    DAEMON_UNRESPONSIVE = "daemon_unresponsive"
    """Reported in class Internal. The session did not answer. Retry, and restart the
    session if it repeats.
    """
    REPLY_TIMEOUT = "reply_timeout"
    """Reported in class Operation. The session did not reply in time. Check the
    session's status before repeating the command.
    """
    FRAME_TRANSPORT_ERROR = "frame_transport_error"
    """Reported in class Operation. The session's reply could not be read. Check the
    session's status before repeating the command.
    """
    SESSION_MODE_CONFLICT = "session_mode_conflict"
    """Reported in class InvalidParams. The session already runs in another mode. Use a
    different session name or close this one first.
    """
    SESSION_CONFIGURATION_CONFLICT = "session_configuration_conflict"
    """Reported in class InvalidParams. The session already runs with other launch
    options. Use a different session name or close this one first.
    """
    CALLER_LEFT = "caller_left"
    """Reported in class Cancelled. The caller disconnected. Inspect the operation
    before repeating it.
    """
    BATCH_ERROR = "batch_error"
    """Reported in class Operation. Inspect each step's result and rerun only the steps
    that did not run.
    """
    AGENT_ERROR = "agent_error"
    """Reported in class Operation. Observe the page and choose the next step from the
    fresh observation.
    """
    OBSERVATION_TRANSPORT_ERROR = "observation_transport_error"
    """Reported in class Operation. The observation reply was lost. Observe the page
    again before acting.
    """
    OPERATION_PENDING = "operation_pending"
    """Reported in class Operation. Wait on the operation ID and inspect it; do not
    repeat the action.
    """
    NOT_DISPATCHED = "not_dispatched"
    """Reported in class Operation. Nothing was dispatched. Fix the cause in the
    message, then run the action again.
    """
    OUTCOME_UNKNOWN = "outcome_unknown"
    """Reported in class Operation. Inspect the operation ID and the page before
    further input; do not repeat the action.
    """
    OPERATION_TRANSPORT_ERROR = "operation_transport_error"
    """Reported in class Operation. The reply was lost after the operation may have
    started. Inspect the operation ID before repeating it.
    """
    OPERATION_ERROR = "operation_error"
    """Reported in class Operation. Inspect the operation record before repeating the
    action.
    """
    OPERATION_ID_CONFLICT = "operation_id_conflict"
    """Reported in class InvalidParams. This operation ID already names an action with
    other arguments; nothing was dispatched. Inspect it, or use a new ID for a new
    action.
    """
    INVALID_ACTION = "invalid_action"
    """Reported in class InvalidParams. Fix the action description; nothing was
    dispatched.
    """
    RUNTIME_INTERRUPTED = "runtime_interrupted"
    """Reported in class Operation. The runtime restarted while the operation ran.
    Inspect the page before repeating it.
    """
    CLEANUP_FAILED = "cleanup_failed"
    """Reported in class Operation. Cleanup did not finish. Release all held inputs and
    observe the page before more input.
    """
    NETWORK_RECORDER_FAILED = "network_recorder_failed"
    """Reported in class Operation. The network recorder could not apply the request.
    Check its status, then start recording again.
    """
    NETWORK_RECORDER_IDLE = "network_recorder_idle"
    """Reported in class Operation. No network recorder has been started. Start network
    recording first.
    """
    NETWORK_ENTRY_NOT_FOUND = "network_entry_not_found"
    """Reported in class Operation. No recorded network entry has this ID. List the
    network log to find current IDs.
    """
    NETWORK_WAIT_TIMEOUT = "network_wait_timeout"
    """Reported in class Timeout. No matching request was recorded before the deadline.
    Check the pattern against the network log, then wait again.
    """
    INTERCEPT_RULE_NOT_FOUND = "intercept_rule_not_found"
    """Reported in class Operation. No intercept rule has this ID. List the intercept
    rules to find current IDs.
    """
    FILE_URL_BLOCKED = "file_url_blocked"
    """Reported in class InvalidParams. Use an http(s) URL, or set
    EOKA_ALLOW_FILE_URLS=1 to allow file: URLs.
    """
    STATE_FILE_UNREADABLE = "state_file_unreadable"
    """Reported in class InvalidParams. Pass the path of a state file that a save-state
    command wrote.
    """
    WASM_MEMORY_UNAVAILABLE = "wasm_memory_unavailable"
    """Reported in class Operation. No WebAssembly memory was found, or the range is
    outside it. Inspect the page's modules with wasm info, or pass the memory
    expression explicitly.
    """
    FETCH_FAILED = "fetch_failed"
    """Reported in class Operation. The request failed in the page. Check the URL and
    the page's network access, then retry.
    """
    FETCH_BINARY_BODY = "fetch_binary_body"
    """Reported in class InvalidParams. The response body is binary. Request it as
    base64 or save it to a file.
    """
    FETCH_BODY_TRUNCATED = "fetch_body_truncated"
    """Reported in class MessageTooLarge. The body exceeded its limit. Raise the limit
    or save the body to a file.
    """
    CHALLENGE_UNRESOLVED = "challenge_unresolved"
    """Reported in class Operation. A bot challenge still answered after a browser tab
    tried to clear it. Open the URL, clear the challenge there, then retry.
    """
    FILE_START = "file_start"
    """Reported in class FileOutput. The output file could not be created. Choose a
    path in a writable directory where no file exists yet.
    """
    FILE_STOP = "file_stop"
    """Reported in class FileOutput. Writing stopped before the file was complete.
    Check the partial path and free disk space.
    """
    FILE_READ = "file_read"
    """Reported in class FileOutput. The source data could not be read. Retry the
    capture.
    """
    FILE_WRITE = "file_write"
    """Reported in class FileOutput. The output could not be written. Check free disk
    space and permissions, then retry with a new path.
    """
    FILE_FLUSH = "file_flush"
    """Reported in class FileOutput. The output could not be flushed to disk. Check
    free disk space, then retry with a new path.
    """
    FILE_CLOSE = "file_close"
    """Reported in class FileOutput. The output file could not be closed. Check free
    disk space, then retry with a new path.
    """
    FILE_PUBLISH = "file_publish"
    """Reported in class FileOutput. The finished file could not be moved into place.
    Choose an output path where no file exists yet.
    """
    FILE_CANCEL = "file_cancel"
    """Reported in class FileOutput. The output was cancelled. Remove the partial file
    if one remains.
    """
    FILE_DISCONNECT = "file_disconnect"
    """Reported in class FileOutput. The browser disconnected while writing. Remove the
    partial file and capture again.
    """
    DOWNLOAD_ADMISSION_FAILED = "download_admission_failed"
    """Reported in class Operation. The download was not admitted. Inspect the page
    before choosing a target again.
    """
    DOWNLOAD_CANCELED = "download_canceled"
    """Reported in class Cancelled. The download was canceled. Start a new download if
    you still need the file.
    """
    DOWNLOAD_CLEANUP_FAILED = "download_cleanup_failed"
    """Reported in class Operation. Staged files could not be cleaned up. Inspect the
    job and remove leftover files.
    """
    DOWNLOAD_DESTINATION_EXISTS = "download_destination_exists"
    """Reported in class Operation. A file already exists at the output path. Choose a
    new path or remove the file.
    """
    DOWNLOAD_EVENT_LOSS = "download_event_loss"
    """Reported in class Operation. Download events were lost, so completion cannot be
    proven. Inspect the job and its files.
    """
    DOWNLOAD_FAILED = "download_failed"
    """Reported in class Operation. Chrome reported the download failed. Inspect the
    page and the job before starting it again.
    """
    DOWNLOAD_INTERRUPTED = "download_interrupted"
    """Reported in class Operation. The download was interrupted. Inspect the job and
    its retained files before starting again.
    """
    DOWNLOAD_INVALID_EVENT = "download_invalid_event"
    """Reported in class Operation. Chrome sent an unexpected download event. Inspect
    the job before starting again.
    """
    DOWNLOAD_INVALID_FILE = "download_invalid_file"
    """Reported in class Operation. The downloaded file failed verification. Inspect
    the job and the file before using it.
    """
    DOWNLOAD_IO_ERROR = "download_io_error"
    """Reported in class Operation. A file operation failed. Check the output
    directory, permissions and free disk space.
    """
    DOWNLOAD_MULTIPLE_FILES = "download_multiple_files"
    """Reported in class Operation. The trigger started several downloads. Choose a
    trigger that downloads one file.
    """
    DOWNLOAD_NO_SPACE = "download_no_space"
    """Reported in class Operation. There is not enough free disk space. Free space or
    choose another output directory.
    """
    DOWNLOAD_NOT_FOUND = "download_not_found"
    """Reported in class Operation. No download job has this ID in this session. List
    the downloads to find it.
    """
    DOWNLOAD_NOT_STARTED = "download_not_started"
    """Reported in class Operation. No download started before the deadline. Inspect
    the page before choosing a trigger again.
    """
    DOWNLOAD_OWNED_ELSEWHERE = "download_owned_elsewhere"
    """Reported in class Operation. Another session owns this download. Inspect it from
    that session.
    """
    DOWNLOAD_SETUP_CANCELED = "download_setup_canceled"
    """Reported in class Cancelled. Download setup was canceled. Start the download
    again if you still need it.
    """
    DOWNLOAD_SETUP_FAILED = "download_setup_failed"
    """Reported in class Operation. Download setup failed. Check the output directory,
    then start again.
    """
    DOWNLOAD_SIZE_MISMATCH = "download_size_mismatch"
    """Reported in class Operation. The file size differs from what Chrome reported.
    Inspect the job before using the file.
    """
    DOWNLOAD_STORE_FAILED = "download_store_failed"
    """Reported in class Operation. The download journal could not be written. Check
    the session's state directory.
    """
    DOWNLOAD_TARGET_DISABLED = "download_target_disabled"
    """Reported in class Operation. The download target is disabled. Observe the page
    and choose an enabled target.
    """
    DOWNLOAD_TARGET_HIDDEN = "download_target_hidden"
    """Reported in class Operation. The download target is hidden. Observe the page and
    choose a visible target.
    """
    DOWNLOAD_TARGET_NOT_FOUND = "download_target_not_found"
    """Reported in class Operation. No element matched the download target. Observe the
    page and choose a target that exists.
    """
    DOWNLOAD_TARGET_RESOLUTION_FAILED = "download_target_resolution_failed"
    """Reported in class Operation. The download target could not be inspected. Observe
    the page before choosing it again.
    """
    DOWNLOAD_TARGET_STALE = "download_target_stale"
    """Reported in class Operation. The download target was replaced. Observe the page
    and choose it again.
    """
    DOWNLOAD_TRANSPORT_ERROR = "download_transport_error"
    """Reported in class Operation. The reply was lost. Inspect the download job before
    starting another.
    """
    DOWNLOAD_TRIGGER_FAILED = "download_trigger_failed"
    """Reported in class Operation. The trigger failed before a download started.
    Inspect the page before choosing a target again.
    """
    DOWNLOAD_WAIT_BUSY = "download_wait_busy"
    """Reported in class Operation. Another wait is already watching this job. Get the
    job instead of waiting again.
    """
    DOWNLOAD_WAIT_TIMEOUT = "download_wait_timeout"
    """Reported in class Timeout. The download is still running. Wait on the job again
    or get its state.
    """
    DATADOME_BLOCKED = "datadome_blocked"
    """Reported in class Operation. DataDome still blocks the page. Change the
    session's network identity before trying again.
    """
    DATADOME_IP_BANNED = "datadome_ip_banned"
    """Reported in class Operation. DataDome banned this IP address. Use a different
    proxy before trying again.
    """
    DATADOME_FAILED = "datadome_failed"
    """Reported in class Operation. The DataDome challenge was not solved. Inspect the
    page before trying again.
    """
    DATADOME_TIMEOUT = "datadome_timeout"
    """Reported in class Timeout. The DataDome challenge was not solved before the
    deadline. Inspect the page before trying again.
    """
    DATADOME_BROWSER_ERROR = "datadome_browser_error"
    """Reported in class Operation. The browser failed while solving DataDome. Observe
    the page before trying again.
    """
    DATADOME_PUZZLE_ERROR = "datadome_puzzle_error"
    """Reported in class Operation. The DataDome puzzle could not be read. Observe the
    page before trying again.
    """
    DATADOME_CLEANUP_FAILED = "datadome_cleanup_failed"
    """Reported in class Operation. Interception cleanup did not finish. Restart the
    session before more DataDome work.
    """
    DATADOME_INTERCEPTION_UNAVAILABLE = "datadome_interception_unavailable"
    """Reported in class Operation. Request interception is in use or unavailable.
    Remove other interception before solving DataDome.
    """
    DATADOME_TRANSPORT_ERROR = "datadome_transport_error"
    """Reported in class Operation. The reply was lost. Observe the page before trying
    again.
    """
    OPERATION_RUNNING = "operation_running"
    """Reported in class Operation. An action was still running when its deadline
    ended; recover it with Browser.wait_operation.
    """
    SESSION_CLOSED = "session_closed"
    """Reported in class Transport. The session ended: after close, or because
    eoka-server exited or broke the connection. Start a new Browser.
    """
    DEADLINE_EXCEEDED = "deadline_exceeded"
    """Reported in class DeadlineExceeded. A timeout or the SDK's default deadline
    ended the call. For an action, check OperationError.uncertain before retrying.
    """
    CAPABILITY_UNAVAILABLE = "capability_unavailable"
    """Reported in class CapabilityUnavailable. The server does not offer a capability
    the call needs; use a newer eoka-server.
    """
    SCRIPT_STEP_FAILED = "script_step_failed"
    """Reported in class Operation. A script step did not verify; ScriptRunError.result
    names the failed step and the steps left.
    """

    @property
    def hint(self) -> str:
        """The protocol's recovery advice for this code."""
        return _HINTS[self]

    @property
    def error_class(self) -> ErrorClass:
        """The error class the server reports this code in."""
        return _CLASSES[self]

    @property
    def retryable(self) -> bool | None:
        """Whether repeating the call can succeed, when the protocol says."""
        return _RETRYABLE[self]


_HINTS: dict[Code, str] = {
    Code.ELEMENT_NOT_FOUND: "No element matched. Check the selector against a fresh observation of the page, or wait for the element before retrying.",
    Code.ELEMENT_NOT_VISIBLE: "The element exists but is not rendered. Wait for it to become visible, scroll it into view, or target a visible element.",
    Code.TIMEOUT: "The condition did not hold before the deadline. Observe the page to see its state, then retry with a longer timeout or a different condition.",
    Code.RETRY_EXHAUSTED: "Every attempt already failed. Observe the page and change the request instead of retrying it unchanged.",
    Code.CDP_ERROR: "Chrome rejected the command. Wait for the page state the message names, then retry.",
    Code.JAVASCRIPT_ERROR: "The page's JavaScript threw. Fix the script or wait for the page state the message names, then retry.",
    Code.INVALID_PAGE: "The page ID is unknown or its tab is closed. List the tabs and use a current page ID.",
    Code.INVALID_PARAMS: "Fix the parameter the message names; the same request fails again unchanged.",
    Code.UNKNOWN_METHOD: "Use a method the server lists in its hello reply or tool manifest.",
    Code.INTERNAL: "The server failed unexpectedly. Read the message, retry once, and report it if it repeats.",
    Code.PROTOCOL_MISMATCH: "Client and server speak different protocol versions. Upgrade one side so they match.",
    Code.MESSAGE_TOO_LARGE: "Ask for less data: narrow the selector, lower the size limit, or write the output to a file.",
    Code.SERVER_BUSY: "Too many requests are in flight. Wait for one to finish, then send this one again.",
    Code.SHUTTING_DOWN: "The server is shutting down. Start a new session before sending more requests.",
    Code.CANCELLED: "The request was cancelled. Observe the page or inspect the operation before sending it again.",
    Code.ACTION: "Inspect the action receipt to see whether input was dispatched before repeating the action.",
    Code.OPERATION: "Inspect the operation and the page before repeating the request.",
    Code.SCREENSHOT_TOO_LARGE: "Write the screenshot to a file with output instead of returning it inline.",
    Code.FILE_OUTPUT: "Choose an output path in a writable directory where no file exists yet.",
    Code.RECORDING_UNSUPPORTED: "This browser or page cannot record natively. Continue without a recording.",
    Code.RECORDING_NOT_FOUND: "Use the recording ID that starting the recording returned.",
    Code.RECORDING_CONFLICT: "Another recorder owns this page. Stop or cancel it before starting a new recording.",
    Code.RECORDING_ALREADY_ACTIVE: "A recording is already running on this page. Stop or cancel it first.",
    Code.RECORDING_INVALID_STATE: "The recording's state does not allow this. Get the recording to see its state.",
    Code.RECORDING_FAILED: "Read the failure stage and partial path in the recording, then start a new recording if you still need one.",
    Code.DIALOG_OPEN: "Accept or dismiss the dialog, then observe the page.",
    Code.NAVIGATION_PENDING: "Wait for the navigation to commit, or abandon it by reloading or opening another URL.",
    Code.PAGE_UNRESPONSIVE: "Retry once the page settles. If it stays frozen, continue in a new tab.",
    Code.NAVIGATION_TIMEOUT: "The load was stopped and the tab kept its page. Observe the page, then open the URL again or wait longer.",
    Code.NO_DIALOG: "No JavaScript dialog is open on this page, so there is nothing to accept or dismiss. Continue with the next command.",
    Code.ACTION_TIMEOUT: "The action missed its deadline. Check the receipt for dispatch and observe the page before retrying with a longer timeout.",
    Code.LAUNCH_FAILED: "Chrome did not start. Check the executable, sandbox and free disk space, then launch again.",
    Code.CHROME_NOT_FOUND: "Install Chrome or Chromium, or pass its executable path explicitly.",
    Code.INVALID_URL: "Pass an absolute URL with a scheme, such as https://example.com/.",
    Code.RESULT_TOO_LARGE: "Return less data from the script, or raise its size limit.",
    Code.DECODE_FAILED: "Chrome returned data that could not be decoded. Retry the command.",
    Code.ACTION_FAILED: "Inspect the action receipt to see whether input landed before repeating the action.",
    Code.INPUT_STATE: "Release all held inputs, observe the page, then retry.",
    Code.UNSUPPORTED_INPUT: "The target does not accept this input. Choose a different element or action.",
    Code.INVALID_INPUT_VALUE: "The control cannot hold this value. Pass a value in the control's own format.",
    Code.TARGET_UNAVAILABLE: "No element matched within 5 s, or it is not rendered. Observe the page and retry with a target that matches; for an element that appears later, raise the action timeout.",
    Code.TARGET_STALE: "The element was replaced. Find it again before acting on it.",
    Code.TARGET_CRASHED: "The page's renderer crashed. Reload the page or open a URL to continue.",
    Code.TARGET_CLOSED: "The tab or frame was closed. Switch to another tab or open a new one.",
    Code.UNRESPONSIVE: "The page did not answer: a script may be blocking it or a dialog may be open. Answer the dialog, wait and retry, or open a new tab.",
    Code.AMBIGUOUS_TARGET: "More than one element matched. Use a more specific selector or locator.",
    Code.ACTIONABILITY_CHANGED: "The target moved, changed or became covered. Observe the page and retry.",
    Code.HISTORY_UNAVAILABLE: "There is no history entry in that direction. Open a URL instead.",
    Code.EXPECTATION_REQUIRED: "Nothing was sent to the page. Add an expectation that is false now and true after the action, or use explore mode for deliberate unverified input.",
    Code.EXPECTATION_ALREADY_SATISFIED: "Nothing was sent: the expectation already held, so it proves nothing. Use a condition that is false now, or omit it if the result is unknown.",
    Code.INVALID_EXPECTATION: "Fix the expectation's kind and fields.",
    Code.INVALID_TIMEOUT: "Pass a timeout between 1 millisecond and 24 hours.",
    Code.INVALID_ARGUMENT: "Fix the argument the message names; the same request fails again unchanged.",
    Code.AMBIGUOUS_DESTINATION: "More than one tab satisfied the expectation. List the tabs and pick the one you meant.",
    Code.NAVIGATION_FAILED: "Chrome could not load the URL. Check the address and the network, then retry.",
    Code.NAVIGATION_ABORTED: "The navigation was replaced or became a download. Observe the page and retry if the load is still needed.",
    Code.VALUE_MISMATCH: "The control settled on a different value. Read it back, then fill it again or type instead.",
    Code.DOWNLOAD_BUSY: "Another download owns this browser's downloads. Wait for it to finish, then start this one.",
    Code.DOWNLOAD_UNSUPPORTED: "This browser connection cannot observe downloads. Use a browser this session launched.",
    Code.UNSUPPORTED: "The browser or connection does not support this operation. Use a launched browser or a different command.",
    Code.PRECONDITION_FAILED: "The page or frame is not in a state that allows this. List the frames or observe the page, then retry with a current target.",
    Code.BUSY: "Another owner holds this resource. Wait for it to finish, then retry.",
    Code.INVALID_STATE: "The handle's state does not allow this. Get a fresh handle or record first.",
    Code.CLEANUP_UNCERTAIN: "Cleanup was not acknowledged. Release all held inputs and observe the page before more input.",
    Code.TRANSPORT: "The connection to Chrome failed. Retry, and relaunch the browser if it repeats.",
    Code.SERIALIZATION: "A value could not be converted to or from JSON. Check the arguments and the page's result.",
    Code.IO: "A file or process operation failed. Check the path and its permissions, then retry.",
    Code.PATCHING: "Binary patching failed. Launch without patching (unset EOKA_PATCH_BINARY), or set EOKA_CHROME_PATH to Chrome's real executable.",
    Code.NO_BROWSER_OPEN: "Open a URL first (open in the CLI, navigate in MCP, a new page in an SDK), then run this command.",
    Code.BROWSER_LOST: "Launch a fresh browser: open a URL in the CLI or MCP, or start a new Browser in an SDK. Pages, logins held only in memory and in-page state are gone.",
    Code.NO_ACTIVE_TAB: "Open a URL or switch to an existing tab before page commands.",
    Code.SESSION_UNAVAILABLE: "Start the session by opening a URL, then run this command.",
    Code.INVALID_INPUT: "Fix the input the message names; the same request fails again unchanged.",
    Code.UNKNOWN_COMMAND: "Use a command from the tool manifest.",
    Code.FEATURE_UNAVAILABLE: "This build does not include the feature. Install a build that includes it.",
    Code.UNSUPPORTED_OPERATION: "This session cannot run the operation. Use a session that supports it.",
    Code.TRANSPORT_ERROR: "The connection to the session failed. Retry, and restart the session if it repeats.",
    Code.EOKA_ERROR: "Read the message and observe the page before retrying.",
    Code.DAEMON_BUSY: "Run it again once the running command returns.",
    Code.DAEMON_UNRESPONSIVE: "The session did not answer. Retry, and restart the session if it repeats.",
    Code.REPLY_TIMEOUT: "The session did not reply in time. Check the session's status before repeating the command.",
    Code.FRAME_TRANSPORT_ERROR: "The session's reply could not be read. Check the session's status before repeating the command.",
    Code.SESSION_MODE_CONFLICT: "The session already runs in another mode. Use a different session name or close this one first.",
    Code.SESSION_CONFIGURATION_CONFLICT: "The session already runs with other launch options. Use a different session name or close this one first.",
    Code.CALLER_LEFT: "The caller disconnected. Inspect the operation before repeating it.",
    Code.BATCH_ERROR: "Inspect each step's result and rerun only the steps that did not run.",
    Code.AGENT_ERROR: "Observe the page and choose the next step from the fresh observation.",
    Code.OBSERVATION_TRANSPORT_ERROR: "The observation reply was lost. Observe the page again before acting.",
    Code.OPERATION_PENDING: "Wait on the operation ID and inspect it; do not repeat the action.",
    Code.NOT_DISPATCHED: "Nothing was dispatched. Fix the cause in the message, then run the action again.",
    Code.OUTCOME_UNKNOWN: "Inspect the operation ID and the page before further input; do not repeat the action.",
    Code.OPERATION_TRANSPORT_ERROR: "The reply was lost after the operation may have started. Inspect the operation ID before repeating it.",
    Code.OPERATION_ERROR: "Inspect the operation record before repeating the action.",
    Code.OPERATION_ID_CONFLICT: "This operation ID already names an action with other arguments; nothing was dispatched. Inspect it, or use a new ID for a new action.",
    Code.INVALID_ACTION: "Fix the action description; nothing was dispatched.",
    Code.RUNTIME_INTERRUPTED: "The runtime restarted while the operation ran. Inspect the page before repeating it.",
    Code.CLEANUP_FAILED: "Cleanup did not finish. Release all held inputs and observe the page before more input.",
    Code.NETWORK_RECORDER_FAILED: "The network recorder could not apply the request. Check its status, then start recording again.",
    Code.NETWORK_RECORDER_IDLE: "No network recorder has been started. Start network recording first.",
    Code.NETWORK_ENTRY_NOT_FOUND: "No recorded network entry has this ID. List the network log to find current IDs.",
    Code.NETWORK_WAIT_TIMEOUT: "No matching request was recorded before the deadline. Check the pattern against the network log, then wait again.",
    Code.INTERCEPT_RULE_NOT_FOUND: "No intercept rule has this ID. List the intercept rules to find current IDs.",
    Code.FILE_URL_BLOCKED: "Use an http(s) URL, or set EOKA_ALLOW_FILE_URLS=1 to allow file: URLs.",
    Code.STATE_FILE_UNREADABLE: "Pass the path of a state file that a save-state command wrote.",
    Code.WASM_MEMORY_UNAVAILABLE: "No WebAssembly memory was found, or the range is outside it. Inspect the page's modules with wasm info, or pass the memory expression explicitly.",
    Code.FETCH_FAILED: "The request failed in the page. Check the URL and the page's network access, then retry.",
    Code.FETCH_BINARY_BODY: "The response body is binary. Request it as base64 or save it to a file.",
    Code.FETCH_BODY_TRUNCATED: "The body exceeded its limit. Raise the limit or save the body to a file.",
    Code.CHALLENGE_UNRESOLVED: "A bot challenge still answered after a browser tab tried to clear it. Open the URL, clear the challenge there, then retry.",
    Code.FILE_START: "The output file could not be created. Choose a path in a writable directory where no file exists yet.",
    Code.FILE_STOP: "Writing stopped before the file was complete. Check the partial path and free disk space.",
    Code.FILE_READ: "The source data could not be read. Retry the capture.",
    Code.FILE_WRITE: "The output could not be written. Check free disk space and permissions, then retry with a new path.",
    Code.FILE_FLUSH: "The output could not be flushed to disk. Check free disk space, then retry with a new path.",
    Code.FILE_CLOSE: "The output file could not be closed. Check free disk space, then retry with a new path.",
    Code.FILE_PUBLISH: "The finished file could not be moved into place. Choose an output path where no file exists yet.",
    Code.FILE_CANCEL: "The output was cancelled. Remove the partial file if one remains.",
    Code.FILE_DISCONNECT: "The browser disconnected while writing. Remove the partial file and capture again.",
    Code.DOWNLOAD_ADMISSION_FAILED: "The download was not admitted. Inspect the page before choosing a target again.",
    Code.DOWNLOAD_CANCELED: "The download was canceled. Start a new download if you still need the file.",
    Code.DOWNLOAD_CLEANUP_FAILED: "Staged files could not be cleaned up. Inspect the job and remove leftover files.",
    Code.DOWNLOAD_DESTINATION_EXISTS: "A file already exists at the output path. Choose a new path or remove the file.",
    Code.DOWNLOAD_EVENT_LOSS: "Download events were lost, so completion cannot be proven. Inspect the job and its files.",
    Code.DOWNLOAD_FAILED: "Chrome reported the download failed. Inspect the page and the job before starting it again.",
    Code.DOWNLOAD_INTERRUPTED: "The download was interrupted. Inspect the job and its retained files before starting again.",
    Code.DOWNLOAD_INVALID_EVENT: "Chrome sent an unexpected download event. Inspect the job before starting again.",
    Code.DOWNLOAD_INVALID_FILE: "The downloaded file failed verification. Inspect the job and the file before using it.",
    Code.DOWNLOAD_IO_ERROR: "A file operation failed. Check the output directory, permissions and free disk space.",
    Code.DOWNLOAD_MULTIPLE_FILES: "The trigger started several downloads. Choose a trigger that downloads one file.",
    Code.DOWNLOAD_NO_SPACE: "There is not enough free disk space. Free space or choose another output directory.",
    Code.DOWNLOAD_NOT_FOUND: "No download job has this ID in this session. List the downloads to find it.",
    Code.DOWNLOAD_NOT_STARTED: "No download started before the deadline. Inspect the page before choosing a trigger again.",
    Code.DOWNLOAD_OWNED_ELSEWHERE: "Another session owns this download. Inspect it from that session.",
    Code.DOWNLOAD_SETUP_CANCELED: "Download setup was canceled. Start the download again if you still need it.",
    Code.DOWNLOAD_SETUP_FAILED: "Download setup failed. Check the output directory, then start again.",
    Code.DOWNLOAD_SIZE_MISMATCH: "The file size differs from what Chrome reported. Inspect the job before using the file.",
    Code.DOWNLOAD_STORE_FAILED: "The download journal could not be written. Check the session's state directory.",
    Code.DOWNLOAD_TARGET_DISABLED: "The download target is disabled. Observe the page and choose an enabled target.",
    Code.DOWNLOAD_TARGET_HIDDEN: "The download target is hidden. Observe the page and choose a visible target.",
    Code.DOWNLOAD_TARGET_NOT_FOUND: "No element matched the download target. Observe the page and choose a target that exists.",
    Code.DOWNLOAD_TARGET_RESOLUTION_FAILED: "The download target could not be inspected. Observe the page before choosing it again.",
    Code.DOWNLOAD_TARGET_STALE: "The download target was replaced. Observe the page and choose it again.",
    Code.DOWNLOAD_TRANSPORT_ERROR: "The reply was lost. Inspect the download job before starting another.",
    Code.DOWNLOAD_TRIGGER_FAILED: "The trigger failed before a download started. Inspect the page before choosing a target again.",
    Code.DOWNLOAD_WAIT_BUSY: "Another wait is already watching this job. Get the job instead of waiting again.",
    Code.DOWNLOAD_WAIT_TIMEOUT: "The download is still running. Wait on the job again or get its state.",
    Code.DATADOME_BLOCKED: "DataDome still blocks the page. Change the session's network identity before trying again.",
    Code.DATADOME_IP_BANNED: "DataDome banned this IP address. Use a different proxy before trying again.",
    Code.DATADOME_FAILED: "The DataDome challenge was not solved. Inspect the page before trying again.",
    Code.DATADOME_TIMEOUT: "The DataDome challenge was not solved before the deadline. Inspect the page before trying again.",
    Code.DATADOME_BROWSER_ERROR: "The browser failed while solving DataDome. Observe the page before trying again.",
    Code.DATADOME_PUZZLE_ERROR: "The DataDome puzzle could not be read. Observe the page before trying again.",
    Code.DATADOME_CLEANUP_FAILED: "Interception cleanup did not finish. Restart the session before more DataDome work.",
    Code.DATADOME_INTERCEPTION_UNAVAILABLE: "Request interception is in use or unavailable. Remove other interception before solving DataDome.",
    Code.DATADOME_TRANSPORT_ERROR: "The reply was lost. Observe the page before trying again.",
    Code.OPERATION_RUNNING: "An action was still running when its deadline ended; recover it with Browser.wait_operation.",
    Code.SESSION_CLOSED: "The session ended: after close, or because eoka-server exited or broke the connection. Start a new Browser.",
    Code.DEADLINE_EXCEEDED: "A timeout or the SDK's default deadline ended the call. For an action, check OperationError.uncertain before retrying.",
    Code.CAPABILITY_UNAVAILABLE: "The server does not offer a capability the call needs; use a newer eoka-server.",
    Code.SCRIPT_STEP_FAILED: "A script step did not verify; ScriptRunError.result names the failed step and the steps left.",
}

_CLASSES: dict[Code, ErrorClass] = {
    Code.ELEMENT_NOT_FOUND: ErrorClass.ELEMENT_NOT_FOUND,
    Code.ELEMENT_NOT_VISIBLE: ErrorClass.ELEMENT_NOT_VISIBLE,
    Code.TIMEOUT: ErrorClass.TIMEOUT,
    Code.RETRY_EXHAUSTED: ErrorClass.RETRY_EXHAUSTED,
    Code.CDP_ERROR: ErrorClass.CDP,
    Code.JAVASCRIPT_ERROR: ErrorClass.CDP,
    Code.INVALID_PAGE: ErrorClass.INVALID_PAGE,
    Code.INVALID_PARAMS: ErrorClass.INVALID_PARAMS,
    Code.UNKNOWN_METHOD: ErrorClass.UNKNOWN_METHOD,
    Code.INTERNAL: ErrorClass.INTERNAL,
    Code.PROTOCOL_MISMATCH: ErrorClass.PROTOCOL_MISMATCH,
    Code.MESSAGE_TOO_LARGE: ErrorClass.MESSAGE_TOO_LARGE,
    Code.SERVER_BUSY: ErrorClass.SERVER_BUSY,
    Code.SHUTTING_DOWN: ErrorClass.SHUTTING_DOWN,
    Code.CANCELLED: ErrorClass.CANCELLED,
    Code.ACTION: ErrorClass.ACTION,
    Code.OPERATION: ErrorClass.OPERATION,
    Code.SCREENSHOT_TOO_LARGE: ErrorClass.SCREENSHOT_TOO_LARGE,
    Code.FILE_OUTPUT: ErrorClass.FILE_OUTPUT,
    Code.RECORDING_UNSUPPORTED: ErrorClass.RECORDING_UNSUPPORTED,
    Code.RECORDING_NOT_FOUND: ErrorClass.RECORDING_NOT_FOUND,
    Code.RECORDING_CONFLICT: ErrorClass.RECORDING_CONFLICT,
    Code.RECORDING_ALREADY_ACTIVE: ErrorClass.RECORDING_ALREADY_ACTIVE,
    Code.RECORDING_INVALID_STATE: ErrorClass.RECORDING_INVALID_STATE,
    Code.RECORDING_FAILED: ErrorClass.RECORDING_FAILED,
    Code.DIALOG_OPEN: ErrorClass.DIALOG_OPEN,
    Code.NAVIGATION_PENDING: ErrorClass.NAVIGATION_PENDING,
    Code.PAGE_UNRESPONSIVE: ErrorClass.PAGE_UNRESPONSIVE,
    Code.NAVIGATION_TIMEOUT: ErrorClass.TIMEOUT,
    Code.NO_DIALOG: ErrorClass.CDP,
    Code.ACTION_TIMEOUT: ErrorClass.TIMEOUT,
    Code.LAUNCH_FAILED: ErrorClass.INTERNAL,
    Code.CHROME_NOT_FOUND: ErrorClass.INTERNAL,
    Code.INVALID_URL: ErrorClass.INTERNAL,
    Code.RESULT_TOO_LARGE: ErrorClass.MESSAGE_TOO_LARGE,
    Code.DECODE_FAILED: ErrorClass.INTERNAL,
    Code.ACTION_FAILED: ErrorClass.ACTION,
    Code.INPUT_STATE: ErrorClass.INTERNAL,
    Code.UNSUPPORTED_INPUT: ErrorClass.INVALID_PARAMS,
    Code.INVALID_INPUT_VALUE: ErrorClass.INVALID_PARAMS,
    Code.TARGET_UNAVAILABLE: ErrorClass.OPERATION,
    Code.TARGET_STALE: ErrorClass.OPERATION,
    Code.TARGET_CRASHED: ErrorClass.OPERATION,
    Code.TARGET_CLOSED: ErrorClass.OPERATION,
    Code.UNRESPONSIVE: ErrorClass.PAGE_UNRESPONSIVE,
    Code.AMBIGUOUS_TARGET: ErrorClass.INVALID_PARAMS,
    Code.ACTIONABILITY_CHANGED: ErrorClass.OPERATION,
    Code.HISTORY_UNAVAILABLE: ErrorClass.OPERATION,
    Code.EXPECTATION_REQUIRED: ErrorClass.INVALID_PARAMS,
    Code.EXPECTATION_ALREADY_SATISFIED: ErrorClass.INVALID_PARAMS,
    Code.INVALID_EXPECTATION: ErrorClass.INVALID_PARAMS,
    Code.INVALID_TIMEOUT: ErrorClass.INVALID_PARAMS,
    Code.INVALID_ARGUMENT: ErrorClass.INVALID_PARAMS,
    Code.AMBIGUOUS_DESTINATION: ErrorClass.OPERATION,
    Code.NAVIGATION_FAILED: ErrorClass.INTERNAL,
    Code.NAVIGATION_ABORTED: ErrorClass.OPERATION,
    Code.VALUE_MISMATCH: ErrorClass.INTERNAL,
    Code.DOWNLOAD_BUSY: ErrorClass.OPERATION,
    Code.DOWNLOAD_UNSUPPORTED: ErrorClass.OPERATION,
    Code.UNSUPPORTED: ErrorClass.OPERATION,
    Code.PRECONDITION_FAILED: ErrorClass.OPERATION,
    Code.BUSY: ErrorClass.OPERATION,
    Code.INVALID_STATE: ErrorClass.OPERATION,
    Code.CLEANUP_UNCERTAIN: ErrorClass.OPERATION,
    Code.TRANSPORT: ErrorClass.INTERNAL,
    Code.SERIALIZATION: ErrorClass.INTERNAL,
    Code.IO: ErrorClass.INTERNAL,
    Code.PATCHING: ErrorClass.INTERNAL,
    Code.NO_BROWSER_OPEN: ErrorClass.OPERATION,
    Code.BROWSER_LOST: ErrorClass.OPERATION,
    Code.NO_ACTIVE_TAB: ErrorClass.OPERATION,
    Code.SESSION_UNAVAILABLE: ErrorClass.OPERATION,
    Code.INVALID_INPUT: ErrorClass.INVALID_PARAMS,
    Code.UNKNOWN_COMMAND: ErrorClass.UNKNOWN_METHOD,
    Code.FEATURE_UNAVAILABLE: ErrorClass.UNKNOWN_METHOD,
    Code.UNSUPPORTED_OPERATION: ErrorClass.OPERATION,
    Code.TRANSPORT_ERROR: ErrorClass.INTERNAL,
    Code.EOKA_ERROR: ErrorClass.INTERNAL,
    Code.DAEMON_BUSY: ErrorClass.SERVER_BUSY,
    Code.DAEMON_UNRESPONSIVE: ErrorClass.INTERNAL,
    Code.REPLY_TIMEOUT: ErrorClass.OPERATION,
    Code.FRAME_TRANSPORT_ERROR: ErrorClass.OPERATION,
    Code.SESSION_MODE_CONFLICT: ErrorClass.INVALID_PARAMS,
    Code.SESSION_CONFIGURATION_CONFLICT: ErrorClass.INVALID_PARAMS,
    Code.CALLER_LEFT: ErrorClass.CANCELLED,
    Code.BATCH_ERROR: ErrorClass.OPERATION,
    Code.AGENT_ERROR: ErrorClass.OPERATION,
    Code.OBSERVATION_TRANSPORT_ERROR: ErrorClass.OPERATION,
    Code.OPERATION_PENDING: ErrorClass.OPERATION,
    Code.NOT_DISPATCHED: ErrorClass.OPERATION,
    Code.OUTCOME_UNKNOWN: ErrorClass.OPERATION,
    Code.OPERATION_TRANSPORT_ERROR: ErrorClass.OPERATION,
    Code.OPERATION_ERROR: ErrorClass.OPERATION,
    Code.OPERATION_ID_CONFLICT: ErrorClass.INVALID_PARAMS,
    Code.INVALID_ACTION: ErrorClass.INVALID_PARAMS,
    Code.RUNTIME_INTERRUPTED: ErrorClass.OPERATION,
    Code.CLEANUP_FAILED: ErrorClass.OPERATION,
    Code.NETWORK_RECORDER_FAILED: ErrorClass.OPERATION,
    Code.NETWORK_RECORDER_IDLE: ErrorClass.OPERATION,
    Code.NETWORK_ENTRY_NOT_FOUND: ErrorClass.OPERATION,
    Code.NETWORK_WAIT_TIMEOUT: ErrorClass.TIMEOUT,
    Code.INTERCEPT_RULE_NOT_FOUND: ErrorClass.OPERATION,
    Code.FILE_URL_BLOCKED: ErrorClass.INVALID_PARAMS,
    Code.STATE_FILE_UNREADABLE: ErrorClass.INVALID_PARAMS,
    Code.WASM_MEMORY_UNAVAILABLE: ErrorClass.OPERATION,
    Code.FETCH_FAILED: ErrorClass.OPERATION,
    Code.FETCH_BINARY_BODY: ErrorClass.INVALID_PARAMS,
    Code.FETCH_BODY_TRUNCATED: ErrorClass.MESSAGE_TOO_LARGE,
    Code.CHALLENGE_UNRESOLVED: ErrorClass.OPERATION,
    Code.FILE_START: ErrorClass.FILE_OUTPUT,
    Code.FILE_STOP: ErrorClass.FILE_OUTPUT,
    Code.FILE_READ: ErrorClass.FILE_OUTPUT,
    Code.FILE_WRITE: ErrorClass.FILE_OUTPUT,
    Code.FILE_FLUSH: ErrorClass.FILE_OUTPUT,
    Code.FILE_CLOSE: ErrorClass.FILE_OUTPUT,
    Code.FILE_PUBLISH: ErrorClass.FILE_OUTPUT,
    Code.FILE_CANCEL: ErrorClass.FILE_OUTPUT,
    Code.FILE_DISCONNECT: ErrorClass.FILE_OUTPUT,
    Code.DOWNLOAD_ADMISSION_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_CANCELED: ErrorClass.CANCELLED,
    Code.DOWNLOAD_CLEANUP_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_DESTINATION_EXISTS: ErrorClass.OPERATION,
    Code.DOWNLOAD_EVENT_LOSS: ErrorClass.OPERATION,
    Code.DOWNLOAD_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_INTERRUPTED: ErrorClass.OPERATION,
    Code.DOWNLOAD_INVALID_EVENT: ErrorClass.OPERATION,
    Code.DOWNLOAD_INVALID_FILE: ErrorClass.OPERATION,
    Code.DOWNLOAD_IO_ERROR: ErrorClass.OPERATION,
    Code.DOWNLOAD_MULTIPLE_FILES: ErrorClass.OPERATION,
    Code.DOWNLOAD_NO_SPACE: ErrorClass.OPERATION,
    Code.DOWNLOAD_NOT_FOUND: ErrorClass.OPERATION,
    Code.DOWNLOAD_NOT_STARTED: ErrorClass.OPERATION,
    Code.DOWNLOAD_OWNED_ELSEWHERE: ErrorClass.OPERATION,
    Code.DOWNLOAD_SETUP_CANCELED: ErrorClass.CANCELLED,
    Code.DOWNLOAD_SETUP_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_SIZE_MISMATCH: ErrorClass.OPERATION,
    Code.DOWNLOAD_STORE_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_TARGET_DISABLED: ErrorClass.OPERATION,
    Code.DOWNLOAD_TARGET_HIDDEN: ErrorClass.OPERATION,
    Code.DOWNLOAD_TARGET_NOT_FOUND: ErrorClass.OPERATION,
    Code.DOWNLOAD_TARGET_RESOLUTION_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_TARGET_STALE: ErrorClass.OPERATION,
    Code.DOWNLOAD_TRANSPORT_ERROR: ErrorClass.OPERATION,
    Code.DOWNLOAD_TRIGGER_FAILED: ErrorClass.OPERATION,
    Code.DOWNLOAD_WAIT_BUSY: ErrorClass.OPERATION,
    Code.DOWNLOAD_WAIT_TIMEOUT: ErrorClass.TIMEOUT,
    Code.DATADOME_BLOCKED: ErrorClass.OPERATION,
    Code.DATADOME_IP_BANNED: ErrorClass.OPERATION,
    Code.DATADOME_FAILED: ErrorClass.OPERATION,
    Code.DATADOME_TIMEOUT: ErrorClass.TIMEOUT,
    Code.DATADOME_BROWSER_ERROR: ErrorClass.OPERATION,
    Code.DATADOME_PUZZLE_ERROR: ErrorClass.OPERATION,
    Code.DATADOME_CLEANUP_FAILED: ErrorClass.OPERATION,
    Code.DATADOME_INTERCEPTION_UNAVAILABLE: ErrorClass.OPERATION,
    Code.DATADOME_TRANSPORT_ERROR: ErrorClass.OPERATION,
    Code.OPERATION_RUNNING: ErrorClass.OPERATION,
    Code.SESSION_CLOSED: ErrorClass.TRANSPORT,
    Code.DEADLINE_EXCEEDED: ErrorClass.DEADLINE_EXCEEDED,
    Code.CAPABILITY_UNAVAILABLE: ErrorClass.CAPABILITY_UNAVAILABLE,
    Code.SCRIPT_STEP_FAILED: ErrorClass.OPERATION,
}

_RETRYABLE: dict[Code, bool | None] = {
    Code.ELEMENT_NOT_FOUND: True,
    Code.ELEMENT_NOT_VISIBLE: True,
    Code.TIMEOUT: True,
    Code.RETRY_EXHAUSTED: False,
    Code.CDP_ERROR: True,
    Code.JAVASCRIPT_ERROR: True,
    Code.INVALID_PAGE: False,
    Code.INVALID_PARAMS: False,
    Code.UNKNOWN_METHOD: False,
    Code.INTERNAL: None,
    Code.PROTOCOL_MISMATCH: False,
    Code.MESSAGE_TOO_LARGE: False,
    Code.SERVER_BUSY: True,
    Code.SHUTTING_DOWN: False,
    Code.CANCELLED: False,
    Code.ACTION: None,
    Code.OPERATION: False,
    Code.SCREENSHOT_TOO_LARGE: False,
    Code.FILE_OUTPUT: False,
    Code.RECORDING_UNSUPPORTED: False,
    Code.RECORDING_NOT_FOUND: False,
    Code.RECORDING_CONFLICT: False,
    Code.RECORDING_ALREADY_ACTIVE: False,
    Code.RECORDING_INVALID_STATE: False,
    Code.RECORDING_FAILED: False,
    Code.DIALOG_OPEN: False,
    Code.NAVIGATION_PENDING: False,
    Code.PAGE_UNRESPONSIVE: False,
    Code.NAVIGATION_TIMEOUT: False,
    Code.NO_DIALOG: False,
    Code.ACTION_TIMEOUT: True,
    Code.LAUNCH_FAILED: True,
    Code.CHROME_NOT_FOUND: False,
    Code.INVALID_URL: False,
    Code.RESULT_TOO_LARGE: False,
    Code.DECODE_FAILED: True,
    Code.ACTION_FAILED: True,
    Code.INPUT_STATE: False,
    Code.UNSUPPORTED_INPUT: False,
    Code.INVALID_INPUT_VALUE: False,
    Code.TARGET_UNAVAILABLE: True,
    Code.TARGET_STALE: False,
    Code.TARGET_CRASHED: False,
    Code.TARGET_CLOSED: False,
    Code.UNRESPONSIVE: True,
    Code.AMBIGUOUS_TARGET: False,
    Code.ACTIONABILITY_CHANGED: True,
    Code.HISTORY_UNAVAILABLE: False,
    Code.EXPECTATION_REQUIRED: False,
    Code.EXPECTATION_ALREADY_SATISFIED: False,
    Code.INVALID_EXPECTATION: False,
    Code.INVALID_TIMEOUT: False,
    Code.INVALID_ARGUMENT: False,
    Code.AMBIGUOUS_DESTINATION: False,
    Code.NAVIGATION_FAILED: True,
    Code.NAVIGATION_ABORTED: True,
    Code.VALUE_MISMATCH: False,
    Code.DOWNLOAD_BUSY: True,
    Code.DOWNLOAD_UNSUPPORTED: False,
    Code.UNSUPPORTED: False,
    Code.PRECONDITION_FAILED: True,
    Code.BUSY: True,
    Code.INVALID_STATE: False,
    Code.CLEANUP_UNCERTAIN: False,
    Code.TRANSPORT: True,
    Code.SERIALIZATION: False,
    Code.IO: True,
    Code.PATCHING: True,
    Code.NO_BROWSER_OPEN: True,
    Code.BROWSER_LOST: True,
    Code.NO_ACTIVE_TAB: True,
    Code.SESSION_UNAVAILABLE: False,
    Code.INVALID_INPUT: False,
    Code.UNKNOWN_COMMAND: False,
    Code.FEATURE_UNAVAILABLE: False,
    Code.UNSUPPORTED_OPERATION: False,
    Code.TRANSPORT_ERROR: True,
    Code.EOKA_ERROR: None,
    Code.DAEMON_BUSY: True,
    Code.DAEMON_UNRESPONSIVE: True,
    Code.REPLY_TIMEOUT: False,
    Code.FRAME_TRANSPORT_ERROR: False,
    Code.SESSION_MODE_CONFLICT: False,
    Code.SESSION_CONFIGURATION_CONFLICT: False,
    Code.CALLER_LEFT: False,
    Code.BATCH_ERROR: False,
    Code.AGENT_ERROR: False,
    Code.OBSERVATION_TRANSPORT_ERROR: False,
    Code.OPERATION_PENDING: False,
    Code.NOT_DISPATCHED: False,
    Code.OUTCOME_UNKNOWN: False,
    Code.OPERATION_TRANSPORT_ERROR: False,
    Code.OPERATION_ERROR: False,
    Code.OPERATION_ID_CONFLICT: False,
    Code.INVALID_ACTION: False,
    Code.RUNTIME_INTERRUPTED: False,
    Code.CLEANUP_FAILED: False,
    Code.NETWORK_RECORDER_FAILED: False,
    Code.NETWORK_RECORDER_IDLE: False,
    Code.NETWORK_ENTRY_NOT_FOUND: False,
    Code.NETWORK_WAIT_TIMEOUT: True,
    Code.INTERCEPT_RULE_NOT_FOUND: False,
    Code.FILE_URL_BLOCKED: False,
    Code.STATE_FILE_UNREADABLE: False,
    Code.WASM_MEMORY_UNAVAILABLE: False,
    Code.FETCH_FAILED: True,
    Code.FETCH_BINARY_BODY: False,
    Code.FETCH_BODY_TRUNCATED: False,
    Code.CHALLENGE_UNRESOLVED: False,
    Code.FILE_START: False,
    Code.FILE_STOP: False,
    Code.FILE_READ: False,
    Code.FILE_WRITE: False,
    Code.FILE_FLUSH: False,
    Code.FILE_CLOSE: False,
    Code.FILE_PUBLISH: False,
    Code.FILE_CANCEL: False,
    Code.FILE_DISCONNECT: False,
    Code.DOWNLOAD_ADMISSION_FAILED: False,
    Code.DOWNLOAD_CANCELED: False,
    Code.DOWNLOAD_CLEANUP_FAILED: False,
    Code.DOWNLOAD_DESTINATION_EXISTS: False,
    Code.DOWNLOAD_EVENT_LOSS: False,
    Code.DOWNLOAD_FAILED: False,
    Code.DOWNLOAD_INTERRUPTED: False,
    Code.DOWNLOAD_INVALID_EVENT: False,
    Code.DOWNLOAD_INVALID_FILE: False,
    Code.DOWNLOAD_IO_ERROR: False,
    Code.DOWNLOAD_MULTIPLE_FILES: False,
    Code.DOWNLOAD_NO_SPACE: False,
    Code.DOWNLOAD_NOT_FOUND: False,
    Code.DOWNLOAD_NOT_STARTED: False,
    Code.DOWNLOAD_OWNED_ELSEWHERE: False,
    Code.DOWNLOAD_SETUP_CANCELED: False,
    Code.DOWNLOAD_SETUP_FAILED: False,
    Code.DOWNLOAD_SIZE_MISMATCH: False,
    Code.DOWNLOAD_STORE_FAILED: False,
    Code.DOWNLOAD_TARGET_DISABLED: False,
    Code.DOWNLOAD_TARGET_HIDDEN: False,
    Code.DOWNLOAD_TARGET_NOT_FOUND: False,
    Code.DOWNLOAD_TARGET_RESOLUTION_FAILED: False,
    Code.DOWNLOAD_TARGET_STALE: False,
    Code.DOWNLOAD_TRANSPORT_ERROR: False,
    Code.DOWNLOAD_TRIGGER_FAILED: False,
    Code.DOWNLOAD_WAIT_BUSY: True,
    Code.DOWNLOAD_WAIT_TIMEOUT: True,
    Code.DATADOME_BLOCKED: False,
    Code.DATADOME_IP_BANNED: False,
    Code.DATADOME_FAILED: False,
    Code.DATADOME_TIMEOUT: False,
    Code.DATADOME_BROWSER_ERROR: False,
    Code.DATADOME_PUZZLE_ERROR: False,
    Code.DATADOME_CLEANUP_FAILED: False,
    Code.DATADOME_INTERCEPTION_UNAVAILABLE: False,
    Code.DATADOME_TRANSPORT_ERROR: False,
    Code.OPERATION_RUNNING: None,
    Code.SESSION_CLOSED: None,
    Code.DEADLINE_EXCEEDED: None,
    Code.CAPABILITY_UNAVAILABLE: None,
    Code.SCRIPT_STEP_FAILED: None,
}
