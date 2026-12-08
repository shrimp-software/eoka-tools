// Generated from the eoka operation catalog by scripts/generate-protocol.mjs. Do not edit.

package eoka

import (
	"context"
	"encoding/json"
)

var _ json.RawMessage

// Ops exposes every catalog operation of one page as a typed method. Get it
// with Page.Ops. Prefer Page's own verified methods where one exists: catalog
// actions return their record without verifying the outcome.
type Ops struct {
	p *Page
}

// Ops returns the page's catalog operations.
func (p *Page) Ops() Ops { return Ops{p: p} }

// Back calls the catalog operation "back" on this page.
func (o Ops) Back(ctx context.Context, input BackInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpBack, params, &result)
	return result, err
}

// CaptchaDatadome calls the catalog operation "captcha.datadome" on this page.
func (o Ops) CaptchaDatadome(ctx context.Context, input CaptchaDatadomeInput) (CaptchaDatadomeResult, error) {
	var result CaptchaDatadomeResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpCaptchaDatadome, params, &result)
	return result, err
}

// CaptchaDetect calls the catalog operation "captcha.detect" on this page.
func (o Ops) CaptchaDetect(ctx context.Context) (CaptchaDetection, error) {
	var result CaptchaDetection
	err := o.p.call(ctx, OpCaptchaDetect, nil, &result)
	return result, err
}

// CaptchaInject calls the catalog operation "captcha.inject" on this page.
func (o Ops) CaptchaInject(ctx context.Context, input CaptchaInjectInput) (CaptchaInjectResult, error) {
	var result CaptchaInjectResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpCaptchaInject, params, &result)
	return result, err
}

// CaptchaTurnstile calls the catalog operation "captcha.turnstile" on this page.
func (o Ops) CaptchaTurnstile(ctx context.Context, input CaptchaTurnstileInput) (CaptchaTurnstileResult, error) {
	var result CaptchaTurnstileResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpCaptchaTurnstile, params, &result)
	return result, err
}

// ClearCookies calls the catalog operation "clear_cookies" on this page.
func (o Ops) ClearCookies(ctx context.Context) (string, error) {
	var result string
	err := o.p.call(ctx, OpClearCookies, nil, &result)
	return result, err
}

// Click calls the catalog operation "click" on this page.
func (o Ops) Click(ctx context.Context, input ClickInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpClick, params, &result)
	return result, err
}

// ClickShadow calls the catalog operation "click_shadow" on this page.
func (o Ops) ClickShadow(ctx context.Context, input ClickShadowInput) (ShadowClick, error) {
	var result ShadowClick
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpClickShadow, params, &result)
	return result, err
}

// CloneFrom calls the catalog operation "clone_from" on this page.
func (o Ops) CloneFrom(ctx context.Context, input CloneFromInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpCloneFrom, params, &result)
	return result, err
}

// Console calls the catalog operation "console" on this page.
func (o Ops) Console(ctx context.Context, input ConsoleInput) ([]ConsoleEntry, error) {
	var result []ConsoleEntry
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpConsole, params, &result)
	return result, err
}

// Content calls the catalog operation "content" on this page.
func (o Ops) Content(ctx context.Context) (string, error) {
	var result string
	err := o.p.call(ctx, OpContent, nil, &result)
	return result, err
}

// Cookies calls the catalog operation "cookies" on this page.
func (o Ops) Cookies(ctx context.Context) ([]Cookie, error) {
	var result []Cookie
	err := o.p.call(ctx, OpCookies, nil, &result)
	return result, err
}

// DeleteCookie calls the catalog operation "delete_cookie" on this page.
func (o Ops) DeleteCookie(ctx context.Context, input DeleteCookieInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDeleteCookie, params, &result)
	return result, err
}

// DialogAccept calls the catalog operation "dialog.accept" on this page.
func (o Ops) DialogAccept(ctx context.Context, input DialogAcceptInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDialogAccept, params, &result)
	return result, err
}

// DialogDismiss calls the catalog operation "dialog.dismiss" on this page.
func (o Ops) DialogDismiss(ctx context.Context) (string, error) {
	var result string
	err := o.p.call(ctx, OpDialogDismiss, nil, &result)
	return result, err
}

