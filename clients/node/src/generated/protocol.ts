/** Native input or document action to perform once. `Debug` prints only the kind and target, because values and headers can hold secrets. It deserializes the kinds and fields of eoka 0.26 too (`back`, `forward`, `reload`, `select_option`, `select_text`, `insert_text`, `navigate_with_headers`, and `human`/`double` booleans), so saved scripts keep working; it always serializes in this form. */
export type Action = ({ "count"?: Action__ClickCount; "kind": "click"; "pace"?: (Action__Pace | null); "target": Action__LocatorSpec; } | { "kind": "hover"; "pace"?: (Action__Pace | null); "target": Action__LocatorSpec; } | { "input_mode"?: (Action__InputMode | null); "kind": "fill"; "target": Action__LocatorSpec; "value": string; } | { "input_mode"?: (Action__InputMode | null); "kind": "type"; "target"?: (Action__LocatorSpec | null); "text": string; } | { "by"?: Action__OptionMatch; "kind": "select"; "target": Action__LocatorSpec; "values": Array<string>; } | { "files": Array<string>; "kind": "upload"; "target": Action__LocatorSpec; } | { "key": string; "kind": "press_key"; } | { "kind": "submit"; "target": Action__LocatorSpec; } | { "kind": "focus"; "target": Action__LocatorSpec; } | { "kind": "scroll_into_view"; "target": Action__LocatorSpec; } | { "dx": number; "dy": number; "kind": "drag"; "target": Action__LocatorSpec; } | { "headers"?: Record<string, string>; "kind": "navigate"; "referrer"?: (string | null); "url": string; } | { "delta": number; "kind": "history"; });
export type Action__ClickCount = ("single" | "double");
export type Action__InputMode = ("sequential" | "bulk" | "human");
export type Action__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": Action__LocatorQuery; "within"?: (Action__LocatorSpec | null); };
export type Action__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type Action__LocatorSpec = (string | Action__LocatorObject);
export type Action__OptionMatch = ("value" | "label" | "value_or_label");
export type Action__Pace = ("native" | "human");

/** One deadline includes queueing, preparation, dispatch and verification. */
export type ActionOptions = { "destination"?: ActionOptions__Destination; "expect"?: (ActionOptions__Expectation | null); "missing_target_ms"?: number; "timeout_ms"?: number; "wait_for_target"?: boolean; };
export type ActionOptions__Destination = ("current" | "new_tab" | "current_or_new");
export type ActionOptions__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<ActionOptions__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": ActionOptions__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": ActionOptions__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": ActionOptions__LocatorSpec; } | { "kind": "hidden"; "target": ActionOptions__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": ActionOptions__LocatorSpec; "value": string; } | { "kind": "value"; "target": ActionOptions__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": ActionOptions__LocatorSpec; } | { "kind": "selected"; "target": ActionOptions__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type ActionOptions__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": ActionOptions__LocatorQuery; "within"?: (ActionOptions__LocatorSpec | null); };
export type ActionOptions__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type ActionOptions__LocatorSpec = (string | ActionOptions__LocatorObject);

/** Whether completion is proven, uncertain, or undispatched. */
export type ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");

