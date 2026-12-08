// Generated from the eoka operation catalog by scripts/generate-protocol.mjs. Do not edit.

// Package ops exposes every eoka catalog operation (the operations of the eoka
// CLI) as a typed method on one page. Prefer eoka.Page's own verified methods
// where one exists: catalog actions return their record without verifying the
// outcome.
package ops

import (
	"context"
	"encoding/json"

	eoka "github.com/shrimp-software/eoka-tools/clients/go"
)

// Client calls catalog operations on one page.
type Client struct {
	page *eoka.Page
}

// New returns a Client for page.
func New(page *eoka.Page) Client { return Client{page: page} }

const (
	// MethodBack is the catalog method "back", for eoka.Page.Invoke.
	MethodBack = "back"

	// MethodCaptchaDatadome is the catalog method "captcha.datadome", for eoka.Page.Invoke.
	MethodCaptchaDatadome = "captcha.datadome"

	// MethodCaptchaDetect is the catalog method "captcha.detect", for eoka.Page.Invoke.
	MethodCaptchaDetect = "captcha.detect"

	// MethodCaptchaInject is the catalog method "captcha.inject", for eoka.Page.Invoke.
	MethodCaptchaInject = "captcha.inject"

	// MethodCaptchaTurnstile is the catalog method "captcha.turnstile", for eoka.Page.Invoke.
	MethodCaptchaTurnstile = "captcha.turnstile"

	// MethodClearCookies is the catalog method "clear_cookies", for eoka.Page.Invoke.
	MethodClearCookies = "clear_cookies"

	// MethodClick is the catalog method "click", for eoka.Page.Invoke.
	MethodClick = "click"

	// MethodClickShadow is the catalog method "click_shadow", for eoka.Page.Invoke.
	MethodClickShadow = "click_shadow"

	// MethodCloneFrom is the catalog method "clone_from", for eoka.Page.Invoke.
	MethodCloneFrom = "clone_from"

	// MethodConsole is the catalog method "console", for eoka.Page.Invoke.
	MethodConsole = "console"

	// MethodContent is the catalog method "content", for eoka.Page.Invoke.
	MethodContent = "content"

	// MethodCookies is the catalog method "cookies", for eoka.Page.Invoke.
	MethodCookies = "cookies"

	// MethodDeleteCookie is the catalog method "delete_cookie", for eoka.Page.Invoke.
	MethodDeleteCookie = "delete_cookie"

	// MethodDialogAccept is the catalog method "dialog.accept", for eoka.Page.Invoke.
	MethodDialogAccept = "dialog.accept"

	// MethodDialogDismiss is the catalog method "dialog.dismiss", for eoka.Page.Invoke.
	MethodDialogDismiss = "dialog.dismiss"

	// MethodDoubleClick is the catalog method "double_click", for eoka.Page.Invoke.
	MethodDoubleClick = "double_click"

	// MethodDownloadCancel is the catalog method "download.cancel", for eoka.Page.Invoke.
	MethodDownloadCancel = "download.cancel"

	// MethodDownloadGet is the catalog method "download.get", for eoka.Page.Invoke.
	MethodDownloadGet = "download.get"

	// MethodDownloadList is the catalog method "download.list", for eoka.Page.Invoke.
	MethodDownloadList = "download.list"

	// MethodDownloadStart is the catalog method "download.start", for eoka.Page.Invoke.
	MethodDownloadStart = "download.start"

	// MethodDownloadWait is the catalog method "download.wait", for eoka.Page.Invoke.
	MethodDownloadWait = "download.wait"

	// MethodDumpStorage is the catalog method "dump_storage", for eoka.Page.Invoke.
	MethodDumpStorage = "dump_storage"

	// MethodEmulate is the catalog method "emulate", for eoka.Page.Invoke.
	MethodEmulate = "emulate"

	// MethodErrors is the catalog method "errors", for eoka.Page.Invoke.
	MethodErrors = "errors"

	// MethodEval is the catalog method "eval", for eoka.Page.Invoke.
	MethodEval = "eval"

	// MethodExec is the catalog method "exec", for eoka.Page.Invoke.
	MethodExec = "exec"

	// MethodExists is the catalog method "exists", for eoka.Page.Invoke.
	MethodExists = "exists"

	// MethodFakeCamera is the catalog method "fake_camera", for eoka.Page.Invoke.
	MethodFakeCamera = "fake_camera"

	// MethodFetch is the catalog method "fetch", for eoka.Page.Invoke.
	MethodFetch = "fetch"

	// MethodFill is the catalog method "fill", for eoka.Page.Invoke.
	MethodFill = "fill"

	// MethodFind is the catalog method "find", for eoka.Page.Invoke.
	MethodFind = "find"

	// MethodForward is the catalog method "forward", for eoka.Page.Invoke.
	MethodForward = "forward"

	// MethodFrameEval is the catalog method "frame_eval", for eoka.Page.Invoke.
	MethodFrameEval = "frame_eval"

	// MethodFrames is the catalog method "frames", for eoka.Page.Invoke.
	MethodFrames = "frames"

	// MethodGetAttribute is the catalog method "get_attribute", for eoka.Page.Invoke.
	MethodGetAttribute = "get_attribute"

	// MethodGetText is the catalog method "get_text", for eoka.Page.Invoke.
	MethodGetText = "get_text"

	// MethodHeaders is the catalog method "headers", for eoka.Page.Invoke.
	MethodHeaders = "headers"

	// MethodHover is the catalog method "hover", for eoka.Page.Invoke.
	MethodHover = "hover"

	// MethodInfo is the catalog method "info", for eoka.Page.Invoke.
	MethodInfo = "info"

	// MethodInterceptAdd is the catalog method "intercept.add", for eoka.Page.Invoke.
	MethodInterceptAdd = "intercept.add"

	// MethodInterceptList is the catalog method "intercept.list", for eoka.Page.Invoke.
	MethodInterceptList = "intercept.list"

	// MethodInterceptLog is the catalog method "intercept.log", for eoka.Page.Invoke.
	MethodInterceptLog = "intercept.log"

	// MethodInterceptRemove is the catalog method "intercept.remove", for eoka.Page.Invoke.
	MethodInterceptRemove = "intercept.remove"

	// MethodJSAllow is the catalog method "js.allow", for eoka.Page.Invoke.
	MethodJSAllow = "js.allow"

	// MethodJSBlock is the catalog method "js.block", for eoka.Page.Invoke.
	MethodJSBlock = "js.block"

	// MethodJSList is the catalog method "js.list", for eoka.Page.Invoke.
	MethodJSList = "js.list"

	// MethodJSMode is the catalog method "js.mode", for eoka.Page.Invoke.
	MethodJSMode = "js.mode"

	// MethodJSRemove is the catalog method "js.remove", for eoka.Page.Invoke.
	MethodJSRemove = "js.remove"

	// MethodKey is the catalog method "key", for eoka.Page.Invoke.
	MethodKey = "key"

	// MethodKeyDown is the catalog method "key.down", for eoka.Page.Invoke.
	MethodKeyDown = "key.down"

	// MethodKeyUp is the catalog method "key.up", for eoka.Page.Invoke.
	MethodKeyUp = "key.up"

	// MethodLoadState is the catalog method "load_state", for eoka.Page.Invoke.
	MethodLoadState = "load_state"

	// MethodMouseDown is the catalog method "mouse.down", for eoka.Page.Invoke.
	MethodMouseDown = "mouse.down"

	// MethodMouseMove is the catalog method "mouse.move", for eoka.Page.Invoke.
	MethodMouseMove = "mouse.move"

	// MethodMouseUp is the catalog method "mouse.up", for eoka.Page.Invoke.
	MethodMouseUp = "mouse.up"

	// MethodNetworkClear is the catalog method "network.clear", for eoka.Page.Invoke.
	MethodNetworkClear = "network.clear"

	// MethodNetworkExport is the catalog method "network.export", for eoka.Page.Invoke.
	MethodNetworkExport = "network.export"

	// MethodNetworkLog is the catalog method "network.log", for eoka.Page.Invoke.
	MethodNetworkLog = "network.log"

	// MethodNetworkRecordStart is the catalog method "network.record.start", for eoka.Page.Invoke.
	MethodNetworkRecordStart = "network.record.start"

	// MethodNetworkRecordStatus is the catalog method "network.record.status", for eoka.Page.Invoke.
	MethodNetworkRecordStatus = "network.record.status"

	// MethodNetworkRecordStop is the catalog method "network.record.stop", for eoka.Page.Invoke.
	MethodNetworkRecordStop = "network.record.stop"

	// MethodNetworkShow is the catalog method "network.show", for eoka.Page.Invoke.
	MethodNetworkShow = "network.show"

	// MethodNetworkWait is the catalog method "network.wait", for eoka.Page.Invoke.
	MethodNetworkWait = "network.wait"

	// MethodObserve is the catalog method "observe", for eoka.Page.Invoke.
	MethodObserve = "observe"

	// MethodOpen is the catalog method "open", for eoka.Page.Invoke.
	MethodOpen = "open"

	// MethodReleaseAllInputs is the catalog method "release_all_inputs", for eoka.Page.Invoke.
	MethodReleaseAllInputs = "release_all_inputs"

	// MethodReload is the catalog method "reload", for eoka.Page.Invoke.
	MethodReload = "reload"

	// MethodSaveState is the catalog method "save_state", for eoka.Page.Invoke.
	MethodSaveState = "save_state"

	// MethodScreenshot is the catalog method "screenshot", for eoka.Page.Invoke.
	MethodScreenshot = "screenshot"

	// MethodScriptClear is the catalog method "script.clear", for eoka.Page.Invoke.
	MethodScriptClear = "script.clear"

	// MethodScriptRun is the catalog method "script.run", for eoka.Page.Invoke.
	MethodScriptRun = "script.run"

	// MethodScriptSave is the catalog method "script.save", for eoka.Page.Invoke.
	MethodScriptSave = "script.save"

	// MethodScriptShow is the catalog method "script.show", for eoka.Page.Invoke.
	MethodScriptShow = "script.show"

	// MethodScroll is the catalog method "scroll", for eoka.Page.Invoke.
	MethodScroll = "scroll"

	// MethodSelect is the catalog method "select", for eoka.Page.Invoke.
	MethodSelect = "select"

	// MethodSetCookie is the catalog method "set_cookie", for eoka.Page.Invoke.
	MethodSetCookie = "set_cookie"

	// MethodSetStorage is the catalog method "set_storage", for eoka.Page.Invoke.
	MethodSetStorage = "set_storage"

	// MethodSnapshot is the catalog method "snapshot", for eoka.Page.Invoke.
	MethodSnapshot = "snapshot"

	// MethodSpaInfo is the catalog method "spa.info", for eoka.Page.Invoke.
	MethodSpaInfo = "spa.info"

	// MethodSpaNavigate is the catalog method "spa.navigate", for eoka.Page.Invoke.
	MethodSpaNavigate = "spa.navigate"

	// MethodStorage is the catalog method "storage", for eoka.Page.Invoke.
	MethodStorage = "storage"

	// MethodText is the catalog method "text", for eoka.Page.Invoke.
	MethodText = "text"

	// MethodWait is the catalog method "wait", for eoka.Page.Invoke.
	MethodWait = "wait"

	// MethodWasmFind is the catalog method "wasm.find", for eoka.Page.Invoke.
	MethodWasmFind = "wasm.find"

	// MethodWasmInfo is the catalog method "wasm.info", for eoka.Page.Invoke.
	MethodWasmInfo = "wasm.info"

	// MethodWasmRead is the catalog method "wasm.read", for eoka.Page.Invoke.
	MethodWasmRead = "wasm.read"

	// MethodWasmWrite is the catalog method "wasm.write", for eoka.Page.Invoke.
	MethodWasmWrite = "wasm.write"
)