// DoubleClick calls the catalog operation "double_click" on this page.
func (o Ops) DoubleClick(ctx context.Context, input DoubleClickInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDoubleClick, params, &result)
	return result, err
}

// DownloadCancel calls the catalog operation "download.cancel" on this page.
func (o Ops) DownloadCancel(ctx context.Context, input DownloadCancelInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDownloadCancel, params, &result)
	return result, err
}

// DownloadGet calls the catalog operation "download.get" on this page.
func (o Ops) DownloadGet(ctx context.Context, input DownloadGetInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDownloadGet, params, &result)
	return result, err
}

// DownloadList calls the catalog operation "download.list" on this page.
func (o Ops) DownloadList(ctx context.Context) ([]DownloadRecord, error) {
	var result []DownloadRecord
	err := o.p.call(ctx, OpDownloadList, nil, &result)
	return result, err
}

// DownloadStart calls the catalog operation "download.start" on this page.
func (o Ops) DownloadStart(ctx context.Context, input DownloadStartInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDownloadStart, params, &result)
	return result, err
}

// DownloadWait calls the catalog operation "download.wait" on this page.
func (o Ops) DownloadWait(ctx context.Context, input DownloadWaitInput) (DownloadResult, error) {
	var result DownloadResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpDownloadWait, params, &result)
	return result, err
}

// DumpStorage calls the catalog operation "dump_storage" on this page.
func (o Ops) DumpStorage(ctx context.Context) (StorageDump, error) {
	var result StorageDump
	err := o.p.call(ctx, OpDumpStorage, nil, &result)
	return result, err
}

// Emulate calls the catalog operation "emulate" on this page.
func (o Ops) Emulate(ctx context.Context, input EmulateInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpEmulate, params, &result)
	return result, err
}

// Errors calls the catalog operation "errors" on this page.
func (o Ops) Errors(ctx context.Context, input ErrorsInput) ([]PageError, error) {
	var result []PageError
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpErrors, params, &result)
	return result, err
}

// Eval calls the catalog operation "eval" on this page.
func (o Ops) Eval(ctx context.Context, input EvalInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpEval, params, &result)
	return result, err
}

// Exec calls the catalog operation "exec" on this page.
func (o Ops) Exec(ctx context.Context, input ExecInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpExec, params, &result)
	return result, err
}

// Exists calls the catalog operation "exists" on this page.
func (o Ops) Exists(ctx context.Context, input ExistsInput) (Existence, error) {
	var result Existence
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpExists, params, &result)
	return result, err
}

// FakeCamera calls the catalog operation "fake_camera" on this page.
func (o Ops) FakeCamera(ctx context.Context, input FakeCameraInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpFakeCamera, params, &result)
	return result, err
}

// Fetch calls the catalog operation "fetch" on this page.
func (o Ops) Fetch(ctx context.Context, input FetchInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpFetch, params, &result)
	return result, err
}

// Fill calls the catalog operation "fill" on this page.
func (o Ops) Fill(ctx context.Context, input FillInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpFill, params, &result)
	return result, err
}

// Find calls the catalog operation "find" on this page.
func (o Ops) Find(ctx context.Context, input FindInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpFind, params, &result)
	return result, err
}

// Forward calls the catalog operation "forward" on this page.
func (o Ops) Forward(ctx context.Context, input ForwardInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpForward, params, &result)
	return result, err
}

// FrameEval calls the catalog operation "frame_eval" on this page.
func (o Ops) FrameEval(ctx context.Context, input FrameEvalInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpFrameEval, params, &result)
	return result, err
}

// Frames calls the catalog operation "frames" on this page.
func (o Ops) Frames(ctx context.Context) ([]FrameSummary, error) {
	var result []FrameSummary
	err := o.p.call(ctx, OpFrames, nil, &result)
	return result, err
}

// GetAttribute calls the catalog operation "get_attribute" on this page.
func (o Ops) GetAttribute(ctx context.Context, input GetAttributeInput) (AttributeValue, error) {
	var result AttributeValue
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpGetAttribute, params, &result)
	return result, err
}

