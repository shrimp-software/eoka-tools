export type Action = ({ "delta": number; "kind": "history"; } | { "kind": "select_option"; "target": Action__LocatorSpec; "value": string; } | { "headers": Record<string, string>; "kind": "navigate_with_headers"; "url": string; } | { "dx": number; "dy": number; "kind": "drag"; "target": Action__LocatorSpec; } | { "kind": "insert_text"; "text": string; } | { "kind": "select_text"; "target": Action__LocatorSpec; "text": string; } | { "double"?: boolean; "human"?: boolean; "kind": "click"; "target": Action__LocatorSpec; } | { "input_mode"?: Action__InputMode; "kind": "fill"; "target": Action__LocatorSpec; "value": string; } | { "input_mode"?: Action__InputMode; "kind": "type"; "target": Action__LocatorSpec; "text": string; } | { "kind": "select"; "target": Action__LocatorSpec; "values": Array<string>; } | { "files": Array<string>; "kind": "upload"; "target": Action__LocatorSpec; } | { "key": string; "kind": "press_key"; } | { "kind": "submit"; "target": Action__LocatorSpec; } | { "human"?: boolean; "kind": "hover"; "target": Action__LocatorSpec; } | { "kind": "focus"; "target": Action__LocatorSpec; } | { "kind": "scroll_into_view"; "target": Action__LocatorSpec; } | { "kind": "navigate"; "referrer"?: (string | null); "url": string; } | { "kind": "reload"; } | { "kind": "back"; } | { "kind": "forward"; });
export type Action__InputMode = ("sequential" | "bulk" | "human");
export type Action__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": Action__LocatorQuery; };
export type Action__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type Action__LocatorSpec = (string | Action__LocatorObject);