// Methods lists every catalog method this package was generated against.
func Methods() []string {
	return []string{
		MethodBack,
		MethodCaptchaDatadome,
		MethodCaptchaDetect,
		MethodCaptchaInject,
		MethodCaptchaTurnstile,
		MethodClearCookies,
		MethodClick,
		MethodClickShadow,
		MethodCloneFrom,
		MethodConsole,
		MethodContent,
		MethodCookies,
		MethodDeleteCookie,
		MethodDialogAccept,
		MethodDialogDismiss,
		MethodDoubleClick,
		MethodDownloadCancel,
		MethodDownloadGet,
		MethodDownloadList,
		MethodDownloadStart,
		MethodDownloadWait,
		MethodDumpStorage,
		MethodEmulate,
		MethodErrors,
		MethodEval,
		MethodExec,
		MethodExists,
		MethodFakeCamera,
		MethodFetch,
		MethodFill,
		MethodFind,
		MethodForward,
		MethodFrameEval,
		MethodFrames,
		MethodGetAttribute,
		MethodGetText,
		MethodHeaders,
		MethodHover,
		MethodInfo,
		MethodInterceptAdd,
		MethodInterceptList,
		MethodInterceptLog,
		MethodInterceptRemove,
		MethodJSAllow,
		MethodJSBlock,
		MethodJSList,
		MethodJSMode,
		MethodJSRemove,
		MethodKey,
		MethodKeyDown,
		MethodKeyUp,
		MethodLoadState,
		MethodMouseDown,
		MethodMouseMove,
		MethodMouseUp,
		MethodNetworkClear,
		MethodNetworkExport,
		MethodNetworkLog,
		MethodNetworkRecordStart,
		MethodNetworkRecordStatus,
		MethodNetworkRecordStop,
		MethodNetworkShow,
		MethodNetworkWait,
		MethodObserve,
		MethodOpen,
		MethodReleaseAllInputs,
		MethodReload,
		MethodSaveState,
		MethodScreenshot,
		MethodScriptClear,
		MethodScriptRun,
		MethodScriptSave,
		MethodScriptShow,
		MethodScroll,
		MethodSelect,
		MethodSetCookie,
		MethodSetStorage,
		MethodSnapshot,
		MethodSpaInfo,
		MethodSpaNavigate,
		MethodStorage,
		MethodText,
		MethodWait,
		MethodWasmFind,
		MethodWasmInfo,
		MethodWasmRead,
		MethodWasmWrite,
	}
}

func encode(input any) (map[string]any, error) {
	data, err := json.Marshal(input)
	if err != nil {
		return nil, err
	}
	var params map[string]any
	err = json.Unmarshal(data, &params)
	return params, err
}

// Back calls the catalog operation "back" on the page.
func (c Client) Back(ctx context.Context, input BackInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodBack, params, &result)
	return result, err
}

// CaptchaDatadome calls the catalog operation "captcha.datadome" on the page.
func (c Client) CaptchaDatadome(ctx context.Context, input CaptchaDatadomeInput) (CaptchaDatadomeResult, error) {
	var result CaptchaDatadomeResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodCaptchaDatadome, params, &result)
	return result, err
}

// CaptchaDetect calls the catalog operation "captcha.detect" on the page.
func (c Client) CaptchaDetect(ctx context.Context) (CaptchaDetection, error) {
	var result CaptchaDetection
	err := c.page.Invoke(ctx, MethodCaptchaDetect, nil, &result)
	return result, err
}

// CaptchaInject calls the catalog operation "captcha.inject" on the page.
func (c Client) CaptchaInject(ctx context.Context, input CaptchaInjectInput) (CaptchaInjectResult, error) {
	var result CaptchaInjectResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodCaptchaInject, params, &result)
	return result, err
}

// CaptchaTurnstile calls the catalog operation "captcha.turnstile" on the page.
func (c Client) CaptchaTurnstile(ctx context.Context, input CaptchaTurnstileInput) (CaptchaTurnstileResult, error) {
	var result CaptchaTurnstileResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodCaptchaTurnstile, params, &result)
	return result, err
}

// ClearCookies calls the catalog operation "clear_cookies" on the page.
func (c Client) ClearCookies(ctx context.Context) (string, error) {
	var result string
	err := c.page.Invoke(ctx, MethodClearCookies, nil, &result)
	return result, err
}

// Click calls the catalog operation "click" on the page.
func (c Client) Click(ctx context.Context, input ClickInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodClick, params, &result)
	return result, err
}