// GetText calls the catalog operation "get_text" on this page.
func (o Ops) GetText(ctx context.Context, input GetTextInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpGetText, params, &result)
	return result, err
}

// Headers calls the catalog operation "headers" on this page.
func (o Ops) Headers(ctx context.Context, input HeadersInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpHeaders, params, &result)
	return result, err
}

// Hover calls the catalog operation "hover" on this page.
func (o Ops) Hover(ctx context.Context, input HoverInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpHover, params, &result)
	return result, err
}

// Info calls the catalog operation "info" on this page.
func (o Ops) Info(ctx context.Context) (PageInfo, error) {
	var result PageInfo
	err := o.p.call(ctx, OpInfo, nil, &result)
	return result, err
}

// InterceptAdd calls the catalog operation "intercept.add" on this page.
func (o Ops) InterceptAdd(ctx context.Context, input InterceptAddInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpInterceptAdd, params, &result)
	return result, err
}

// InterceptList calls the catalog operation "intercept.list" on this page.
func (o Ops) InterceptList(ctx context.Context) ([]InterceptRuleSummary, error) {
	var result []InterceptRuleSummary
	err := o.p.call(ctx, OpInterceptList, nil, &result)
	return result, err
}

// InterceptLog calls the catalog operation "intercept.log" on this page.
func (o Ops) InterceptLog(ctx context.Context, input InterceptLogInput) ([]InterceptLogRecord, error) {
	var result []InterceptLogRecord
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpInterceptLog, params, &result)
	return result, err
}

// InterceptRemove calls the catalog operation "intercept.remove" on this page.
func (o Ops) InterceptRemove(ctx context.Context, input InterceptRemoveInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpInterceptRemove, params, &result)
	return result, err
}

// JSAllow calls the catalog operation "js.allow" on this page.
func (o Ops) JSAllow(ctx context.Context, input JSAllowInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpJSAllow, params, &result)
	return result, err
}

// JSBlock calls the catalog operation "js.block" on this page.
func (o Ops) JSBlock(ctx context.Context, input JSBlockInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpJSBlock, params, &result)
	return result, err
}

// JSList calls the catalog operation "js.list" on this page.
func (o Ops) JSList(ctx context.Context) (ScriptPolicy, error) {
	var result ScriptPolicy
	err := o.p.call(ctx, OpJSList, nil, &result)
	return result, err
}

// JSMode calls the catalog operation "js.mode" on this page.
func (o Ops) JSMode(ctx context.Context, input JSModeInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpJSMode, params, &result)
	return result, err
}

// JSRemove calls the catalog operation "js.remove" on this page.
func (o Ops) JSRemove(ctx context.Context, input JSRemoveInput) (ScriptPolicy, error) {
	var result ScriptPolicy
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpJSRemove, params, &result)
	return result, err
}

// Key calls the catalog operation "key" on this page.
func (o Ops) Key(ctx context.Context, input KeyInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpKey, params, &result)
	return result, err
}

// KeyDown calls the catalog operation "key.down" on this page.
func (o Ops) KeyDown(ctx context.Context, input KeyDownInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpKeyDown, params, &result)
	return result, err
}

// KeyUp calls the catalog operation "key.up" on this page.
func (o Ops) KeyUp(ctx context.Context, input KeyUpInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpKeyUp, params, &result)
	return result, err
}

// LoadState calls the catalog operation "load_state" on this page.
func (o Ops) LoadState(ctx context.Context, input LoadStateInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpLoadState, params, &result)
	return result, err
}

// MouseDown calls the catalog operation "mouse.down" on this page.
func (o Ops) MouseDown(ctx context.Context, input MouseDownInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpMouseDown, params, &result)
	return result, err
}

// MouseMove calls the catalog operation "mouse.move" on this page.
func (o Ops) MouseMove(ctx context.Context, input MouseMoveInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpMouseMove, params, &result)
	return result, err
}

// MouseUp calls the catalog operation "mouse.up" on this page.
func (o Ops) MouseUp(ctx context.Context, input MouseUpInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpMouseUp, params, &result)
	return result, err
}