export type ActionOptions = { "destination"?: ActionOptions__Destination; "expect"?: (ActionOptions__Expectation | null); "missing_target_ms"?: number; "timeout_ms"?: number; "wait_for_target"?: boolean; };
export type ActionOptions__Destination = ("current" | "new_tab" | "current_or_new");
export type ActionOptions__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<ActionOptions__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": ActionOptions__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": ActionOptions__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": ActionOptions__LocatorSpec; } | { "kind": "hidden"; "target": ActionOptions__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": ActionOptions__LocatorSpec; "value": string; } | { "kind": "value"; "target": ActionOptions__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": ActionOptions__LocatorSpec; } | { "kind": "selected"; "target": ActionOptions__LocatorSpec; "values": Array<string>; });
export type ActionOptions__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": ActionOptions__LocatorQuery; };
export type ActionOptions__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type ActionOptions__LocatorSpec = (string | ActionOptions__LocatorObject);

export type ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");

export type ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": ActionReceipt__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": ActionReceipt__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type ActionReceipt__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type ActionReceipt__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");

export type AgentAction = ({ "kind": "click"; "target": string; } | { "input_mode"?: AgentAction__InputMode; "kind": "fill"; "target": string; "value": string; } | { "input_mode"?: AgentAction__InputMode; "kind": "type"; "target": string; "text": string; } | { "kind": "focus"; "target": string; } | { "kind": "select"; "target": string; "value": string; } | { "kind": "hover"; "target": string; } | { "kind": "scroll_into_view"; "target": string; } | { "key": string; "kind": "press_key"; } | { "kind": "navigate"; "url": string; } | { "kind": "back"; } | { "kind": "forward"; });
export type AgentAction__InputMode = ("sequential" | "bulk" | "human");

export type AgentMode = ("explore" | "verify");

export type AgentObservation = { "controls": Array<AgentObservation__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (AgentObservation__PageContext | null); "tab_id": string; "tabs": Array<AgentObservation__AgentTab>; "total_controls": number; "truncated": boolean; "warnings": Array<string>; };
export type AgentObservation__AgentControl = { "checked"?: (boolean | null); "disabled": boolean; "editable": boolean; "expanded"?: (boolean | null); "focused": boolean; "frame"?: (string | null); "invalid": boolean; "name": string; "readonly": boolean; "required": boolean; "role": string; "target": string; "validation_message"?: (string | null); };
export type AgentObservation__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type AgentObservation__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type AgentObservation__PageContext = { "frames"?: Array<AgentObservation__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type AgentStepResult = { "observation"?: (AgentStepResult__AgentObservation | null); "observation_error"?: (string | null); "operation"?: (AgentStepResult__OperationRecord | null); "operation_error"?: (AgentStepResult__ErrorDetail | null); "operation_id": string; "status": AgentStepResult__OperationStatus; };
export type AgentStepResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type AgentStepResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": AgentStepResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": AgentStepResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type AgentStepResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type AgentStepResult__AgentControl = { "checked"?: (boolean | null); "disabled": boolean; "editable": boolean; "expanded"?: (boolean | null); "focused": boolean; "frame"?: (string | null); "invalid": boolean; "name": string; "readonly": boolean; "required": boolean; "role": string; "target": string; "validation_message"?: (string | null); };
export type AgentStepResult__AgentObservation = { "controls": Array<AgentStepResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (AgentStepResult__PageContext | null); "tab_id": string; "tabs": Array<AgentStepResult__AgentTab>; "total_controls": number; "truncated": boolean; "warnings": Array<string>; };
export type AgentStepResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type AgentStepResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type AgentStepResult__ErrorContext = { "action_status"?: (AgentStepResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (AgentStepResult__PageContext | null); "phase"?: (string | null); };
export type AgentStepResult__ErrorDetail = { "code": string; "context"?: (AgentStepResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type AgentStepResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type AgentStepResult__OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (AgentStepResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": AgentStepResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (AgentStepResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": AgentStepResult__OperationState; "target_id": string; };
export type AgentStepResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type AgentStepResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type AgentStepResult__PageContext = { "frames"?: Array<AgentStepResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type Artifact = { "bytes": number; "container"?: (Artifact__ArtifactContainer | null); "mimeType": string; "path": string; };
export type Artifact__ArtifactContainer = "mp4";

export type ArtifactContainer = "mp4";

export type BrowserState = { "cookies": Array<BrowserState__SessionCookie>; "localStorage"?: Record<string, string>; "sessionStorage"?: Record<string, string>; "url": string; "userAgent": string; };
export type BrowserState__CookiePartitionKey = { "has_cross_site_ancestor"?: boolean; "top_level_site": string; };
export type BrowserState__SessionCookie = { "domain": string; "expires"?: (number | null); "http_only": boolean; "name": string; "partition_key"?: (BrowserState__CookiePartitionKey | null); "path": string; "same_site"?: (string | null); "secure": boolean; "value": string; };

export type CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };

export type CloudflareAutoSolve = { "intervalMs"?: number; "timeoutMs"?: number; };

export type Destination = ("current" | "new_tab" | "current_or_new");

export type DetailCode = ("element_not_found" | "element_not_visible" | "timeout" | "retry_exhausted" | "cdp_error" | "invalid_page" | "invalid_params" | "unknown_method" | "internal" | "protocol_mismatch" | "message_too_large" | "server_busy" | "shutting_down" | "cancelled" | "action" | "operation" | "screenshot_too_large" | "file_output" | "recording_unsupported" | "recording_not_found" | "recording_conflict" | "recording_already_active" | "recording_invalid_state" | "recording_failed" | "dialog_open" | "navigation_pending" | "page_unresponsive" | "navigation_timeout" | "no_dialog" | "action_timeout" | "launch_failed" | "chrome_not_found" | "invalid_url" | "result_too_large" | "decode_failed" | "action_failed" | "input_state" | "unsupported_input" | "invalid_input_value" | "target_unavailable" | "target_stale" | "target_crashed" | "ambiguous_target" | "actionability_changed" | "history_unavailable" | "expectation_required" | "expectation_already_satisfied" | "invalid_expectation" | "invalid_timeout" | "invalid_argument" | "ambiguous_destination" | "navigation_failed" | "navigation_aborted" | "value_mismatch" | "download_busy" | "download_unsupported" | "unsupported" | "precondition_failed" | "busy" | "invalid_state" | "cleanup_uncertain" | "transport" | "serialization" | "io" | "patching" | "no_browser_open" | "no_active_tab" | "session_unavailable" | "invalid_input" | "unknown_command" | "feature_unavailable" | "unsupported_operation" | "transport_error" | "eoka_error" | "daemon_busy" | "daemon_unresponsive" | "reply_timeout" | "frame_transport_error" | "session_mode_conflict" | "session_configuration_conflict" | "caller_left" | "batch_error" | "agent_error" | "observation_transport_error" | "operation_pending" | "not_dispatched" | "outcome_unknown" | "operation_transport_error" | "operation_error" | "invalid_action" | "runtime_interrupted" | "cleanup_failed" | "network_recorder_failed" | "network_recorder_idle" | "network_entry_not_found" | "network_wait_timeout" | "intercept_rule_not_found" | "file_url_blocked" | "path_not_allowed" | "state_file_unreadable" | "wasm_memory_unavailable" | "fetch_failed" | "fetch_binary_body" | "fetch_body_truncated" | "file_start" | "file_stop" | "file_read" | "file_write" | "file_flush" | "file_close" | "file_publish" | "file_cancel" | "file_disconnect" | "download_admission_failed" | "download_canceled" | "download_cleanup_failed" | "download_destination_exists" | "download_event_loss" | "download_failed" | "download_interrupted" | "download_invalid_event" | "download_invalid_file" | "download_io_error" | "download_multiple_files" | "download_no_space" | "download_not_found" | "download_not_started" | "download_owned_elsewhere" | "download_setup_canceled" | "download_setup_failed" | "download_size_mismatch" | "download_store_failed" | "download_target_disabled" | "download_target_hidden" | "download_target_not_found" | "download_target_resolution_failed" | "download_target_stale" | "download_transport_error" | "download_trigger_failed" | "download_wait_busy" | "download_wait_timeout" | "datadome_blocked" | "datadome_ip_banned" | "datadome_failed" | "datadome_timeout" | "datadome_browser_error" | "datadome_puzzle_error" | "datadome_cleanup_failed" | "datadome_interception_unavailable" | "datadome_transport_error");

export type DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");

export type ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");

export type ErrorData = { "blocker"?: (ErrorData__PageBlocker | null); "cdp"?: (ErrorData__CdpErrorDetail | null); "detail"?: (ErrorData__ErrorDetail | null); "operation_id"?: (string | null); "partialPath"?: (string | null); "path"?: (string | null); "receipt"?: (ErrorData__ActionReceipt | null); "recording"?: (ErrorData__RecordingRecord | null); "recordingId"?: (string | null); "result"?: unknown; "source"?: (ErrorData__ServerError | null); };
export type ErrorData__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type ErrorData__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": ErrorData__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": ErrorData__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type ErrorData__ActionStatus = ("not_attempted" | "may_have_executed");
export type ErrorData__Artifact = { "bytes": number; "container"?: (ErrorData__ArtifactContainer | null); "mimeType": string; "path": string; };
export type ErrorData__ArtifactContainer = "mp4";
export type ErrorData__CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };
export type ErrorData__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type ErrorData__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type ErrorData__ErrorContext = { "action_status"?: (ErrorData__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (ErrorData__PageContext | null); "phase"?: (string | null); };
export type ErrorData__ErrorDetail = { "code": string; "context"?: (ErrorData__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type ErrorData__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ErrorData__PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });
export type ErrorData__PageContext = { "frames"?: Array<ErrorData__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ErrorData__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": ErrorData__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": ErrorData__RecordingFailureStage; };
export type ErrorData__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type ErrorData__RecordingRecord = { "artifact"?: (ErrorData__Artifact | null); "durationMs"?: (number | null); "failure"?: (ErrorData__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": ErrorData__RecordingState; };
export type ErrorData__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");
export type ErrorData__ServerError = { "code": ErrorData__ErrorCode; "data"?: (ErrorData | null); "message": string; };

export type ErrorDetail = { "code": string; "context"?: (ErrorDetail__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type ErrorDetail__ActionStatus = ("not_attempted" | "may_have_executed");
export type ErrorDetail__ErrorContext = { "action_status"?: (ErrorDetail__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (ErrorDetail__PageContext | null); "phase"?: (string | null); };
export type ErrorDetail__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ErrorDetail__PageContext = { "frames"?: Array<ErrorDetail__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": Expectation__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": Expectation__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": Expectation__LocatorSpec; } | { "kind": "hidden"; "target": Expectation__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": Expectation__LocatorSpec; "value": string; } | { "kind": "value"; "target": Expectation__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": Expectation__LocatorSpec; } | { "kind": "selected"; "target": Expectation__LocatorSpec; "values": Array<string>; });
export type Expectation__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": Expectation__LocatorQuery; };
export type Expectation__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type Expectation__LocatorSpec = (string | Expectation__LocatorObject);

export type HelloParams = { "protocol": HelloParams__ProtocolVersion; };
export type HelloParams__ProtocolVersion = { "major": number; "minor": number; };

export type HelloResult = { "capabilities": Array<string>; "coreVersion": string; "limits": HelloResult__TransportLimits; "methods": Array<string>; "protocol": HelloResult__ProtocolVersion; "serverVersion": string; };
export type HelloResult__ProtocolVersion = { "major": number; "minor": number; };
export type HelloResult__TransportLimits = { "maxInFlight": number; "maxMessageBytes": number; };

export type InputMode = ("sequential" | "bulk" | "human");

export type LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });

export type LocatorSpec = (string | LocatorSpec__LocatorObject);
export type LocatorSpec__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": LocatorSpec__LocatorQuery; };
export type LocatorSpec__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });

export type OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (OperationRecord__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": OperationRecord__ActionOutcome; "preparation_intent": boolean; "receipt"?: (OperationRecord__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": OperationRecord__OperationState; "target_id": string; };
export type OperationRecord__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type OperationRecord__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": OperationRecord__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": OperationRecord__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type OperationRecord__ActionStatus = ("not_attempted" | "may_have_executed");
export type OperationRecord__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type OperationRecord__ErrorContext = { "action_status"?: (OperationRecord__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (OperationRecord__PageContext | null); "phase"?: (string | null); };
export type OperationRecord__ErrorDetail = { "code": string; "context"?: (OperationRecord__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type OperationRecord__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type OperationRecord__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type OperationRecord__PageContext = { "frames"?: Array<OperationRecord__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type OperationState = ("running" | "finished" | "interrupted" | "expired");

export type PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });

export type ProtocolVersion = { "major": number; "minor": number; };

export type RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": RecordingFailure__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": RecordingFailure__RecordingFailureStage; };
export type RecordingFailure__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type RecordingFailure__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");

export type RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");

export type RecordingIdParams = { "recordingId": string; };

export type RecordingRecord = { "artifact"?: (RecordingRecord__Artifact | null); "durationMs"?: (number | null); "failure"?: (RecordingRecord__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": RecordingRecord__RecordingState; };
export type RecordingRecord__Artifact = { "bytes": number; "container"?: (RecordingRecord__ArtifactContainer | null); "mimeType": string; "path": string; };
export type RecordingRecord__ArtifactContainer = "mp4";
export type RecordingRecord__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type RecordingRecord__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": RecordingRecord__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": RecordingRecord__RecordingFailureStage; };
export type RecordingRecord__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type RecordingRecord__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type RecordingStartParams = { "fps"?: (number | null); "maxHeight"?: (number | null); "maxWidth"?: (number | null); "pageId": string; "path": string; "recordingId": string; };

export type RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type Request = { "id": number; "method": string; "params"?: unknown; };

export type Response = (({ "id": (number | null); "result": unknown; } & { "error"?: never; }) | ({ "error": Response__ServerError; "id": (number | null); } & { "result"?: never; }));
export type Response__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type Response__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": Response__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": Response__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type Response__ActionStatus = ("not_attempted" | "may_have_executed");
export type Response__Artifact = { "bytes": number; "container"?: (Response__ArtifactContainer | null); "mimeType": string; "path": string; };
export type Response__ArtifactContainer = "mp4";
export type Response__CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };
export type Response__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type Response__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type Response__ErrorContext = { "action_status"?: (Response__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (Response__PageContext | null); "phase"?: (string | null); };
export type Response__ErrorData = { "blocker"?: (Response__PageBlocker | null); "cdp"?: (Response__CdpErrorDetail | null); "detail"?: (Response__ErrorDetail | null); "operation_id"?: (string | null); "partialPath"?: (string | null); "path"?: (string | null); "receipt"?: (Response__ActionReceipt | null); "recording"?: (Response__RecordingRecord | null); "recordingId"?: (string | null); "result"?: unknown; "source"?: (Response__ServerError | null); };
export type Response__ErrorDetail = { "code": string; "context"?: (Response__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type Response__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type Response__PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });
export type Response__PageContext = { "frames"?: Array<Response__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type Response__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": Response__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": Response__RecordingFailureStage; };
export type Response__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type Response__RecordingRecord = { "artifact"?: (Response__Artifact | null); "durationMs"?: (number | null); "failure"?: (Response__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": Response__RecordingState; };
export type Response__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");
export type Response__ServerError = { "code": Response__ErrorCode; "data"?: (Response__ErrorData | null); "message": string; };

export type ScreenshotClip = { "height": number; "width": number; "x": number; "y": number; };

export type ScreenshotFormat = ("png" | "jpeg" | "webp");

export type ServerError = { "code": ServerError__ErrorCode; "data"?: (ServerError__ErrorData | null); "message": string; };
export type ServerError__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type ServerError__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": ServerError__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": ServerError__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type ServerError__ActionStatus = ("not_attempted" | "may_have_executed");
export type ServerError__Artifact = { "bytes": number; "container"?: (ServerError__ArtifactContainer | null); "mimeType": string; "path": string; };
export type ServerError__ArtifactContainer = "mp4";
export type ServerError__CdpErrorDetail = { "code"?: (number | null); "message": string; "method"?: (string | null); };
export type ServerError__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type ServerError__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type ServerError__ErrorContext = { "action_status"?: (ServerError__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (ServerError__PageContext | null); "phase"?: (string | null); };
export type ServerError__ErrorData = { "blocker"?: (ServerError__PageBlocker | null); "cdp"?: (ServerError__CdpErrorDetail | null); "detail"?: (ServerError__ErrorDetail | null); "operation_id"?: (string | null); "partialPath"?: (string | null); "path"?: (string | null); "receipt"?: (ServerError__ActionReceipt | null); "recording"?: (ServerError__RecordingRecord | null); "recordingId"?: (string | null); "result"?: unknown; "source"?: (ServerError | null); };
export type ServerError__ErrorDetail = { "code": string; "context"?: (ServerError__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type ServerError__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ServerError__PageBlocker = ({ "dialogType": string; "elapsedMs": number; "kind": "dialog"; "message": string; "url": string; } | { "elapsedMs": number; "kind": "navigation"; "url"?: (string | null); });
export type ServerError__PageContext = { "frames"?: Array<ServerError__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type ServerError__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": ServerError__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": ServerError__RecordingFailureStage; };
export type ServerError__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type ServerError__RecordingRecord = { "artifact"?: (ServerError__Artifact | null); "durationMs"?: (number | null); "failure"?: (ServerError__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": ServerError__RecordingState; };
export type ServerError__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type TransportLimits = { "maxInFlight": number; "maxMessageBytes": number; };

export type MethodActionsPerformParams = { "action": MethodActionsPerformParams__Action; "operation_id": string; "options"?: MethodActionsPerformParams__ActionOptions; "pageId": string; };
export type MethodActionsPerformParams__Action = ({ "delta": number; "kind": "history"; } | { "kind": "select_option"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "headers": Record<string, string>; "kind": "navigate_with_headers"; "url": string; } | { "dx": number; "dy": number; "kind": "drag"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "insert_text"; "text": string; } | { "kind": "select_text"; "target": MethodActionsPerformParams__LocatorSpec; "text": string; } | { "double"?: boolean; "human"?: boolean; "kind": "click"; "target": MethodActionsPerformParams__LocatorSpec; } | { "input_mode"?: MethodActionsPerformParams__InputMode; "kind": "fill"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "input_mode"?: MethodActionsPerformParams__InputMode; "kind": "type"; "target": MethodActionsPerformParams__LocatorSpec; "text": string; } | { "kind": "select"; "target": MethodActionsPerformParams__LocatorSpec; "values": Array<string>; } | { "files": Array<string>; "kind": "upload"; "target": MethodActionsPerformParams__LocatorSpec; } | { "key": string; "kind": "press_key"; } | { "kind": "submit"; "target": MethodActionsPerformParams__LocatorSpec; } | { "human"?: boolean; "kind": "hover"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "focus"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "scroll_into_view"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "navigate"; "referrer"?: (string | null); "url": string; } | { "kind": "reload"; } | { "kind": "back"; } | { "kind": "forward"; });
export type MethodActionsPerformParams__ActionOptions = { "destination"?: MethodActionsPerformParams__Destination; "expect"?: (MethodActionsPerformParams__Expectation | null); "missing_target_ms"?: number; "timeout_ms"?: number; "wait_for_target"?: boolean; };
export type MethodActionsPerformParams__Destination = ("current" | "new_tab" | "current_or_new");
export type MethodActionsPerformParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodActionsPerformParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodActionsPerformParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodActionsPerformParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodActionsPerformParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodActionsPerformParams__LocatorSpec; } | { "kind": "selected"; "target": MethodActionsPerformParams__LocatorSpec; "values": Array<string>; });
export type MethodActionsPerformParams__InputMode = ("sequential" | "bulk" | "human");
export type MethodActionsPerformParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodActionsPerformParams__LocatorQuery; };
export type MethodActionsPerformParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodActionsPerformParams__LocatorSpec = (string | MethodActionsPerformParams__LocatorObject);

export type MethodActionsPerformResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodActionsPerformResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodActionsPerformResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodActionsPerformResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodActionsPerformResult__OperationState; "target_id": string; };
export type MethodActionsPerformResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodActionsPerformResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodActionsPerformResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodActionsPerformResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodActionsPerformResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodActionsPerformResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodActionsPerformResult__ErrorContext = { "action_status"?: (MethodActionsPerformResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodActionsPerformResult__PageContext | null); "phase"?: (string | null); };
export type MethodActionsPerformResult__ErrorDetail = { "code": string; "context"?: (MethodActionsPerformResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodActionsPerformResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodActionsPerformResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodActionsPerformResult__PageContext = { "frames"?: Array<MethodActionsPerformResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodAgentObserveParams = { "cursor"?: (string | null); "max_controls"?: number; "name"?: (string | null); "pageId": string; "role"?: (string | null); "timeout_ms"?: number; };

export type MethodAgentObserveResult = { "controls": Array<MethodAgentObserveResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (MethodAgentObserveResult__PageContext | null); "tab_id": string; "tabs": Array<MethodAgentObserveResult__AgentTab>; "total_controls": number; "truncated": boolean; "warnings": Array<string>; };
export type MethodAgentObserveResult__AgentControl = { "checked"?: (boolean | null); "disabled": boolean; "editable": boolean; "expanded"?: (boolean | null); "focused": boolean; "frame"?: (string | null); "invalid": boolean; "name": string; "readonly": boolean; "required": boolean; "role": string; "target": string; "validation_message"?: (string | null); };
export type MethodAgentObserveResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type MethodAgentObserveResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodAgentObserveResult__PageContext = { "frames"?: Array<MethodAgentObserveResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodAgentStepParams = { "action": MethodAgentStepParams__AgentAction; "action_timeout_ms"?: (number | null); "destination"?: MethodAgentStepParams__Destination; "expect"?: (MethodAgentStepParams__Expectation | null); "max_controls"?: number; "mode"?: MethodAgentStepParams__AgentMode; "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: number; };
export type MethodAgentStepParams__AgentAction = ({ "kind": "click"; "target": string; } | { "input_mode"?: MethodAgentStepParams__InputMode; "kind": "fill"; "target": string; "value": string; } | { "input_mode"?: MethodAgentStepParams__InputMode; "kind": "type"; "target": string; "text": string; } | { "kind": "focus"; "target": string; } | { "kind": "select"; "target": string; "value": string; } | { "kind": "hover"; "target": string; } | { "kind": "scroll_into_view"; "target": string; } | { "key": string; "kind": "press_key"; } | { "kind": "navigate"; "url": string; } | { "kind": "back"; } | { "kind": "forward"; });
export type MethodAgentStepParams__AgentMode = ("explore" | "verify");
export type MethodAgentStepParams__Destination = ("current" | "new_tab" | "current_or_new");
export type MethodAgentStepParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodAgentStepParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodAgentStepParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodAgentStepParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodAgentStepParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodAgentStepParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodAgentStepParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodAgentStepParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodAgentStepParams__LocatorSpec; } | { "kind": "selected"; "target": MethodAgentStepParams__LocatorSpec; "values": Array<string>; });
export type MethodAgentStepParams__InputMode = ("sequential" | "bulk" | "human");
export type MethodAgentStepParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodAgentStepParams__LocatorQuery; };
export type MethodAgentStepParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodAgentStepParams__LocatorSpec = (string | MethodAgentStepParams__LocatorObject);

export type MethodAgentStepResult = { "observation"?: (MethodAgentStepResult__AgentObservation | null); "observation_error"?: (string | null); "operation"?: (MethodAgentStepResult__OperationRecord | null); "operation_error"?: (MethodAgentStepResult__ErrorDetail | null); "operation_id": string; "status": MethodAgentStepResult__OperationStatus; };
export type MethodAgentStepResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodAgentStepResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodAgentStepResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodAgentStepResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodAgentStepResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodAgentStepResult__AgentControl = { "checked"?: (boolean | null); "disabled": boolean; "editable": boolean; "expanded"?: (boolean | null); "focused": boolean; "frame"?: (string | null); "invalid": boolean; "name": string; "readonly": boolean; "required": boolean; "role": string; "target": string; "validation_message"?: (string | null); };
export type MethodAgentStepResult__AgentObservation = { "controls": Array<MethodAgentStepResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (MethodAgentStepResult__PageContext | null); "tab_id": string; "tabs": Array<MethodAgentStepResult__AgentTab>; "total_controls": number; "truncated": boolean; "warnings": Array<string>; };
export type MethodAgentStepResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type MethodAgentStepResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodAgentStepResult__ErrorContext = { "action_status"?: (MethodAgentStepResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodAgentStepResult__PageContext | null); "phase"?: (string | null); };
export type MethodAgentStepResult__ErrorDetail = { "code": string; "context"?: (MethodAgentStepResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodAgentStepResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodAgentStepResult__OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (MethodAgentStepResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodAgentStepResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodAgentStepResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodAgentStepResult__OperationState; "target_id": string; };
export type MethodAgentStepResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodAgentStepResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodAgentStepResult__PageContext = { "frames"?: Array<MethodAgentStepResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodBackParams = { "expect"?: (MethodBackParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); };
export type MethodBackParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodBackParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodBackParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodBackParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodBackParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodBackParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodBackParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodBackParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodBackParams__LocatorSpec; } | { "kind": "selected"; "target": MethodBackParams__LocatorSpec; "values": Array<string>; });
export type MethodBackParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodBackParams__LocatorQuery; };
export type MethodBackParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodBackParams__LocatorSpec = (string | MethodBackParams__LocatorObject);

export type MethodBackResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodBackResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodBackResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodBackResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodBackResult__OperationState; "status": MethodBackResult__OperationStatus; "target_id": string; };
export type MethodBackResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodBackResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodBackResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodBackResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodBackResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodBackResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodBackResult__ErrorContext = { "action_status"?: (MethodBackResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodBackResult__PageContext | null); "phase"?: (string | null); };
export type MethodBackResult__ErrorDetail = { "code": string; "context"?: (MethodBackResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodBackResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodBackResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodBackResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodBackResult__PageContext = { "frames"?: Array<MethodBackResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodBrowserCloseParams = Record<string, never>;

export type MethodBrowserCloseResult = Record<string, never>;

export type MethodBrowserCloseTabParams = { "pageId": string; };

export type MethodBrowserCloseTabResult = { "cleanupError"?: (string | null); };

export type MethodBrowserConnectParams = { "autoSolveCloudflare"?: (MethodBrowserConnectParams__CloudflareAutoSolve | null); "wsEndpoint": string; };
export type MethodBrowserConnectParams__CloudflareAutoSolve = { "intervalMs"?: number; "timeoutMs"?: number; };

export type MethodBrowserConnectResult = { "browserVersion": string; "ownership": MethodBrowserConnectResult__BrowserOwnership; };
export type MethodBrowserConnectResult__BrowserOwnership = ("owned" | "borrowed");

export type MethodBrowserLaunchParams = { "aggressiveCdpEvasion"?: boolean; "autoSolveCloudflare"?: (MethodBrowserLaunchParams__CloudflareAutoSolve | null); "deviceScaleFactor"?: (number | null); "executablePath"?: (string | null); "extraArgs"?: Array<string>; "geoAlign"?: boolean; "headless"?: boolean; "proxy"?: (MethodBrowserLaunchParams__ProxyParams | null); "runtimeDir"?: (string | null); "sandbox"?: boolean; "timezone"?: (string | null); "userAgent"?: (string | null); "userDataDir"?: (string | null); "viewportHeight"?: (number | null); "viewportWidth"?: (number | null); };
export type MethodBrowserLaunchParams__CloudflareAutoSolve = { "intervalMs"?: number; "timeoutMs"?: number; };
export type MethodBrowserLaunchParams__ProxyParams = { "password"?: (string | null); "server": string; "username"?: (string | null); };

export type MethodBrowserLaunchResult = { "browserVersion": string; "ownership": MethodBrowserLaunchResult__BrowserOwnership; };
export type MethodBrowserLaunchResult__BrowserOwnership = ("owned" | "borrowed");

export type MethodBrowserNewPageParams = { "url"?: (string | null); };

export type MethodBrowserNewPageResult = { "pageId": string; };

export type MethodBrowserTabsParams = Record<string, never>;

export type MethodBrowserTabsResult = { "tabs": Array<MethodBrowserTabsResult__Tab>; };
export type MethodBrowserTabsResult__Tab = { "id": string; "title": string; "url": string; };

export type MethodCaptchaDatadomeParams = { "max_attempts"?: number; "pageId": string; "timeout_ms"?: number; };

export type MethodCaptchaDatadomeResult = { "elapsed_ms": number; "outcome": MethodCaptchaDatadomeResult__DataDomeOutcome; "tab_id": string; };
export type MethodCaptchaDatadomeResult__DataDomeOutcome = ("challenge_cleared" | "not_present" | "blocked" | "ip_banned" | "failed");

export type MethodCaptchaDetectParams = { "pageId": string; };

export type MethodCaptchaDetectResult = { "detected": boolean; "sitekey"?: (string | null); "type"?: (string | null); };

export type MethodCaptchaInjectParams = { "callback"?: (string | null); "captcha_type"?: string; "click_after"?: (string | null); "pageId": string; "token": string; };

export type MethodCaptchaInjectResult = { "callbacks": Array<string>; "click_after"?: (MethodCaptchaInjectResult__ClickAfter | null); "created": Array<string>; "errors": Array<string>; "kind": string; "next_action"?: (string | null); "solverUserAgent"?: (string | null); "updated_count": number; };
export type MethodCaptchaInjectResult__ClickAfter = { "clicked": string; "target": string; };

export type MethodCaptchaTurnstileParams = { "pageId": string; "timeout_ms"?: number; };

export type MethodCaptchaTurnstileResult = { "clicks": number; "elapsed_ms": number; "tab_id": string; };

export type MethodClearCookiesParams = { "pageId": string; };

export type MethodClearCookiesResult = string;

export type MethodClickParams = { "expect"?: (MethodClickParams__Expectation | null); "intercept_nav"?: (MethodClickParams__NavIntercept | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodClickParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodClickParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodClickParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodClickParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodClickParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodClickParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodClickParams__LocatorSpec; } | { "kind": "selected"; "target": MethodClickParams__LocatorSpec; "values": Array<string>; });
export type MethodClickParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodClickParams__LocatorQuery; };
export type MethodClickParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodClickParams__LocatorSpec = (string | MethodClickParams__LocatorObject);
export type MethodClickParams__NavIntercept = ("block" | "allow");

export type MethodClickResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodClickResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodClickResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodClickResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodClickResult__OperationState; "status": MethodClickResult__OperationStatus; "target_id": string; };
export type MethodClickResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodClickResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodClickResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodClickResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodClickResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodClickResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodClickResult__ErrorContext = { "action_status"?: (MethodClickResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodClickResult__PageContext | null); "phase"?: (string | null); };
export type MethodClickResult__ErrorDetail = { "code": string; "context"?: (MethodClickResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodClickResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodClickResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodClickResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodClickResult__PageContext = { "frames"?: Array<MethodClickResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodClickShadowParams = { "frame_id"?: (string | null); "pageId": string; "selector": string; "timeout_ms"?: number; };

export type MethodClickShadowResult = { "frame_id": string; "selector": string; "x": number; "y": number; };

export type MethodCloneFromParams = { "pageId": string; "source": string; "to"?: (string | null); };

export type MethodCloneFromResult = string;

export type MethodConsoleParams = { "clear"?: boolean; "level"?: (string | null); "pageId": string; };

export type MethodConsoleResult = Array<MethodConsoleResult__ConsoleEntry>;
export type MethodConsoleResult__ConsoleEntry = { "level": MethodConsoleResult__ConsoleLevel; "text": string; "ts": number; };
export type MethodConsoleResult__ConsoleLevel = ("log" | "warn" | "error" | "info" | "debug");

export type MethodContentParams = { "pageId": string; };

export type MethodContentResult = string;

export type MethodCookiesParams = { "pageId": string; };

export type MethodCookiesResult = Array<MethodCookiesResult__Cookie>;
export type MethodCookiesResult__Cookie = { "domain": string; "expires"?: (number | null); "httpOnly": boolean; "name": string; "partitionKey"?: (MethodCookiesResult__CookiePartition | null); "path": string; "sameSite"?: (string | null); "secure": boolean; "value": string; };
export type MethodCookiesResult__CookiePartition = { "hasCrossSiteAncestor"?: boolean; "topLevelSite": string; };

export type MethodDeleteCookieParams = { "domain"?: (string | null); "name": string; "pageId": string; };

export type MethodDeleteCookieResult = string;

export type MethodDialogAcceptParams = { "pageId": string; "prompt_text"?: (string | null); };

export type MethodDialogAcceptResult = string;

export type MethodDialogDismissParams = { "pageId": string; };

export type MethodDialogDismissResult = string;

export type MethodDoubleClickParams = { "expect"?: (MethodDoubleClickParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodDoubleClickParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodDoubleClickParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodDoubleClickParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodDoubleClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodDoubleClickParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodDoubleClickParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodDoubleClickParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodDoubleClickParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodDoubleClickParams__LocatorSpec; } | { "kind": "selected"; "target": MethodDoubleClickParams__LocatorSpec; "values": Array<string>; });
export type MethodDoubleClickParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodDoubleClickParams__LocatorQuery; };
export type MethodDoubleClickParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodDoubleClickParams__LocatorSpec = (string | MethodDoubleClickParams__LocatorObject);

export type MethodDoubleClickResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodDoubleClickResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodDoubleClickResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodDoubleClickResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodDoubleClickResult__OperationState; "status": MethodDoubleClickResult__OperationStatus; "target_id": string; };
export type MethodDoubleClickResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodDoubleClickResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodDoubleClickResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodDoubleClickResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodDoubleClickResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDoubleClickResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodDoubleClickResult__ErrorContext = { "action_status"?: (MethodDoubleClickResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDoubleClickResult__PageContext | null); "phase"?: (string | null); };
export type MethodDoubleClickResult__ErrorDetail = { "code": string; "context"?: (MethodDoubleClickResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDoubleClickResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDoubleClickResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodDoubleClickResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodDoubleClickResult__PageContext = { "frames"?: Array<MethodDoubleClickResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodDownloadCancelParams = { "id": string; "pageId": string; };

export type MethodDownloadCancelResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadCancelResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadCancelResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadCancelResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadCancelResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadCancelResult__ErrorContext = { "action_status"?: (MethodDownloadCancelResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadCancelResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadCancelResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadCancelResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadCancelResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadCancelResult__PageContext = { "frames"?: Array<MethodDownloadCancelResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodDownloadGetParams = { "id": string; "pageId": string; };

export type MethodDownloadGetResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadGetResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadGetResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadGetResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadGetResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadGetResult__ErrorContext = { "action_status"?: (MethodDownloadGetResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadGetResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadGetResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadGetResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadGetResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadGetResult__PageContext = { "frames"?: Array<MethodDownloadGetResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodDownloadListParams = { "pageId": string; };

export type MethodDownloadListResult = Array<MethodDownloadListResult__DownloadRecord>;
export type MethodDownloadListResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadListResult__DownloadRecord = { "created_at_ms": number; "error"?: (MethodDownloadListResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadListResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadListResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadListResult__ErrorContext = { "action_status"?: (MethodDownloadListResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadListResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadListResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadListResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadListResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadListResult__PageContext = { "frames"?: Array<MethodDownloadListResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodDownloadStartParams = { "click"?: (string | null); "expect_bytes"?: (number | null); "operation_id"?: (string | null); "output": string; "pageId": string; "start_timeout_ms"?: number; "url"?: (string | null); };

export type MethodDownloadStartResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadStartResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadStartResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadStartResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadStartResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadStartResult__ErrorContext = { "action_status"?: (MethodDownloadStartResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadStartResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadStartResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadStartResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadStartResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadStartResult__PageContext = { "frames"?: Array<MethodDownloadStartResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodDownloadWaitParams = { "id": string; "pageId": string; "timeout_ms"?: number; };

export type MethodDownloadWaitResult = { "completion"?: (string | null); "created_at_ms": number; "error"?: (MethodDownloadWaitResult__ErrorDetail | null); "id": string; "native_complete"?: boolean; "native_guid"?: (string | null); "output": string; "published_path"?: (string | null); "received_bytes": number; "sha256"?: (string | null); "source_url"?: (string | null); "staging_path"?: (string | null); "state": MethodDownloadWaitResult__DownloadState; "suggested_filename"?: (string | null); "tab_id": string; "total_bytes"?: (number | null); "updated_at_ms": number; };
export type MethodDownloadWaitResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodDownloadWaitResult__DownloadState = ("pending" | "downloading" | "verifying" | "completed" | "canceled" | "failed");
export type MethodDownloadWaitResult__ErrorContext = { "action_status"?: (MethodDownloadWaitResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodDownloadWaitResult__PageContext | null); "phase"?: (string | null); };
export type MethodDownloadWaitResult__ErrorDetail = { "code": string; "context"?: (MethodDownloadWaitResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodDownloadWaitResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodDownloadWaitResult__PageContext = { "frames"?: Array<MethodDownloadWaitResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodDumpStorageParams = { "pageId": string; };

export type MethodDumpStorageResult = { "localStorage": Record<string, string>; "sessionStorage": Record<string, string>; };

export type MethodEmulateParams = { "desktop"?: boolean; "dpr"?: number; "height"?: number; "pageId": string; "reset"?: boolean; "width"?: number; };

export type MethodEmulateResult = (MethodEmulateResult__Viewport | string);
export type MethodEmulateResult__Viewport = { "dpr": number; "height": number; "mobile": boolean; "width": number; };

export type MethodErrorsParams = { "clear"?: boolean; "pageId": string; };

export type MethodErrorsResult = Array<MethodErrorsResult__PageError>;
export type MethodErrorsResult__PageError = { "col": number; "line": number; "message": string; "source": string; "stack": string; "ts": number; };

export type MethodEvalParams = { "arguments"?: Array<unknown>; "code"?: (string | null); "file"?: (string | null); "function"?: boolean; "json"?: boolean; "max_size"?: (number | null); "no_await"?: boolean; "pageId": string; "raw"?: boolean; };

export type MethodEvalResult = unknown;

export type MethodExecParams = { "arguments"?: Array<unknown>; "code"?: (string | null); "file"?: (string | null); "function"?: boolean; "json"?: boolean; "max_size"?: (number | null); "no_await"?: boolean; "pageId": string; "raw"?: boolean; };

export type MethodExecResult = string;

export type MethodExistsParams = { "pageId": string; "selector": string; };

export type MethodExistsResult = { "exists": boolean; };

export type MethodFakeCameraParams = { "file": string; "loop_video"?: boolean; "pageId": string; };

export type MethodFakeCameraResult = string;

export type MethodFetchParams = { "body"?: (string | null); "body_only"?: boolean; "headers"?: unknown; "max_body"?: (number | null); "method"?: (string | null); "pageId": string; "redirect"?: (string | null); "url": string; };

export type MethodFetchResult = (string | MethodFetchResult__FetchedResponse);
export type MethodFetchResult__FetchedResponse = { "body": string; "bodyOmitted"?: (string | null); "bytesRead": number; "headers": Record<string, string>; "redirected": boolean; "status": number; "statusText": string; "truncated": boolean; "type": string; "url": string; };

export type MethodFillParams = { "expect"?: (MethodFillParams__Expectation | null); "input_mode"?: MethodFillParams__InputMode; "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); "value": string; };
export type MethodFillParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodFillParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodFillParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodFillParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodFillParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodFillParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodFillParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodFillParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodFillParams__LocatorSpec; } | { "kind": "selected"; "target": MethodFillParams__LocatorSpec; "values": Array<string>; });
export type MethodFillParams__InputMode = ("sequential" | "bulk" | "human");
export type MethodFillParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodFillParams__LocatorQuery; };
export type MethodFillParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodFillParams__LocatorSpec = (string | MethodFillParams__LocatorObject);

export type MethodFillResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodFillResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodFillResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodFillResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodFillResult__OperationState; "status": MethodFillResult__OperationStatus; "target_id": string; };
export type MethodFillResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodFillResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodFillResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodFillResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodFillResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodFillResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodFillResult__ErrorContext = { "action_status"?: (MethodFillResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodFillResult__PageContext | null); "phase"?: (string | null); };
export type MethodFillResult__ErrorDetail = { "code": string; "context"?: (MethodFillResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodFillResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodFillResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodFillResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodFillResult__PageContext = { "frames"?: Array<MethodFillResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodFindParams = { "pageId": string; "text": string; };

export type MethodFindResult = string;

export type MethodForwardParams = { "expect"?: (MethodForwardParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); };
export type MethodForwardParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodForwardParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodForwardParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodForwardParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodForwardParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodForwardParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodForwardParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodForwardParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodForwardParams__LocatorSpec; } | { "kind": "selected"; "target": MethodForwardParams__LocatorSpec; "values": Array<string>; });
export type MethodForwardParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodForwardParams__LocatorQuery; };
export type MethodForwardParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodForwardParams__LocatorSpec = (string | MethodForwardParams__LocatorObject);

export type MethodForwardResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodForwardResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodForwardResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodForwardResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodForwardResult__OperationState; "status": MethodForwardResult__OperationStatus; "target_id": string; };
export type MethodForwardResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodForwardResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodForwardResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodForwardResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodForwardResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodForwardResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodForwardResult__ErrorContext = { "action_status"?: (MethodForwardResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodForwardResult__PageContext | null); "phase"?: (string | null); };
export type MethodForwardResult__ErrorDetail = { "code": string; "context"?: (MethodForwardResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodForwardResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodForwardResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodForwardResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodForwardResult__PageContext = { "frames"?: Array<MethodForwardResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodFrameEvalParams = { "code"?: (string | null); "file"?: (string | null); "frame": string; "pageId": string; };

export type MethodFrameEvalResult = string;

export type MethodFramesParams = { "pageId": string; };

export type MethodFramesResult = Array<MethodFramesResult__FrameSummary>;
export type MethodFramesResult__FrameSummary = { "id": string; "name"?: (string | null); "url": string; };

export type MethodGetAttributeParams = { "name": string; "pageId": string; "selector": string; };

export type MethodGetAttributeResult = { "value"?: (string | null); };

export type MethodGetTextParams = { "pageId": string; "selector": string; };

export type MethodGetTextResult = string;

export type MethodHeadersParams = { "headers_json": string; "pageId": string; };

export type MethodHeadersResult = string;

export type MethodHoverParams = { "expect"?: (MethodHoverParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodHoverParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodHoverParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodHoverParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodHoverParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodHoverParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodHoverParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodHoverParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodHoverParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodHoverParams__LocatorSpec; } | { "kind": "selected"; "target": MethodHoverParams__LocatorSpec; "values": Array<string>; });
export type MethodHoverParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodHoverParams__LocatorQuery; };
export type MethodHoverParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodHoverParams__LocatorSpec = (string | MethodHoverParams__LocatorObject);

export type MethodHoverResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodHoverResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodHoverResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodHoverResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodHoverResult__OperationState; "status": MethodHoverResult__OperationStatus; "target_id": string; };
export type MethodHoverResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodHoverResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodHoverResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodHoverResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodHoverResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodHoverResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodHoverResult__ErrorContext = { "action_status"?: (MethodHoverResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodHoverResult__PageContext | null); "phase"?: (string | null); };
export type MethodHoverResult__ErrorDetail = { "code": string; "context"?: (MethodHoverResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodHoverResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodHoverResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodHoverResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodHoverResult__PageContext = { "frames"?: Array<MethodHoverResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodInfoParams = { "pageId": string; };

export type MethodInfoResult = { "title": string; "url": string; };

export type MethodInterceptAddParams = { "capture"?: (string | null); "pageId": string; "respond"?: (string | null); "status"?: number; "url_pattern": string; };

export type MethodInterceptAddResult = string;

export type MethodInterceptListParams = { "pageId": string; };

export type MethodInterceptListResult = Array<MethodInterceptListResult__InterceptRuleSummary>;
export type MethodInterceptListResult__InterceptRuleSummary = { "capture"?: (string | null); "id": number; "pattern": string; "respond"?: (string | null); "status": number; };

export type MethodInterceptLogParams = { "clear"?: boolean; "pageId": string; };

export type MethodInterceptLogResult = Array<MethodInterceptLogResult__InterceptLogRecord>;
export type MethodInterceptLogResult__InterceptLogRecord = { "action": string; "has_body": boolean; "method": string; "network_entry_id"?: (number | null); "network_id"?: (string | null); "rule_id": number; "session_id"?: (string | null); "url": string; };

export type MethodInterceptRemoveParams = { "id": string; "pageId": string; };

export type MethodInterceptRemoveResult = string;

export type MethodJsAllowParams = { "domain": string; "pageId": string; };

export type MethodJsAllowResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsAllowResult__ScriptMode; };
export type MethodJsAllowResult__ScriptMode = ("allow-all" | "block-all");

export type MethodJsBlockParams = { "domain": string; "pageId": string; };

export type MethodJsBlockResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsBlockResult__ScriptMode; };
export type MethodJsBlockResult__ScriptMode = ("allow-all" | "block-all");

export type MethodJsListParams = { "pageId": string; };

export type MethodJsListResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsListResult__ScriptMode; };
export type MethodJsListResult__ScriptMode = ("allow-all" | "block-all");

export type MethodJsModeParams = { "mode": string; "pageId": string; };

export type MethodJsModeResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsModeResult__ScriptMode; };
export type MethodJsModeResult__ScriptMode = ("allow-all" | "block-all");

export type MethodJsRemoveParams = { "domain": string; "pageId": string; };

export type MethodJsRemoveResult = { "allow": Array<string>; "block": Array<string>; "mode": MethodJsRemoveResult__ScriptMode; };
export type MethodJsRemoveResult__ScriptMode = ("allow-all" | "block-all");

export type MethodKeyParams = { "expect"?: (MethodKeyParams__Expectation | null); "key": string; "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); };
export type MethodKeyParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodKeyParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodKeyParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodKeyParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodKeyParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodKeyParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodKeyParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodKeyParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodKeyParams__LocatorSpec; } | { "kind": "selected"; "target": MethodKeyParams__LocatorSpec; "values": Array<string>; });
export type MethodKeyParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodKeyParams__LocatorQuery; };
export type MethodKeyParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodKeyParams__LocatorSpec = (string | MethodKeyParams__LocatorObject);

export type MethodKeyResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodKeyResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodKeyResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodKeyResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodKeyResult__OperationState; "status": MethodKeyResult__OperationStatus; "target_id": string; };
export type MethodKeyResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodKeyResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodKeyResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodKeyResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodKeyResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodKeyResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodKeyResult__ErrorContext = { "action_status"?: (MethodKeyResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodKeyResult__PageContext | null); "phase"?: (string | null); };
export type MethodKeyResult__ErrorDetail = { "code": string; "context"?: (MethodKeyResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodKeyResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodKeyResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodKeyResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodKeyResult__PageContext = { "frames"?: Array<MethodKeyResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodKeyDownParams = { "key": string; "pageId": string; };

export type MethodKeyDownResult = string;

export type MethodKeyUpParams = { "key": string; "pageId": string; };

export type MethodKeyUpResult = string;

export type MethodLoadStateParams = { "no_navigate"?: boolean; "pageId": string; "path": string; };

export type MethodLoadStateResult = string;

export type MethodMouseDownParams = { "button": MethodMouseDownParams__MouseButton; "pageId": string; "x": number; "y": number; };
export type MethodMouseDownParams__MouseButton = ("left" | "middle" | "right" | "back" | "forward");

export type MethodMouseDownResult = string;

export type MethodMouseMoveParams = { "pageId": string; "x": number; "y": number; };

export type MethodMouseMoveResult = string;

export type MethodMouseUpParams = { "button": MethodMouseUpParams__MouseButton; "pageId": string; "x": number; "y": number; };
export type MethodMouseUpParams__MouseButton = ("left" | "middle" | "right" | "back" | "forward");

export type MethodMouseUpResult = string;

export type MethodNetworkClearParams = { "pageId": string; };

export type MethodNetworkClearResult = { "cleared": boolean; "meta": MethodNetworkClearResult__NetworkMeta; };
export type MethodNetworkClearResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

export type MethodNetworkExportParams = { "format"?: string; "pageId": string; "path": string; "settle_ms"?: (number | null); };

export type MethodNetworkExportResult = { "body_omitted": number; "body_pending": number; "entries": number; "exported": number; "format": string; "meta": MethodNetworkExportResult__NetworkMeta; "path": string; "skipped_in_flight": number; "warnings": Array<string>; };
export type MethodNetworkExportResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

export type MethodNetworkLogParams = { "compact"?: boolean; "limit"?: (number | null); "method"?: (string | null); "pageId": string; "pattern"?: (string | null); "since"?: (number | null); "status"?: (number | null); };

export type MethodNetworkLogResult = { "count": number; "entries": Array<MethodNetworkLogResult__NetworkLogRow>; "filters": MethodNetworkLogResult__NetworkLogFilters; "meta": MethodNetworkLogResult__NetworkMeta; };
export type MethodNetworkLogResult__NetworkBodySummary = { "base64": boolean; "bytes": number; "omitted"?: (string | null); };
export type MethodNetworkLogResult__NetworkCompactEntry = { "complete": boolean; "id": number; "method": string; "status"?: (number | null); "url": string; };
export type MethodNetworkLogResult__NetworkLogEntry = { "complete": boolean; "duration_ms": number; "failed"?: (string | null); "id": number; "method": string; "request_body"?: (MethodNetworkLogResult__NetworkBodySummary | null); "resource_type"?: (string | null); "response_body"?: (MethodNetworkLogResult__NetworkBodySummary | null); "status"?: (number | null); "url": string; };
export type MethodNetworkLogResult__NetworkLogFilters = { "compact": boolean; "limit": number; "method"?: (string | null); "pattern"?: (string | null); "since"?: (number | null); "status"?: (number | null); };
export type MethodNetworkLogResult__NetworkLogRow = (MethodNetworkLogResult__NetworkLogEntry | MethodNetworkLogResult__NetworkCompactEntry);
export type MethodNetworkLogResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

export type MethodNetworkRecordStartParams = { "clear"?: boolean; "max_body_bytes"?: number; "no_bodies"?: boolean; "pageId": string; "patterns"?: Array<string>; };

export type MethodNetworkRecordStartResult = { "meta": MethodNetworkRecordStartResult__NetworkMeta; "status": MethodNetworkRecordStartResult__NetworkStatus; };
export type MethodNetworkRecordStartResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkRecordStartResult__NetworkStatus = { "active": boolean; "body_failed": number; "body_limit_bytes": number; "body_pending": number; "captured_body_bytes": number; "dropped_events": number; "entry_count": number; "in_flight": number; "lagged_events": number; "last_id": number; "next_since": number; "patterns": Array<string>; "per_body_limit_bytes": number; "session_id"?: (string | null); "started_at"?: (number | null); "target_id"?: (string | null); };

export type MethodNetworkRecordStatusParams = { "pageId": string; };

export type MethodNetworkRecordStatusResult = { "meta": MethodNetworkRecordStatusResult__NetworkMeta; "status": MethodNetworkRecordStatusResult__NetworkStatus; };
export type MethodNetworkRecordStatusResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkRecordStatusResult__NetworkStatus = { "active": boolean; "body_failed": number; "body_limit_bytes": number; "body_pending": number; "captured_body_bytes": number; "dropped_events": number; "entry_count": number; "in_flight": number; "lagged_events": number; "last_id": number; "next_since": number; "patterns": Array<string>; "per_body_limit_bytes": number; "session_id"?: (string | null); "started_at"?: (number | null); "target_id"?: (string | null); };

export type MethodNetworkRecordStopParams = { "pageId": string; };

export type MethodNetworkRecordStopResult = { "meta": MethodNetworkRecordStopResult__NetworkMeta; "status": MethodNetworkRecordStopResult__NetworkStatus; };
export type MethodNetworkRecordStopResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };
export type MethodNetworkRecordStopResult__NetworkStatus = { "active": boolean; "body_failed": number; "body_limit_bytes": number; "body_pending": number; "captured_body_bytes": number; "dropped_events": number; "entry_count": number; "in_flight": number; "lagged_events": number; "last_id": number; "next_since": number; "patterns": Array<string>; "per_body_limit_bytes": number; "session_id"?: (string | null); "started_at"?: (number | null); "target_id"?: (string | null); };

export type MethodNetworkShowParams = { "body"?: boolean; "id": number; "max_body"?: (number | null); "pageId": string; };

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

export type MethodNetworkWaitParams = { "include_existing"?: boolean; "method"?: (string | null); "pageId": string; "pattern"?: (string | null); "since"?: (number | null); "status"?: (number | null); "timeout"?: (number | null); };

export type MethodNetworkWaitResult = { "entry": MethodNetworkWaitResult__NetworkLogEntry; "matched": boolean; "meta": MethodNetworkWaitResult__NetworkMeta; };
export type MethodNetworkWaitResult__NetworkBodySummary = { "base64": boolean; "bytes": number; "omitted"?: (string | null); };
export type MethodNetworkWaitResult__NetworkLogEntry = { "complete": boolean; "duration_ms": number; "failed"?: (string | null); "id": number; "method": string; "request_body"?: (MethodNetworkWaitResult__NetworkBodySummary | null); "resource_type"?: (string | null); "response_body"?: (MethodNetworkWaitResult__NetworkBodySummary | null); "status"?: (number | null); "url": string; };
export type MethodNetworkWaitResult__NetworkMeta = { "active": boolean; "body_failed": number; "body_pending": number; "entry_count": number; "in_flight": number; "last_id": number; "namespace": string; "next_since": number; "suggested_commands": Array<string>; "warnings": Array<string>; };

export type MethodObserveParams = { "filter"?: (string | null); "max"?: (number | null); "pageId": string; "structured"?: boolean; };

export type MethodObserveResult = (string | MethodObserveResult__StructuredObservation);
export type MethodObserveResult__ElementBox = { "height": number; "width": number; "x": number; "y": number; };
export type MethodObserveResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodObserveResult__ObservedElement = { "bbox": MethodObserveResult__ElementBox; "checked": boolean; "disabled": boolean; "index": number; "input_type"?: (string | null); "placeholder"?: (string | null); "role"?: (string | null); "selector": string; "tag": string; "text": string; "value"?: (string | null); "visible": boolean; };
export type MethodObserveResult__PageContext = { "frames"?: Array<MethodObserveResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodObserveResult__StructuredObservation = { "elements": Array<MethodObserveResult__ObservedElement>; "page"?: (MethodObserveResult__PageContext | null); "text": string; };

export type MethodOpenParams = { "bypass_csp"?: boolean; "expect"?: (MethodOpenParams__Expectation | null); "headers"?: unknown; "inject_js"?: (string | null); "load_state"?: (string | null); "operation_id"?: (string | null); "pageId": string; "timeout_ms"?: (number | null); "url": string; "user_agent"?: (string | null); };
export type MethodOpenParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodOpenParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodOpenParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodOpenParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodOpenParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodOpenParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodOpenParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodOpenParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodOpenParams__LocatorSpec; } | { "kind": "selected"; "target": MethodOpenParams__LocatorSpec; "values": Array<string>; });
export type MethodOpenParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodOpenParams__LocatorQuery; };
export type MethodOpenParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodOpenParams__LocatorSpec = (string | MethodOpenParams__LocatorObject);

export type MethodOpenResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOpenResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOpenResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOpenResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOpenResult__OperationState; "status": MethodOpenResult__OperationStatus; "target_id": string; };
export type MethodOpenResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOpenResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodOpenResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOpenResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodOpenResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOpenResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOpenResult__ErrorContext = { "action_status"?: (MethodOpenResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOpenResult__PageContext | null); "phase"?: (string | null); };
export type MethodOpenResult__ErrorDetail = { "code": string; "context"?: (MethodOpenResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOpenResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOpenResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOpenResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodOpenResult__PageContext = { "frames"?: Array<MethodOpenResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodOperationsCancelParams = { "id": string; };

export type MethodOperationsCancelResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsCancelResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsCancelResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsCancelResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsCancelResult__OperationState; "target_id": string; };
export type MethodOperationsCancelResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsCancelResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodOperationsCancelResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsCancelResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodOperationsCancelResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsCancelResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsCancelResult__ErrorContext = { "action_status"?: (MethodOperationsCancelResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsCancelResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsCancelResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsCancelResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsCancelResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsCancelResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsCancelResult__PageContext = { "frames"?: Array<MethodOperationsCancelResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodOperationsGetParams = { "id": string; };

export type MethodOperationsGetResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsGetResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsGetResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsGetResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsGetResult__OperationState; "target_id": string; };
export type MethodOperationsGetResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsGetResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodOperationsGetResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsGetResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodOperationsGetResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsGetResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsGetResult__ErrorContext = { "action_status"?: (MethodOperationsGetResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsGetResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsGetResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsGetResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsGetResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsGetResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsGetResult__PageContext = { "frames"?: Array<MethodOperationsGetResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodOperationsListParams = { "before_ms"?: (number | null); "limit"?: (number | null); };

export type MethodOperationsListResult = Array<MethodOperationsListResult__OperationRecord>;
export type MethodOperationsListResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsListResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodOperationsListResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsListResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodOperationsListResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsListResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsListResult__ErrorContext = { "action_status"?: (MethodOperationsListResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsListResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsListResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsListResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsListResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsListResult__OperationRecord = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsListResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsListResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsListResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsListResult__OperationState; "target_id": string; };
export type MethodOperationsListResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsListResult__PageContext = { "frames"?: Array<MethodOperationsListResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodOperationsWaitParams = { "id": string; "timeout_ms"?: number; };

export type MethodOperationsWaitResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodOperationsWaitResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodOperationsWaitResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodOperationsWaitResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodOperationsWaitResult__OperationState; "target_id": string; };
export type MethodOperationsWaitResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodOperationsWaitResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodOperationsWaitResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodOperationsWaitResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodOperationsWaitResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodOperationsWaitResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodOperationsWaitResult__ErrorContext = { "action_status"?: (MethodOperationsWaitResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodOperationsWaitResult__PageContext | null); "phase"?: (string | null); };
export type MethodOperationsWaitResult__ErrorDetail = { "code": string; "context"?: (MethodOperationsWaitResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodOperationsWaitResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodOperationsWaitResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodOperationsWaitResult__PageContext = { "frames"?: Array<MethodOperationsWaitResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodPageCaptureStateParams = { "pageId": string; };

export type MethodPageCaptureStateResult = { "state": MethodPageCaptureStateResult__BrowserState; };
export type MethodPageCaptureStateResult__BrowserState = { "cookies": Array<MethodPageCaptureStateResult__SessionCookie>; "localStorage"?: Record<string, string>; "sessionStorage"?: Record<string, string>; "url": string; "userAgent": string; };
export type MethodPageCaptureStateResult__CookiePartitionKey = { "has_cross_site_ancestor"?: boolean; "top_level_site": string; };
export type MethodPageCaptureStateResult__SessionCookie = { "domain": string; "expires"?: (number | null); "http_only": boolean; "name": string; "partition_key"?: (MethodPageCaptureStateResult__CookiePartitionKey | null); "path": string; "same_site"?: (string | null); "secure": boolean; "value": string; };

export type MethodPageRestoreStateParams = { "pageId": string; "state": MethodPageRestoreStateParams__BrowserState; };
export type MethodPageRestoreStateParams__BrowserState = { "cookies": Array<MethodPageRestoreStateParams__SessionCookie>; "localStorage"?: Record<string, string>; "sessionStorage"?: Record<string, string>; "url": string; "userAgent": string; };
export type MethodPageRestoreStateParams__CookiePartitionKey = { "has_cross_site_ancestor"?: boolean; "top_level_site": string; };
export type MethodPageRestoreStateParams__SessionCookie = { "domain": string; "expires"?: (number | null); "http_only": boolean; "name": string; "partition_key"?: (MethodPageRestoreStateParams__CookiePartitionKey | null); "path": string; "same_site"?: (string | null); "secure": boolean; "value": string; };

export type MethodPageRestoreStateResult = Record<string, never>;

export type MethodPageSolveCaptchaParams = { "apiDomain"?: (string | null); "apiKey": string; "callback"?: (string | null); "captchaMode": string; "captchaType": string; "enterprisePayload"?: unknown; "pageId": string; "websiteKey": string; "websiteURL": string; };

export type MethodPageSolveCaptchaResult = { "injection": MethodPageSolveCaptchaResult__CaptchaInjection; };
export type MethodPageSolveCaptchaResult__CaptchaInjection = { "callbacks": Array<string>; "created": Array<string>; "errors": Array<string>; "kind": string; "solverUserAgent"?: (string | null); "updated_count": number; };

export type MethodRecordingCancelParams = { "recordingId": string; };

export type MethodRecordingCancelResult = { "artifact"?: (MethodRecordingCancelResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingCancelResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingCancelResult__RecordingState; };
export type MethodRecordingCancelResult__Artifact = { "bytes": number; "container"?: (MethodRecordingCancelResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingCancelResult__ArtifactContainer = "mp4";
export type MethodRecordingCancelResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingCancelResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingCancelResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingCancelResult__RecordingFailureStage; };
export type MethodRecordingCancelResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingCancelResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type MethodRecordingGetParams = { "recordingId": string; };

export type MethodRecordingGetResult = { "artifact"?: (MethodRecordingGetResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingGetResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingGetResult__RecordingState; };
export type MethodRecordingGetResult__Artifact = { "bytes": number; "container"?: (MethodRecordingGetResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingGetResult__ArtifactContainer = "mp4";
export type MethodRecordingGetResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingGetResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingGetResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingGetResult__RecordingFailureStage; };
export type MethodRecordingGetResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingGetResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type MethodRecordingStartParams = { "fps"?: (number | null); "maxHeight"?: (number | null); "maxWidth"?: (number | null); "pageId": string; "path": string; "recordingId": string; };

export type MethodRecordingStartResult = { "artifact"?: (MethodRecordingStartResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingStartResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingStartResult__RecordingState; };
export type MethodRecordingStartResult__Artifact = { "bytes": number; "container"?: (MethodRecordingStartResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingStartResult__ArtifactContainer = "mp4";
export type MethodRecordingStartResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingStartResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingStartResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingStartResult__RecordingFailureStage; };
export type MethodRecordingStartResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingStartResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type MethodRecordingStopParams = { "recordingId": string; };

export type MethodRecordingStopResult = { "artifact"?: (MethodRecordingStopResult__Artifact | null); "durationMs"?: (number | null); "failure"?: (MethodRecordingStopResult__RecordingFailure | null); "frames"?: (number | null); "pageId": string; "path": string; "recordingId": string; "state": MethodRecordingStopResult__RecordingState; };
export type MethodRecordingStopResult__Artifact = { "bytes": number; "container"?: (MethodRecordingStopResult__ArtifactContainer | null); "mimeType": string; "path": string; };
export type MethodRecordingStopResult__ArtifactContainer = "mp4";
export type MethodRecordingStopResult__ErrorCode = ("ElementNotFound" | "ElementNotVisible" | "Timeout" | "RetryExhausted" | "Cdp" | "InvalidPage" | "InvalidParams" | "UnknownMethod" | "Internal" | "ProtocolMismatch" | "MessageTooLarge" | "ServerBusy" | "ShuttingDown" | "Cancelled" | "Action" | "Operation" | "ScreenshotTooLarge" | "FileOutput" | "RecordingUnsupported" | "RecordingNotFound" | "RecordingConflict" | "RecordingAlreadyActive" | "RecordingInvalidState" | "RecordingFailed" | "DialogOpen" | "NavigationPending" | "PageUnresponsive");
export type MethodRecordingStopResult__RecordingFailure = { "cleanupUncertain"?: (boolean | null); "code": MethodRecordingStopResult__ErrorCode; "message": string; "partialPath"?: (string | null); "stage": MethodRecordingStopResult__RecordingFailureStage; };
export type MethodRecordingStopResult__RecordingFailureStage = ("start" | "stop" | "read" | "write" | "flush" | "close" | "publish" | "cancel" | "disconnect");
export type MethodRecordingStopResult__RecordingState = ("running" | "finalizing" | "completed" | "cancelled" | "failed");

export type MethodReleaseAllInputsParams = { "pageId": string; };

export type MethodReleaseAllInputsResult = string;

export type MethodReloadParams = { "pageId": string; };

export type MethodReloadResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodReloadResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodReloadResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodReloadResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodReloadResult__OperationState; "status": MethodReloadResult__OperationStatus; "target_id": string; };
export type MethodReloadResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodReloadResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodReloadResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodReloadResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodReloadResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodReloadResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodReloadResult__ErrorContext = { "action_status"?: (MethodReloadResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodReloadResult__PageContext | null); "phase"?: (string | null); };
export type MethodReloadResult__ErrorDetail = { "code": string; "context"?: (MethodReloadResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodReloadResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodReloadResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodReloadResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodReloadResult__PageContext = { "frames"?: Array<MethodReloadResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodSaveStateParams = { "pageId": string; "path": string; };

export type MethodSaveStateResult = string;

export type MethodScreenshotParams = { "annotate"?: boolean; "clip"?: (MethodScreenshotParams__ScreenshotClip | null); "format"?: (MethodScreenshotParams__ScreenshotFormat | null); "full_page"?: boolean; "inline"?: boolean; "output"?: (string | null); "pageId": string; "quality"?: (number | null); };
export type MethodScreenshotParams__ScreenshotClip = { "height": number; "width": number; "x": number; "y": number; };
export type MethodScreenshotParams__ScreenshotFormat = ("png" | "jpeg" | "webp");

export type MethodScreenshotResult = (MethodScreenshotResult__InlineScreenshot | MethodScreenshotResult__ScreenshotFile);
export type MethodScreenshotResult__InlineScreenshot = { "dataBase64": string; "elements"?: (string | null); };
export type MethodScreenshotResult__ScreenshotFile = { "bytes": number; "elements"?: (string | null); "mimeType": string; "path": string; "size": number; };

export type MethodScriptClearParams = { "pageId": string; };

export type MethodScriptClearResult = { "cleared": number; };

export type MethodScriptRunParams = { "base_dir"?: (string | null); "pageId": string; "params"?: Record<string, string>; "timeout_ms"?: number; "yaml": string; };

export type MethodScriptRunResult = { "completed": number; "failed_step"?: (MethodScriptRunResult__ScriptFailedStep | null); "name": string; "next"?: (string | null); "observation"?: (MethodScriptRunResult__AgentObservation | null); "observation_error"?: (string | null); "remaining": Array<MethodScriptRunResult__ScriptStepSummary>; "status": MethodScriptRunResult__OperationStatus; "steps": Array<MethodScriptRunResult__ScriptStepSummary>; "total": number; };
export type MethodScriptRunResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodScriptRunResult__AgentControl = { "checked"?: (boolean | null); "disabled": boolean; "editable": boolean; "expanded"?: (boolean | null); "focused": boolean; "frame"?: (string | null); "invalid": boolean; "name": string; "readonly": boolean; "required": boolean; "role": string; "target": string; "validation_message"?: (string | null); };
export type MethodScriptRunResult__AgentObservation = { "controls": Array<MethodScriptRunResult__AgentControl>; "next_cursor"?: (string | null); "observation_id": string; "page"?: (MethodScriptRunResult__PageContext | null); "tab_id": string; "tabs": Array<MethodScriptRunResult__AgentTab>; "total_controls": number; "truncated": boolean; "warnings": Array<string>; };
export type MethodScriptRunResult__AgentTab = { "id": string; "selected": boolean; "title": string; "url": string; };
export type MethodScriptRunResult__ErrorContext = { "action_status"?: (MethodScriptRunResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodScriptRunResult__PageContext | null); "phase"?: (string | null); };
export type MethodScriptRunResult__ErrorDetail = { "code": string; "context"?: (MethodScriptRunResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodScriptRunResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodScriptRunResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodScriptRunResult__PageContext = { "frames"?: Array<MethodScriptRunResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodScriptRunResult__ScriptFailedStep = { "action": string; "detail"?: (string | null); "error"?: (MethodScriptRunResult__ErrorDetail | null); "frame"?: (string | null); "index": number; "locator"?: (string | null); "operation_id"?: (string | null); "result"?: unknown; "status": MethodScriptRunResult__OperationStatus; "url"?: (string | null); };
export type MethodScriptRunResult__ScriptStepSummary = { "action": string; "detail"?: (string | null); "frame"?: (string | null); "index": number; "locator"?: (string | null); "url"?: (string | null); };

export type MethodScriptSaveParams = { "allow_unstable"?: boolean; "from_step"?: number; "inline_values"?: boolean; "name"?: (string | null); "pageId": string; };

export type MethodScriptSaveResult = { "name": string; "params": Array<string>; "steps": number; "url": string; "warnings": Array<string>; "yaml": string; };

export type MethodScriptShowParams = { "pageId": string; };

export type MethodScriptShowResult = { "dropped": number; "steps": Array<MethodScriptShowResult__ScriptTraceStep>; };
export type MethodScriptShowResult__ScriptFrame = { "index"?: (number | null); "name"?: (string | null); "url"?: (string | null); };
export type MethodScriptShowResult__ScriptTraceStep = (({ "step": "goto"; "url": string; } | { "action": unknown; "frame"?: (MethodScriptShowResult__ScriptFrame | null); "options"?: unknown; "step": "perform"; }) & { "command": string; "index": number; "page_url"?: (string | null); "unstable"?: (string | null); "unverified"?: boolean; });

export type MethodScrollParams = { "expect"?: (MethodScrollParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); };
export type MethodScrollParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodScrollParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodScrollParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodScrollParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodScrollParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodScrollParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodScrollParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodScrollParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodScrollParams__LocatorSpec; } | { "kind": "selected"; "target": MethodScrollParams__LocatorSpec; "values": Array<string>; });
export type MethodScrollParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodScrollParams__LocatorQuery; };
export type MethodScrollParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodScrollParams__LocatorSpec = (string | MethodScrollParams__LocatorObject);

export type MethodScrollResult = (string | MethodScrollResult__ActionResult);
export type MethodScrollResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodScrollResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodScrollResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodScrollResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodScrollResult__ActionResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodScrollResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodScrollResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodScrollResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodScrollResult__OperationState; "status": MethodScrollResult__OperationStatus; "target_id": string; };
export type MethodScrollResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodScrollResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodScrollResult__ErrorContext = { "action_status"?: (MethodScrollResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodScrollResult__PageContext | null); "phase"?: (string | null); };
export type MethodScrollResult__ErrorDetail = { "code": string; "context"?: (MethodScrollResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodScrollResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodScrollResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodScrollResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodScrollResult__PageContext = { "frames"?: Array<MethodScrollResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodSelectParams = { "expect"?: (MethodSelectParams__Expectation | null); "operation_id"?: (string | null); "pageId": string; "target": string; "timeout_ms"?: (number | null); "value": string; };
export type MethodSelectParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodSelectParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodSelectParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodSelectParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodSelectParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodSelectParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodSelectParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodSelectParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodSelectParams__LocatorSpec; } | { "kind": "selected"; "target": MethodSelectParams__LocatorSpec; "values": Array<string>; });
export type MethodSelectParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodSelectParams__LocatorQuery; };
export type MethodSelectParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodSelectParams__LocatorSpec = (string | MethodSelectParams__LocatorObject);

export type MethodSelectResult = { "action": string; "dispatch_intent": boolean; "error"?: (MethodSelectResult__ErrorDetail | null); "error_code"?: (string | null); "finished_at_ms"?: (number | null); "id": string; "outcome": MethodSelectResult__ActionOutcome; "preparation_intent": boolean; "receipt"?: (MethodSelectResult__ActionReceipt | null); "runtime_id": string; "started_at_ms": number; "state": MethodSelectResult__OperationState; "status": MethodSelectResult__OperationStatus; "target_id": string; };
export type MethodSelectResult__ActionOutcome = ("not_dispatched" | "outcome_unknown" | "verified_complete");
export type MethodSelectResult__ActionReceipt = { "action": string; "already_satisfied": boolean; "cleanup_pending": boolean; "destination_target_id"?: (string | null); "dispatch": MethodSelectResult__DispatchState; "download_guid"?: (string | null); "effect"?: (string | null); "elapsed_ms": number; "finished_at_ms": number; "outcome": MethodSelectResult__ActionOutcome; "preparation_may_have_executed": boolean; "started_at_ms": number; "target_id": string; "verification"?: (string | null); };
export type MethodSelectResult__ActionStatus = ("not_attempted" | "may_have_executed");
export type MethodSelectResult__DispatchState = ("not_sent" | "may_have_been_sent" | "acknowledged");
export type MethodSelectResult__ErrorContext = { "action_status"?: (MethodSelectResult__ActionStatus | null); "download_id"?: (string | null); "operation_id"?: (string | null); "page"?: (MethodSelectResult__PageContext | null); "phase"?: (string | null); };
export type MethodSelectResult__ErrorDetail = { "code": string; "context"?: (MethodSelectResult__ErrorContext | null); "hint"?: (string | null); "message": string; "retryable"?: (boolean | null); };
export type MethodSelectResult__FrameContext = { "headings": Array<string>; "messages": Array<string>; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };
export type MethodSelectResult__OperationState = ("running" | "finished" | "interrupted" | "expired");
export type MethodSelectResult__OperationStatus = ("running" | "verified_complete" | "not_dispatched" | "outcome_unknown");
export type MethodSelectResult__PageContext = { "frames"?: Array<MethodSelectResult__FrameContext>; "headings": Array<string>; "messages": Array<string>; "ready_state": string; "tab_id": string; "text_excerpt": string; "title": string; "truncated": boolean; "url": string; };

export type MethodServerHelloParams = { "protocol": MethodServerHelloParams__ProtocolVersion; };
export type MethodServerHelloParams__ProtocolVersion = { "major": number; "minor": number; };

export type MethodServerHelloResult = { "capabilities": Array<string>; "coreVersion": string; "limits": MethodServerHelloResult__TransportLimits; "methods": Array<string>; "protocol": MethodServerHelloResult__ProtocolVersion; "serverVersion": string; };
export type MethodServerHelloResult__ProtocolVersion = { "major": number; "minor": number; };
export type MethodServerHelloResult__TransportLimits = { "maxInFlight": number; "maxMessageBytes": number; };

export type MethodServerShutdownParams = Record<string, never>;

export type MethodServerShutdownResult = Record<string, never>;

export type MethodSetCookieParams = { "domain"?: (string | null); "name": string; "pageId": string; "path"?: (string | null); "value": string; };

export type MethodSetCookieResult = string;

export type MethodSetStorageParams = { "key": string; "pageId": string; "session_storage"?: boolean; "value": string; };

export type MethodSetStorageResult = string;

export type MethodSnapshotParams = { "all"?: boolean; "interactive"?: boolean; "pageId": string; };

export type MethodSnapshotResult = string;

export type MethodSpaInfoParams = { "pageId": string; };

export type MethodSpaInfoResult = { "can_navigate": boolean; "current_path": string; "router_type": MethodSpaInfoResult__SpaRouter; };
export type MethodSpaInfoResult__SpaRouter = ("ReactRouter" | "NextJs" | "VueRouter" | "AngularRouter" | "HistoryApi" | "Unknown");

export type MethodSpaNavigateParams = { "pageId": string; "path": string; };

export type MethodSpaNavigateResult = string;

export type MethodStorageParams = { "key"?: (string | null); "pageId": string; "session_storage"?: boolean; };

export type MethodStorageResult = ((string | null) | Record<string, string>);

export type MethodTextParams = { "pageId": string; };

export type MethodTextResult = string;

export type MethodWaitParams = { "expect"?: (MethodWaitParams__Expectation | null); "load"?: (string | null); "ms"?: (number | null); "network_idle"?: (number | null); "pageId": string; "selector"?: (string | null); "state"?: (MethodWaitParams__WaitSelectorState | null); "text"?: (string | null); "timeout"?: (number | null); "url"?: (string | null); };
export type MethodWaitParams__Expectation = ({ "kind": "document_ready"; } | { "conditions": Array<MethodWaitParams__Expectation>; "kind": "all"; } | { "enabled": boolean; "kind": "enabled"; "target": MethodWaitParams__LocatorSpec; } | { "kind": "download_started"; } | { "kind": "focused"; "target": MethodWaitParams__LocatorSpec; } | { "contains"?: boolean; "kind": "url"; "value": string; } | { "kind": "visible"; "target": MethodWaitParams__LocatorSpec; } | { "kind": "hidden"; "target": MethodWaitParams__LocatorSpec; } | { "contains"?: boolean; "kind": "text"; "target": MethodWaitParams__LocatorSpec; "value": string; } | { "kind": "value"; "target": MethodWaitParams__LocatorSpec; "value": string; } | { "checked": boolean; "kind": "checked"; "target": MethodWaitParams__LocatorSpec; } | { "kind": "selected"; "target": MethodWaitParams__LocatorSpec; "values": Array<string>; });
export type MethodWaitParams__LocatorObject = { "frame_id"?: (string | null); "index"?: (number | null); "query": MethodWaitParams__LocatorQuery; };
export type MethodWaitParams__LocatorQuery = ({ "id": number; "kind": "node"; } | { "kind": "css"; "selector": string; } | { "exact"?: boolean; "kind": "text"; "text": string; } | { "kind": "placeholder"; "text": string; } | { "exact"?: boolean; "kind": "role"; "name"?: (string | null); "role": string; } | { "exact"?: boolean; "kind": "label"; "text": string; } | { "id": number; "kind": "backend_node"; });
export type MethodWaitParams__LocatorSpec = (string | MethodWaitParams__LocatorObject);
export type MethodWaitParams__WaitSelectorState = ("attached" | "visible" | "hidden");

export type MethodWaitResult = string;

export type MethodWasmFindParams = { "end"?: (string | null); "max"?: number; "memory"?: (string | null); "pageId": string; "pattern": string; "start"?: (string | null); };

export type MethodWasmFindResult = string;

export type MethodWasmInfoParams = { "pageId": string; };

export type MethodWasmInfoResult = Array<MethodWasmInfoResult__WasmMemory>;
export type MethodWasmInfoResult__WasmMemory = { "pages": number; "path": string; "size": number; "type": string; };

export type MethodWasmReadParams = { "addr": string; "len": number; "memory"?: (string | null); "pageId": string; };

export type MethodWasmReadResult = string;

export type MethodWasmWriteParams = { "addr": string; "hex": string; "memory"?: (string | null); "pageId": string; };

export type MethodWasmWriteResult = string;

export type MethodParams = {
  "actions.perform": MethodActionsPerformParams;
  "agent.observe": MethodAgentObserveParams;
  "agent.step": MethodAgentStepParams;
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
  "network.show": MethodNetworkShowParams;
  "network.wait": MethodNetworkWaitParams;
  "observe": MethodObserveParams;
  "open": MethodOpenParams;
  "operations.cancel": MethodOperationsCancelParams;
  "operations.get": MethodOperationsGetParams;
  "operations.list": MethodOperationsListParams;
  "operations.wait": MethodOperationsWaitParams;
  "page.capture_state": MethodPageCaptureStateParams;
  "page.restore_state": MethodPageRestoreStateParams;
  "page.solve_captcha": MethodPageSolveCaptchaParams;
  "recording.cancel": MethodRecordingCancelParams;
  "recording.get": MethodRecordingGetParams;
  "recording.start": MethodRecordingStartParams;
  "recording.stop": MethodRecordingStopParams;
  "release_all_inputs": MethodReleaseAllInputsParams;
  "reload": MethodReloadParams;
  "save_state": MethodSaveStateParams;
  "screenshot": MethodScreenshotParams;
  "script.clear": MethodScriptClearParams;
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

export type MethodResults = {
  "actions.perform": MethodActionsPerformResult;
  "agent.observe": MethodAgentObserveResult;
  "agent.step": MethodAgentStepResult;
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
  "network.show": MethodNetworkShowResult;
  "network.wait": MethodNetworkWaitResult;
  "observe": MethodObserveResult;
  "open": MethodOpenResult;
  "operations.cancel": MethodOperationsCancelResult;
  "operations.get": MethodOperationsGetResult;
  "operations.list": MethodOperationsListResult;
  "operations.wait": MethodOperationsWaitResult;
  "page.capture_state": MethodPageCaptureStateResult;
  "page.restore_state": MethodPageRestoreStateResult;
  "page.solve_captcha": MethodPageSolveCaptchaResult;
  "recording.cancel": MethodRecordingCancelResult;
  "recording.get": MethodRecordingGetResult;
  "recording.start": MethodRecordingStartResult;
  "recording.stop": MethodRecordingStopResult;
  "release_all_inputs": MethodReleaseAllInputsResult;
  "reload": MethodReloadResult;
  "save_state": MethodSaveStateResult;
  "screenshot": MethodScreenshotResult;
  "script.clear": MethodScriptClearResult;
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

export type MethodName = keyof MethodParams;

export type ProtocolRequest<M extends MethodName = MethodName> = {
  [K in M]: { id: number; method: K; params: MethodParams[K] };
}[M];

export type ProtocolSuccessResponse<M extends MethodName = MethodName> = {
  [K in M]: { id: number; result: MethodResults[K]; error?: never };
}[M];

export type ProtocolErrorResponse = { id: number | null; error: ServerError; result?: never };

export type ProtocolResponse<M extends MethodName = MethodName> = ProtocolSuccessResponse<M> | ProtocolErrorResponse;

export const protocolVersion = {"major":4,"minor":0} as const;
export const methodNames = ["actions.perform","agent.observe","agent.step","back","browser.close","browser.close_tab","browser.connect","browser.launch","browser.new_page","browser.tabs","captcha.datadome","captcha.detect","captcha.inject","captcha.turnstile","clear_cookies","click","click_shadow","clone_from","console","content","cookies","delete_cookie","dialog.accept","dialog.dismiss","double_click","download.cancel","download.get","download.list","download.start","download.wait","dump_storage","emulate","errors","eval","exec","exists","fake_camera","fetch","fill","find","forward","frame_eval","frames","get_attribute","get_text","headers","hover","info","intercept.add","intercept.list","intercept.log","intercept.remove","js.allow","js.block","js.list","js.mode","js.remove","key","key.down","key.up","load_state","mouse.down","mouse.move","mouse.up","network.clear","network.export","network.log","network.record.start","network.record.status","network.record.stop","network.show","network.wait","observe","open","operations.cancel","operations.get","operations.list","operations.wait","page.capture_state","page.restore_state","page.solve_captcha","recording.cancel","recording.get","recording.start","recording.stop","release_all_inputs","reload","save_state","screenshot","script.clear","script.run","script.save","script.show","scroll","select","server.hello","server.shutdown","set_cookie","set_storage","snapshot","spa.info","spa.navigate","storage","text","wait","wasm.find","wasm.info","wasm.read","wasm.write"] as const;