// ClickShadow calls the catalog operation "click_shadow" on the page.
func (c Client) ClickShadow(ctx context.Context, input ClickShadowInput) (ShadowClick, error) {
	var result ShadowClick
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodClickShadow, params, &result)
	return result, err
}

// CloneFrom calls the catalog operation "clone_from" on the page.
func (c Client) CloneFrom(ctx context.Context, input CloneFromInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodCloneFrom, params, &result)
	return result, err
}

// Console calls the catalog operation "console" on the page.
func (c Client) Console(ctx context.Context, input ConsoleInput) ([]ConsoleEntry, error) {
	var result []ConsoleEntry
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodConsole, params, &result)
	return result, err
}

// Content calls the catalog operation "content" on the page.
func (c Client) Content(ctx context.Context) (string, error) {
	var result string
	err := c.page.Invoke(ctx, MethodContent, nil, &result)
	return result, err
}

// Cookies calls the catalog operation "cookies" on the page.
func (c Client) Cookies(ctx context.Context) ([]Cookie, error) {
	var result []Cookie
	err := c.page.Invoke(ctx, MethodCookies, nil, &result)
	return result, err
}

// DeleteCookie calls the catalog operation "delete_cookie" on the page.
func (c Client) DeleteCookie(ctx context.Context, input DeleteCookieInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDeleteCookie, params, &result)
	return result, err
}

// DialogAccept calls the catalog operation "dialog.accept" on the page.
func (c Client) DialogAccept(ctx context.Context, input DialogAcceptInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDialogAccept, params, &result)
	return result, err
}

// DialogDismiss calls the catalog operation "dialog.dismiss" on the page.
func (c Client) DialogDismiss(ctx context.Context) (string, error) {
	var result string
	err := c.page.Invoke(ctx, MethodDialogDismiss, nil, &result)
	return result, err
}

// DoubleClick calls the catalog operation "double_click" on the page.
func (c Client) DoubleClick(ctx context.Context, input DoubleClickInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDoubleClick, params, &result)
	return result, err
}

// DownloadCancel calls the catalog operation "download.cancel" on the page.
func (c Client) DownloadCancel(ctx context.Context, input DownloadCancelInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDownloadCancel, params, &result)
	return result, err
}

// DownloadGet calls the catalog operation "download.get" on the page.
func (c Client) DownloadGet(ctx context.Context, input DownloadGetInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDownloadGet, params, &result)
	return result, err
}

// DownloadList calls the catalog operation "download.list" on the page.
func (c Client) DownloadList(ctx context.Context) ([]DownloadRecord, error) {
	var result []DownloadRecord
	err := c.page.Invoke(ctx, MethodDownloadList, nil, &result)
	return result, err
}

// DownloadStart calls the catalog operation "download.start" on the page.
func (c Client) DownloadStart(ctx context.Context, input DownloadStartInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDownloadStart, params, &result)
	return result, err
}

// DownloadWait calls the catalog operation "download.wait" on the page.
func (c Client) DownloadWait(ctx context.Context, input DownloadWaitInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodDownloadWait, params, &result)
	return result, err
}

// DumpStorage calls the catalog operation "dump_storage" on the page.
func (c Client) DumpStorage(ctx context.Context) (StorageDump, error) {
	var result StorageDump
	err := c.page.Invoke(ctx, MethodDumpStorage, nil, &result)
	return result, err
}

// Emulate calls the catalog operation "emulate" on the page.
func (c Client) Emulate(ctx context.Context, input EmulateInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodEmulate, params, &result)
	return result, err
}

// Errors calls the catalog operation "errors" on the page.
func (c Client) Errors(ctx context.Context, input ErrorsInput) ([]PageError, error) {
	var result []PageError
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodErrors, params, &result)
	return result, err
}

// Eval calls the catalog operation "eval" on the page.
func (c Client) Eval(ctx context.Context, input EvalInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodEval, params, &result)
	return result, err
}

// Exec calls the catalog operation "exec" on the page.
func (c Client) Exec(ctx context.Context, input ExecInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodExec, params, &result)
	return result, err
}

// Exists calls the catalog operation "exists" on the page.
func (c Client) Exists(ctx context.Context, input ExistsInput) (Existence, error) {
	var result Existence
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodExists, params, &result)
	return result, err
}

// FakeCamera calls the catalog operation "fake_camera" on the page.
func (c Client) FakeCamera(ctx context.Context, input FakeCameraInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodFakeCamera, params, &result)
	return result, err
}

// Fetch calls the catalog operation "fetch" on the page.
func (c Client) Fetch(ctx context.Context, input FetchInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodFetch, params, &result)
	return result, err
}

// Fill calls the catalog operation "fill" on the page.
func (c Client) Fill(ctx context.Context, input FillInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodFill, params, &result)
	return result, err
}

// Find calls the catalog operation "find" on the page.
func (c Client) Find(ctx context.Context, input FindInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodFind, params, &result)
	return result, err
}

// Forward calls the catalog operation "forward" on the page.
func (c Client) Forward(ctx context.Context, input ForwardInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodForward, params, &result)
	return result, err
}

// FrameEval calls the catalog operation "frame_eval" on the page.
func (c Client) FrameEval(ctx context.Context, input FrameEvalInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodFrameEval, params, &result)
	return result, err
}

// Frames calls the catalog operation "frames" on the page.
func (c Client) Frames(ctx context.Context) ([]FrameSummary, error) {
	var result []FrameSummary
	err := c.page.Invoke(ctx, MethodFrames, nil, &result)
	return result, err
}

// GetAttribute calls the catalog operation "get_attribute" on the page.
func (c Client) GetAttribute(ctx context.Context, input GetAttributeInput) (AttributeValue, error) {
	var result AttributeValue
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodGetAttribute, params, &result)
	return result, err
}

// GetText calls the catalog operation "get_text" on the page.
func (c Client) GetText(ctx context.Context, input GetTextInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodGetText, params, &result)
	return result, err
}

// Headers calls the catalog operation "headers" on the page.
func (c Client) Headers(ctx context.Context, input HeadersInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodHeaders, params, &result)
	return result, err
}

// Hover calls the catalog operation "hover" on the page.
func (c Client) Hover(ctx context.Context, input HoverInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodHover, params, &result)
	return result, err
}

// Info calls the catalog operation "info" on the page.
func (c Client) Info(ctx context.Context) (PageInfo, error) {
	var result PageInfo
	err := c.page.Invoke(ctx, MethodInfo, nil, &result)
	return result, err
}

// InterceptAdd calls the catalog operation "intercept.add" on the page.
func (c Client) InterceptAdd(ctx context.Context, input InterceptAddInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodInterceptAdd, params, &result)
	return result, err
}

// InterceptList calls the catalog operation "intercept.list" on the page.
func (c Client) InterceptList(ctx context.Context) ([]InterceptRuleSummary, error) {
	var result []InterceptRuleSummary
	err := c.page.Invoke(ctx, MethodInterceptList, nil, &result)
	return result, err
}

// InterceptLog calls the catalog operation "intercept.log" on the page.
func (c Client) InterceptLog(ctx context.Context, input InterceptLogInput) ([]InterceptLogRecord, error) {
	var result []InterceptLogRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodInterceptLog, params, &result)
	return result, err
}

// InterceptRemove calls the catalog operation "intercept.remove" on the page.
func (c Client) InterceptRemove(ctx context.Context, input InterceptRemoveInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodInterceptRemove, params, &result)
	return result, err
}

// JSAllow calls the catalog operation "js.allow" on the page.
func (c Client) JSAllow(ctx context.Context, input JSAllowInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodJSAllow, params, &result)
	return result, err
}

// JSBlock calls the catalog operation "js.block" on the page.
func (c Client) JSBlock(ctx context.Context, input JSBlockInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodJSBlock, params, &result)
	return result, err
}

// JSList calls the catalog operation "js.list" on the page.
func (c Client) JSList(ctx context.Context) (ScriptPolicy, error) {
	var result ScriptPolicy
	err := c.page.Invoke(ctx, MethodJSList, nil, &result)
	return result, err
}