// NetworkClear calls the catalog operation "network.clear" on this page.
func (o Ops) NetworkClear(ctx context.Context) (NetworkCleared, error) {
	var result NetworkCleared
	err := o.p.call(ctx, OpNetworkClear, nil, &result)
	return result, err
}

// NetworkExport calls the catalog operation "network.export" on this page.
func (o Ops) NetworkExport(ctx context.Context, input NetworkExportInput) (NetworkExport, error) {
	var result NetworkExport
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpNetworkExport, params, &result)
	return result, err
}

// NetworkLog calls the catalog operation "network.log" on this page.
func (o Ops) NetworkLog(ctx context.Context, input NetworkLogInput) (NetworkLog, error) {
	var result NetworkLog
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpNetworkLog, params, &result)
	return result, err
}

// NetworkRecordStart calls the catalog operation "network.record.start" on this page.
func (o Ops) NetworkRecordStart(ctx context.Context, input NetworkRecordStartInput) (NetworkRecording, error) {
	var result NetworkRecording
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpNetworkRecordStart, params, &result)
	return result, err
}

// NetworkRecordStatus calls the catalog operation "network.record.status" on this page.
func (o Ops) NetworkRecordStatus(ctx context.Context) (NetworkRecording, error) {
	var result NetworkRecording
	err := o.p.call(ctx, OpNetworkRecordStatus, nil, &result)
	return result, err
}

// NetworkRecordStop calls the catalog operation "network.record.stop" on this page.
func (o Ops) NetworkRecordStop(ctx context.Context) (NetworkRecording, error) {
	var result NetworkRecording
	err := o.p.call(ctx, OpNetworkRecordStop, nil, &result)
	return result, err
}

// NetworkShow calls the catalog operation "network.show" on this page.
func (o Ops) NetworkShow(ctx context.Context, input NetworkShowInput) (NetworkShow, error) {
	var result NetworkShow
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpNetworkShow, params, &result)
	return result, err
}

// NetworkWait calls the catalog operation "network.wait" on this page.
func (o Ops) NetworkWait(ctx context.Context, input NetworkWaitInput) (NetworkMatch, error) {
	var result NetworkMatch
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpNetworkWait, params, &result)
	return result, err
}

// Observe calls the catalog operation "observe" on this page.
func (o Ops) Observe(ctx context.Context, input ObserveInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpObserve, params, &result)
	return result, err
}

// Open calls the catalog operation "open" on this page.
func (o Ops) Open(ctx context.Context, input OpenInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpOpen, params, &result)
	return result, err
}

// ReleaseAllInputs calls the catalog operation "release_all_inputs" on this page.
func (o Ops) ReleaseAllInputs(ctx context.Context) (string, error) {
	var result string
	err := o.p.call(ctx, OpReleaseAllInputs, nil, &result)
	return result, err
}

// Reload calls the catalog operation "reload" on this page.
func (o Ops) Reload(ctx context.Context) (ActionResult, error) {
	var result ActionResult
	err := o.p.call(ctx, OpReload, nil, &result)
	return result, err
}

// SaveState calls the catalog operation "save_state" on this page.
func (o Ops) SaveState(ctx context.Context, input SaveStateInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpSaveState, params, &result)
	return result, err
}

// Screenshot calls the catalog operation "screenshot" on this page.
func (o Ops) Screenshot(ctx context.Context, input ScreenshotInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpScreenshot, params, &result)
	return result, err
}

// ScriptClear calls the catalog operation "script.clear" on this page.
func (o Ops) ScriptClear(ctx context.Context) (ScriptClearResult, error) {
	var result ScriptClearResult
	err := o.p.call(ctx, OpScriptClear, nil, &result)
	return result, err
}

// ScriptRun calls the catalog operation "script.run" on this page.
func (o Ops) ScriptRun(ctx context.Context, input ScriptRunInput) (OpScriptRunResult, error) {
	var result OpScriptRunResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpScriptRun, params, &result)
	return result, err
}