/** Evidence about an action, deliberately excluding input values and page text. Times serialize as Unix milliseconds (`started_at_ms`, `finished_at_ms`) and the duration as `elapsed_ms`. */
export type ActionReceipt = { "action": ActionReceipt__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (ActionReceipt__DialogKind | null); "dispatch": ActionReceipt__DispatchState; "download_guid"?: (string | null); "effect"?: (ActionReceipt__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": ActionReceipt__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (ActionReceipt__Evidence | null); };
export type ActionReceipt__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type ActionReceipt__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type ActionReceipt__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type ActionReceipt__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type ActionReceipt__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type ActionReceipt__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");

/** The protocol type AgentAction, generated from the eoka-protocol schema. */
export type AgentAction = ({ "human"?: boolean; "kind": "click"; "target": string; } | { "input_mode"?: (AgentAction__InputMode | null); "kind": "fill"; "target": string; "value": string; } | { "input_mode"?: (AgentAction__InputMode | null); "kind": "type"; "target": string; "text": string; } | { "kind": "focus"; "target": string; } | { "kind": "select"; "target": string; "value": string; } | { "human"?: boolean; "kind": "hover"; "target": string; } | { "kind": "scroll_into_view"; "target": string; } | { "key": string; "kind": "press_key"; } | { "kind": "navigate"; "url": string; } | { "kind": "back"; } | { "kind": "forward"; });
export type AgentAction__InputMode = ("sequential" | "bulk" | "human");

/** How `agent.step` runs its action: `verify` (the default) needs proof that it worked, `explore` may end with `outcome_unknown`. */
export type AgentMode = ("explore" | "verify");

/** The protocol type AgentObservation, generated from the eoka-protocol schema. */
export type AgentObservation = { "controls": Array<AgentObservation__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (AgentObservation__PageContext | null); "tab_id": string; "tabs": Array<AgentObservation__AgentTab>; "total_controls": number; "truncated"?: boolean; "warnings"?: Array<string>; };
export type AgentObservation__AgentControl = { "checked"?: (boolean | null); "disabled"?: boolean; "editable"?: boolean; "expanded"?: (boolean | null); "focused"?: boolean; "frame"?: (string | null); "invalid"?: boolean; "name": string; "options"?: Array<string>; "readonly"?: boolean; "required"?: boolean; "role": string; "row"?: (string | null); "target": string; "validation_message"?: (string | null); "value"?: (string | null); };
export type AgentObservation__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type AgentObservation__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type AgentObservation__PageContext = { "frames"?: Array<AgentObservation__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type AgentStepResult, generated from the eoka-protocol schema. */
export type AgentStepResult = { "changes"?: (AgentStepResult__AgentChanges | null); "observation"?: (AgentStepResult__AgentObservation | null); "observation_error"?: (string | null); "operation"?: (AgentStepResult__OperationRecord | null); "operation_error"?: (AgentStepResult__ErrorDetail | null); "operation_id": string; "status": AgentStepResult__OperationStatus; };
export type AgentStepResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type AgentStepResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type AgentStepResult__ActionReceipt = { "action": AgentStepResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (AgentStepResult__DialogKind | null); "dispatch": AgentStepResult__DispatchState; "download_guid"?: (string | null); "effect"?: (AgentStepResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": AgentStepResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (AgentStepResult__Evidence | null); };
export type AgentStepResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type AgentStepResult__AgentChanges = { "added"?: Array<AgentStepResult__AgentControl>; "changed"?: Array<AgentStepResult__AgentControl>; "headings"?: Array<string>; "messages"?: Array<string>; "removed"?: Array<string>; "tabs"?: (Array<AgentStepResult__AgentTab> | null); "text"?: (string | null); "title"?: (string | null); "total_controls"?: (number | null); "url"?: (string | null); };
export type AgentStepResult__AgentControl = { "checked"?: (boolean | null); "disabled"?: boolean; "editable"?: boolean; "expanded"?: (boolean | null); "focused"?: boolean; "frame"?: (string | null); "invalid"?: boolean; "name": string; "options"?: Array<string>; "readonly"?: boolean; "required"?: boolean; "role": string; "row"?: (string | null); "target": string; "validation_message"?: (string | null); "value"?: (string | null); };
export type AgentStepResult__AgentObservation = { "controls": Array<AgentStepResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (AgentStepResult__PageContext | null); "tab_id": string; "tabs": Array<AgentStepResult__AgentTab>; "total_controls": number; "truncated"?: boolean; "warnings"?: Array<string>; };
export type AgentStepResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type AgentStepResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type AgentStepResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type AgentStepResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type AgentStepResult__ErrorContext = { "action_status"?: (AgentStepResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (AgentStepResult__PageContext | null); "phase"?: (string | null); };
export type AgentStepResult__ErrorDetail = { "code": string; "context"?: (AgentStepResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type AgentStepResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type AgentStepResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type AgentStepResult__OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (AgentStepResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": AgentStepResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (AgentStepResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": AgentStepResult__OperationState; "target_id": string; };
export type AgentStepResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type AgentStepResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type AgentStepResult__PageContext = { "frames"?: Array<AgentStepResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** A file eoka-server wrote, such as a finished recording. */
export type Artifact = { "bytes": number; "container"?: (Artifact__ArtifactContainer | null); "mimeType": string; "path": string; };
export type Artifact__ArtifactContainer = "mp4";

/** The container format of a recording artifact. */
export type ArtifactContainer = "mp4";

/** The protocol type BrowserState, generated from the eoka-protocol schema. */
export type BrowserState = { "cookies": Array<BrowserState__SessionCookie>; "localStorage"?: Record<string, string>; "sessionStorage"?: Record<string, string>; "url": string; "userAgent": string; };
export type BrowserState__CookiePartitionKey = { "has_cross_site_ancestor"?: boolean; "top_level_site": string; };
export type BrowserState__SessionCookie = { "domain": string; "expires"?: (number | null); "http_only": boolean; "name": string; "partition_key"?: (BrowserState__CookiePartitionKey | null); "path": string; "same_site"?: (string | null); "secure": boolean; "value": string; };

/** The protocol type CdpErrorDetail, generated from the eoka-protocol schema. */
export type CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };

/** The protocol type CloudflareAutoSolve, generated from the eoka-protocol schema. */
export type CloudflareAutoSolve = { "intervalMs"?: number; "timeoutMs"?: number; };

/** Which page may satisfy an action's completion expectation. */
export type Destination = ("current" | "new_tab" | "current_or_new");

/** Every precise snake_case error reason the server can report. */
export type DetailCode = ("element_not_found" | "element_not_visible" | "timeout" | "retry_exhausted" | "cdp_error" | "javascript_error" | "invalid_page" | "invalid_params" | "unknown_method" | "internal" | "protocol_mismatch" | "message_too_large" | "server_busy" | "shutting_down" | "cancelled" | "action" | "operation" | "screenshot_too_large" | "file_output" | "recording_unsupported" | "recording_not_found" | "recording_conflict" | "recording_already_active" | "recording_invalid_state" | "recording_failed" | "dialog_open" | "navigation_pending" | "page_unresponsive" | "navigation_timeout" | "no_dialog" | "action_timeout" | "launch_failed" | "chrome_not_found" | "invalid_url" | "result_too_large" | "decode_failed" | "action_failed" | "input_state" | "unsupported_input" | "invalid_input_value" | "target_unavailable" | "target_stale" | "target_crashed" | "target_closed" | "unresponsive" | "ambiguous_target" | "actionability_changed" | "history_unavailable" | "expectation_required" | "expectation_already_satisfied" | "invalid_expectation" | "invalid_timeout" | "invalid_argument" | "ambiguous_destination" | "navigation_failed" | "navigation_aborted" | "value_mismatch" | "download_busy" | "download_unsupported" | "unsupported" | "precondition_failed" | "busy" | "invalid_state" | "cleanup_uncertain" | "transport" | "serialization" | "io" | "patching" | "no_browser_open" | "browser_lost" | "no_active_tab" | "session_unavailable" | "invalid_input" | "unknown_command" | "feature_unavailable" | "unsupported_operation" | "transport_error" | "eoka_error" | "daemon_busy" | "daemon_unresponsive" | "reply_timeout" | "frame_transport_error" | "session_mode_conflict" | "session_configuration_conflict" | "caller_left" | "batch_error" | "agent_error" | "observation_transport_error" | "operation_pending" | "not_dispatched" | "outcome_unknown" | "operation_transport_error" | "operation_error" | "operation_id_conflict" | "invalid_action" | "runtime_interrupted" | "cleanup_failed" | "network_recorder_failed" | "network_recorder_idle" | "network_entry_not_found" | "network_wait_timeout" | "intercept_rule_not_found" | "file_url_blocked" | "state_file_unreadable" | "wasm_memory_unavailable" | "fetch_failed" | "fetch_binary_body" | "fetch_body_truncated" | "challenge_unresolved" | "file_start" | "file_stop" | "file_read" | "file_write" | "file_flush" | "file_close" | "file_publish" | "file_cancel" | "file_disconnect" | "download_admission_failed" | "download_canceled" | "download_cleanup_failed" | "download_destination_exists" | "download_event_loss" | "download_failed" | "download_interrupted" | "download_invalid_event" | "download_invalid_file" | "download_io_error" | "download_multiple_files" | "download_no_space" | "download_not_found" | "download_not_started" | "download_owned_elsewhere" | "download_setup_canceled" | "download_setup_failed" | "download_size_mismatch" | "download_store_failed" | "download_target_disabled" | "download_target_hidden" | "download_target_not_found" | "download_target_resolution_failed" | "download_target_stale" | "download_transport_error" | "download_trigger_failed" | "download_wait_busy" | "download_wait_timeout" | "datadome_blocked" | "datadome_ip_banned" | "datadome_failed" | "datadome_timeout" | "datadome_browser_error" | "datadome_puzzle_error" | "datadome_cleanup_failed" | "datadome_interception_unavailable" | "datadome_transport_error");

/** Transport evidence for the primary action commands. */
export type DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");

/** Every PascalCase error class the server can report. */
export type ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");

/** The protocol type ErrorData, generated from the eoka-protocol schema. */
export type ErrorData = { "blocker"?: (ErrorData__PageBlocker | null); "cdp"?: (ErrorData__CdpErrorDetail | null); "detail"?: (ErrorData__ErrorDetail | null); "operation_id"?: (string | null); "partialPath"?: (string | null); "path"?: (string | null); "receipt"?: (ErrorData__ActionReceipt | null); "recording"?: (ErrorData__RecordingRecord | null); "recordingId"?: (string | null); "result"?: unknown; "source"?: (ErrorData__ServerError | null); };
export type ErrorData__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type ErrorData__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type ErrorData__ActionReceipt = { "action": ErrorData__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (ErrorData__DialogKind | null); "dispatch": ErrorData__DispatchState; "download_guid"?: (string | null); "effect"?: (ErrorData__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": ErrorData__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (ErrorData__Evidence | null); };
export type ErrorData__ActionStatus = ("not_attempted" | "may_have_executed");
export type ErrorData__Artifact = { "bytes": number; "container"?: (ErrorData__ArtifactContainer | null); "mimeType": string; "path": string; };
export type ErrorData__ArtifactContainer = "mp4";
export type ErrorData__CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };
export type ErrorData__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type ErrorData__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type ErrorData__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type ErrorData__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type ErrorData__ErrorContext = { "action_status"?: (ErrorData__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (ErrorData__PageContext | null); "phase"?: (string | null); };
export type ErrorData__ErrorDetail = { "code": string; "context"?: (ErrorData__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type ErrorData__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type ErrorData__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ErrorData__PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });
export type ErrorData__PageContext = { "frames"?: Array<ErrorData__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ErrorData__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": ErrorData__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": ErrorData__RecordingFailureStage; };
export type ErrorData__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type ErrorData__RecordingRecord = { "artifact"?: (ErrorData__Artifact | null); "durationMs"?: (number | null); "failure"?: (ErrorData__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": ErrorData__RecordingState; };
export type ErrorData__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");
export type ErrorData__ServerError = { "code": ErrorData__ErrorCode; "data"?: (ErrorData | null); "message": string; };

/** The protocol type ErrorDetail, generated from the eoka-protocol schema. */
export type ErrorDetail = { "code": string; "context"?: (ErrorDetail__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type ErrorDetail__ActionStatus = ("not_attempted" | "may_have_executed");
export type ErrorDetail__ErrorContext = { "action_status"?: (ErrorDetail__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (ErrorDetail__PageContext | null); "phase"?: (string | null); };
export type ErrorDetail__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ErrorDetail__PageContext = { "frames"?: Array<ErrorDetail__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** An observable completion condition. Values are not copied into receipts, and `Debug` prints only the kind. */
export type Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": Expectation__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": Expectation__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": Expectation__LocatorSpec; } | { "kind": "hidden"; "target": Expectation__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": Expectation__LocatorSpec; "value": string; } | { "kind": "value"; "target": Expectation__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": Expectation__LocatorSpec; } | { "kind": "selected"; "target": Expectation__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type Expectation__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": Expectation__LocatorQuery; "within"?: (Expectation__LocatorSpec | null); };
export type Expectation__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type Expectation__LocatorSpec = (string | Expectation__LocatorObject);

/** The protocol type HelloParams, generated from the eoka-protocol schema. */
export type HelloParams = { "protocol": HelloParams__ProtocolVersion; };
export type HelloParams__ProtocolVersion = { "major": number; "minor": number; };

/** The protocol type HelloResult, generated from the eoka-protocol schema. */
export type HelloResult = { "capabilities": Array<string>; "coreVersion": string; "limits": HelloResult__TransportLimits; "methods": Array<string>; "protocol": HelloResult__ProtocolVersion; "serverVersion": string; };
export type HelloResult__ProtocolVersion = { "major": number; "minor": number; };
export type HelloResult__TransportLimits = { "maxInFlight": number; "maxMessageBytes": number; };

/** Text event delivery, independent of pointer pacing. A fill or typing that names no mode types like a person ([`InputMode::Human`]) in [`Mode::Stealth`](crate::Mode::Stealth), the default, and at machine speed ([`InputMode::Sequential`]) in [`Mode::Plain`](crate::Mode::Plain). */
export type InputMode = ("sequential" | "bulk" | "human");

/** A query evaluated afresh immediately before an action. */
export type LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });

/** A serializable locator. Frame identifiers and backend nodes are pinned identities. It deserializes from its object form or from the one-line form that [`str::parse`] reads (`css:#id`, `text:Save`, `role:button:Save`, `label:Email`, `placeholder:Search`, `id:login`), and always serializes as the object. `Display` writes the one-line form. */
export type LocatorSpec = (string | LocatorSpec__LocatorObject);
export type LocatorSpec__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": LocatorSpec__LocatorQuery; "within"?: (LocatorSpec | null); };
export type LocatorSpec__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });

/** The protocol type OperationRecord, generated from the eoka-protocol schema. */
export type OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (OperationRecord__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": OperationRecord__ActionOutcome; "preparation_intent": boolean; "receipt"?: (OperationRecord__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": OperationRecord__OperationState; "target_id": string; };
export type OperationRecord__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type OperationRecord__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type OperationRecord__ActionReceipt = { "action": OperationRecord__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (OperationRecord__DialogKind | null); "dispatch": OperationRecord__DispatchState; "download_guid"?: (string | null); "effect"?: (OperationRecord__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": OperationRecord__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (OperationRecord__Evidence | null); };
export type OperationRecord__ActionStatus = ("not_attempted" | "may_have_executed");
export type OperationRecord__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type OperationRecord__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type OperationRecord__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type OperationRecord__ErrorContext = { "action_status"?: (OperationRecord__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (OperationRecord__PageContext | null); "phase"?: (string | null); };
export type OperationRecord__ErrorDetail = { "code": string; "context"?: (OperationRecord__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type OperationRecord__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type OperationRecord__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type OperationRecord__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type OperationRecord__PageContext = { "frames"?: Array<OperationRecord__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** Where an operation is in its life: running, finished, interrupted or expired. */
export type OperationState = ("running" | "finished" | "interrupted" | "expired");

/** What kept a page from answering: an open JavaScript dialog or a navigation that has not committed. */
export type PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });

/** The protocol type ProtocolVersion, generated from the eoka-protocol schema. */
export type ProtocolVersion = { "major": number; "minor": number; };

/** Why a native recording failed, and at which stage. */
export type RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": RecordingFailure__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": RecordingFailure__RecordingFailureStage; };
export type RecordingFailure__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type RecordingFailure__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");

/** The stage at which a native recording failed. */
export type RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");

/** The protocol type RecordingIdParams, generated from the eoka-protocol schema. */
export type RecordingIdParams = { "recordingId": string; };

/** The state of a native recording, as the server reports it. */
export type RecordingRecord = { "artifact"?: (RecordingRecord__Artifact | null); "durationMs"?: (number | null); "failure"?: (RecordingRecord__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": RecordingRecord__RecordingState; };
export type RecordingRecord__Artifact = { "bytes": number; "container"?: (RecordingRecord__ArtifactContainer | null); "mimeType": string; "path": string; };
export type RecordingRecord__ArtifactContainer = "mp4";
export type RecordingRecord__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type RecordingRecord__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": RecordingRecord__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": RecordingRecord__RecordingFailureStage; };
export type RecordingRecord__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type RecordingRecord__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type RecordingStartParams, generated from the eoka-protocol schema. */
export type RecordingStartParams = { "fps"?: (number | null); "maxHeight"?: (number | null); "maxWidth"?: (number | null); "pageId": string; "path": string; "recordingId": string; };

/** Where a native recording is in its life. */
export type RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type Request, generated from the eoka-protocol schema. */
export type Request = { "id": number; "method": string; "params"?: unknown; };

/** The protocol type Response, generated from the eoka-protocol schema. */
export type Response = (({ "id": (number | null); "result": unknown; } & { "error"?: never; }) | ({ "error": Response__ServerError; "id": (number | null); } & { "result"?: never; }));
export type Response__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type Response__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type Response__ActionReceipt = { "action": Response__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (Response__DialogKind | null); "dispatch": Response__DispatchState; "download_guid"?: (string | null); "effect"?: (Response__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": Response__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (Response__Evidence | null); };
export type Response__ActionStatus = ("not_attempted" | "may_have_executed");
export type Response__Artifact = { "bytes": number; "container"?: (Response__ArtifactContainer | null); "mimeType": string; "path": string; };
export type Response__ArtifactContainer = "mp4";
export type Response__CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };
export type Response__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type Response__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type Response__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type Response__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type Response__ErrorContext = { "action_status"?: (Response__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (Response__PageContext | null); "phase"?: (string | null); };
export type Response__ErrorData = { "blocker"?: (Response__PageBlocker | null); "cdp"?: (Response__CdpErrorDetail | null); "detail"?: (Response__ErrorDetail | null); "operation_id"?: (string | null); "partialPath"?: (string | null); "path"?: (string | null); "receipt"?: (Response__ActionReceipt | null); "recording"?: (Response__RecordingRecord | null); "recordingId"?: (string | null); "result"?: unknown; "source"?: (Response__ServerError | null); };
export type Response__ErrorDetail = { "code": string; "context"?: (Response__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type Response__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type Response__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type Response__PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });
export type Response__PageContext = { "frames"?: Array<Response__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type Response__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": Response__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": Response__RecordingFailureStage; };
export type Response__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type Response__RecordingRecord = { "artifact"?: (Response__Artifact | null); "durationMs"?: (number | null); "failure"?: (Response__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": Response__RecordingState; };
export type Response__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");
export type Response__ServerError = { "code": Response__ErrorCode; "data"?: (Response__ErrorData | null); "message": string; };

/** A page region to capture, in CSS pixels. */
export type ScreenshotClip = { "height": number; "width": number; "x": number; "y": number; };

/** A screenshot image format. */
export type ScreenshotFormat = ("png" | "jpeg" | "webp");

/** An error exactly as eoka-server sends it. */
export type ServerError = { "code": ServerError__ErrorCode; "data"?: (ServerError__ErrorData | null); "message": string; };
export type ServerError__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type ServerError__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type ServerError__ActionReceipt = { "action": ServerError__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (ServerError__DialogKind | null); "dispatch": ServerError__DispatchState; "download_guid"?: (string | null); "effect"?: (ServerError__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": ServerError__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (ServerError__Evidence | null); };
export type ServerError__ActionStatus = ("not_attempted" | "may_have_executed");
export type ServerError__Artifact = { "bytes": number; "container"?: (ServerError__ArtifactContainer | null); "mimeType": string; "path": string; };
export type ServerError__ArtifactContainer = "mp4";
export type ServerError__CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };
export type ServerError__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type ServerError__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type ServerError__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type ServerError__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type ServerError__ErrorContext = { "action_status"?: (ServerError__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (ServerError__PageContext | null); "phase"?: (string | null); };
export type ServerError__ErrorData = { "blocker"?: (ServerError__PageBlocker | null); "cdp"?: (ServerError__CdpErrorDetail | null); "detail"?: (ServerError__ErrorDetail | null); "operation_id"?: (string | null); "partialPath"?: (string | null); "path"?: (string | null); "receipt"?: (ServerError__ActionReceipt | null); "recording"?: (ServerError__RecordingRecord | null); "recordingId"?: (string | null); "result"?: unknown; "source"?: (ServerError | null); };
export type ServerError__ErrorDetail = { "code": string; "context"?: (ServerError__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type ServerError__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type ServerError__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ServerError__PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });
export type ServerError__PageContext = { "frames"?: Array<ServerError__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ServerError__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": ServerError__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": ServerError__RecordingFailureStage; };
export type ServerError__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type ServerError__RecordingRecord = { "artifact"?: (ServerError__Artifact | null); "durationMs"?: (number | null); "failure"?: (ServerError__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": ServerError__RecordingState; };
export type ServerError__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type TransportLimits, generated from the eoka-protocol schema. */
export type TransportLimits = { "maxInFlight": number; "maxMessageBytes": number; };

/** The protocol type MethodActionsPerformParams, generated from the eoka-protocol schema. */
export type MethodActionsPerformParams = { "action": MethodActionsPerformParams__Action; "operation_id": string; "options"?: MethodActionsPerformParams__ActionOptions; "pageId": string; };
export type MethodActionsPerformParams__Action = ({ "count"?: MethodActionsPerformParams__ClickCount; "kind": "click"; "pace"?: (MethodActionsPerformParams__Pace | null); "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "hover"; "pace"?: (MethodActionsPerformParams__Pace | null); "target": MethodActionsPerformParams__LocatorSpec; } | { "input_mode"?: (MethodActionsPerformParams__InputMode | null); "kind": "fill"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "input_mode"?: (MethodActionsPerformParams__InputMode | null); "kind": "type"; "target"?: (MethodActionsPerformParams__LocatorSpec | null); "text": string; } | { "by"?: MethodActionsPerformParams__OptionMatch; "kind": "select"; "target": MethodActionsPerformParams__LocatorSpec; "values": Array<string>; } | { "files": Array<string>; "kind": "upload"; "target": MethodActionsPerformParams__LocatorSpec; } | { "key": string; "kind": "press_key"; } | { "kind": "submit"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "focus"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "scroll_into_view"; "target": MethodActionsPerformParams__LocatorSpec; } | { "dx": number; "dy": number; "kind": "drag"; "target": MethodActionsPerformParams__LocatorSpec; } | { "headers"?: Record<string, string>; "kind": "navigate"; "referrer"?: (string | null); "url": string; } | { "delta": number; "kind": "history"; });
export type MethodActionsPerformParams__ActionOptions = { "destination"?: MethodActionsPerformParams__Destination; "expect"?: (MethodActionsPerformParams__Expectation | null); "missing_target_ms"?: number; "timeout_ms"?: number; "wait_for_target"?: boolean; };
export type MethodActionsPerformParams__ClickCount = ("single" | "double");
export type MethodActionsPerformParams__Destination = ("current" | "new_tab" | "current_or_new");
export type MethodActionsPerformParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodActionsPerformParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodActionsPerformParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodActionsPerformParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "selected"; "target": MethodActionsPerformParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodActionsPerformParams__InputMode = ("sequential" | "bulk" | "human");
export type MethodActionsPerformParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodActionsPerformParams__LocatorQuery; "within"?: (MethodActionsPerformParams__LocatorSpec | null); };
export type MethodActionsPerformParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodActionsPerformParams__LocatorSpec = (string | MethodActionsPerformParams__LocatorObject);
export type MethodActionsPerformParams__OptionMatch = ("value" | "label" | "value_or_label");
export type MethodActionsPerformParams__Pace = ("native" | "human");

/** The protocol type MethodActionsPerformResult, generated from the eoka-protocol schema. */
export type MethodActionsPerformResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodActionsPerformResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodActionsPerformResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodActionsPerformResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodActionsPerformResult__OperationState; "target_id": string; };
export type MethodActionsPerformResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodActionsPerformResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodActionsPerformResult__ActionReceipt = { "action": MethodActionsPerformResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodActionsPerformResult__DialogKind | null); "dispatch": MethodActionsPerformResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodActionsPerformResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodActionsPerformResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodActionsPerformResult__Evidence | null); };
export type MethodActionsPerformResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodActionsPerformResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodActionsPerformResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodActionsPerformResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodActionsPerformResult__ErrorContext = { "action_status"?: (MethodActionsPerformResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodActionsPerformResult__PageContext | null); "phase"?: (string | null); };
export type MethodActionsPerformResult__ErrorDetail = { "code": string; "context"?: (MethodActionsPerformResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodActionsPerformResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodActionsPerformResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodActionsPerformResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodActionsPerformResult__PageContext = { "frames"?: Array<MethodActionsPerformResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodAgentObserveParams, generated from the eoka-protocol schema. */
export type MethodAgentObserveParams = { "cursor"?: (string | null); "max_controls"?: number; "name"?: (string | null); "pageId": string; "role"?: (string | null); "timeout_ms"?: number; };

/** The protocol type MethodAgentObserveResult, generated from the eoka-protocol schema. */
export type MethodAgentObserveResult = { "controls": Array<MethodAgentObserveResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (MethodAgentObserveResult__PageContext | null); "tab_id": string; "tabs": Array<MethodAgentObserveResult__AgentTab>; "total_controls": number; "truncated"?: boolean; "warnings"?: Array<string>; };
export type MethodAgentObserveResult__AgentControl = { "checked"?: (boolean | null); "disabled"?: boolean; "editable"?: boolean; "expanded"?: (boolean | null); "focused"?: boolean; "frame"?: (string | null); "invalid"?: boolean; "name": string; "options"?: Array<string>; "readonly"?: boolean; "required"?: boolean; "role": string; "row"?: (string | null); "target": string; "validation_message"?: (string | null); "value"?: (string | null); };
export type MethodAgentObserveResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type MethodAgentObserveResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodAgentObserveResult__PageContext = { "frames"?: Array<MethodAgentObserveResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodAgentStepParams, generated from the eoka-protocol schema. */
export type MethodAgentStepParams = { "action": MethodAgentStepParams__AgentAction; "action_timeout_ms"?: (number | null); "destination"?: MethodAgentStepParams__Destination; "expect"?: (MethodAgentStepParams__Expectation | null); "max_controls"?: number; "mode"?: MethodAgentStepParams__AgentMode; "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: number; };
export type MethodAgentStepParams__AgentAction = ({ "human"?: boolean; "kind": "click"; "target": string; } | { "input_mode"?: (MethodAgentStepParams__InputMode | null); "kind": "fill"; "target": string; "value": string; } | { "input_mode"?: (MethodAgentStepParams__InputMode | null); "kind": "type"; "target": string; "text": string; } | { "kind": "focus"; "target": string; } | { "kind": "select"; "target": string; "value": string; } | { "human"?: boolean; "kind": "hover"; "target": string; } | { "kind": "scroll_into_view"; "target": string; } | { "key": string; "kind": "press_key"; } | { "kind": "navigate"; "url": string; } | { "kind": "back"; } | { "kind": "forward"; });
export type MethodAgentStepParams__AgentMode = ("explore" | "verify");
export type MethodAgentStepParams__Destination = ("current" | "new_tab" | "current_or_new");
export type MethodAgentStepParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodAgentStepParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodAgentStepParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodAgentStepParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodAgentStepParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodAgentStepParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodAgentStepParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodAgentStepParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodAgentStepParams__LocatorSpec; } | { "kind": "selected"; "target": MethodAgentStepParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodAgentStepParams__InputMode = ("sequential" | "bulk" | "human");
export type MethodAgentStepParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodAgentStepParams__LocatorQuery; "within"?: (MethodAgentStepParams__LocatorSpec | null); };
export type MethodAgentStepParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodAgentStepParams__LocatorSpec = (string | MethodAgentStepParams__LocatorObject);

/** The protocol type MethodAgentStepResult, generated from the eoka-protocol schema. */
export type MethodAgentStepResult = { "changes"?: (MethodAgentStepResult__AgentChanges | null); "observation"?: (MethodAgentStepResult__AgentObservation | null); "observation_error"?: (string | null); "operation"?: (MethodAgentStepResult__OperationRecord | null); "operation_error"?: (MethodAgentStepResult__ErrorDetail | null); "operation_id": string; "status": MethodAgentStepResult__OperationStatus; };
export type MethodAgentStepResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodAgentStepResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodAgentStepResult__ActionReceipt = { "action": MethodAgentStepResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodAgentStepResult__DialogKind | null); "dispatch": MethodAgentStepResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodAgentStepResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodAgentStepResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodAgentStepResult__Evidence | null); };
export type MethodAgentStepResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodAgentStepResult__AgentChanges = { "added"?: Array<MethodAgentStepResult__AgentControl>; "changed"?: Array<MethodAgentStepResult__AgentControl>; "headings"?: Array<string>; "messages"?: Array<string>; "removed"?: Array<string>; "tabs"?: (Array<MethodAgentStepResult__AgentTab> | null); "text"?: (string | null); "title"?: (string | null); "total_controls"?: (number | null); "url"?: (string | null); };
export type MethodAgentStepResult__AgentControl = { "checked"?: (boolean | null); "disabled"?: boolean; "editable"?: boolean; "expanded"?: (boolean | null); "focused"?: boolean; "frame"?: (string | null); "invalid"?: boolean; "name": string; "options"?: Array<string>; "readonly"?: boolean; "required"?: boolean; "role": string; "row"?: (string | null); "target": string; "validation_message"?: (string | null); "value"?: (string | null); };
export type MethodAgentStepResult__AgentObservation = { "controls": Array<MethodAgentStepResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (MethodAgentStepResult__PageContext | null); "tab_id": string; "tabs": Array<MethodAgentStepResult__AgentTab>; "total_controls": number; "truncated"?: boolean; "warnings"?: Array<string>; };
export type MethodAgentStepResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type MethodAgentStepResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodAgentStepResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodAgentStepResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodAgentStepResult__ErrorContext = { "action_status"?: (MethodAgentStepResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodAgentStepResult__PageContext | null); "phase"?: (string | null); };
export type MethodAgentStepResult__ErrorDetail = { "code": string; "context"?: (MethodAgentStepResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodAgentStepResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodAgentStepResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodAgentStepResult__OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (MethodAgentStepResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodAgentStepResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodAgentStepResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodAgentStepResult__OperationState; "target_id": string; };
export type MethodAgentStepResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodAgentStepResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodAgentStepResult__PageContext = { "frames"?: Array<MethodAgentStepResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodApiCallParams, generated from the eoka-protocol schema. */
export type MethodApiCallParams = { "args"?: Record<string, unknown>; "endpoint": string; "name": string; "pageId": string; };

/** The protocol type MethodApiCallResult, generated from the eoka-protocol schema. */
export type MethodApiCallResult = { "data": unknown; "next"?: (Record<string, unknown> | null); "refreshed"?: boolean; "status": number; };

/** The protocol type MethodApiCompileParams, generated from the eoka-protocol schema. */
export type MethodApiCompileParams = { "name": string; "pageId": string; };

/** The protocol type MethodApiCompileResult, generated from the eoka-protocol schema. */
export type MethodApiCompileResult = { "kept": string; "spec": MethodApiCompileResult__ApiSpec; "warnings": Array<string>; };
export type MethodApiCompileResult__ApiBody = ("json" | "form");
export type MethodApiCompileResult__ApiEndpoint = { "body"?: (MethodApiCompileResult__ApiBody | null); "headers"?: Record<string, string>; "method": string; "pagination"?: (MethodApiCompileResult__ApiPagination | null); "params"?: Record<string, MethodApiCompileResult__ApiParam>; "path": string; "returns"?: unknown; "tokens"?: Array<MethodApiCompileResult__ApiToken>; };
export type MethodApiCompileResult__ApiLocation = ("path" | "query" | "body" | "header");
export type MethodApiCompileResult__ApiPageKind = ("page" | "offset" | "cursor");
export type MethodApiCompileResult__ApiPagination = { "kind": MethodApiCompileResult__ApiPageKind; "next"?: (string | null); "param": string; };
export type MethodApiCompileResult__ApiParam = { "default"?: unknown; "example"?: unknown; "in": MethodApiCompileResult__ApiLocation; "required"?: boolean; "type": MethodApiCompileResult__ApiType; };
export type MethodApiCompileResult__ApiSpec = { "endpoints": Record<string, MethodApiCompileResult__ApiEndpoint>; "name": string; "page": string; "site": string; };
export type MethodApiCompileResult__ApiToken = { "from": MethodApiCompileResult__ApiTokenSource; "in": MethodApiCompileResult__ApiLocation; "name": string; "prefix"?: string; };
export type MethodApiCompileResult__ApiTokenSource = ({ "kind": "cookie"; "name": string; } | { "kind": "meta"; "name": string; } | { "kind": "input"; "name": string; } | { "kind": "storage"; "name": string; });
export type MethodApiCompileResult__ApiType = ("string" | "integer" | "number" | "boolean" | "object" | "array");

/** The protocol type MethodApiExportParams, generated from the eoka-protocol schema. */
export type MethodApiExportParams = { "format"?: MethodApiExportParams__ApiExportFormat; "name": string; "pageId": string; };
export type MethodApiExportParams__ApiExportFormat = ("openapi" | "typescript");

/** The protocol type MethodApiExportResult, generated from the eoka-protocol schema. */
export type MethodApiExportResult = { "text": string; };

/** The protocol type MethodApiListParams, generated from the eoka-protocol schema. */
export type MethodApiListParams = { "pageId": string; "url"?: (string | null); };

/** The protocol type MethodApiListResult, generated from the eoka-protocol schema. */
export type MethodApiListResult = { "apis": Array<MethodApiListResult__ApiSpec>; };
export type MethodApiListResult__ApiBody = ("json" | "form");
export type MethodApiListResult__ApiEndpoint = { "body"?: (MethodApiListResult__ApiBody | null); "headers"?: Record<string, string>; "method": string; "pagination"?: (MethodApiListResult__ApiPagination | null); "params"?: Record<string, MethodApiListResult__ApiParam>; "path": string; "returns"?: unknown; "tokens"?: Array<MethodApiListResult__ApiToken>; };
export type MethodApiListResult__ApiLocation = ("path" | "query" | "body" | "header");
export type MethodApiListResult__ApiPageKind = ("page" | "offset" | "cursor");
export type MethodApiListResult__ApiPagination = { "kind": MethodApiListResult__ApiPageKind; "next"?: (string | null); "param": string; };
export type MethodApiListResult__ApiParam = { "default"?: unknown; "example"?: unknown; "in": MethodApiListResult__ApiLocation; "required"?: boolean; "type": MethodApiListResult__ApiType; };
export type MethodApiListResult__ApiSpec = { "endpoints": Record<string, MethodApiListResult__ApiEndpoint>; "name": string; "page": string; "site": string; };
export type MethodApiListResult__ApiToken = { "from": MethodApiListResult__ApiTokenSource; "in": MethodApiListResult__ApiLocation; "name": string; "prefix"?: string; };
export type MethodApiListResult__ApiTokenSource = ({ "kind": "cookie"; "name": string; } | { "kind": "meta"; "name": string; } | { "kind": "input"; "name": string; } | { "kind": "storage"; "name": string; });
export type MethodApiListResult__ApiType = ("string" | "integer" | "number" | "boolean" | "object" | "array");

/** The protocol type MethodBackParams, generated from the eoka-protocol schema. */
export type MethodBackParams = { "expect"?: (MethodBackParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); };
export type MethodBackParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodBackParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodBackParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodBackParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodBackParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodBackParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodBackParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodBackParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodBackParams__LocatorSpec; } | { "kind": "selected"; "target": MethodBackParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodBackParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodBackParams__LocatorQuery; "within"?: (MethodBackParams__LocatorSpec | null); };
export type MethodBackParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodBackParams__LocatorSpec = (string | MethodBackParams__LocatorObject);

/** The protocol type MethodBackResult, generated from the eoka-protocol schema. */
export type MethodBackResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodBackResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodBackResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodBackResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodBackResult__OperationState; "status": MethodBackResult__OperationStatus; "target_id": string; };
export type MethodBackResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodBackResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodBackResult__ActionReceipt = { "action": MethodBackResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodBackResult__DialogKind | null); "dispatch": MethodBackResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodBackResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodBackResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodBackResult__Evidence | null); };
export type MethodBackResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodBackResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodBackResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodBackResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodBackResult__ErrorContext = { "action_status"?: (MethodBackResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodBackResult__PageContext | null); "phase"?: (string | null); };
export type MethodBackResult__ErrorDetail = { "code": string; "context"?: (MethodBackResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodBackResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodBackResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodBackResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodBackResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodBackResult__PageContext = { "frames"?: Array<MethodBackResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodBrowserCloseParams, generated from the eoka-protocol schema. */
export type MethodBrowserCloseParams = Record<string, never>;

/** The protocol type MethodBrowserCloseResult, generated from the eoka-protocol schema. */
export type MethodBrowserCloseResult = Record<string, never>;

/** The protocol type MethodBrowserCloseTabParams, generated from the eoka-protocol schema. */
export type MethodBrowserCloseTabParams = { "pageId": string; };

/** The protocol type MethodBrowserCloseTabResult, generated from the eoka-protocol schema. */
export type MethodBrowserCloseTabResult = { "cleanupError"?: (string | null); };

/** The protocol type MethodBrowserConnectParams, generated from the eoka-protocol schema. */
export type MethodBrowserConnectParams = { "autoSolveCloudflare"?: (MethodBrowserConnectParams__CloudflareAutoSolve | null); "wsEndpoint": string; };
export type MethodBrowserConnectParams__CloudflareAutoSolve = { "intervalMs"?: number; "timeoutMs"?: number; };

/** The protocol type MethodBrowserConnectResult, generated from the eoka-protocol schema. */
export type MethodBrowserConnectResult = { "browserVersion": string; "ownership": MethodBrowserConnectResult__BrowserOwnership; };
export type MethodBrowserConnectResult__BrowserOwnership = ("owned" | "borrowed");

/** The protocol type MethodBrowserLaunchParams, generated from the eoka-protocol schema. */
export type MethodBrowserLaunchParams = { "aggressiveCdpEvasion"?: boolean; "autoSolveCloudflare"?: (MethodBrowserLaunchParams__CloudflareAutoSolve | null); "deviceScaleFactor"?: (number | null); "executablePath"?: (string | null); "extraArgs"?: Array<string>; "geoAlign"?: boolean; "headless"?: boolean; "proxy"?: (MethodBrowserLaunchParams__ProxyParams | null); "runtimeDir"?: (string | null); "sandbox"?: boolean; "timezone"?: (string | null); "userAgent"?: (string | null); "userDataDir"?: (string | null); "viewportHeight"?: (number | null); "viewportWidth"?: (number | null); };
export type MethodBrowserLaunchParams__CloudflareAutoSolve = { "intervalMs"?: number; "timeoutMs"?: number; };
export type MethodBrowserLaunchParams__ProxyParams = { "password"?: (string | null); "server": string; "username"?: (string | null); };

/** The protocol type MethodBrowserLaunchResult, generated from the eoka-protocol schema. */
export type MethodBrowserLaunchResult = { "browserVersion": string; "ownership": MethodBrowserLaunchResult__BrowserOwnership; };
export type MethodBrowserLaunchResult__BrowserOwnership = ("owned" | "borrowed");

/** The protocol type MethodBrowserNewPageParams, generated from the eoka-protocol schema. */
export type MethodBrowserNewPageParams = { "url"?: (string | null); };

/** The protocol type MethodBrowserNewPageResult, generated from the eoka-protocol schema. */
export type MethodBrowserNewPageResult = { "pageId": string; };

/** The protocol type MethodBrowserTabsParams, generated from the eoka-protocol schema. */
export type MethodBrowserTabsParams = Record<string, never>;

/** The protocol type MethodBrowserTabsResult, generated from the eoka-protocol schema. */
export type MethodBrowserTabsResult = { "tabs": Array<MethodBrowserTabsResult__Tab>; };
export type MethodBrowserTabsResult__Tab = { "id": string; "title": string; "unresponsive"?: boolean; "url": string; };

/** The protocol type MethodCaptchaDatadomeParams, generated from the eoka-protocol schema. */
export type MethodCaptchaDatadomeParams = { "max_attempts"?: number; "pageId": string; "timeout_ms"?: number; };

/** The protocol type MethodCaptchaDatadomeResult, generated from the eoka-protocol schema. */
export type MethodCaptchaDatadomeResult = { "elapsed_ms": number; "outcome": MethodCaptchaDatadomeResult__DataDomeOutcome; "tab_id": string; };
export type MethodCaptchaDatadomeResult__DataDomeOutcome = ("challenge_cleared" | "not_present" | "blocked" | "ip_banned" | "failed");

/** The protocol type MethodCaptchaDetectParams, generated from the eoka-protocol schema. */
export type MethodCaptchaDetectParams = { "pageId": string; };

/** The protocol type MethodCaptchaDetectResult, generated from the eoka-protocol schema. */
export type MethodCaptchaDetectResult = { "detected": boolean; "sitekey"?: (string | null); "type"?: (string | null); };

/** The protocol type MethodCaptchaInjectParams, generated from the eoka-protocol schema. */
export type MethodCaptchaInjectParams = { "callback"?: (string | null); "captcha_type"?: string; "click_after"?: (string | null); "pageId": string; "token": string; };

/** The protocol type MethodCaptchaInjectResult, generated from the eoka-protocol schema. */
export type MethodCaptchaInjectResult = { "callbacks": Array<string>; "click_after"?: (MethodCaptchaInjectResult__ClickAfter | null); "created": Array<string>; "errors": Array<string>; "kind": string; "next_action"?: (string | null); "solverUserAgent"?: (string | null); "updated_count": number; };
export type MethodCaptchaInjectResult__ClickAfter = { "clicked": string; "target": string; };

/** The protocol type MethodCaptchaTurnstileParams, generated from the eoka-protocol schema. */
export type MethodCaptchaTurnstileParams = { "pageId": string; "timeout_ms"?: number; };

/** The protocol type MethodCaptchaTurnstileResult, generated from the eoka-protocol schema. */
export type MethodCaptchaTurnstileResult = { "clicks": number; "elapsed_ms": number; "tab_id": string; };

/** The protocol type MethodClearCookiesParams, generated from the eoka-protocol schema. */
export type MethodClearCookiesParams = { "pageId": string; };

/** The protocol type MethodClearCookiesResult, generated from the eoka-protocol schema. */
export type MethodClearCookiesResult = string;

/** The protocol type MethodClickParams, generated from the eoka-protocol schema. */
export type MethodClickParams = { "expect"?: (MethodClickParams__Expectation | null); "human"?: boolean; "intercept_nav"?: (MethodClickParams__NavIntercept | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodClickParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodClickParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodClickParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodClickParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodClickParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodClickParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodClickParams__LocatorSpec; } | { "kind": "selected"; "target": MethodClickParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodClickParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodClickParams__LocatorQuery; "within"?: (MethodClickParams__LocatorSpec | null); };
export type MethodClickParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodClickParams__LocatorSpec = (string | MethodClickParams__LocatorObject);
export type MethodClickParams__NavIntercept = ("block" | "allow");

/** The protocol type MethodClickResult, generated from the eoka-protocol schema. */
export type MethodClickResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodClickResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodClickResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodClickResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodClickResult__OperationState; "status": MethodClickResult__OperationStatus; "target_id": string; };
export type MethodClickResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodClickResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodClickResult__ActionReceipt = { "action": MethodClickResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodClickResult__DialogKind | null); "dispatch": MethodClickResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodClickResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodClickResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodClickResult__Evidence | null); };
export type MethodClickResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodClickResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodClickResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodClickResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodClickResult__ErrorContext = { "action_status"?: (MethodClickResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodClickResult__PageContext | null); "phase"?: (string | null); };
export type MethodClickResult__ErrorDetail = { "code": string; "context"?: (MethodClickResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodClickResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodClickResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodClickResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodClickResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodClickResult__PageContext = { "frames"?: Array<MethodClickResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodClickShadowParams, generated from the eoka-protocol schema. */
export type MethodClickShadowParams = { "frame_id"?: (string | null); "pageId": string; "selector": string; "timeout_ms"?: number; };

/** The protocol type MethodClickShadowResult, generated from the eoka-protocol schema. */
export type MethodClickShadowResult = { "frame_id": string; "selector": string; "x": number; "y": number; };

/** The protocol type MethodCloneFromParams, generated from the eoka-protocol schema. */
export type MethodCloneFromParams = { "pageId": string; "source": string; "to"?: (string | null); };

/** The protocol type MethodCloneFromResult, generated from the eoka-protocol schema. */
export type MethodCloneFromResult = string;

/** The protocol type MethodConsoleParams, generated from the eoka-protocol schema. */
export type MethodConsoleParams = { "clear"?: boolean; "level"?: (string | null); "pageId": string; };

/** The protocol type MethodConsoleResult, generated from the eoka-protocol schema. */
export type MethodConsoleResult = Array<MethodConsoleResult__ConsoleEntry>;
export type MethodConsoleResult__ConsoleEntry = { "level": MethodConsoleResult__ConsoleLevel; "text": string; "ts": number; };
export type MethodConsoleResult__ConsoleLevel = ("log" | "warn" | "error" | "info" | "debug");

/** The protocol type MethodContentParams, generated from the eoka-protocol schema. */
export type MethodContentParams = { "pageId": string; };

/** The protocol type MethodContentResult, generated from the eoka-protocol schema. */
export type MethodContentResult = string;

/** The protocol type MethodCookiesParams, generated from the eoka-protocol schema. */
export type MethodCookiesParams = { "pageId": string; };

/** The protocol type MethodCookiesResult, generated from the eoka-protocol schema. */
export type MethodCookiesResult = Array<MethodCookiesResult__Cookie>;
export type MethodCookiesResult__Cookie = { "domain": string; "expires"?: (number | null); "httpOnly": boolean; "name": string; "partitionKey"?: (MethodCookiesResult__CookiePartition | null); "path": string; "sameSite"?: (string | null); "secure": boolean; "value": string; };
export type MethodCookiesResult__CookiePartition = { "hasCrossSiteAncestor"?: boolean; "topLevelSite": string; };

/** The protocol type MethodDeleteCookieParams, generated from the eoka-protocol schema. */
export type MethodDeleteCookieParams = { "domain"?: (string | null); "name": string; "pageId": string; };

/** The protocol type MethodDeleteCookieResult, generated from the eoka-protocol schema. */
export type MethodDeleteCookieResult = string;

/** The protocol type MethodDialogAcceptParams, generated from the eoka-protocol schema. */
export type MethodDialogAcceptParams = { "pageId": string; "prompt_text"?: (string | null); };

/** The protocol type MethodDialogAcceptResult, generated from the eoka-protocol schema. */
export type MethodDialogAcceptResult = string;

/** The protocol type MethodDialogDismissParams, generated from the eoka-protocol schema. */
export type MethodDialogDismissParams = { "pageId": string; };

/** The protocol type MethodDialogDismissResult, generated from the eoka-protocol schema. */
export type MethodDialogDismissResult = string;

/** The protocol type MethodDoubleClickParams, generated from the eoka-protocol schema. */
export type MethodDoubleClickParams = { "expect"?: (MethodDoubleClickParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodDoubleClickParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodDoubleClickParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodDoubleClickParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodDoubleClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodDoubleClickParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodDoubleClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodDoubleClickParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodDoubleClickParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodDoubleClickParams__LocatorSpec; } | { "kind": "selected"; "target": MethodDoubleClickParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodDoubleClickParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodDoubleClickParams__LocatorQuery; "within"?: (MethodDoubleClickParams__LocatorSpec | null); };
export type MethodDoubleClickParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodDoubleClickParams__LocatorSpec = (string | MethodDoubleClickParams__LocatorObject);

/** The protocol type MethodDoubleClickResult, generated from the eoka-protocol schema. */
export type MethodDoubleClickResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodDoubleClickResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodDoubleClickResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodDoubleClickResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodDoubleClickResult__OperationState; "status": MethodDoubleClickResult__OperationStatus; "target_id": string; };
export type MethodDoubleClickResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodDoubleClickResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodDoubleClickResult__ActionReceipt = { "action": MethodDoubleClickResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodDoubleClickResult__DialogKind | null); "dispatch": MethodDoubleClickResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodDoubleClickResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodDoubleClickResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodDoubleClickResult__Evidence | null); };
export type MethodDoubleClickResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDoubleClickResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodDoubleClickResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodDoubleClickResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodDoubleClickResult__ErrorContext = { "action_status"?: (MethodDoubleClickResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDoubleClickResult__PageContext | null); "phase"?: (string | null); };
export type MethodDoubleClickResult__ErrorDetail = { "code": string; "context"?: (MethodDoubleClickResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDoubleClickResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodDoubleClickResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDoubleClickResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodDoubleClickResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodDoubleClickResult__PageContext = { "frames"?: Array<MethodDoubleClickResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodDownloadCancelParams, generated from the eoka-protocol schema. */
export type MethodDownloadCancelParams = { "id": string; "pageId": string; };

/** The protocol type MethodDownloadCancelResult, generated from the eoka-protocol schema. */
export type MethodDownloadCancelResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadCancelResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadCancelResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadCancelResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadCancelResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadCancelResult__ErrorContext = { "action_status"?: (MethodDownloadCancelResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadCancelResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadCancelResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadCancelResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadCancelResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadCancelResult__PageContext = { "frames"?: Array<MethodDownloadCancelResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodDownloadGetParams, generated from the eoka-protocol schema. */
export type MethodDownloadGetParams = { "id": string; "pageId": string; };

/** The protocol type MethodDownloadGetResult, generated from the eoka-protocol schema. */
export type MethodDownloadGetResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadGetResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadGetResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadGetResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadGetResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadGetResult__ErrorContext = { "action_status"?: (MethodDownloadGetResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadGetResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadGetResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadGetResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadGetResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadGetResult__PageContext = { "frames"?: Array<MethodDownloadGetResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodDownloadListParams, generated from the eoka-protocol schema. */
export type MethodDownloadListParams = { "pageId": string; };

/** The protocol type MethodDownloadListResult, generated from the eoka-protocol schema. */
export type MethodDownloadListResult = Array<MethodDownloadListResult__DownloadRecord>;
export type MethodDownloadListResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadListResult__DownloadRecord = { "created_at_ms": number; "error"?: (MethodDownloadListResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadListResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadListResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadListResult__ErrorContext = { "action_status"?: (MethodDownloadListResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadListResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadListResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadListResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadListResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadListResult__PageContext = { "frames"?: Array<MethodDownloadListResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodDownloadStartParams, generated from the eoka-protocol schema. */
export type MethodDownloadStartParams = { "click"?: (string | null); "expect_bytes"?: (number | null); "operation_id"?: (string | null); "output": string; "pageId": string; "start_timeout_ms"?: number; "url"?: (string | null); };

/** The protocol type MethodDownloadStartResult, generated from the eoka-protocol schema. */
export type MethodDownloadStartResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadStartResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadStartResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadStartResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadStartResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadStartResult__ErrorContext = { "action_status"?: (MethodDownloadStartResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadStartResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadStartResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadStartResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadStartResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadStartResult__PageContext = { "frames"?: Array<MethodDownloadStartResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodDownloadWaitParams, generated from the eoka-protocol schema. */
export type MethodDownloadWaitParams = { "id": string; "pageId": string; "timeout_ms"?: number; };

/** The protocol type MethodDownloadWaitResult, generated from the eoka-protocol schema. */
export type MethodDownloadWaitResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadWaitResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadWaitResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadWaitResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadWaitResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadWaitResult__ErrorContext = { "action_status"?: (MethodDownloadWaitResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadWaitResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadWaitResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadWaitResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadWaitResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadWaitResult__PageContext = { "frames"?: Array<MethodDownloadWaitResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodDumpStorageParams, generated from the eoka-protocol schema. */
export type MethodDumpStorageParams = { "pageId": string; };

/** The protocol type MethodDumpStorageResult, generated from the eoka-protocol schema. */
export type MethodDumpStorageResult = { "localStorage": Record<string, string>; "sessionStorage": Record<string, string>; };

/** The protocol type MethodEmulateParams, generated from the eoka-protocol schema. */
export type MethodEmulateParams = { "desktop"?: boolean; "dpr"?: number; "height"?: number; "pageId": string; "reset"?: boolean; "width"?: number; };

/** The protocol type MethodEmulateResult, generated from the eoka-protocol schema. */
export type MethodEmulateResult = (MethodEmulateResult__Viewport | string);
export type MethodEmulateResult__Viewport = { "dpr": number; "height": number; "mobile": boolean; "width": number; };

/** The protocol type MethodErrorsParams, generated from the eoka-protocol schema. */
export type MethodErrorsParams = { "clear"?: boolean; "pageId": string; };

/** The protocol type MethodErrorsResult, generated from the eoka-protocol schema. */
export type MethodErrorsResult = Array<MethodErrorsResult__PageError>;
export type MethodErrorsResult__PageError = { "col": number; "line": number; "message": string; "source": string; "stack": string; "ts": number; };

/** The protocol type MethodEvalParams, generated from the eoka-protocol schema. */
export type MethodEvalParams = { "arguments"?: Array<unknown>; "code"?: (string | null); "file"?: (string | null); "function"?: boolean; "json"?: boolean; "max_size"?: (number | null); "no_await"?: boolean; "pageId": string; "raw"?: boolean; };

/** The protocol type MethodEvalResult, generated from the eoka-protocol schema. */
export type MethodEvalResult = unknown;

/** The protocol type MethodExecParams, generated from the eoka-protocol schema. */
export type MethodExecParams = { "arguments"?: Array<unknown>; "code"?: (string | null); "file"?: (string | null); "function"?: boolean; "json"?: boolean; "max_size"?: (number | null); "no_await"?: boolean; "pageId": string; "raw"?: boolean; };

/** The protocol type MethodExecResult, generated from the eoka-protocol schema. */
export type MethodExecResult = string;

/** The protocol type MethodExistsParams, generated from the eoka-protocol schema. */
export type MethodExistsParams = { "pageId": string; "selector": string; };

/** The protocol type MethodExistsResult, generated from the eoka-protocol schema. */
export type MethodExistsResult = { "exists": boolean; };

/** The protocol type MethodExtractParams, generated from the eoka-protocol schema. */
export type MethodExtractParams = { "full"?: boolean; "images"?: boolean; "max_groups"?: number; "max_rows"?: number; "pageId": string; "schema"?: unknown; "selector"?: (string | null); };

/** The protocol type MethodExtractResult, generated from the eoka-protocol schema. */
export type MethodExtractResult = { "data"?: unknown; "fields"?: Record<string, string>; "groups"?: Array<MethodExtractResult__ExtractedGroup>; "missing"?: Array<string>; "structured"?: Array<unknown>; "truncated": boolean; "url": string; };
export type MethodExtractResult__ExtractedGroup = { "columns": Array<string>; "count": number; "frame"?: (string | null); "kind": string; "name"?: string; "rows": Array<Array<string>>; "selector": string; };

/** The protocol type MethodFakeCameraParams, generated from the eoka-protocol schema. */
export type MethodFakeCameraParams = { "file": string; "loop_video"?: boolean; "pageId": string; };

/** The protocol type MethodFakeCameraResult, generated from the eoka-protocol schema. */
export type MethodFakeCameraResult = string;

/** The protocol type MethodFetchParams, generated from the eoka-protocol schema. */
export type MethodFetchParams = { "body"?: (string | null); "body_only"?: boolean; "from"?: (string | null); "headers"?: unknown; "max_body"?: (number | null); "method"?: (string | null); "pageId": string; "redirect"?: (string | null); "url": string; };

/** The protocol type MethodFetchResult, generated from the eoka-protocol schema. */
export type MethodFetchResult = (string | MethodFetchResult__FetchedResponse);
export type MethodFetchResult__ChallengeVendor = ("cloudflare" | "datadome" | "akamai");
export type MethodFetchResult__Clearance = { "elapsedMs": number; "expires"?: (number | null); "vendor": MethodFetchResult__ChallengeVendor; };
export type MethodFetchResult__FetchedResponse = { "body": string; "bodyOmitted"?: (string | null); "bytesRead": number; "clearance"?: (MethodFetchResult__Clearance | null); "headers": Record<string, string>; "redirected": boolean; "status": number; "statusText": string; "truncated": boolean; "type": string; "url": string; };

/** The protocol type MethodFillParams, generated from the eoka-protocol schema. */
export type MethodFillParams = { "expect"?: (MethodFillParams__Expectation | null); "input_mode"?: (MethodFillParams__InputMode | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); "value": string; };
export type MethodFillParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodFillParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodFillParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodFillParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodFillParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodFillParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodFillParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodFillParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodFillParams__LocatorSpec; } | { "kind": "selected"; "target": MethodFillParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodFillParams__InputMode = ("sequential" | "bulk" | "human");
export type MethodFillParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodFillParams__LocatorQuery; "within"?: (MethodFillParams__LocatorSpec | null); };
export type MethodFillParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodFillParams__LocatorSpec = (string | MethodFillParams__LocatorObject);

/** The protocol type MethodFillResult, generated from the eoka-protocol schema. */
export type MethodFillResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodFillResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodFillResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodFillResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodFillResult__OperationState; "status": MethodFillResult__OperationStatus; "target_id": string; };
export type MethodFillResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodFillResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodFillResult__ActionReceipt = { "action": MethodFillResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodFillResult__DialogKind | null); "dispatch": MethodFillResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodFillResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodFillResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodFillResult__Evidence | null); };
export type MethodFillResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodFillResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodFillResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodFillResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodFillResult__ErrorContext = { "action_status"?: (MethodFillResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodFillResult__PageContext | null); "phase"?: (string | null); };
export type MethodFillResult__ErrorDetail = { "code": string; "context"?: (MethodFillResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodFillResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodFillResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodFillResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodFillResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodFillResult__PageContext = { "frames"?: Array<MethodFillResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodFindParams, generated from the eoka-protocol schema. */
export type MethodFindParams = { "pageId": string; "text": string; };

/** The protocol type MethodFindResult, generated from the eoka-protocol schema. */
export type MethodFindResult = string;

/** The protocol type MethodForwardParams, generated from the eoka-protocol schema. */
export type MethodForwardParams = { "expect"?: (MethodForwardParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); };
export type MethodForwardParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodForwardParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodForwardParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodForwardParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodForwardParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodForwardParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodForwardParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodForwardParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodForwardParams__LocatorSpec; } | { "kind": "selected"; "target": MethodForwardParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodForwardParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodForwardParams__LocatorQuery; "within"?: (MethodForwardParams__LocatorSpec | null); };
export type MethodForwardParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodForwardParams__LocatorSpec = (string | MethodForwardParams__LocatorObject);

/** The protocol type MethodForwardResult, generated from the eoka-protocol schema. */
export type MethodForwardResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodForwardResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodForwardResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodForwardResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodForwardResult__OperationState; "status": MethodForwardResult__OperationStatus; "target_id": string; };
export type MethodForwardResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodForwardResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodForwardResult__ActionReceipt = { "action": MethodForwardResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodForwardResult__DialogKind | null); "dispatch": MethodForwardResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodForwardResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodForwardResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodForwardResult__Evidence | null); };
export type MethodForwardResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodForwardResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodForwardResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodForwardResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodForwardResult__ErrorContext = { "action_status"?: (MethodForwardResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodForwardResult__PageContext | null); "phase"?: (string | null); };
export type MethodForwardResult__ErrorDetail = { "code": string; "context"?: (MethodForwardResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodForwardResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodForwardResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodForwardResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodForwardResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodForwardResult__PageContext = { "frames"?: Array<MethodForwardResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodFrameEvalParams, generated from the eoka-protocol schema. */
export type MethodFrameEvalParams = { "code"?: (string | null); "file"?: (string | null); "frame": string; "pageId": string; };

/** The protocol type MethodFrameEvalResult, generated from the eoka-protocol schema. */
export type MethodFrameEvalResult = string;

/** The protocol type MethodFramesParams, generated from the eoka-protocol schema. */
export type MethodFramesParams = { "pageId": string; };

/** The protocol type MethodFramesResult, generated from the eoka-protocol schema. */
export type MethodFramesResult = Array<MethodFramesResult__FrameSummary>;
export type MethodFramesResult__FrameSummary = { "id": string; "name"?: (string | null); "url": string; };

/** The protocol type MethodGetAttributeParams, generated from the eoka-protocol schema. */
export type MethodGetAttributeParams = { "name": string; "pageId": string; "selector": string; };

/** The protocol type MethodGetAttributeResult, generated from the eoka-protocol schema. */
export type MethodGetAttributeResult = { "value"?: (string | null); };

/** The protocol type MethodGetTextParams, generated from the eoka-protocol schema. */
export type MethodGetTextParams = { "pageId": string; "selector": string; };

/** The protocol type MethodGetTextResult, generated from the eoka-protocol schema. */
export type MethodGetTextResult = string;

/** The protocol type MethodHeadersParams, generated from the eoka-protocol schema. */
export type MethodHeadersParams = { "headers_json": string; "pageId": string; };

/** The protocol type MethodHeadersResult, generated from the eoka-protocol schema. */
export type MethodHeadersResult = string;

/** The protocol type MethodHoverParams, generated from the eoka-protocol schema. */
export type MethodHoverParams = { "expect"?: (MethodHoverParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodHoverParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodHoverParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodHoverParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodHoverParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodHoverParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodHoverParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodHoverParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodHoverParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodHoverParams__LocatorSpec; } | { "kind": "selected"; "target": MethodHoverParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodHoverParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodHoverParams__LocatorQuery; "within"?: (MethodHoverParams__LocatorSpec | null); };
export type MethodHoverParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodHoverParams__LocatorSpec = (string | MethodHoverParams__LocatorObject);

/** The protocol type MethodHoverResult, generated from the eoka-protocol schema. */
export type MethodHoverResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodHoverResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodHoverResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodHoverResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodHoverResult__OperationState; "status": MethodHoverResult__OperationStatus; "target_id": string; };
export type MethodHoverResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodHoverResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodHoverResult__ActionReceipt = { "action": MethodHoverResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodHoverResult__DialogKind | null); "dispatch": MethodHoverResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodHoverResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodHoverResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodHoverResult__Evidence | null); };
export type MethodHoverResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodHoverResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodHoverResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodHoverResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodHoverResult__ErrorContext = { "action_status"?: (MethodHoverResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodHoverResult__PageContext | null); "phase"?: (string | null); };
export type MethodHoverResult__ErrorDetail = { "code": string; "context"?: (MethodHoverResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodHoverResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodHoverResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodHoverResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodHoverResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodHoverResult__PageContext = { "frames"?: Array<MethodHoverResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodInfoParams, generated from the eoka-protocol schema. */
export type MethodInfoParams = { "pageId": string; };

/** The protocol type MethodInfoResult, generated from the eoka-protocol schema. */
export type MethodInfoResult = { "title": string; "url": string; };

/** The protocol type MethodInterceptAddParams, generated from the eoka-protocol schema. */
export type MethodInterceptAddParams = { "capture"?: (string | null); "pageId": string; "respond"?: (string | null); "status"?: number; "url_pattern": string; };

/** The protocol type MethodInterceptAddResult, generated from the eoka-protocol schema. */
export type MethodInterceptAddResult = string;

/** The protocol type MethodInterceptListParams, generated from the eoka-protocol schema. */
export type MethodInterceptListParams = { "pageId": string; };

/** The protocol type MethodInterceptListResult, generated from the eoka-protocol schema. */
export type MethodInterceptListResult = Array<MethodInterceptListResult__InterceptRuleSummary>;
export type MethodInterceptListResult__InterceptRuleSummary = { "capture"?: (string | null); "id": number; "pattern": string; "respond"?: (string | null); "status": number; };

/** The protocol type MethodInterceptLogParams, generated from the eoka-protocol schema. */
export type MethodInterceptLogParams = { "clear"?: boolean; "pageId": string; };

/** The protocol type MethodInterceptLogResult, generated from the eoka-protocol schema. */
export type MethodInterceptLogResult = Array<MethodInterceptLogResult__InterceptLogRecord>;
export type MethodInterceptLogResult__InterceptLogRecord = { "action": string; "has_body": boolean; "method": string; "network_entry_id"?: (number | null); "network_id"?: (string | null); "rule_id": number; "session_id"?: (string | null); "url": string; };

/** The protocol type MethodInterceptRemoveParams, generated from the eoka-protocol schema. */
export type MethodInterceptRemoveParams = { "id": string; "pageId": string; };

/** The protocol type MethodInterceptRemoveResult, generated from the eoka-protocol schema. */
export type MethodInterceptRemoveResult = string;

/** The protocol type MethodJsAllowParams, generated from the eoka-protocol schema. */
export type MethodJsAllowParams = { "domain": string; "pageId": string; };

/** The protocol type MethodJsAllowResult, generated from the eoka-protocol schema. */
export type MethodJsAllowResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsAllowResult__ScriptMode; };
export type MethodJsAllowResult__ScriptMode = ("allow-all" | "block-all");

/** The protocol type MethodJsBlockParams, generated from the eoka-protocol schema. */
export type MethodJsBlockParams = { "domain": string; "pageId": string; };

/** The protocol type MethodJsBlockResult, generated from the eoka-protocol schema. */
export type MethodJsBlockResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsBlockResult__ScriptMode; };
export type MethodJsBlockResult__ScriptMode = ("allow-all" | "block-all");

/** The protocol type MethodJsListParams, generated from the eoka-protocol schema. */
export type MethodJsListParams = { "pageId": string; };

/** The protocol type MethodJsListResult, generated from the eoka-protocol schema. */
export type MethodJsListResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsListResult__ScriptMode; };
export type MethodJsListResult__ScriptMode = ("allow-all" | "block-all");

/** The protocol type MethodJsModeParams, generated from the eoka-protocol schema. */
export type MethodJsModeParams = { "mode": string; "pageId": string; };

/** The protocol type MethodJsModeResult, generated from the eoka-protocol schema. */
export type MethodJsModeResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsModeResult__ScriptMode; };
export type MethodJsModeResult__ScriptMode = ("allow-all" | "block-all");

/** The protocol type MethodJsRemoveParams, generated from the eoka-protocol schema. */
export type MethodJsRemoveParams = { "domain": string; "pageId": string; };

/** The protocol type MethodJsRemoveResult, generated from the eoka-protocol schema. */
export type MethodJsRemoveResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsRemoveResult__ScriptMode; };
export type MethodJsRemoveResult__ScriptMode = ("allow-all" | "block-all");

/** The protocol type MethodKeyParams, generated from the eoka-protocol schema. */
export type MethodKeyParams = { "expect"?: (MethodKeyParams__Expectation | null); "key": string; "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); };
export type MethodKeyParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodKeyParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodKeyParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodKeyParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodKeyParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodKeyParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodKeyParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodKeyParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodKeyParams__LocatorSpec; } | { "kind": "selected"; "target": MethodKeyParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodKeyParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodKeyParams__LocatorQuery; "within"?: (MethodKeyParams__LocatorSpec | null); };
export type MethodKeyParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodKeyParams__LocatorSpec = (string | MethodKeyParams__LocatorObject);

/** The protocol type MethodKeyResult, generated from the eoka-protocol schema. */
export type MethodKeyResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodKeyResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodKeyResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodKeyResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodKeyResult__OperationState; "status": MethodKeyResult__OperationStatus; "target_id": string; };
export type MethodKeyResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodKeyResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodKeyResult__ActionReceipt = { "action": MethodKeyResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodKeyResult__DialogKind | null); "dispatch": MethodKeyResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodKeyResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodKeyResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodKeyResult__Evidence | null); };
export type MethodKeyResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodKeyResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodKeyResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodKeyResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodKeyResult__ErrorContext = { "action_status"?: (MethodKeyResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodKeyResult__PageContext | null); "phase"?: (string | null); };
export type MethodKeyResult__ErrorDetail = { "code": string; "context"?: (MethodKeyResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodKeyResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodKeyResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodKeyResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodKeyResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodKeyResult__PageContext = { "frames"?: Array<MethodKeyResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodKeyDownParams, generated from the eoka-protocol schema. */
export type MethodKeyDownParams = { "key": string; "pageId": string; };

/** The protocol type MethodKeyDownResult, generated from the eoka-protocol schema. */
export type MethodKeyDownResult = string;

/** The protocol type MethodKeyUpParams, generated from the eoka-protocol schema. */
export type MethodKeyUpParams = { "key": string; "pageId": string; };

/** The protocol type MethodKeyUpResult, generated from the eoka-protocol schema. */
export type MethodKeyUpResult = string;

/** The protocol type MethodLiveHandoffParams, generated from the eoka-protocol schema. */
export type MethodLiveHandoffParams = { "pageId": string; "reason": string; };

/** The protocol type MethodLiveHandoffResult, generated from the eoka-protocol schema. */
export type MethodLiveHandoffResult = { "control": boolean; "handoff"?: (MethodLiveHandoffResult__Handoff | null); "tab_id"?: (string | null); "url": string; "viewers": number; };
export type MethodLiveHandoffResult__Handoff = { "ended_at_ms"?: (number | null); "note"?: (string | null); "reason": string; "requested_at_ms": number; "state": MethodLiveHandoffResult__HandoffState; };
export type MethodLiveHandoffResult__HandoffState = ("with_human" | "returned" | "cancelled");

/** The protocol type MethodLiveStartParams, generated from the eoka-protocol schema. */
export type MethodLiveStartParams = { "control"?: (boolean | null); "pageId": string; };

/** The protocol type MethodLiveStartResult, generated from the eoka-protocol schema. */
export type MethodLiveStartResult = { "control": boolean; "handoff"?: (MethodLiveStartResult__Handoff | null); "tab_id"?: (string | null); "url": string; "viewers": number; };
export type MethodLiveStartResult__Handoff = { "ended_at_ms"?: (number | null); "note"?: (string | null); "reason": string; "requested_at_ms": number; "state": MethodLiveStartResult__HandoffState; };
export type MethodLiveStartResult__HandoffState = ("with_human" | "returned" | "cancelled");

/** The protocol type MethodLiveStopParams, generated from the eoka-protocol schema. */
export type MethodLiveStopParams = { "pageId": string; };

/** The protocol type MethodLiveStopResult, generated from the eoka-protocol schema. */
export type MethodLiveStopResult = { "handoff"?: (MethodLiveStopResult__Handoff | null); "stopped": boolean; };
export type MethodLiveStopResult__Handoff = { "ended_at_ms"?: (number | null); "note"?: (string | null); "reason": string; "requested_at_ms": number; "state": MethodLiveStopResult__HandoffState; };
export type MethodLiveStopResult__HandoffState = ("with_human" | "returned" | "cancelled");

/** The protocol type MethodLiveWaitParams, generated from the eoka-protocol schema. */
export type MethodLiveWaitParams = { "pageId": string; "timeout_ms"?: number; };

/** The protocol type MethodLiveWaitResult, generated from the eoka-protocol schema. */
export type MethodLiveWaitResult = { "control": boolean; "handoff"?: (MethodLiveWaitResult__Handoff | null); "tab_id"?: (string | null); "url": string; "viewers": number; };
export type MethodLiveWaitResult__Handoff = { "ended_at_ms"?: (number | null); "note"?: (string | null); "reason": string; "requested_at_ms": number; "state": MethodLiveWaitResult__HandoffState; };
export type MethodLiveWaitResult__HandoffState = ("with_human" | "returned" | "cancelled");

/** The protocol type MethodLoadStateParams, generated from the eoka-protocol schema. */
export type MethodLoadStateParams = { "no_navigate"?: boolean; "pageId": string; "path": string; };

/** The protocol type MethodLoadStateResult, generated from the eoka-protocol schema. */
export type MethodLoadStateResult = string;

/** The protocol type MethodMouseDownParams, generated from the eoka-protocol schema. */
export type MethodMouseDownParams = { "button": MethodMouseDownParams__MouseButton; "pageId": string; "x": number; "y": number; };
export type MethodMouseDownParams__MouseButton = ("left" | "middle" | "right" | "back" | "forward");

/** The protocol type MethodMouseDownResult, generated from the eoka-protocol schema. */
export type MethodMouseDownResult = string;

/** The protocol type MethodMouseMoveParams, generated from the eoka-protocol schema. */
export type MethodMouseMoveParams = { "pageId": string; "x": number; "y": number; };

/** The protocol type MethodMouseMoveResult, generated from the eoka-protocol schema. */
export type MethodMouseMoveResult = string;

/** The protocol type MethodMouseUpParams, generated from the eoka-protocol schema. */
export type MethodMouseUpParams = { "button": MethodMouseUpParams__MouseButton; "pageId": string; "x": number; "y": number; };
export type MethodMouseUpParams__MouseButton = ("left" | "middle" | "right" | "back" | "forward");

/** The protocol type MethodMouseUpResult, generated from the eoka-protocol schema. */
export type MethodMouseUpResult = string;

/** The protocol type MethodNetworkClearParams, generated from the eoka-protocol schema. */
export type MethodNetworkClearParams = { "pageId": string; };

/** The protocol type MethodNetworkClearResult, generated from the eoka-protocol schema. */
export type MethodNetworkClearResult = { "cleared": boolean; "meta": MethodNetworkClearResult__NetworkMeta; };
export type MethodNetworkClearResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

/** The protocol type MethodNetworkExportParams, generated from the eoka-protocol schema. */
export type MethodNetworkExportParams = { "format"?: string; "pageId": string; "path": string; "settle_ms"?: (number | null); };

/** The protocol type MethodNetworkExportResult, generated from the eoka-protocol schema. */
export type MethodNetworkExportResult = { "body_omitted": number; "body_pending": number; "entries": number; "exported": number; "format": string; "meta": MethodNetworkExportResult__NetworkMeta; "path": string; "skipped_in_flight": number; "warnings": Array<string>; };
export type MethodNetworkExportResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

/** The protocol type MethodNetworkLogParams, generated from the eoka-protocol schema. */
export type MethodNetworkLogParams = { "compact"?: boolean; "limit"?: (number | null); "method"?: (string | null); "pageId": string; "pattern"?: (string | null); "since"?: (number | null); "status"?: (number | null); };

/** The protocol type MethodNetworkLogResult, generated from the eoka-protocol schema. */
export type MethodNetworkLogResult = { "count": number; "entries": Array<MethodNetworkLogResult__NetworkLogRow>; "filters": MethodNetworkLogResult__NetworkLogFilters; "meta": MethodNetworkLogResult__NetworkMeta; };
export type MethodNetworkLogResult__NetworkBodySummary = { "base64": boolean; "bytes": number; "omitted"?: (string | null); };
export type MethodNetworkLogResult__NetworkCompactEntry = { "complete": boolean; "id": number; "method": string; "status"?: (number | null); "url": string; };
export type MethodNetworkLogResult__NetworkLogEntry = { "complete": boolean; "duration_ms": number; "failed"?: (string | null); "id": number; "method": string; "request_body"?: (MethodNetworkLogResult__NetworkBodySummary | null); "resource_type"?: (string | null); "response_body"?: (MethodNetworkLogResult__NetworkBodySummary | null); "status"?: (number | null); "url": string; };
export type MethodNetworkLogResult__NetworkLogFilters = { "compact": boolean; "limit": number; "method"?: (string | null); "pattern"?: (string | null); "since"?: (number | null); "status"?: (number | null); };
export type MethodNetworkLogResult__NetworkLogRow = (MethodNetworkLogResult__NetworkLogEntry | MethodNetworkLogResult__NetworkCompactEntry);
export type MethodNetworkLogResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

/** The protocol type MethodNetworkRecordStartParams, generated from the eoka-protocol schema. */
export type MethodNetworkRecordStartParams = { "clear"?: boolean; "max_body_bytes"?: number; "no_bodies"?: boolean; "pageId": string; "patterns"?: Array<string>; };

/** The protocol type MethodNetworkRecordStartResult, generated from the eoka-protocol schema. */
export type MethodNetworkRecordStartResult = { "meta": MethodNetworkRecordStartResult__NetworkMeta; "status": MethodNetworkRecordStartResult__NetworkStatus; };
export type MethodNetworkRecordStartResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkRecordStartResult__NetworkStatus = { "active": boolean; "body_failed": number; "body_limit_bytes": number; "body_pending": number; "captured_body_bytes": number; "dropped_events": number; "entry_count": number; "in_flight": number; "lagged_events": number; "last_id": number; "next_since": number; "patterns": Array<string>; "per_body_limit_bytes": number; "session_id"?: (string | null); "started_at"?: (number | null); "target_id"?: (string | null); };

/** The protocol type MethodNetworkRecordStatusParams, generated from the eoka-protocol schema. */
export type MethodNetworkRecordStatusParams = { "pageId": string; };

/** The protocol type MethodNetworkRecordStatusResult, generated from the eoka-protocol schema. */
export type MethodNetworkRecordStatusResult = { "meta": MethodNetworkRecordStatusResult__NetworkMeta; "status": MethodNetworkRecordStatusResult__NetworkStatus; };
export type MethodNetworkRecordStatusResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkRecordStatusResult__NetworkStatus = { "active": boolean; "body_failed": number; "body_limit_bytes": number; "body_pending": number; "captured_body_bytes": number; "dropped_events": number; "entry_count": number; "in_flight": number; "lagged_events": number; "last_id": number; "next_since": number; "patterns": Array<string>; "per_body_limit_bytes": number; "session_id"?: (string | null); "started_at"?: (number | null); "target_id"?: (string | null); };

/** The protocol type MethodNetworkRecordStopParams, generated from the eoka-protocol schema. */
export type MethodNetworkRecordStopParams = { "pageId": string; };

/** The protocol type MethodNetworkRecordStopResult, generated from the eoka-protocol schema. */
export type MethodNetworkRecordStopResult = { "meta": MethodNetworkRecordStopResult__NetworkMeta; "status": MethodNetworkRecordStopResult__NetworkStatus; };
export type MethodNetworkRecordStopResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkRecordStopResult__NetworkStatus = { "active": boolean; "body_failed": number; "body_limit_bytes": number; "body_pending": number; "captured_body_bytes": number; "dropped_events": number; "entry_count": number; "in_flight": number; "lagged_events": number; "last_id": number; "next_since": number; "patterns": Array<string>; "per_body_limit_bytes": number; "session_id"?: (string | null); "started_at"?: (number | null); "target_id"?: (string | null); };

/** The protocol type MethodNetworkReplayParams, generated from the eoka-protocol schema. */
export type MethodNetworkReplayParams = { "body"?: (string | null); "body_only"?: boolean; "headers"?: unknown; "id": number; "max_body"?: (number | null); "method"?: (string | null); "pageId": string; "url"?: (string | null); };

/** The protocol type MethodNetworkReplayResult, generated from the eoka-protocol schema. */
export type MethodNetworkReplayResult = (string | MethodNetworkReplayResult__FetchedResponse);
export type MethodNetworkReplayResult__ChallengeVendor = ("cloudflare" | "datadome" | "akamai");
export type MethodNetworkReplayResult__Clearance = { "elapsedMs": number; "expires"?: (number | null); "vendor": MethodNetworkReplayResult__ChallengeVendor; };
export type MethodNetworkReplayResult__FetchedResponse = { "body": string; "bodyOmitted"?: (string | null); "bytesRead": number; "clearance"?: (MethodNetworkReplayResult__Clearance | null); "headers": Record<string, string>; "redirected": boolean; "status": number; "statusText": string; "truncated": boolean; "type": string; "url": string; };

/** The protocol type MethodNetworkShowParams, generated from the eoka-protocol schema. */
export type MethodNetworkShowParams = { "body"?: boolean; "id": number; "max_body"?: (number | null); "pageId": string; };

/** The protocol type MethodNetworkShowResult, generated from the eoka-protocol schema. */
export type MethodNetworkShowResult = { "entry": MethodNetworkShowResult__NetworkShowEntry; "meta": MethodNetworkShowResult__NetworkMeta; };
export type MethodNetworkShowResult__NetworkBody = { "base64": boolean; "bytes": number; "mime_type"?: (string | null); "omitted"?: (string | null); "text"?: (string | null); "truncated"?: (boolean | null); };
export type MethodNetworkShowResult__NetworkBodySummary = { "base64": boolean; "bytes": number; "omitted"?: (string | null); };
export type MethodNetworkShowResult__NetworkEntryDetail = { "canceled": boolean; "complete": boolean; "duration_ms": number; "failure"?: (string | null); "hop": number; "id": number; "method": string; "request": MethodNetworkShowResult__NetworkRequestDetail; "request_id": string; "resource_type"?: (string | null); "response": MethodNetworkShowResult__NetworkResponseDetail; "session_id": string; "started_at"?: (number | null); "target_id": string; "url": string; };
export type MethodNetworkShowResult__NetworkEntryDetail2 = { "canceled": boolean; "complete": boolean; "duration_ms": number; "failure"?: (string | null); "hop": number; "id": number; "method": string; "request": MethodNetworkShowResult__NetworkRequestDetail2; "request_id": string; "resource_type"?: (string | null); "response": MethodNetworkShowResult__NetworkResponseDetail2; "session_id": string; "started_at"?: (number | null); "target_id": string; "url": string; };
export type MethodNetworkShowResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkShowResult__NetworkRequestDetail = { "headers": Record<string, string>; "headers_text"?: (string | null); "post_data"?: (MethodNetworkShowResult__NetworkBodySummary | null); };
export type MethodNetworkShowResult__NetworkRequestDetail2 = { "headers": Record<string, string>; "headers_text"?: (string | null); "post_data"?: (MethodNetworkShowResult__NetworkBody | null); };
export type MethodNetworkShowResult__NetworkResponseDetail = { "body"?: (MethodNetworkShowResult__NetworkBodySummary | null); "encoded_data_length"?: (number | null); "headers": Record<string, string>; "headers_text"?: (string | null); "mime_type"?: (string | null); "protocol"?: (string | null); "redirect_url"?: (string | null); "remote_ip"?: (string | null); "remote_port"?: (number | null); "status"?: (number | null); "status_text"?: (string | null); "timing"?: (Record<string, number> | null); };
export type MethodNetworkShowResult__NetworkResponseDetail2 = { "body"?: (MethodNetworkShowResult__NetworkBody | null); "encoded_data_length"?: (number | null); "headers": Record<string, string>; "headers_text"?: (string | null); "mime_type"?: (string | null); "protocol"?: (string | null); "redirect_url"?: (string | null); "remote_ip"?: (string | null); "remote_port"?: (number | null); "status"?: (number | null); "status_text"?: (string | null); "timing"?: (Record<string, number> | null); };
export type MethodNetworkShowResult__NetworkShowEntry = (MethodNetworkShowResult__NetworkEntryDetail | MethodNetworkShowResult__NetworkEntryDetail2);

/** The protocol type MethodNetworkWaitParams, generated from the eoka-protocol schema. */
export type MethodNetworkWaitParams = { "include_existing"?: boolean; "method"?: (string | null); "pageId": string; "pattern"?: (string | null); "since"?: (number | null); "status"?: (number | null); "timeout"?: (number | null); };

/** The protocol type MethodNetworkWaitResult, generated from the eoka-protocol schema. */
export type MethodNetworkWaitResult = { "entry": MethodNetworkWaitResult__NetworkLogEntry; "matched": boolean; "meta": MethodNetworkWaitResult__NetworkMeta; };
export type MethodNetworkWaitResult__NetworkBodySummary = { "base64": boolean; "bytes": number; "omitted"?: (string | null); };
export type MethodNetworkWaitResult__NetworkLogEntry = { "complete": boolean; "duration_ms": number; "failed"?: (string | null); "id": number; "method": string; "request_body"?: (MethodNetworkWaitResult__NetworkBodySummary | null); "resource_type"?: (string | null); "response_body"?: (MethodNetworkWaitResult__NetworkBodySummary | null); "status"?: (number | null); "url": string; };
export type MethodNetworkWaitResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

/** The protocol type MethodOpenParams, generated from the eoka-protocol schema. */
export type MethodOpenParams = { "bypass_csp"?: boolean; "expect"?: (MethodOpenParams__Expectation | null); "headers"?: unknown; "inject_js"?: (string | null); "load_state"?: (string | null); "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); "url": string; "user_agent"?: (string | null); };
export type MethodOpenParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodOpenParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodOpenParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodOpenParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodOpenParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodOpenParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodOpenParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodOpenParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodOpenParams__LocatorSpec; } | { "kind": "selected"; "target": MethodOpenParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodOpenParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodOpenParams__LocatorQuery; "within"?: (MethodOpenParams__LocatorSpec | null); };
export type MethodOpenParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodOpenParams__LocatorSpec = (string | MethodOpenParams__LocatorObject);

/** The protocol type MethodOpenResult, generated from the eoka-protocol schema. */
export type MethodOpenResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOpenResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOpenResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOpenResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOpenResult__OperationState; "status": MethodOpenResult__OperationStatus; "target_id": string; };
export type MethodOpenResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodOpenResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOpenResult__ActionReceipt = { "action": MethodOpenResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodOpenResult__DialogKind | null); "dispatch": MethodOpenResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodOpenResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOpenResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodOpenResult__Evidence | null); };
export type MethodOpenResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOpenResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodOpenResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodOpenResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOpenResult__ErrorContext = { "action_status"?: (MethodOpenResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOpenResult__PageContext | null); "phase"?: (string | null); };
export type MethodOpenResult__ErrorDetail = { "code": string; "context"?: (MethodOpenResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOpenResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodOpenResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOpenResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOpenResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodOpenResult__PageContext = { "frames"?: Array<MethodOpenResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodOperationsCancelParams, generated from the eoka-protocol schema. */
export type MethodOperationsCancelParams = { "id": string; };

/** The protocol type MethodOperationsCancelResult, generated from the eoka-protocol schema. */
export type MethodOperationsCancelResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsCancelResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsCancelResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsCancelResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsCancelResult__OperationState; "target_id": string; };
export type MethodOperationsCancelResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodOperationsCancelResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsCancelResult__ActionReceipt = { "action": MethodOperationsCancelResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodOperationsCancelResult__DialogKind | null); "dispatch": MethodOperationsCancelResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodOperationsCancelResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsCancelResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodOperationsCancelResult__Evidence | null); };
export type MethodOperationsCancelResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsCancelResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodOperationsCancelResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodOperationsCancelResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsCancelResult__ErrorContext = { "action_status"?: (MethodOperationsCancelResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsCancelResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsCancelResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsCancelResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsCancelResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodOperationsCancelResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsCancelResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsCancelResult__PageContext = { "frames"?: Array<MethodOperationsCancelResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodOperationsGetParams, generated from the eoka-protocol schema. */
export type MethodOperationsGetParams = { "id": string; };

/** The protocol type MethodOperationsGetResult, generated from the eoka-protocol schema. */
export type MethodOperationsGetResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsGetResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsGetResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsGetResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsGetResult__OperationState; "target_id": string; };
export type MethodOperationsGetResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodOperationsGetResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsGetResult__ActionReceipt = { "action": MethodOperationsGetResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodOperationsGetResult__DialogKind | null); "dispatch": MethodOperationsGetResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodOperationsGetResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsGetResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodOperationsGetResult__Evidence | null); };
export type MethodOperationsGetResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsGetResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodOperationsGetResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodOperationsGetResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsGetResult__ErrorContext = { "action_status"?: (MethodOperationsGetResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsGetResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsGetResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsGetResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsGetResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodOperationsGetResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsGetResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsGetResult__PageContext = { "frames"?: Array<MethodOperationsGetResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodOperationsListParams, generated from the eoka-protocol schema. */
export type MethodOperationsListParams = { "before_ms"?: (number | null); "limit"?: (number | null); };

/** The protocol type MethodOperationsListResult, generated from the eoka-protocol schema. */
export type MethodOperationsListResult = Array<MethodOperationsListResult__OperationRecord>;
export type MethodOperationsListResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodOperationsListResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsListResult__ActionReceipt = { "action": MethodOperationsListResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodOperationsListResult__DialogKind | null); "dispatch": MethodOperationsListResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodOperationsListResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsListResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodOperationsListResult__Evidence | null); };
export type MethodOperationsListResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsListResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodOperationsListResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodOperationsListResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsListResult__ErrorContext = { "action_status"?: (MethodOperationsListResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsListResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsListResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsListResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsListResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodOperationsListResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsListResult__OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsListResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsListResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsListResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsListResult__OperationState; "target_id": string; };
export type MethodOperationsListResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsListResult__PageContext = { "frames"?: Array<MethodOperationsListResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodOperationsWaitParams, generated from the eoka-protocol schema. */
export type MethodOperationsWaitParams = { "id": string; "timeout_ms"?: number; };

/** The protocol type MethodOperationsWaitResult, generated from the eoka-protocol schema. */
export type MethodOperationsWaitResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsWaitResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsWaitResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsWaitResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsWaitResult__OperationState; "target_id": string; };
export type MethodOperationsWaitResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodOperationsWaitResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsWaitResult__ActionReceipt = { "action": MethodOperationsWaitResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodOperationsWaitResult__DialogKind | null); "dispatch": MethodOperationsWaitResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodOperationsWaitResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsWaitResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodOperationsWaitResult__Evidence | null); };
export type MethodOperationsWaitResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsWaitResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodOperationsWaitResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodOperationsWaitResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsWaitResult__ErrorContext = { "action_status"?: (MethodOperationsWaitResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsWaitResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsWaitResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsWaitResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsWaitResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodOperationsWaitResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsWaitResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsWaitResult__PageContext = { "frames"?: Array<MethodOperationsWaitResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodPageCaptureStateParams, generated from the eoka-protocol schema. */
export type MethodPageCaptureStateParams = { "pageId": string; };

/** The protocol type MethodPageCaptureStateResult, generated from the eoka-protocol schema. */
export type MethodPageCaptureStateResult = { "state": MethodPageCaptureStateResult__BrowserState; };
export type MethodPageCaptureStateResult__BrowserState = { "cookies": Array<MethodPageCaptureStateResult__SessionCookie>; "localStorage"?: Record<string, string>; "sessionStorage"?: Record<string, string>; "url": string; "userAgent": string; };
export type MethodPageCaptureStateResult__CookiePartitionKey = { "has_cross_site_ancestor"?: boolean; "top_level_site": string; };
export type MethodPageCaptureStateResult__SessionCookie = { "domain": string; "expires"?: (number | null); "http_only": boolean; "name": string; "partition_key"?: (MethodPageCaptureStateResult__CookiePartitionKey | null); "path": string; "same_site"?: (string | null); "secure": boolean; "value": string; };

/** The protocol type MethodPageRestoreStateParams, generated from the eoka-protocol schema. */
export type MethodPageRestoreStateParams = { "pageId": string; "state": MethodPageRestoreStateParams__BrowserState; };
export type MethodPageRestoreStateParams__BrowserState = { "cookies": Array<MethodPageRestoreStateParams__SessionCookie>; "localStorage"?: Record<string, string>; "sessionStorage"?: Record<string, string>; "url": string; "userAgent": string; };
export type MethodPageRestoreStateParams__CookiePartitionKey = { "has_cross_site_ancestor"?: boolean; "top_level_site": string; };
export type MethodPageRestoreStateParams__SessionCookie = { "domain": string; "expires"?: (number | null); "http_only": boolean; "name": string; "partition_key"?: (MethodPageRestoreStateParams__CookiePartitionKey | null); "path": string; "same_site"?: (string | null); "secure": boolean; "value": string; };

/** The protocol type MethodPageRestoreStateResult, generated from the eoka-protocol schema. */
export type MethodPageRestoreStateResult = Record<string, never>;

/** The protocol type MethodPageSolveCaptchaParams, generated from the eoka-protocol schema. */
export type MethodPageSolveCaptchaParams = { "apiDomain"?: (string | null); "apiKey": string; "callback"?: (string | null); "captchaMode": string; "captchaType": string; "enterprisePayload"?: unknown; "pageId": string; "timeoutMs"?: number; "websiteKey": string; "websiteURL": string; };

/** The protocol type MethodPageSolveCaptchaResult, generated from the eoka-protocol schema. */
export type MethodPageSolveCaptchaResult = { "injection": MethodPageSolveCaptchaResult__CaptchaInjection; };
export type MethodPageSolveCaptchaResult__CaptchaInjection = { "callbacks": Array<string>; "created": Array<string>; "errors": Array<string>; "kind": string; "solverUserAgent"?: (string | null); "updated_count": number; };

/** The protocol type MethodReadParams, generated from the eoka-protocol schema. */
export type MethodReadParams = { "full"?: boolean; "images"?: boolean; "max_chars"?: number; "no_links"?: boolean; "offset"?: number; "pageId": string; "selector"?: (string | null); };

/** The protocol type MethodReadResult, generated from the eoka-protocol schema. */
export type MethodReadResult = { "next_offset"?: (number | null); "text": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodRecordingCancelParams, generated from the eoka-protocol schema. */
export type MethodRecordingCancelParams = { "recordingId": string; };

/** The protocol type MethodRecordingCancelResult, generated from the eoka-protocol schema. */
export type MethodRecordingCancelResult = { "artifact"?: (MethodRecordingCancelResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingCancelResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingCancelResult__RecordingState; };
export type MethodRecordingCancelResult__Artifact = { "bytes": number; "container"?: (MethodRecordingCancelResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingCancelResult__ArtifactContainer = "mp4";
export type MethodRecordingCancelResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingCancelResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingCancelResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingCancelResult__RecordingFailureStage; };
export type MethodRecordingCancelResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingCancelResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type MethodRecordingGetParams, generated from the eoka-protocol schema. */
export type MethodRecordingGetParams = { "recordingId": string; };

/** The protocol type MethodRecordingGetResult, generated from the eoka-protocol schema. */
export type MethodRecordingGetResult = { "artifact"?: (MethodRecordingGetResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingGetResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingGetResult__RecordingState; };
export type MethodRecordingGetResult__Artifact = { "bytes": number; "container"?: (MethodRecordingGetResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingGetResult__ArtifactContainer = "mp4";
export type MethodRecordingGetResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingGetResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingGetResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingGetResult__RecordingFailureStage; };
export type MethodRecordingGetResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingGetResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type MethodRecordingStartParams, generated from the eoka-protocol schema. */
export type MethodRecordingStartParams = { "fps"?: (number | null); "maxHeight"?: (number | null); "maxWidth"?: (number | null); "pageId": string; "path": string; "recordingId": string; };

/** The protocol type MethodRecordingStartResult, generated from the eoka-protocol schema. */
export type MethodRecordingStartResult = { "artifact"?: (MethodRecordingStartResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingStartResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingStartResult__RecordingState; };
export type MethodRecordingStartResult__Artifact = { "bytes": number; "container"?: (MethodRecordingStartResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingStartResult__ArtifactContainer = "mp4";
export type MethodRecordingStartResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingStartResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingStartResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingStartResult__RecordingFailureStage; };
export type MethodRecordingStartResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingStartResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type MethodRecordingStopParams, generated from the eoka-protocol schema. */
export type MethodRecordingStopParams = { "recordingId": string; };

/** The protocol type MethodRecordingStopResult, generated from the eoka-protocol schema. */
export type MethodRecordingStopResult = { "artifact"?: (MethodRecordingStopResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingStopResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingStopResult__RecordingState; };
export type MethodRecordingStopResult__Artifact = { "bytes": number; "container"?: (MethodRecordingStopResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingStopResult__ArtifactContainer = "mp4";
export type MethodRecordingStopResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingStopResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingStopResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingStopResult__RecordingFailureStage; };
export type MethodRecordingStopResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingStopResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

/** The protocol type MethodReleaseAllInputsParams, generated from the eoka-protocol schema. */
export type MethodReleaseAllInputsParams = { "pageId": string; };

/** The protocol type MethodReleaseAllInputsResult, generated from the eoka-protocol schema. */
export type MethodReleaseAllInputsResult = string;

/** The protocol type MethodReloadParams, generated from the eoka-protocol schema. */
export type MethodReloadParams = { "pageId": string; };

/** The protocol type MethodReloadResult, generated from the eoka-protocol schema. */
export type MethodReloadResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodReloadResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodReloadResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodReloadResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodReloadResult__OperationState; "status": MethodReloadResult__OperationStatus; "target_id": string; };
export type MethodReloadResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodReloadResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodReloadResult__ActionReceipt = { "action": MethodReloadResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodReloadResult__DialogKind | null); "dispatch": MethodReloadResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodReloadResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodReloadResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodReloadResult__Evidence | null); };
export type MethodReloadResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodReloadResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodReloadResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodReloadResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodReloadResult__ErrorContext = { "action_status"?: (MethodReloadResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodReloadResult__PageContext | null); "phase"?: (string | null); };
export type MethodReloadResult__ErrorDetail = { "code": string; "context"?: (MethodReloadResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodReloadResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodReloadResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodReloadResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodReloadResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodReloadResult__PageContext = { "frames"?: Array<MethodReloadResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodRequestsCancelParams, generated from the eoka-protocol schema. */
export type MethodRequestsCancelParams = { "requestId": number; };

/** The protocol type MethodRequestsCancelResult, generated from the eoka-protocol schema. */
export type MethodRequestsCancelResult = Record<string, never>;

/** The protocol type MethodSaveStateParams, generated from the eoka-protocol schema. */
export type MethodSaveStateParams = { "pageId": string; "path": string; };

/** The protocol type MethodSaveStateResult, generated from the eoka-protocol schema. */
export type MethodSaveStateResult = string;

/** The protocol type MethodScreenshotParams, generated from the eoka-protocol schema. */
export type MethodScreenshotParams = { "annotate"?: boolean; "clip"?: (MethodScreenshotParams__ScreenshotClip | null); "format"?: (MethodScreenshotParams__ScreenshotFormat | null); "full_page"?: boolean; "inline"?: boolean; "output"?: (string | null); "pageId": string; "quality"?: (number | null); };
export type MethodScreenshotParams__ScreenshotClip = { "height": number; "width": number; "x": number; "y": number; };
export type MethodScreenshotParams__ScreenshotFormat = ("png" | "jpeg" | "webp");

/** The protocol type MethodScreenshotResult, generated from the eoka-protocol schema. */
export type MethodScreenshotResult = (MethodScreenshotResult__InlineScreenshot | MethodScreenshotResult__ScreenshotFile);
export type MethodScreenshotResult__InlineScreenshot = { "dataBase64": string; "elements"?: (string | null); };
export type MethodScreenshotResult__ScreenshotFile = { "bytes": number; "elements"?: (string | null); "mimeType": string; "path": string; "size": number; };

/** The protocol type MethodScriptClearParams, generated from the eoka-protocol schema. */
export type MethodScriptClearParams = { "pageId": string; };

/** The protocol type MethodScriptClearResult, generated from the eoka-protocol schema. */
export type MethodScriptClearResult = { "cleared": number; };

/** The protocol type MethodScriptListParams, generated from the eoka-protocol schema. */
export type MethodScriptListParams = { "pageId": string; "url"?: (string | null); };

/** The protocol type MethodScriptListResult, generated from the eoka-protocol schema. */
export type MethodScriptListResult = { "scripts": Array<MethodScriptListResult__KeptScript>; };
export type MethodScriptListResult__KeptScript = { "name": string; "params": Array<string>; "steps": number; "title": string; "url": string; };

/** The protocol type MethodScriptRunParams, generated from the eoka-protocol schema. */
export type MethodScriptRunParams = { "base_dir"?: (string | null); "fast"?: boolean; "name"?: (string | null); "pageId": string; "params"?: Record<string, string>; "timeout_ms"?: number; "yaml"?: string; };

/** The protocol type MethodScriptRunResult, generated from the eoka-protocol schema. */
export type MethodScriptRunResult = { "completed": number; "failed_step"?: (MethodScriptRunResult__ScriptFailedStep | null); "name": string; "next"?: (string | null); "observation"?: (MethodScriptRunResult__AgentObservation | null); "observation_error"?: (string | null); "remaining": Array<MethodScriptRunResult__ScriptStepSummary>; "retargeted"?: Array<MethodScriptRunResult__ScriptRetarget>; "status": MethodScriptRunResult__OperationStatus; "steps": Array<MethodScriptRunResult__ScriptStepSummary>; "total": number; };
export type MethodScriptRunResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodScriptRunResult__AgentControl = { "checked"?: (boolean | null); "disabled"?: boolean; "editable"?: boolean; "expanded"?: (boolean | null); "focused"?: boolean; "frame"?: (string | null); "invalid"?: boolean; "name": string; "options"?: Array<string>; "readonly"?: boolean; "required"?: boolean; "role": string; "row"?: (string | null); "target": string; "validation_message"?: (string | null); "value"?: (string | null); };
export type MethodScriptRunResult__AgentObservation = { "controls": Array<MethodScriptRunResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (MethodScriptRunResult__PageContext | null); "tab_id": string; "tabs": Array<MethodScriptRunResult__AgentTab>; "total_controls": number; "truncated"?: boolean; "warnings"?: Array<string>; };
export type MethodScriptRunResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type MethodScriptRunResult__ErrorContext = { "action_status"?: (MethodScriptRunResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodScriptRunResult__PageContext | null); "phase"?: (string | null); };
export type MethodScriptRunResult__ErrorDetail = { "code": string; "context"?: (MethodScriptRunResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodScriptRunResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodScriptRunResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodScriptRunResult__PageContext = { "frames"?: Array<MethodScriptRunResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodScriptRunResult__ScriptFailedStep = { "action": string; "detail"?: (string | null); "error"?: (MethodScriptRunResult__ErrorDetail | null); "frame"?: (string | null); "index": number; "locator"?: (string | null); "operation_id"?: (string | null); "result"?: unknown; "status": MethodScriptRunResult__OperationStatus; "url"?: (string | null); };
export type MethodScriptRunResult__ScriptRetarget = { "recorded": string; "step": number; "used": string; };
export type MethodScriptRunResult__ScriptStepSummary = { "action": string; "detail"?: (string | null); "frame"?: (string | null); "index": number; "locator"?: (string | null); "url"?: (string | null); };

/** The protocol type MethodScriptSaveParams, generated from the eoka-protocol schema. */
export type MethodScriptSaveParams = { "allow_unstable"?: boolean; "from_step"?: number; "inline_values"?: boolean; "keep"?: boolean; "name"?: (string | null); "pageId": string; };

/** The protocol type MethodScriptSaveResult, generated from the eoka-protocol schema. */
export type MethodScriptSaveResult = { "kept"?: (string | null); "name": string; "params": Array<string>; "steps": number; "url": string; "warnings": Array<string>; "yaml": string; };

/** The protocol type MethodScriptShowParams, generated from the eoka-protocol schema. */
export type MethodScriptShowParams = { "pageId": string; };

/** The protocol type MethodScriptShowResult, generated from the eoka-protocol schema. */
export type MethodScriptShowResult = { "dropped": number; "steps": Array<MethodScriptShowResult__ScriptTraceStep>; };
export type MethodScriptShowResult__DialogButton = ("accept" | "dismiss");
export type MethodScriptShowResult__ScriptDialog = (MethodScriptShowResult__DialogButton | { "prompt": string; });
export type MethodScriptShowResult__ScriptFrame = { "index"?: (number | null); "name"?: (string | null); "url"?: (string | null); };
export type MethodScriptShowResult__ScriptTraceStep = (({ "step": "goto"; "url": string; } | { "action": unknown; "dialog"?: (MethodScriptShowResult__ScriptDialog | null); "fallback"?: Array<unknown>; "frame"?: (MethodScriptShowResult__ScriptFrame | null); "options"?: unknown; "row"?: Array<string>; "step": "perform"; }) & { "command": string; "index": number; "page_url"?: (string | null); "unstable"?: (string | null); "unverified"?: boolean; });

/** The protocol type MethodScrollParams, generated from the eoka-protocol schema. */
export type MethodScrollParams = { "expect"?: (MethodScrollParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodScrollParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodScrollParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodScrollParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodScrollParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodScrollParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodScrollParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodScrollParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodScrollParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodScrollParams__LocatorSpec; } | { "kind": "selected"; "target": MethodScrollParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodScrollParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodScrollParams__LocatorQuery; "within"?: (MethodScrollParams__LocatorSpec | null); };
export type MethodScrollParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodScrollParams__LocatorSpec = (string | MethodScrollParams__LocatorObject);

/** The protocol type MethodScrollResult, generated from the eoka-protocol schema. */
export type MethodScrollResult = (string | MethodScrollResult__ActionResult);
export type MethodScrollResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodScrollResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodScrollResult__ActionReceipt = { "action": MethodScrollResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodScrollResult__DialogKind | null); "dispatch": MethodScrollResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodScrollResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodScrollResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodScrollResult__Evidence | null); };
export type MethodScrollResult__ActionResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodScrollResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodScrollResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodScrollResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodScrollResult__OperationState; "status": MethodScrollResult__OperationStatus; "target_id": string; };
export type MethodScrollResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodScrollResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodScrollResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodScrollResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodScrollResult__ErrorContext = { "action_status"?: (MethodScrollResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodScrollResult__PageContext | null); "phase"?: (string | null); };
export type MethodScrollResult__ErrorDetail = { "code": string; "context"?: (MethodScrollResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodScrollResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodScrollResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodScrollResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodScrollResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodScrollResult__PageContext = { "frames"?: Array<MethodScrollResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodSelectParams, generated from the eoka-protocol schema. */
export type MethodSelectParams = { "expect"?: (MethodSelectParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); "value": string; };
export type MethodSelectParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodSelectParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodSelectParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodSelectParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodSelectParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodSelectParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodSelectParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodSelectParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodSelectParams__LocatorSpec; } | { "kind": "selected"; "target": MethodSelectParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodSelectParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodSelectParams__LocatorQuery; "within"?: (MethodSelectParams__LocatorSpec | null); };
export type MethodSelectParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodSelectParams__LocatorSpec = (string | MethodSelectParams__LocatorObject);

/** The protocol type MethodSelectResult, generated from the eoka-protocol schema. */
export type MethodSelectResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodSelectResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodSelectResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodSelectResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodSelectResult__OperationState; "status": MethodSelectResult__OperationStatus; "target_id": string; };
export type MethodSelectResult__ActionKind = ("click" | "double_click" | "hover" | "fill" | "type" | "select" | "upload" | "press_key" | "submit" | "focus" | "scroll_into_view" | "drag" | "navigate" | "reload" | "history" | "back" | "forward");
export type MethodSelectResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodSelectResult__ActionReceipt = { "action": MethodSelectResult__ActionKind; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dialog"?: (MethodSelectResult__DialogKind | null); "dispatch": MethodSelectResult__DispatchState; "download_guid"?: (string | null); "effect"?: (MethodSelectResult__ClickEffect | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodSelectResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (MethodSelectResult__Evidence | null); };
export type MethodSelectResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodSelectResult__ClickEffect = ("none" | "dom_change" | "value_change" | "same_document_navigation" | "navigation" | "form_submit" | "download" | "new_tab");
export type MethodSelectResult__DialogKind = ("alert" | "confirm" | "prompt" | "beforeunload");
export type MethodSelectResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodSelectResult__ErrorContext = { "action_status"?: (MethodSelectResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodSelectResult__PageContext | null); "phase"?: (string | null); };
export type MethodSelectResult__ErrorDetail = { "code": string; "context"?: (MethodSelectResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodSelectResult__Evidence = ("document_ready" | "download_started" | "already_satisfied" | "all" | "enabled" | "focused" | "hovered" | "inViewport" | "url" | "visible" | "hidden" | "text" | "value" | "checked" | "selected" | "files" | "network_idle");
export type MethodSelectResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodSelectResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodSelectResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodSelectResult__PageContext = { "frames"?: Array<MethodSelectResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

/** The protocol type MethodServerHelloParams, generated from the eoka-protocol schema. */
export type MethodServerHelloParams = { "protocol": MethodServerHelloParams__ProtocolVersion; };
export type MethodServerHelloParams__ProtocolVersion = { "major": number; "minor": number; };

/** The protocol type MethodServerHelloResult, generated from the eoka-protocol schema. */
export type MethodServerHelloResult = { "capabilities": Array<string>; "coreVersion": string; "limits": MethodServerHelloResult__TransportLimits; "methods": Array<string>; "protocol": MethodServerHelloResult__ProtocolVersion; "serverVersion": string; };
export type MethodServerHelloResult__ProtocolVersion = { "major": number; "minor": number; };
export type MethodServerHelloResult__TransportLimits = { "maxInFlight": number; "maxMessageBytes": number; };

/** The protocol type MethodServerShutdownParams, generated from the eoka-protocol schema. */
export type MethodServerShutdownParams = Record<string, never>;

/** The protocol type MethodServerShutdownResult, generated from the eoka-protocol schema. */
export type MethodServerShutdownResult = Record<string, never>;

/** The protocol type MethodSetCookieParams, generated from the eoka-protocol schema. */
export type MethodSetCookieParams = { "domain"?: (string | null); "name": string; "pageId": string; "path"?: (string | null); "value": string; };

/** The protocol type MethodSetCookieResult, generated from the eoka-protocol schema. */
export type MethodSetCookieResult = string;

/** The protocol type MethodSetStorageParams, generated from the eoka-protocol schema. */
export type MethodSetStorageParams = { "key": string; "pageId": string; "session_storage"?: boolean; "value": string; };

/** The protocol type MethodSetStorageResult, generated from the eoka-protocol schema. */
export type MethodSetStorageResult = string;

/** The protocol type MethodSnapshotParams, generated from the eoka-protocol schema. */
export type MethodSnapshotParams = { "all"?: boolean; "interactive"?: boolean; "pageId": string; };

/** The protocol type MethodSnapshotResult, generated from the eoka-protocol schema. */
export type MethodSnapshotResult = string;

/** The protocol type MethodSpaInfoParams, generated from the eoka-protocol schema. */
export type MethodSpaInfoParams = { "pageId": string; };

/** The protocol type MethodSpaInfoResult, generated from the eoka-protocol schema. */
export type MethodSpaInfoResult = { "can_navigate": boolean; "current_path": string; "router_type": MethodSpaInfoResult__SpaRouter; };
export type MethodSpaInfoResult__SpaRouter = ("ReactRouter" | "NextJs" | "VueRouter" | "AngularRouter" | "HistoryApi" | "Unknown");

/** The protocol type MethodSpaNavigateParams, generated from the eoka-protocol schema. */
export type MethodSpaNavigateParams = { "pageId": string; "path": string; };

/** The protocol type MethodSpaNavigateResult, generated from the eoka-protocol schema. */
export type MethodSpaNavigateResult = string;

/** The protocol type MethodStorageParams, generated from the eoka-protocol schema. */
export type MethodStorageParams = { "key"?: (string | null); "pageId": string; "session_storage"?: boolean; };

/** The protocol type MethodStorageResult, generated from the eoka-protocol schema. */
export type MethodStorageResult = ((string | null) | Record<string, string>);

/** The protocol type MethodTextParams, generated from the eoka-protocol schema. */
export type MethodTextParams = { "pageId": string; };

/** The protocol type MethodTextResult, generated from the eoka-protocol schema. */
export type MethodTextResult = string;

/** The protocol type MethodWaitParams, generated from the eoka-protocol schema. */
export type MethodWaitParams = { "expect"?: (MethodWaitParams__Expectation | null); "load"?: (string | null); "ms"?: (number | null); "network_idle"?: (number | null); "pageId": string; "selector"?: (string | null); "state"?: (MethodWaitParams__WaitSelectorState | null); "text"?: (string | null); "timeout"?: (number | null); "url"?: (string | null); };
export type MethodWaitParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodWaitParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodWaitParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodWaitParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodWaitParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodWaitParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodWaitParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodWaitParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodWaitParams__LocatorSpec; } | { "kind": "selected"; "target": MethodWaitParams__LocatorSpec; "values": Array<string>; } | { "idle_ms": number; "kind": "network_idle"; });
export type MethodWaitParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodWaitParams__LocatorQuery; "within"?: (MethodWaitParams__LocatorSpec | null); };
export type MethodWaitParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodWaitParams__LocatorSpec = (string | MethodWaitParams__LocatorObject);
export type MethodWaitParams__WaitSelectorState = ("attached" | "visible" | "hidden");

/** The protocol type MethodWaitResult, generated from the eoka-protocol schema. */
export type MethodWaitResult = string;

/** The protocol type MethodWasmFindParams, generated from the eoka-protocol schema. */
export type MethodWasmFindParams = { "end"?: (string | null); "max"?: number; "memory"?: (string | null); "pageId": string; "pattern": string; "start"?: (string | null); };

/** The protocol type MethodWasmFindResult, generated from the eoka-protocol schema. */
export type MethodWasmFindResult = string;

/** The protocol type MethodWasmInfoParams, generated from the eoka-protocol schema. */
export type MethodWasmInfoParams = { "pageId": string; };

/** The protocol type MethodWasmInfoResult, generated from the eoka-protocol schema. */
export type MethodWasmInfoResult = Array<MethodWasmInfoResult__WasmMemory>;
export type MethodWasmInfoResult__WasmMemory = { "pages": number; "path": string; "size": number; "type": string; };

/** The protocol type MethodWasmReadParams, generated from the eoka-protocol schema. */
export type MethodWasmReadParams = { "addr": string; "len": number; "memory"?: (string | null); "pageId": string; };

/** The protocol type MethodWasmReadResult, generated from the eoka-protocol schema. */
export type MethodWasmReadResult = string;

/** The protocol type MethodWasmWriteParams, generated from the eoka-protocol schema. */
export type MethodWasmWriteParams = { "addr": string; "hex": string; "memory"?: (string | null); "pageId": string; };

/** The protocol type MethodWasmWriteResult, generated from the eoka-protocol schema. */
export type MethodWasmWriteResult = string;

/** The params of every protocol method, by method name. */
export type MethodParams = {
  "actions.perform": MethodActionsPerformParams;
  "agent.observe": MethodAgentObserveParams;
  "agent.step": MethodAgentStepParams;
  "api.call": MethodApiCallParams;
  "api.compile": MethodApiCompileParams;
  "api.export": MethodApiExportParams;
  "api.list": MethodApiListParams;
  "back": MethodBackParams;
  "browser.close": MethodBrowserCloseParams;
  "browser.close_tab": MethodBrowserCloseTabParams;
  "browser.connect": MethodBrowserConnectParams;
  "browser.launch": MethodBrowserLaunchParams;
  "browser.new_page": MethodBrowserNewPageParams;
  "browser.tabs": MethodBrowserTabsParams;
  "captcha.datadome": MethodCaptchaDatadomeParams;
  "captcha.detect": MethodCaptchaDetectParams;
  "captcha.inject": MethodCaptchaInjectParams;
  "captcha.turnstile": MethodCaptchaTurnstileParams;
  "clear_cookies": MethodClearCookiesParams;
  "click": MethodClickParams;
  "click_shadow": MethodClickShadowParams;
  "clone_from": MethodCloneFromParams;
  "console": MethodConsoleParams;
  "content": MethodContentParams;
  "cookies": MethodCookiesParams;
  "delete_cookie": MethodDeleteCookieParams;
  "dialog.accept": MethodDialogAcceptParams;
  "dialog.dismiss": MethodDialogDismissParams;
  "double_click": MethodDoubleClickParams;
  "download.cancel": MethodDownloadCancelParams;
  "download.get": MethodDownloadGetParams;
  "download.list": MethodDownloadListParams;
  "download.start": MethodDownloadStartParams;
  "download.wait": MethodDownloadWaitParams;
  "dump_storage": MethodDumpStorageParams;
  "emulate": MethodEmulateParams;
  "errors": MethodErrorsParams;
  "eval": MethodEvalParams;
  "exec": MethodExecParams;
  "exists": MethodExistsParams;
  "extract": MethodExtractParams;
  "fake_camera": MethodFakeCameraParams;
  "fetch": MethodFetchParams;
  "fill": MethodFillParams;
  "find": MethodFindParams;
  "forward": MethodForwardParams;
  "frame_eval": MethodFrameEvalParams;
  "frames": MethodFramesParams;
  "get_attribute": MethodGetAttributeParams;
  "get_text": MethodGetTextParams;
  "headers": MethodHeadersParams;
  "hover": MethodHoverParams;
  "info": MethodInfoParams;
  "intercept.add": MethodInterceptAddParams;
  "intercept.list": MethodInterceptListParams;
  "intercept.log": MethodInterceptLogParams;
  "intercept.remove": MethodInterceptRemoveParams;
  "js.allow": MethodJsAllowParams;
  "js.block": MethodJsBlockParams;
  "js.list": MethodJsListParams;
  "js.mode": MethodJsModeParams;
  "js.remove": MethodJsRemoveParams;
  "key": MethodKeyParams;
  "key.down": MethodKeyDownParams;
  "key.up": MethodKeyUpParams;
  "live.handoff": MethodLiveHandoffParams;
  "live.start": MethodLiveStartParams;
  "live.stop": MethodLiveStopParams;
  "live.wait": MethodLiveWaitParams;
  "load_state": MethodLoadStateParams;
  "mouse.down": MethodMouseDownParams;
  "mouse.move": MethodMouseMoveParams;
  "mouse.up": MethodMouseUpParams;
  "network.clear": MethodNetworkClearParams;
  "network.export": MethodNetworkExportParams;
  "network.log": MethodNetworkLogParams;
  "network.record.start": MethodNetworkRecordStartParams;
  "network.record.status": MethodNetworkRecordStatusParams;
  "network.record.stop": MethodNetworkRecordStopParams;
  "network.replay": MethodNetworkReplayParams;
  "network.show": MethodNetworkShowParams;
  "network.wait": MethodNetworkWaitParams;
  "open": MethodOpenParams;
  "operations.cancel": MethodOperationsCancelParams;
  "operations.get": MethodOperationsGetParams;
  "operations.list": MethodOperationsListParams;
  "operations.wait": MethodOperationsWaitParams;
  "page.capture_state": MethodPageCaptureStateParams;
  "page.restore_state": MethodPageRestoreStateParams;
  "page.solve_captcha": MethodPageSolveCaptchaParams;
  "read": MethodReadParams;
  "recording.cancel": MethodRecordingCancelParams;
  "recording.get": MethodRecordingGetParams;
  "recording.start": MethodRecordingStartParams;
  "recording.stop": MethodRecordingStopParams;
  "release_all_inputs": MethodReleaseAllInputsParams;
  "reload": MethodReloadParams;
  "requests.cancel": MethodRequestsCancelParams;
  "save_state": MethodSaveStateParams;
  "screenshot": MethodScreenshotParams;
  "script.clear": MethodScriptClearParams;
  "script.list": MethodScriptListParams;
  "script.run": MethodScriptRunParams;
  "script.save": MethodScriptSaveParams;
  "script.show": MethodScriptShowParams;
  "scroll": MethodScrollParams;
  "select": MethodSelectParams;
  "server.hello": MethodServerHelloParams;
  "server.shutdown": MethodServerShutdownParams;
  "set_cookie": MethodSetCookieParams;
  "set_storage": MethodSetStorageParams;
  "snapshot": MethodSnapshotParams;
  "spa.info": MethodSpaInfoParams;
  "spa.navigate": MethodSpaNavigateParams;
  "storage": MethodStorageParams;
  "text": MethodTextParams;
  "wait": MethodWaitParams;
  "wasm.find": MethodWasmFindParams;
  "wasm.info": MethodWasmInfoParams;
  "wasm.read": MethodWasmReadParams;
  "wasm.write": MethodWasmWriteParams;
};

/** The result of every protocol method, by method name. */
export type MethodResults = {
  "actions.perform": MethodActionsPerformResult;
  "agent.observe": MethodAgentObserveResult;
  "agent.step": MethodAgentStepResult;
  "api.call": MethodApiCallResult;
  "api.compile": MethodApiCompileResult;
  "api.export": MethodApiExportResult;
  "api.list": MethodApiListResult;
  "back": MethodBackResult;
  "browser.close": MethodBrowserCloseResult;
  "browser.close_tab": MethodBrowserCloseTabResult;
  "browser.connect": MethodBrowserConnectResult;
  "browser.launch": MethodBrowserLaunchResult;
  "browser.new_page": MethodBrowserNewPageResult;
  "browser.tabs": MethodBrowserTabsResult;
  "captcha.datadome": MethodCaptchaDatadomeResult;
  "captcha.detect": MethodCaptchaDetectResult;
  "captcha.inject": MethodCaptchaInjectResult;
  "captcha.turnstile": MethodCaptchaTurnstileResult;
  "clear_cookies": MethodClearCookiesResult;
  "click": MethodClickResult;
  "click_shadow": MethodClickShadowResult;
  "clone_from": MethodCloneFromResult;
  "console": MethodConsoleResult;
  "content": MethodContentResult;
  "cookies": MethodCookiesResult;
  "delete_cookie": MethodDeleteCookieResult;
  "dialog.accept": MethodDialogAcceptResult;
  "dialog.dismiss": MethodDialogDismissResult;
  "double_click": MethodDoubleClickResult;
  "download.cancel": MethodDownloadCancelResult;
  "download.get": MethodDownloadGetResult;
  "download.list": MethodDownloadListResult;
  "download.start": MethodDownloadStartResult;
  "download.wait": MethodDownloadWaitResult;
  "dump_storage": MethodDumpStorageResult;
  "emulate": MethodEmulateResult;
  "errors": MethodErrorsResult;
  "eval": MethodEvalResult;
  "exec": MethodExecResult;
  "exists": MethodExistsResult;
  "extract": MethodExtractResult;
  "fake_camera": MethodFakeCameraResult;
  "fetch": MethodFetchResult;
  "fill": MethodFillResult;
  "find": MethodFindResult;
  "forward": MethodForwardResult;
  "frame_eval": MethodFrameEvalResult;
  "frames": MethodFramesResult;
  "get_attribute": MethodGetAttributeResult;
  "get_text": MethodGetTextResult;
  "headers": MethodHeadersResult;
  "hover": MethodHoverResult;
  "info": MethodInfoResult;
  "intercept.add": MethodInterceptAddResult;
  "intercept.list": MethodInterceptListResult;
  "intercept.log": MethodInterceptLogResult;
  "intercept.remove": MethodInterceptRemoveResult;
  "js.allow": MethodJsAllowResult;
  "js.block": MethodJsBlockResult;
  "js.list": MethodJsListResult;
  "js.mode": MethodJsModeResult;
  "js.remove": MethodJsRemoveResult;
  "key": MethodKeyResult;
  "key.down": MethodKeyDownResult;
  "key.up": MethodKeyUpResult;
  "live.handoff": MethodLiveHandoffResult;
  "live.start": MethodLiveStartResult;
  "live.stop": MethodLiveStopResult;
  "live.wait": MethodLiveWaitResult;
  "load_state": MethodLoadStateResult;
  "mouse.down": MethodMouseDownResult;
  "mouse.move": MethodMouseMoveResult;
  "mouse.up": MethodMouseUpResult;
  "network.clear": MethodNetworkClearResult;
  "network.export": MethodNetworkExportResult;
  "network.log": MethodNetworkLogResult;
  "network.record.start": MethodNetworkRecordStartResult;
  "network.record.status": MethodNetworkRecordStatusResult;
  "network.record.stop": MethodNetworkRecordStopResult;
  "network.replay": MethodNetworkReplayResult;
  "network.show": MethodNetworkShowResult;
  "network.wait": MethodNetworkWaitResult;
  "open": MethodOpenResult;
  "operations.cancel": MethodOperationsCancelResult;
  "operations.get": MethodOperationsGetResult;
  "operations.list": MethodOperationsListResult;
  "operations.wait": MethodOperationsWaitResult;
  "page.capture_state": MethodPageCaptureStateResult;
  "page.restore_state": MethodPageRestoreStateResult;
  "page.solve_captcha": MethodPageSolveCaptchaResult;
  "read": MethodReadResult;
  "recording.cancel": MethodRecordingCancelResult;
  "recording.get": MethodRecordingGetResult;
  "recording.start": MethodRecordingStartResult;
  "recording.stop": MethodRecordingStopResult;
  "release_all_inputs": MethodReleaseAllInputsResult;
  "reload": MethodReloadResult;
  "requests.cancel": MethodRequestsCancelResult;
  "save_state": MethodSaveStateResult;
  "screenshot": MethodScreenshotResult;
  "script.clear": MethodScriptClearResult;
  "script.list": MethodScriptListResult;
  "script.run": MethodScriptRunResult;
  "script.save": MethodScriptSaveResult;
  "script.show": MethodScriptShowResult;
  "scroll": MethodScrollResult;
  "select": MethodSelectResult;
  "server.hello": MethodServerHelloResult;
  "server.shutdown": MethodServerShutdownResult;
  "set_cookie": MethodSetCookieResult;
  "set_storage": MethodSetStorageResult;
  "snapshot": MethodSnapshotResult;
  "spa.info": MethodSpaInfoResult;
  "spa.navigate": MethodSpaNavigateResult;
  "storage": MethodStorageResult;
  "text": MethodTextResult;
  "wait": MethodWaitResult;
  "wasm.find": MethodWasmFindResult;
  "wasm.info": MethodWasmInfoResult;
  "wasm.read": MethodWasmReadResult;
  "wasm.write": MethodWasmWriteResult;
};

/** A protocol method name. */
export type MethodName = keyof MethodParams;

export type ProtocolRequest<M extends MethodName = MethodName> = {
  [K in M]: { id: number; method: K; params: MethodParams[K] };
}[M];

export type ProtocolSuccessResponse<M extends MethodName = MethodName> = {
  [K in M]: { id: number; result: MethodResults[K]; error?: never };
}[M];

export type ProtocolErrorResponse = { id: number | null; error: ServerError; result?: never };

export type ProtocolResponse<M extends MethodName = MethodName> = ProtocolSuccessResponse<M> | ProtocolErrorResponse;

/** The sidecar protocol version this SDK speaks. */
export const protocolVersion = {"major":4,"minor":0} as const;
/** Every protocol method name. */
export const methodNames = ["actions.perform","agent.observe","agent.step","api.call","api.compile","api.export","api.list","back","browser.close","browser.close_tab","browser.connect","browser.launch","browser.new_page","browser.tabs","captcha.datadome","captcha.detect","captcha.inject","captcha.turnstile","clear_cookies","click","click_shadow","clone_from","console","content","cookies","delete_cookie","dialog.accept","dialog.dismiss","double_click","download.cancel","download.get","download.list","download.start","download.wait","dump_storage","emulate","errors","eval","exec","exists","extract","fake_camera","fetch","fill","find","forward","frame_eval","frames","get_attribute","get_text","headers","hover","info","intercept.add","intercept.list","intercept.log","intercept.remove","js.allow","js.block","js.list","js.mode","js.remove","key","key.down","key.up","live.handoff","live.start","live.stop","live.wait","load_state","mouse.down","mouse.move","mouse.up","network.clear","network.export","network.log","network.record.start","network.record.status","network.record.stop","network.replay","network.show","network.wait","open","operations.cancel","operations.get","operations.list","operations.wait","page.capture_state","page.restore_state","page.solve_captcha","read","recording.cancel","recording.get","recording.start","recording.stop","release_all_inputs","reload","requests.cancel","save_state","screenshot","script.clear","script.list","script.run","script.save","script.show","scroll","select","server.hello","server.shutdown","set_cookie","set_storage","snapshot","spa.info","spa.navigate","storage","text","wait","wasm.find","wasm.info","wasm.read","wasm.write"] as const;