// JSMode calls the catalog operation "js.mode" on the page.
func (c Client) JSMode(ctx context.Context, input JSModeInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodJSMode, params, &result)
	return result, err
}

// JSRemove calls the catalog operation "js.remove" on the page.
func (c Client) JSRemove(ctx context.Context, input JSRemoveInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodJSRemove, params, &result)
	return result, err
}

// Key calls the catalog operation "key" on the page.
func (c Client) Key(ctx context.Context, input KeyInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodKey, params, &result)
	return result, err
}

// KeyDown calls the catalog operation "key.down" on the page.
func (c Client) KeyDown(ctx context.Context, input KeyDownInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodKeyDown, params, &result)
	return result, err
}

// KeyUp calls the catalog operation "key.up" on the page.
func (c Client) KeyUp(ctx context.Context, input KeyUpInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodKeyUp, params, &result)
	return result, err
}

// LoadState calls the catalog operation "load_state" on the page.
func (c Client) LoadState(ctx context.Context, input LoadStateInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodLoadState, params, &result)
	return result, err
}

// MouseDown calls the catalog operation "mouse.down" on the page.
func (c Client) MouseDown(ctx context.Context, input MouseDownInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodMouseDown, params, &result)
	return result, err
}

// MouseMove calls the catalog operation "mouse.move" on the page.
func (c Client) MouseMove(ctx context.Context, input MouseMoveInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodMouseMove, params, &result)
	return result, err
}

// MouseUp calls the catalog operation "mouse.up" on the page.
func (c Client) MouseUp(ctx context.Context, input MouseUpInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodMouseUp, params, &result)
	return result, err
}

// NetworkClear calls the catalog operation "network.clear" on the page.
func (c Client) NetworkClear(ctx context.Context) (NetworkCleared, error) {
	var result NetworkCleared
	err := c.page.Invoke(ctx, MethodNetworkClear, nil, &result)
	return result, err
}

// NetworkExport calls the catalog operation "network.export" on the page.
func (c Client) NetworkExport(ctx context.Context, input NetworkExportInput) (NetworkExport, error) {
	var result NetworkExport
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodNetworkExport, params, &result)
	return result, err
}

// NetworkLog calls the catalog operation "network.log" on the page.
func (c Client) NetworkLog(ctx context.Context, input NetworkLogInput) (NetworkLog, error) {
	var result NetworkLog
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodNetworkLog, params, &result)
	return result, err
}

// NetworkRecordStart calls the catalog operation "network.record.start" on the page.
func (c Client) NetworkRecordStart(ctx context.Context, input NetworkRecordStartInput) (NetworkRecording, error) {
	var result NetworkRecording
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodNetworkRecordStart, params, &result)
	return result, err
}

// NetworkRecordStatus calls the catalog operation "network.record.status" on the page.
func (c Client) NetworkRecordStatus(ctx context.Context) (NetworkRecording, error) {
	var result NetworkRecording
	err := c.page.Invoke(ctx, MethodNetworkRecordStatus, nil, &result)
	return result, err
}

// NetworkRecordStop calls the catalog operation "network.record.stop" on the page.
func (c Client) NetworkRecordStop(ctx context.Context) (NetworkRecording, error) {
	var result NetworkRecording
	err := c.page.Invoke(ctx, MethodNetworkRecordStop, nil, &result)
	return result, err
}

// NetworkShow calls the catalog operation "network.show" on the page.
func (c Client) NetworkShow(ctx context.Context, input NetworkShowInput) (NetworkShow, error) {
	var result NetworkShow
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodNetworkShow, params, &result)
	return result, err
}

// NetworkWait calls the catalog operation "network.wait" on the page.
func (c Client) NetworkWait(ctx context.Context, input NetworkWaitInput) (NetworkMatch, error) {
	var result NetworkMatch
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodNetworkWait, params, &result)
	return result, err
}

// Observe calls the catalog operation "observe" on the page.
func (c Client) Observe(ctx context.Context, input ObserveInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodObserve, params, &result)
	return result, err
}

// Open calls the catalog operation "open" on the page.
func (c Client) Open(ctx context.Context, input OpenInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodOpen, params, &result)
	return result, err
}

// ReleaseAllInputs calls the catalog operation "release_all_inputs" on the page.
func (c Client) ReleaseAllInputs(ctx context.Context) (string, error) {
	var result string
	err := c.page.Invoke(ctx, MethodReleaseAllInputs, nil, &result)
	return result, err
}

// Reload calls the catalog operation "reload" on the page.
func (c Client) Reload(ctx context.Context) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	err := c.page.Invoke(ctx, MethodReload, nil, &result)
	return result, err
}

// SaveState calls the catalog operation "save_state" on the page.
func (c Client) SaveState(ctx context.Context, input SaveStateInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodSaveState, params, &result)
	return result, err
}

// Screenshot calls the catalog operation "screenshot" on the page.
func (c Client) Screenshot(ctx context.Context, input ScreenshotInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodScreenshot, params, &result)
	return result, err
}

// ScriptClear calls the catalog operation "script.clear" on the page.
func (c Client) ScriptClear(ctx context.Context) (ScriptClearResult, error) {
	var result ScriptClearResult
	err := c.page.Invoke(ctx, MethodScriptClear, nil, &result)
	return result, err
}

// ScriptRun calls the catalog operation "script.run" on the page.
func (c Client) ScriptRun(ctx context.Context, input ScriptRunInput) (eoka.ScriptRunResult, error) {
	var result eoka.ScriptRunResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodScriptRun, params, &result)
	return result, err
}

// ScriptSave calls the catalog operation "script.save" on the page.
func (c Client) ScriptSave(ctx context.Context, input ScriptSaveInput) (eoka.ScriptSaveResult, error) {
	var result eoka.ScriptSaveResult
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodScriptSave, params, &result)
	return result, err
}

// ScriptShow calls the catalog operation "script.show" on the page.
func (c Client) ScriptShow(ctx context.Context) (eoka.ScriptTrace, error) {
	var result eoka.ScriptTrace
	err := c.page.Invoke(ctx, MethodScriptShow, nil, &result)
	return result, err
}

// Scroll calls the catalog operation "scroll" on the page.
func (c Client) Scroll(ctx context.Context, input ScrollInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodScroll, params, &result)
	return result, err
}

// Select calls the catalog operation "select" on the page.
func (c Client) Select(ctx context.Context, input SelectInput) (eoka.OperationRecord, error) {
	var result eoka.OperationRecord
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodSelect, params, &result)
	return result, err
}

// SetCookie calls the catalog operation "set_cookie" on the page.
func (c Client) SetCookie(ctx context.Context, input SetCookieInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodSetCookie, params, &result)
	return result, err
}

// SetStorage calls the catalog operation "set_storage" on the page.
func (c Client) SetStorage(ctx context.Context, input SetStorageInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodSetStorage, params, &result)
	return result, err
}

// Snapshot calls the catalog operation "snapshot" on the page.
func (c Client) Snapshot(ctx context.Context, input SnapshotInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodSnapshot, params, &result)
	return result, err
}

// SpaInfo calls the catalog operation "spa.info" on the page.
func (c Client) SpaInfo(ctx context.Context) (SPAInfo, error) {
	var result SPAInfo
	err := c.page.Invoke(ctx, MethodSpaInfo, nil, &result)
	return result, err
}

// SpaNavigate calls the catalog operation "spa.navigate" on the page.
func (c Client) SpaNavigate(ctx context.Context, input SPANavigateInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodSpaNavigate, params, &result)
	return result, err
}

// Storage calls the catalog operation "storage" on the page.
func (c Client) Storage(ctx context.Context, input StorageInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodStorage, params, &result)
	return result, err
}

// Text calls the catalog operation "text" on the page.
func (c Client) Text(ctx context.Context) (string, error) {
	var result string
	err := c.page.Invoke(ctx, MethodText, nil, &result)
	return result, err
}

// Wait calls the catalog operation "wait" on the page.
func (c Client) Wait(ctx context.Context, input WaitInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodWait, params, &result)
	return result, err
}