// ScriptSave calls the catalog operation "script.save" on this page.
func (o Ops) ScriptSave(ctx context.Context, input ScriptSaveInput) (OpScriptSaveResult, error) {
	var result OpScriptSaveResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpScriptSave, params, &result)
	return result, err
}

// ScriptShow calls the catalog operation "script.show" on this page.
func (o Ops) ScriptShow(ctx context.Context) (OpScriptTrace, error) {
	var result OpScriptTrace
	err := o.p.call(ctx, OpScriptShow, nil, &result)
	return result, err
}

// Scroll calls the catalog operation "scroll" on this page.
func (o Ops) Scroll(ctx context.Context, input ScrollInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpScroll, params, &result)
	return result, err
}

// Select calls the catalog operation "select" on this page.
func (o Ops) Select(ctx context.Context, input SelectInput) (ActionResult, error) {
	var result ActionResult
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpSelect, params, &result)
	return result, err
}

// SetCookie calls the catalog operation "set_cookie" on this page.
func (o Ops) SetCookie(ctx context.Context, input SetCookieInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpSetCookie, params, &result)
	return result, err
}

// SetStorage calls the catalog operation "set_storage" on this page.
func (o Ops) SetStorage(ctx context.Context, input SetStorageInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpSetStorage, params, &result)
	return result, err
}

// Snapshot calls the catalog operation "snapshot" on this page.
func (o Ops) Snapshot(ctx context.Context, input SnapshotInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpSnapshot, params, &result)
	return result, err
}

// SpaInfo calls the catalog operation "spa.info" on this page.
func (o Ops) SpaInfo(ctx context.Context) (SPAInfo, error) {
	var result SPAInfo
	err := o.p.call(ctx, OpSpaInfo, nil, &result)
	return result, err
}

// SpaNavigate calls the catalog operation "spa.navigate" on this page.
func (o Ops) SpaNavigate(ctx context.Context, input SPANavigateInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpSpaNavigate, params, &result)
	return result, err
}

// Storage calls the catalog operation "storage" on this page.
func (o Ops) Storage(ctx context.Context, input StorageInput) (json.RawMessage, error) {
	var result json.RawMessage
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpStorage, params, &result)
	return result, err
}

// Text calls the catalog operation "text" on this page.
func (o Ops) Text(ctx context.Context) (string, error) {
	var result string
	err := o.p.call(ctx, OpText, nil, &result)
	return result, err
}

// Wait calls the catalog operation "wait" on this page.
func (o Ops) Wait(ctx context.Context, input WaitInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpWait, params, &result)
	return result, err
}

// WasmFind calls the catalog operation "wasm.find" on this page.
func (o Ops) WasmFind(ctx context.Context, input WasmFindInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpWasmFind, params, &result)
	return result, err
}

// WasmInfo calls the catalog operation "wasm.info" on this page.
func (o Ops) WasmInfo(ctx context.Context) ([]WasmMemory, error) {
	var result []WasmMemory
	err := o.p.call(ctx, OpWasmInfo, nil, &result)
	return result, err
}

// WasmRead calls the catalog operation "wasm.read" on this page.
func (o Ops) WasmRead(ctx context.Context, input WasmReadInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpWasmRead, params, &result)
	return result, err
}

// WasmWrite calls the catalog operation "wasm.write" on this page.
func (o Ops) WasmWrite(ctx context.Context, input WasmWriteInput) (string, error) {
	var result string
	params, err := structParams(input)
	if err != nil {
		return result, err
	}
	err = o.p.call(ctx, OpWasmWrite, params, &result)
	return result, err
}

// BackInput is part of the back operation's input.
type BackInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect json.RawMessage `json:"expect,omitempty"`
	// OperationID is optional UUID. Generated when omitted and returned as id.
	// Send your own to retry safely after a lost response.
	OperationID *string `json:"operation_id,omitempty"`
	TimeoutMS   *uint64 `json:"timeout_ms,omitempty"`
}

// FrameContext is part of an operation's result.
type FrameContext struct {
	Headings    []string `json:"headings"`
	Messages    []string `json:"messages"`
	TextExcerpt string   `json:"text_excerpt"`
	Title       string   `json:"title"`
	Truncated   bool     `json:"truncated"`
	URL         string   `json:"url"`
}

// PageContext is part of an operation's result.
type PageContext struct {
	Frames      []FrameContext `json:"frames,omitempty"`
	Headings    []string       `json:"headings"`
	Messages    []string       `json:"messages"`
	ReadyState  string         `json:"ready_state"`
	TabID       string         `json:"tab_id"`
	TextExcerpt string         `json:"text_excerpt"`
	Title       string         `json:"title"`
	Truncated   bool           `json:"truncated"`
	URL         string         `json:"url"`
}

// ErrorContext is part of an operation's result.
type ErrorContext struct {
	ActionStatus *string      `json:"action_status,omitempty"`
	DownloadID   *string      `json:"download_id,omitempty"`
	OperationID  *string      `json:"operation_id,omitempty"`
	Page         *PageContext `json:"page,omitempty"`
	Phase        *string      `json:"phase,omitempty"`
}

// OpErrorDetail is part of an operation's result.
type OpErrorDetail struct {
	Code      string        `json:"code"`
	Context   *ErrorContext `json:"context,omitempty"`
	Hint      *string       `json:"hint,omitempty"`
	Message   string        `json:"message"`
	Retryable *bool         `json:"retryable,omitempty"`
}

// ActionReceipt is evidence about an action, deliberately excluding input values and page text.
type ActionReceipt struct {
	// Action is action kind, without submitted values.
	Action string `json:"action"`
	// AlreadySatisfied is whether the intrinsic result required no mutation.
	AlreadySatisfied bool `json:"already_satisfied"`
	// CleanupPending is whether input release is continuing after return.
	CleanupPending bool `json:"cleanup_pending"`
	// DestinationTargetID is page that satisfied the completion expectation, if
	// known.
	DestinationTargetID *string `json:"destination_target_id,omitempty"`
	// Dispatch is evidence about primary command dispatch.
	Dispatch json.RawMessage `json:"dispatch"`
	// DownloadGuid is native GUID observed for a download expectation.
	DownloadGuid *string `json:"download_guid,omitempty"`
	// Effect is what a click without an expectation visibly did in a short window
	// after dispatch: `navigation`, `new_tab`, `download`, `form_submit`,
	// `same_document_navigation`, `value_change`, `dom_change` or `none`. A hint
	// for exploration, never proof of completion; absent otherwise.
	Effect *string `json:"effect,omitempty"`
	// ElapsedMS is elapsed wall-clock time in milliseconds.
	ElapsedMS uint64 `json:"elapsed_ms"`
	// FinishedAtMS is unix time when this receipt was produced, in milliseconds.
	FinishedAtMS uint64 `json:"finished_at_ms"`
	// Outcome is conservative classification of the result.
	Outcome json.RawMessage `json:"outcome"`
	// PreparationMayHaveExecuted is whether focus, scrolling, or other preparatory
	// input may have run.
	PreparationMayHaveExecuted bool `json:"preparation_may_have_executed"`
	// StartedAtMS is unix time at admission, in milliseconds.
	StartedAtMS uint64 `json:"started_at_ms"`
	// TargetID is chrome target identifier.
	TargetID string `json:"target_id"`
	// Verification is kind of completion evidence observed, without sensitive
	// values.
	Verification *string `json:"verification,omitempty"`
}