// WasmFind calls the catalog operation "wasm.find" on the page.
func (c Client) WasmFind(ctx context.Context, input WasmFindInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodWasmFind, params, &result)
	return result, err
}

// WasmInfo calls the catalog operation "wasm.info" on the page.
func (c Client) WasmInfo(ctx context.Context) ([]WasmMemory, error) {
	var result []WasmMemory
	err := c.page.Invoke(ctx, MethodWasmInfo, nil, &result)
	return result, err
}

// WasmRead calls the catalog operation "wasm.read" on the page.
func (c Client) WasmRead(ctx context.Context, input WasmReadInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodWasmRead, params, &result)
	return result, err
}

// WasmWrite calls the catalog operation "wasm.write" on the page.
func (c Client) WasmWrite(ctx context.Context, input WasmWriteInput) (string, error) {
	var result string
	params, err := encode(input)
	if err != nil {
		return result, err
	}
	err = c.page.Invoke(ctx, MethodWasmWrite, params, &result)
	return result, err
}

// BackInput is part of the back operation's input.
type BackInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	TimeoutMS   *uint64 `json:"timeout_ms,omitempty"`
}

// CaptchaDatadomeInput is part of the captcha.datadome operation's input.
type CaptchaDatadomeInput struct {
	MaxAttempts *uint64 `json:"max_attempts,omitempty"`
	TimeoutMS   *uint64 `json:"timeout_ms,omitempty"`
}

// CaptchaDatadomeResult is part of an operation's result.
type CaptchaDatadomeResult struct {
	ElapsedMS uint64 `json:"elapsed_ms"`
	Outcome   string `json:"outcome"`
	TabID     string `json:"tab_id"`
}

// CaptchaDetection is part of an operation's result.
type CaptchaDetection struct {
	Detected bool    `json:"detected"`
	Sitekey  *string `json:"sitekey,omitempty"`
	Type     *string `json:"type,omitempty"`
}

// CaptchaInjectInput is part of the captcha.inject operation's input.
type CaptchaInjectInput struct {
	Callback    *string `json:"callback,omitempty"`
	CaptchaType string  `json:"captcha_type,omitempty"`
	ClickAfter  *string `json:"click_after,omitempty"`
	Token       string  `json:"token"`
}

// ClickAfter is part of an operation's result.
type ClickAfter struct {
	Clicked string `json:"clicked"`
	Target  string `json:"target"`
}

// CaptchaInjectResult is part of an operation's result.
type CaptchaInjectResult struct {
	Callbacks       []string    `json:"callbacks"`
	ClickAfter      *ClickAfter `json:"click_after,omitempty"`
	Created         []string    `json:"created"`
	Errors          []string    `json:"errors"`
	Kind            string      `json:"kind"`
	NextAction      *string     `json:"next_action,omitempty"`
	SolverUserAgent *string     `json:"solverUserAgent,omitempty"`
	UpdatedCount    uint64      `json:"updated_count"`
}

// CaptchaTurnstileInput is part of the captcha.turnstile operation's input.
type CaptchaTurnstileInput struct {
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// CaptchaTurnstileResult is part of an operation's result.
type CaptchaTurnstileResult struct {
	Clicks    uint64 `json:"clicks"`
	ElapsedMS uint64 `json:"elapsed_ms"`
	TabID     string `json:"tab_id"`
}

// ClickInput is part of the click operation's input.
type ClickInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect       *eoka.Expectation `json:"expect,omitempty"`
	InterceptNav *string           `json:"intercept_nav,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	// Target is target element. Supports scoped refs from view, text:Submit,
	// placeholder:Email, label:Email, role:button or role:button:Save (role plus
	// accessible name), css:form button, id:my-btn, or plain text search.
	Target    string  `json:"target"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// ClickShadowInput is part of the click_shadow operation's input.
type ClickShadowInput struct {
	// FrameID is frame ID from `frames`; the top frame when omitted.
	FrameID *string `json:"frame_id,omitempty"`
	// Selector is cSS selector, matched through open and closed shadow roots.
	Selector  string  `json:"selector"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// ShadowClick is part of an operation's result.
type ShadowClick struct {
	FrameID  string  `json:"frame_id"`
	Selector string  `json:"selector"`
	X        float64 `json:"x"`
	Y        float64 `json:"y"`
}

// CloneFromInput is part of the clone_from operation's input.
type CloneFromInput struct {
	Source string  `json:"source"`
	To     *string `json:"to,omitempty"`
}

// ConsoleInput is part of the console operation's input.
type ConsoleInput struct {
	Clear *bool   `json:"clear,omitempty"`
	Level *string `json:"level,omitempty"`
}

// ConsoleEntry is part of an operation's result.
type ConsoleEntry struct {
	Level string `json:"level"`
	Text  string `json:"text"`
	Ts    uint64 `json:"ts"`
}

// CookiePartition is part of an operation's result.
type CookiePartition struct {
	HasCrossSiteAncestor bool   `json:"hasCrossSiteAncestor,omitempty"`
	TopLevelSite         string `json:"topLevelSite"`
}

// Cookie is part of an operation's result.
type Cookie struct {
	Domain       string           `json:"domain"`
	Expires      *float64         `json:"expires,omitempty"`
	HTTPOnly     bool             `json:"httpOnly"`
	Name         string           `json:"name"`
	PartitionKey *CookiePartition `json:"partitionKey,omitempty"`
	Path         string           `json:"path"`
	SameSite     *string          `json:"sameSite,omitempty"`
	Secure       bool             `json:"secure"`
	Value        string           `json:"value"`
}

// DeleteCookieInput is part of the delete_cookie operation's input.
type DeleteCookieInput struct {
	Domain *string `json:"domain,omitempty"`
	Name   string  `json:"name"`
}

// DialogAcceptInput is part of the dialog.accept operation's input.
type DialogAcceptInput struct {
	// PromptText is text to enter for a prompt() dialog; ignored for alert and
	// confirm.
	PromptText *string `json:"prompt_text,omitempty"`
}

// DoubleClickInput is part of the double_click operation's input.
type DoubleClickInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	// Target is target element. Supports scoped refs from view, text:Submit,
	// placeholder:Email, label:Email, role:button or role:button:Save (role plus
	// accessible name), css:form button, id:my-btn, or plain text search.
	Target    string  `json:"target"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// DownloadCancelInput is part of the download.cancel operation's input.
type DownloadCancelInput struct {
	ID string `json:"id"`
}

// DownloadResult is part of an operation's result.
type DownloadResult struct {
	Completion        *string           `json:"completion,omitempty"`
	CreatedAtMS       uint64            `json:"created_at_ms"`
	Error             *eoka.ErrorDetail `json:"error,omitempty"`
	ID                string            `json:"id"`
	NativeComplete    bool              `json:"native_complete,omitempty"`
	NativeGuid        *string           `json:"native_guid,omitempty"`
	Output            string            `json:"output"`
	PublishedPath     *string           `json:"published_path,omitempty"`
	ReceivedBytes     uint64            `json:"received_bytes"`
	Sha256            *string           `json:"sha256,omitempty"`
	SourceURL         *string           `json:"source_url,omitempty"`
	StagingPath       *string           `json:"staging_path,omitempty"`
	State             string            `json:"state"`
	SuggestedFilename *string           `json:"suggested_filename,omitempty"`
	TabID             string            `json:"tab_id"`
	TotalBytes        *uint64           `json:"total_bytes,omitempty"`
	UpdatedAtMS       uint64            `json:"updated_at_ms"`
}

// DownloadGetInput is part of the download.get operation's input.
type DownloadGetInput struct {
	ID string `json:"id"`
}

// DownloadRecord is part of an operation's result.
type DownloadRecord struct {
	CreatedAtMS       uint64            `json:"created_at_ms"`
	Error             *eoka.ErrorDetail `json:"error,omitempty"`
	ID                string            `json:"id"`
	NativeComplete    bool              `json:"native_complete,omitempty"`
	NativeGuid        *string           `json:"native_guid,omitempty"`
	Output            string            `json:"output"`
	PublishedPath     *string           `json:"published_path,omitempty"`
	ReceivedBytes     uint64            `json:"received_bytes"`
	Sha256            *string           `json:"sha256,omitempty"`
	SourceURL         *string           `json:"source_url,omitempty"`
	StagingPath       *string           `json:"staging_path,omitempty"`
	State             string            `json:"state"`
	SuggestedFilename *string           `json:"suggested_filename,omitempty"`
	TabID             string            `json:"tab_id"`
	TotalBytes        *uint64           `json:"total_bytes,omitempty"`
	UpdatedAtMS       uint64            `json:"updated_at_ms"`
}

// DownloadStartInput is part of the download.start operation's input.
type DownloadStartInput struct {
	Click       *string `json:"click,omitempty"`
	ExpectBytes *uint64 `json:"expect_bytes,omitempty"`
	OperationID *string `json:"operation_id,omitempty"`
	// Output is absolute output filename. Must not exist; its parent directory
	// must exist.
	Output         string  `json:"output"`
	StartTimeoutMS *uint64 `json:"start_timeout_ms,omitempty"`
	URL            *string `json:"url,omitempty"`
}

// DownloadWaitInput is part of the download.wait operation's input.
type DownloadWaitInput struct {
	ID        string  `json:"id"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// StorageDump is part of an operation's result.
type StorageDump struct {
	LocalStorage   map[string]string `json:"localStorage"`
	SessionStorage map[string]string `json:"sessionStorage"`
}

// EmulateInput is part of the emulate operation's input.
type EmulateInput struct {
	Desktop *bool    `json:"desktop,omitempty"`
	Dpr     *float64 `json:"dpr,omitempty"`
	Height  *uint64  `json:"height,omitempty"`
	Reset   *bool    `json:"reset,omitempty"`
	Width   *uint64  `json:"width,omitempty"`
}

// ErrorsInput is part of the errors operation's input.
type ErrorsInput struct {
	Clear *bool `json:"clear,omitempty"`
}

// PageError is part of an operation's result.
type PageError struct {
	Col     uint64 `json:"col"`
	Line    uint64 `json:"line"`
	Message string `json:"message"`
	Source  string `json:"source"`
	Stack   string `json:"stack"`
	Ts      uint64 `json:"ts"`
}

// EvalInput is part of the eval operation's input.
type EvalInput struct {
	Arguments []json.RawMessage `json:"arguments,omitempty"`
	Code      *string           `json:"code,omitempty"`
	File      *string           `json:"file,omitempty"`
	// Function is treat code as function source and call it with arguments as
	// written, without expression or statement wrapping; conflicts with raw.
	Function *bool `json:"function,omitempty"`
	// JSON is with raw, return the expression's value as strict JSON, failing on
	// values JSON cannot represent.
	JSON    *bool   `json:"json,omitempty"`
	MaxSize *uint64 `json:"max_size,omitempty"`
	NoAwait *bool   `json:"no_await,omitempty"`
	Raw     *bool   `json:"raw,omitempty"`
}

// ExecInput is part of the exec operation's input.
type ExecInput struct {
	Arguments []json.RawMessage `json:"arguments,omitempty"`
	Code      *string           `json:"code,omitempty"`
	File      *string           `json:"file,omitempty"`
	// Function is treat code as function source and call it with arguments as
	// written, without expression or statement wrapping; conflicts with raw.
	Function *bool `json:"function,omitempty"`
	// JSON is with raw, return the expression's value as strict JSON, failing on
	// values JSON cannot represent.
	JSON    *bool   `json:"json,omitempty"`
	MaxSize *uint64 `json:"max_size,omitempty"`
	NoAwait *bool   `json:"no_await,omitempty"`
	Raw     *bool   `json:"raw,omitempty"`
}

// ExistsInput is part of the exists operation's input.
type ExistsInput struct {
	// Selector is cSS selector of the element.
	Selector string `json:"selector"`
}

// Existence is part of an operation's result.
type Existence struct {
	Exists bool `json:"exists"`
}

// FakeCameraInput is part of the fake_camera operation's input.
type FakeCameraInput struct {
	File      string `json:"file"`
	LoopVideo *bool  `json:"loop_video,omitempty"`
}

// FetchInput is part of the fetch operation's input.
type FetchInput struct {
	Body     *string         `json:"body,omitempty"`
	BodyOnly *bool           `json:"body_only,omitempty"`
	Headers  json.RawMessage `json:"headers,omitempty"`
	// MaxBody is raw text byte limit: default 8192, maximum 16777216; zero
	// inspects headers only.
	MaxBody  *uint64 `json:"max_body,omitempty"`
	Method   *string `json:"method,omitempty"`
	Redirect *string `json:"redirect,omitempty"`
	URL      string  `json:"url"`
}

// FillInput is part of the fill operation's input.
type FillInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// InputMode is text event delivery, independent of pointer pacing.
	InputMode json.RawMessage `json:"input_mode,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	// Target is target input. Supports scoped refs from view, text:Email,
	// label:Email, placeholder:Enter code, role:textbox:Email, css:input.search,
	// id:email-field, or plain text search.
	Target    string  `json:"target"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
	// Value is value to enter into the element (`text` is accepted too).
	Value string `json:"value"`
}

// FindInput is part of the find operation's input.
type FindInput struct {
	// Text is text substring to search for, matched case-insensitively.
	Text string `json:"text"`
}

// ForwardInput is part of the forward operation's input.
type ForwardInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	TimeoutMS   *uint64 `json:"timeout_ms,omitempty"`
}

// FrameEvalInput is part of the frame_eval operation's input.
type FrameEvalInput struct {
	Code *string `json:"code,omitempty"`
	File *string `json:"file,omitempty"`
	// Frame is cSS selector matching exactly one iframe/frame in the top document,
	// or id:<frame-id> from frames for explicit/nested selection. Bare URLs and
	// indices are not supported. Evaluation uses an isolated world, not page-owned
	// JavaScript globals.
	Frame string `json:"frame"`
}

// FrameSummary is part of an operation's result.
type FrameSummary struct {
	ID   string  `json:"id"`
	Name *string `json:"name,omitempty"`
	URL  string  `json:"url"`
}

// GetAttributeInput is part of the get_attribute operation's input.
type GetAttributeInput struct {
	// Name is attribute name, for example href.
	Name string `json:"name"`
	// Selector is cSS selector of the element.
	Selector string `json:"selector"`
}

// AttributeValue is part of an operation's result.
type AttributeValue struct {
	Value *string `json:"value,omitempty"`
}

// GetTextInput is part of the get_text operation's input.
type GetTextInput struct {
	// Selector is cSS selector of the element.
	Selector string `json:"selector"`
}

// HeadersInput is part of the headers operation's input.
type HeadersInput struct {
	HeadersJSON string `json:"headers_json"`
}

// HoverInput is part of the hover operation's input.
type HoverInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	// Target is target element. Supports scoped refs from view, text:Submit,
	// placeholder:Email, label:Email, role:button or role:button:Save (role plus
	// accessible name), css:form button, id:my-btn, or plain text search.
	Target    string  `json:"target"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// PageInfo is part of an operation's result.
type PageInfo struct {
	Title string `json:"title"`
	URL   string `json:"url"`
}

// InterceptAddInput is part of the intercept.add operation's input.
type InterceptAddInput struct {
	Capture    *string `json:"capture,omitempty"`
	Respond    *string `json:"respond,omitempty"`
	Status     *uint64 `json:"status,omitempty"`
	URLPattern string  `json:"url_pattern"`
}

// InterceptRuleSummary is part of an operation's result.
type InterceptRuleSummary struct {
	Capture *string `json:"capture,omitempty"`
	ID      uint64  `json:"id"`
	Pattern string  `json:"pattern"`
	Respond *string `json:"respond,omitempty"`
	Status  uint64  `json:"status"`
}

// InterceptLogInput is part of the intercept.log operation's input.
type InterceptLogInput struct {
	Clear *bool `json:"clear,omitempty"`
}

// InterceptLogRecord is part of an operation's result.
type InterceptLogRecord struct {
	Action         string  `json:"action"`
	HasBody        bool    `json:"has_body"`
	Method         string  `json:"method"`
	NetworkEntryID *uint64 `json:"network_entry_id,omitempty"`
	NetworkID      *string `json:"network_id,omitempty"`
	RuleID         uint64  `json:"rule_id"`
	SessionID      *string `json:"session_id,omitempty"`
	URL            string  `json:"url"`
}

// InterceptRemoveInput is part of the intercept.remove operation's input.
type InterceptRemoveInput struct {
	ID string `json:"id"`
}

// JSAllowInput is part of the js.allow operation's input.
type JSAllowInput struct {
	Domain string `json:"domain"`
}

// ScriptPolicy is part of an operation's result.
type ScriptPolicy struct {
	Allow []string `json:"allow"`
	Block []string `json:"block"`
	Mode  string   `json:"mode"`
}

// JSBlockInput is part of the js.block operation's input.
type JSBlockInput struct {
	Domain string `json:"domain"`
}

// JSModeInput is part of the js.mode operation's input.
type JSModeInput struct {
	Mode string `json:"mode"`
}

// JSRemoveInput is part of the js.remove operation's input.
type JSRemoveInput struct {
	Domain string `json:"domain"`
}

// KeyInput is part of the key operation's input.
type KeyInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// Key is key to press, for example Enter, Tab, Escape, ArrowDown, or
	// Backspace.
	Key string `json:"key"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	TimeoutMS   *uint64 `json:"timeout_ms,omitempty"`
}

// KeyDownInput is part of the key.down operation's input.
type KeyDownInput struct {
	// Key is key to hold or release, for example Shift, Control, or a.
	Key string `json:"key"`
}

// KeyUpInput is part of the key.up operation's input.
type KeyUpInput struct {
	// Key is key to hold or release, for example Shift, Control, or a.
	Key string `json:"key"`
}

// LoadStateInput is part of the load_state operation's input.
type LoadStateInput struct {
	NoNavigate *bool  `json:"no_navigate,omitempty"`
	Path       string `json:"path"`
}

// MouseDownInput is part of the mouse.down operation's input.
type MouseDownInput struct {
	// Button is mouse button to hold or release.
	Button string `json:"button"`
	// X is viewport horizontal coordinate in CSS pixels.
	X float64 `json:"x"`
	// Y is viewport vertical coordinate in CSS pixels.
	Y float64 `json:"y"`
}

// MouseMoveInput is part of the mouse.move operation's input.
type MouseMoveInput struct {
	// X is viewport horizontal coordinate in CSS pixels.
	X float64 `json:"x"`
	// Y is viewport vertical coordinate in CSS pixels.
	Y float64 `json:"y"`
}

// MouseUpInput is part of the mouse.up operation's input.
type MouseUpInput struct {
	// Button is mouse button to hold or release.
	Button string `json:"button"`
	// X is viewport horizontal coordinate in CSS pixels.
	X float64 `json:"x"`
	// Y is viewport vertical coordinate in CSS pixels.
	Y float64 `json:"y"`
}

// NetworkMeta is part of an operation's result.
type NetworkMeta struct {
	Active            bool     `json:"active"`
	BodyFailed        uint64   `json:"body_failed"`
	BodyPending       uint64   `json:"body_pending"`
	EntryCount        uint64   `json:"entry_count"`
	InFlight          uint64   `json:"in_flight"`
	LastID            uint64   `json:"last_id"`
	Namespace         string   `json:"namespace"`
	NextSince         uint64   `json:"next_since"`
	SuggestedCommands []string `json:"suggested_commands"`
	Warnings          []string `json:"warnings"`
}

// NetworkCleared is part of an operation's result.
type NetworkCleared struct {
	Cleared bool        `json:"cleared"`
	Meta    NetworkMeta `json:"meta"`
}

// NetworkExportInput is part of the network.export operation's input.
type NetworkExportInput struct {
	Format   string  `json:"format,omitempty"`
	Path     string  `json:"path"`
	SettleMS *uint64 `json:"settle_ms,omitempty"`
}

// NetworkExport is part of an operation's result.
type NetworkExport struct {
	BodyOmitted     uint64      `json:"body_omitted"`
	BodyPending     uint64      `json:"body_pending"`
	Entries         uint64      `json:"entries"`
	Exported        uint64      `json:"exported"`
	Format          string      `json:"format"`
	Meta            NetworkMeta `json:"meta"`
	Path            string      `json:"path"`
	SkippedInFlight uint64      `json:"skipped_in_flight"`
	Warnings        []string    `json:"warnings"`
}

// NetworkLogInput is part of the network.log operation's input.
type NetworkLogInput struct {
	Compact *bool   `json:"compact,omitempty"`
	Limit   *uint64 `json:"limit,omitempty"`
	Method  *string `json:"method,omitempty"`
	Pattern *string `json:"pattern,omitempty"`
	Since   *uint64 `json:"since,omitempty"`
	Status  *uint64 `json:"status,omitempty"`
}

// NetworkLogFilters is part of an operation's result.
type NetworkLogFilters struct {
	Compact bool    `json:"compact"`
	Limit   uint64  `json:"limit"`
	Method  *string `json:"method,omitempty"`
	Pattern *string `json:"pattern,omitempty"`
	Since   *uint64 `json:"since,omitempty"`
	Status  *uint64 `json:"status,omitempty"`
}

// NetworkLog is part of an operation's result.
type NetworkLog struct {
	Count   uint64            `json:"count"`
	Entries []json.RawMessage `json:"entries"`
	Filters NetworkLogFilters `json:"filters"`
	Meta    NetworkMeta       `json:"meta"`
}

// NetworkRecordStartInput is part of the network.record.start operation's input.
type NetworkRecordStartInput struct {
	Clear        *bool    `json:"clear,omitempty"`
	MaxBodyBytes *uint64  `json:"max_body_bytes,omitempty"`
	NoBodies     *bool    `json:"no_bodies,omitempty"`
	Patterns     []string `json:"patterns,omitempty"`
}

// NetworkStatus is part of an operation's result.
type NetworkStatus struct {
	Active            bool     `json:"active"`
	BodyFailed        uint64   `json:"body_failed"`
	BodyLimitBytes    uint64   `json:"body_limit_bytes"`
	BodyPending       uint64   `json:"body_pending"`
	CapturedBodyBytes uint64   `json:"captured_body_bytes"`
	DroppedEvents     uint64   `json:"dropped_events"`
	EntryCount        uint64   `json:"entry_count"`
	InFlight          uint64   `json:"in_flight"`
	LaggedEvents      uint64   `json:"lagged_events"`
	LastID            uint64   `json:"last_id"`
	NextSince         uint64   `json:"next_since"`
	Patterns          []string `json:"patterns"`
	PerBodyLimitBytes uint64   `json:"per_body_limit_bytes"`
	SessionID         *string  `json:"session_id,omitempty"`
	StartedAt         *uint64  `json:"started_at,omitempty"`
	TargetID          *string  `json:"target_id,omitempty"`
}

// NetworkRecording is part of an operation's result.
type NetworkRecording struct {
	Meta   NetworkMeta   `json:"meta"`
	Status NetworkStatus `json:"status"`
}

// NetworkShowInput is part of the network.show operation's input.
type NetworkShowInput struct {
	Body    *bool   `json:"body,omitempty"`
	ID      uint64  `json:"id"`
	MaxBody *uint64 `json:"max_body,omitempty"`
}

// NetworkShow is part of an operation's result.
type NetworkShow struct {
	Entry json.RawMessage `json:"entry"`
	Meta  NetworkMeta     `json:"meta"`
}

// NetworkWaitInput is part of the network.wait operation's input.
type NetworkWaitInput struct {
	IncludeExisting *bool   `json:"include_existing,omitempty"`
	Method          *string `json:"method,omitempty"`
	Pattern         *string `json:"pattern,omitempty"`
	Since           *uint64 `json:"since,omitempty"`
	Status          *uint64 `json:"status,omitempty"`
	Timeout         *uint64 `json:"timeout,omitempty"`
}

// NetworkBodySummary is part of an operation's result.
type NetworkBodySummary struct {
	Base64  bool    `json:"base64"`
	Bytes   uint64  `json:"bytes"`
	Omitted *string `json:"omitted,omitempty"`
}

// NetworkLogEntry is part of an operation's result.
type NetworkLogEntry struct {
	Complete     bool                `json:"complete"`
	DurationMS   float64             `json:"duration_ms"`
	Failed       *string             `json:"failed,omitempty"`
	ID           uint64              `json:"id"`
	Method       string              `json:"method"`
	RequestBody  *NetworkBodySummary `json:"request_body,omitempty"`
	ResourceType *string             `json:"resource_type,omitempty"`
	ResponseBody *NetworkBodySummary `json:"response_body,omitempty"`
	Status       *uint64             `json:"status,omitempty"`
	URL          string              `json:"url"`
}

// NetworkMatch is part of an operation's result.
type NetworkMatch struct {
	Entry   NetworkLogEntry `json:"entry"`
	Matched bool            `json:"matched"`
	Meta    NetworkMeta     `json:"meta"`
}

// ObserveInput is part of the observe operation's input.
type ObserveInput struct {
	// Filter is filter: 'inputs' for form elements, 'buttons' for buttons and
	// links, or 'all' for all observed elements.
	Filter *string `json:"filter,omitempty"`
	// Max is maximum elements to return.
	Max        *uint64 `json:"max,omitempty"`
	Structured *bool   `json:"structured,omitempty"`
}

// OpenInput is part of the open operation's input.
type OpenInput struct {
	BypassCSP *bool `json:"bypass_csp,omitempty"`
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect    *eoka.Expectation `json:"expect,omitempty"`
	Headers   json.RawMessage   `json:"headers,omitempty"`
	InjectJS  *string           `json:"inject_js,omitempty"`
	LoadState *string           `json:"load_state,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	TimeoutMS   *uint64 `json:"timeout_ms,omitempty"`
	URL         string  `json:"url"`
	UserAgent   *string `json:"user_agent,omitempty"`
}

// SaveStateInput is part of the save_state operation's input.
type SaveStateInput struct {
	// Path is file path.
	Path string `json:"path"`
}

// ScreenshotInput is part of the screenshot operation's input.
type ScreenshotInput struct {
	Annotate *bool `json:"annotate,omitempty"`
	// Clip is document-relative CSS pixel region; conflicts with full_page.
	Clip *eoka.ScreenshotClip `json:"clip,omitempty"`
	// Format is image format; PNG when omitted.
	Format *string `json:"format,omitempty"`
	// FullPage is capture the whole scrollable page instead of the viewport.
	FullPage *bool `json:"full_page,omitempty"`
	// Inline is return the image as base64 dataBase64 instead of writing a file;
	// conflicts with output.
	Inline *bool   `json:"inline,omitempty"`
	Output *string `json:"output,omitempty"`
	// Quality is jPEG or WebP quality, 0 to 100.
	Quality *uint64 `json:"quality,omitempty"`
}

// ScriptClearResult is part of an operation's result.
type ScriptClearResult struct {
	Cleared uint64 `json:"cleared"`
}

// ScriptRunInput is part of the script.run operation's input.
type ScriptRunInput struct {
	// BaseDir is absolute directory that relative `include` paths in eoka-runner
	// YAML resolve against. Defaults to the server's working directory.
	BaseDir *string `json:"base_dir,omitempty"`
	// Params is values for the script's ${name} params, for example
	// {"email":"ada@example.com","password":"..."}. Every required param needs a
	// value.
	Params map[string]string `json:"params,omitempty"`
	// TimeoutMS is deadline for the whole replay in milliseconds. Defaults to
	// 300000. Each step also keeps its own recorded timeout.
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
	// Yaml is script YAML text, as script_save returned it, or any eoka-runner
	// YAML.
	Yaml string `json:"yaml"`
}

// ScriptSaveInput is part of the script.save operation's input.
type ScriptSaveInput struct {
	// AllowUnstable is save steps whose target has no replayable locator. Off by
	// default: such steps are refused with the reason, so act on them again with a
	// role:, label:, placeholder: or css: target first.
	AllowUnstable *bool `json:"allow_unstable,omitempty"`
	// FromStep is first recorded step to save, numbered as script_show lists them.
	// Defaults to 1.
	FromStep *uint64 `json:"from_step,omitempty"`
	// InlineValues is write filled and typed text literally, passwords included.
	// Off by default: each typed value becomes a required ${param} and never
	// appears in the YAML.
	InlineValues *bool `json:"inline_values,omitempty"`
	// Name is script name written to the YAML. Defaults to "Recorded flow".
	Name *string `json:"name,omitempty"`
}

// ScrollInput is part of the scroll operation's input.
type ScrollInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	// Target is target element. Supports scoped refs from view, text:Submit,
	// placeholder:Email, label:Email, role:button or role:button:Save (role plus
	// accessible name), css:form button, id:my-btn, or plain text search.
	Target    string  `json:"target"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
}

// SelectInput is part of the select operation's input.
type SelectInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect *eoka.Expectation `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	// Target is target select element by scoped reference, text, CSS selector, id,
	// or role.
	Target    string  `json:"target"`
	TimeoutMS *uint64 `json:"timeout_ms,omitempty"`
	// Value is option value or visible text to select.
	Value string `json:"value"`
}

// SetCookieInput is part of the set_cookie operation's input.
type SetCookieInput struct {
	Domain *string `json:"domain,omitempty"`
	Name   string  `json:"name"`
	Path   *string `json:"path,omitempty"`
	Value  string  `json:"value"`
}

// SetStorageInput is part of the set_storage operation's input.
type SetStorageInput struct {
	Key            string `json:"key"`
	SessionStorage *bool  `json:"session_storage,omitempty"`
	Value          string `json:"value"`
}

// SnapshotInput is part of the snapshot operation's input.
type SnapshotInput struct {
	All         *bool `json:"all,omitempty"`
	Interactive *bool `json:"interactive,omitempty"`
}

// SPAInfo is part of an operation's result.
type SPAInfo struct {
	CanNavigate bool   `json:"can_navigate"`
	CurrentPath string `json:"current_path"`
	RouterType  string `json:"router_type"`
}

// SPANavigateInput is part of the spa.navigate operation's input.
type SPANavigateInput struct {
	// Path is target path, for example /docs or /about.
	Path string `json:"path"`
}

// StorageInput is part of the storage operation's input.
type StorageInput struct {
	Key            *string `json:"key,omitempty"`
	SessionStorage *bool   `json:"session_storage,omitempty"`
}

// WaitInput is part of the wait operation's input.
type WaitInput struct {
	Expect *eoka.Expectation `json:"expect,omitempty"`
	Load   *string           `json:"load,omitempty"`
	MS     *uint64           `json:"ms,omitempty"`
	// NetworkIdle is wait until no XHR or fetch request has run for this many
	// milliseconds.
	NetworkIdle *uint64 `json:"network_idle,omitempty"`
	// Selector is cSS selector to wait for; see `state`.
	Selector *string `json:"selector,omitempty"`
	// State is what the selector must become. Defaults to visible.
	State   json.RawMessage `json:"state,omitempty"`
	Text    *string         `json:"text,omitempty"`
	Timeout *uint64         `json:"timeout,omitempty"`
	URL     *string         `json:"url,omitempty"`
}

// WasmFindInput is part of the wasm.find operation's input.
type WasmFindInput struct {
	End     *string `json:"end,omitempty"`
	Max     *uint64 `json:"max,omitempty"`
	Memory  *string `json:"memory,omitempty"`
	Pattern string  `json:"pattern"`
	Start   *string `json:"start,omitempty"`
}

// WasmMemory is part of an operation's result.
type WasmMemory struct {
	Pages float64 `json:"pages"`
	Path  string  `json:"path"`
	Size  uint64  `json:"size"`
	Type  string  `json:"type"`
}

// WasmReadInput is part of the wasm.read operation's input.
type WasmReadInput struct {
	Addr   string  `json:"addr"`
	Len    uint64  `json:"len"`
	Memory *string `json:"memory,omitempty"`
}

// WasmWriteInput is part of the wasm.write operation's input.
type WasmWriteInput struct {
	Addr   string  `json:"addr"`
	Hex    string  `json:"hex"`
	Memory *string `json:"memory,omitempty"`
}