// ActionResult is part of an operation's result.
type ActionResult struct {
	Action         string         `json:"action"`
	DispatchIntent bool           `json:"dispatch_intent"`
	Error          *OpErrorDetail `json:"error,omitempty"`
	ErrorCode      *string        `json:"error_code,omitempty"`
	FinishedAtMS   *uint64        `json:"finished_at_ms,omitempty"`
	ID             string         `json:"id"`
	// Outcome is whether completion is proven, uncertain, or undispatched.
	Outcome           json.RawMessage `json:"outcome"`
	PreparationIntent bool            `json:"preparation_intent"`
	Receipt           *ActionReceipt  `json:"receipt,omitempty"`
	RuntimeID         string          `json:"runtime_id"`
	StartedAtMS       uint64          `json:"started_at_ms"`
	State             string          `json:"state"`
	Status            string          `json:"status"`
	TargetID          string          `json:"target_id"`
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
	Expect       json.RawMessage `json:"expect,omitempty"`
	InterceptNav *string         `json:"intercept_nav,omitempty"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Completion        *string        `json:"completion,omitempty"`
	CreatedAtMS       uint64         `json:"created_at_ms"`
	Error             *OpErrorDetail `json:"error,omitempty"`
	ID                string         `json:"id"`
	NativeComplete    bool           `json:"native_complete,omitempty"`
	NativeGuid        *string        `json:"native_guid,omitempty"`
	Output            string         `json:"output"`
	PublishedPath     *string        `json:"published_path,omitempty"`
	ReceivedBytes     uint64         `json:"received_bytes"`
	Sha256            *string        `json:"sha256,omitempty"`
	SourceURL         *string        `json:"source_url,omitempty"`
	StagingPath       *string        `json:"staging_path,omitempty"`
	State             string         `json:"state"`
	SuggestedFilename *string        `json:"suggested_filename,omitempty"`
	TabID             string         `json:"tab_id"`
	TotalBytes        *uint64        `json:"total_bytes,omitempty"`
	UpdatedAtMS       uint64         `json:"updated_at_ms"`
}

// DownloadGetInput is part of the download.get operation's input.
type DownloadGetInput struct {
	ID string `json:"id"`
}

// DownloadRecord is part of an operation's result.
type DownloadRecord struct {
	CreatedAtMS       uint64         `json:"created_at_ms"`
	Error             *OpErrorDetail `json:"error,omitempty"`
	ID                string         `json:"id"`
	NativeComplete    bool           `json:"native_complete,omitempty"`
	NativeGuid        *string        `json:"native_guid,omitempty"`
	Output            string         `json:"output"`
	PublishedPath     *string        `json:"published_path,omitempty"`
	ReceivedBytes     uint64         `json:"received_bytes"`
	Sha256            *string        `json:"sha256,omitempty"`
	SourceURL         *string        `json:"source_url,omitempty"`
	StagingPath       *string        `json:"staging_path,omitempty"`
	State             string         `json:"state"`
	SuggestedFilename *string        `json:"suggested_filename,omitempty"`
	TabID             string         `json:"tab_id"`
	TotalBytes        *uint64        `json:"total_bytes,omitempty"`
	UpdatedAtMS       uint64         `json:"updated_at_ms"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Expect    json.RawMessage `json:"expect,omitempty"`
	Headers   json.RawMessage `json:"headers,omitempty"`
	InjectJS  *string         `json:"inject_js,omitempty"`
	LoadState *string         `json:"load_state,omitempty"`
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

// OpScreenshotClip is part of the screenshot operation's input.
type OpScreenshotClip struct {
	Height float64 `json:"height"`
	Width  float64 `json:"width"`
	X      float64 `json:"x"`
	Y      float64 `json:"y"`
}

// ScreenshotInput is part of the screenshot operation's input.
type ScreenshotInput struct {
	Annotate *bool `json:"annotate,omitempty"`
	// Clip is document-relative CSS pixel region; conflicts with full_page.
	Clip *OpScreenshotClip `json:"clip,omitempty"`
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

// OpScriptFailedStep is part of an operation's result.
type OpScriptFailedStep struct {
	Action string         `json:"action"`
	Detail *string        `json:"detail,omitempty"`
	Error  *OpErrorDetail `json:"error,omitempty"`
	// Frame is the iframe the step acts in, as its saved address describes it.
	Frame       *string `json:"frame,omitempty"`
	Index       uint64  `json:"index"`
	Locator     *string `json:"locator,omitempty"`
	OperationID *string `json:"operation_id,omitempty"`
	// Result is the step's own reply data, such as its operation record.
	Result json.RawMessage `json:"result,omitempty"`
	Status string          `json:"status"`
	URL    *string         `json:"url,omitempty"`
}

// OpAgentControl is part of an operation's result.
type OpAgentControl struct {
	Checked           *bool   `json:"checked,omitempty"`
	Disabled          bool    `json:"disabled"`
	Editable          bool    `json:"editable"`
	Expanded          *bool   `json:"expanded,omitempty"`
	Focused           bool    `json:"focused"`
	Frame             *string `json:"frame,omitempty"`
	Invalid           bool    `json:"invalid"`
	Name              string  `json:"name"`
	Readonly          bool    `json:"readonly"`
	Required          bool    `json:"required"`
	Role              string  `json:"role"`
	Target            string  `json:"target"`
	ValidationMessage *string `json:"validation_message,omitempty"`
}

// AgentTab is part of an operation's result.
type AgentTab struct {
	ID       string `json:"id"`
	Selected bool   `json:"selected"`
	Title    string `json:"title"`
	URL      string `json:"url"`
}

// OpAgentObservation is part of an operation's result.
type OpAgentObservation struct {
	Controls      []OpAgentControl `json:"controls"`
	NextCursor    *string          `json:"next_cursor,omitempty"`
	ObservationID string           `json:"observation_id"`
	Page          *PageContext     `json:"page,omitempty"`
	TabID         string           `json:"tab_id"`
	Tabs          []AgentTab       `json:"tabs"`
	TotalControls uint64           `json:"total_controls"`
	Truncated     bool             `json:"truncated"`
	Warnings      []string         `json:"warnings"`
}

// OpScriptStepSummary is part of an operation's result.
type OpScriptStepSummary struct {
	Action string  `json:"action"`
	Detail *string `json:"detail,omitempty"`
	// Frame is the iframe the step acts in, as its saved address describes it.
	Frame   *string `json:"frame,omitempty"`
	Index   uint64  `json:"index"`
	Locator *string `json:"locator,omitempty"`
	URL     *string `json:"url,omitempty"`
}

// OpScriptRunResult is part of an operation's result.
type OpScriptRunResult struct {
	// Completed is steps replayed and verified before the run stopped.
	Completed uint64 `json:"completed"`
	// FailedStep is the first step that was not verified. Do not repeat it
	// blindly: read observation first.
	FailedStep *OpScriptFailedStep `json:"failed_step,omitempty"`
	Name       string              `json:"name"`
	// Next is what to do next after a failure.
	Next *string `json:"next,omitempty"`
	// Observation is fresh page observation taken after the failure, with targets
	// to continue by hand.
	Observation      *OpAgentObservation `json:"observation,omitempty"`
	ObservationError *string             `json:"observation_error,omitempty"`
	// Remaining is steps after the failed one, not run.
	Remaining []OpScriptStepSummary `json:"remaining"`
	// Status is verified_complete when every step was verified; otherwise the
	// failed step's status.
	Status string                `json:"status"`
	Steps  []OpScriptStepSummary `json:"steps"`
	Total  uint64                `json:"total"`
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

// OpScriptSaveResult is part of an operation's result.
type OpScriptSaveResult struct {
	Name string `json:"name"`
	// Params is required params script_run needs values for.
	Params []string `json:"params"`
	// Steps is steps in the script, the starting navigation included.
	Steps uint64 `json:"steps"`
	// URL is uRL the script starts at.
	URL string `json:"url"`
	// Warnings is unstable steps saved because allow_unstable was set, and steps
	// recorded without an expectation whose saved expectation was inferred.
	Warnings []string `json:"warnings"`
	// Yaml is eoka-runner YAML. Pass it to script_run, or store it; it holds no
	// typed values unless inline_values was set.
	Yaml string `json:"yaml"`
}

// OpScriptTrace is part of an operation's result.
type OpScriptTrace struct {
	// Dropped is older steps dropped because the session keeps at most 500.
	Dropped uint64 `json:"dropped"`
	// Steps is recorded steps, oldest first. Filled and typed text is shown as a
	// character count.
	Steps []json.RawMessage `json:"steps"`
}

// ScrollInput is part of the scroll operation's input.
type ScrollInput struct {
	// Expect is a condition that is false now and true after the action, for
	// example {"kind":"url","value":"/submit","contains":true}. A wrong guess
	// fails after the action has already run.
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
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
	Expect json.RawMessage `json:"expect,omitempty"`
	Load   *string         `json:"load,omitempty"`
	MS     *uint64         `json:"ms,omitempty"`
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
