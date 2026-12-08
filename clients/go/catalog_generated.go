// Generated from the eoka operation catalog by scripts/generate-protocol.mjs. Do not edit.

package eoka

const (
	// OpBack is the catalog method "back", for Page.Invoke.
	OpBack = "back"

	// OpCaptchaDatadome is the catalog method "captcha.datadome", for Page.Invoke.
	OpCaptchaDatadome = "captcha.datadome"

	// OpCaptchaDetect is the catalog method "captcha.detect", for Page.Invoke.
	OpCaptchaDetect = "captcha.detect"

	// OpCaptchaInject is the catalog method "captcha.inject", for Page.Invoke.
	OpCaptchaInject = "captcha.inject"

	// OpCaptchaTurnstile is the catalog method "captcha.turnstile", for Page.Invoke.
	OpCaptchaTurnstile = "captcha.turnstile"

	// OpClearCookies is the catalog method "clear_cookies", for Page.Invoke.
	OpClearCookies = "clear_cookies"

	// OpClick is the catalog method "click", for Page.Invoke.
	OpClick = "click"

	// OpClickShadow is the catalog method "click_shadow", for Page.Invoke.
	OpClickShadow = "click_shadow"

	// OpCloneFrom is the catalog method "clone_from", for Page.Invoke.
	OpCloneFrom = "clone_from"

	// OpConsole is the catalog method "console", for Page.Invoke.
	OpConsole = "console"

	// OpContent is the catalog method "content", for Page.Invoke.
	OpContent = "content"

	// OpCookies is the catalog method "cookies", for Page.Invoke.
	OpCookies = "cookies"

	// OpDeleteCookie is the catalog method "delete_cookie", for Page.Invoke.
	OpDeleteCookie = "delete_cookie"

	// OpDialogAccept is the catalog method "dialog.accept", for Page.Invoke.
	OpDialogAccept = "dialog.accept"

	// OpDialogDismiss is the catalog method "dialog.dismiss", for Page.Invoke.
	OpDialogDismiss = "dialog.dismiss"

	// OpDoubleClick is the catalog method "double_click", for Page.Invoke.
	OpDoubleClick = "double_click"

	// OpDownloadCancel is the catalog method "download.cancel", for Page.Invoke.
	OpDownloadCancel = "download.cancel"

	// OpDownloadGet is the catalog method "download.get", for Page.Invoke.
	OpDownloadGet = "download.get"

	// OpDownloadList is the catalog method "download.list", for Page.Invoke.
	OpDownloadList = "download.list"

	// OpDownloadStart is the catalog method "download.start", for Page.Invoke.
	OpDownloadStart = "download.start"

	// OpDownloadWait is the catalog method "download.wait", for Page.Invoke.
	OpDownloadWait = "download.wait"

	// OpDumpStorage is the catalog method "dump_storage", for Page.Invoke.
	OpDumpStorage = "dump_storage"

	// OpEmulate is the catalog method "emulate", for Page.Invoke.
	OpEmulate = "emulate"

	// OpErrors is the catalog method "errors", for Page.Invoke.
	OpErrors = "errors"

	// OpEval is the catalog method "eval", for Page.Invoke.
	OpEval = "eval"

	// OpExec is the catalog method "exec", for Page.Invoke.
	OpExec = "exec"

	// OpExists is the catalog method "exists", for Page.Invoke.
	OpExists = "exists"

	// OpFakeCamera is the catalog method "fake_camera", for Page.Invoke.
	OpFakeCamera = "fake_camera"

	// OpFetch is the catalog method "fetch", for Page.Invoke.
	OpFetch = "fetch"

	// OpFill is the catalog method "fill", for Page.Invoke.
	OpFill = "fill"

	// OpFind is the catalog method "find", for Page.Invoke.
	OpFind = "find"

	// OpForward is the catalog method "forward", for Page.Invoke.
	OpForward = "forward"

	// OpFrameEval is the catalog method "frame_eval", for Page.Invoke.
	OpFrameEval = "frame_eval"

	// OpFrames is the catalog method "frames", for Page.Invoke.
	OpFrames = "frames"

	// OpGetAttribute is the catalog method "get_attribute", for Page.Invoke.
	OpGetAttribute = "get_attribute"

	// OpGetText is the catalog method "get_text", for Page.Invoke.
	OpGetText = "get_text"

	// OpHeaders is the catalog method "headers", for Page.Invoke.
	OpHeaders = "headers"

	// OpHover is the catalog method "hover", for Page.Invoke.
	OpHover = "hover"

	// OpInfo is the catalog method "info", for Page.Invoke.
	OpInfo = "info"

	// OpInterceptAdd is the catalog method "intercept.add", for Page.Invoke.
	OpInterceptAdd = "intercept.add"

	// OpInterceptList is the catalog method "intercept.list", for Page.Invoke.
	OpInterceptList = "intercept.list"

	// OpInterceptLog is the catalog method "intercept.log", for Page.Invoke.
	OpInterceptLog = "intercept.log"

	// OpInterceptRemove is the catalog method "intercept.remove", for Page.Invoke.
	OpInterceptRemove = "intercept.remove"

	// OpJSAllow is the catalog method "js.allow", for Page.Invoke.
	OpJSAllow = "js.allow"

	// OpJSBlock is the catalog method "js.block", for Page.Invoke.
	OpJSBlock = "js.block"

	// OpJSList is the catalog method "js.list", for Page.Invoke.
	OpJSList = "js.list"

	// OpJSMode is the catalog method "js.mode", for Page.Invoke.
	OpJSMode = "js.mode"

	// OpJSRemove is the catalog method "js.remove", for Page.Invoke.
	OpJSRemove = "js.remove"

	// OpKey is the catalog method "key", for Page.Invoke.
	OpKey = "key"

	// OpKeyDown is the catalog method "key.down", for Page.Invoke.
	OpKeyDown = "key.down"

	// OpKeyUp is the catalog method "key.up", for Page.Invoke.
	OpKeyUp = "key.up"

	// OpLoadState is the catalog method "load_state", for Page.Invoke.
	OpLoadState = "load_state"

	// OpMouseDown is the catalog method "mouse.down", for Page.Invoke.
	OpMouseDown = "mouse.down"

	// OpMouseMove is the catalog method "mouse.move", for Page.Invoke.
	OpMouseMove = "mouse.move"

	// OpMouseUp is the catalog method "mouse.up", for Page.Invoke.
	OpMouseUp = "mouse.up"

	// OpNetworkClear is the catalog method "network.clear", for Page.Invoke.
	OpNetworkClear = "network.clear"

	// OpNetworkExport is the catalog method "network.export", for Page.Invoke.
	OpNetworkExport = "network.export"

	// OpNetworkLog is the catalog method "network.log", for Page.Invoke.
	OpNetworkLog = "network.log"

	// OpNetworkRecordStart is the catalog method "network.record.start", for Page.Invoke.
	OpNetworkRecordStart = "network.record.start"

	// OpNetworkRecordStatus is the catalog method "network.record.status", for Page.Invoke.
	OpNetworkRecordStatus = "network.record.status"

	// OpNetworkRecordStop is the catalog method "network.record.stop", for Page.Invoke.
	OpNetworkRecordStop = "network.record.stop"

	// OpNetworkShow is the catalog method "network.show", for Page.Invoke.
	OpNetworkShow = "network.show"

	// OpNetworkWait is the catalog method "network.wait", for Page.Invoke.
	OpNetworkWait = "network.wait"

	// OpObserve is the catalog method "observe", for Page.Invoke.
	OpObserve = "observe"

	// OpOpen is the catalog method "open", for Page.Invoke.
	OpOpen = "open"

	// OpReleaseAllInputs is the catalog method "release_all_inputs", for Page.Invoke.
	OpReleaseAllInputs = "release_all_inputs"

	// OpReload is the catalog method "reload", for Page.Invoke.
	OpReload = "reload"

	// OpSaveState is the catalog method "save_state", for Page.Invoke.
	OpSaveState = "save_state"

	// OpScreenshot is the catalog method "screenshot", for Page.Invoke.
	OpScreenshot = "screenshot"

	// OpScriptClear is the catalog method "script.clear", for Page.Invoke.
	OpScriptClear = "script.clear"

	// OpScriptRun is the catalog method "script.run", for Page.Invoke.
	OpScriptRun = "script.run"

	// OpScriptSave is the catalog method "script.save", for Page.Invoke.
	OpScriptSave = "script.save"

	// OpScriptShow is the catalog method "script.show", for Page.Invoke.
	OpScriptShow = "script.show"

	// OpScroll is the catalog method "scroll", for Page.Invoke.
	OpScroll = "scroll"

	// OpSelect is the catalog method "select", for Page.Invoke.
	OpSelect = "select"

	// OpSetCookie is the catalog method "set_cookie", for Page.Invoke.
	OpSetCookie = "set_cookie"

	// OpSetStorage is the catalog method "set_storage", for Page.Invoke.
	OpSetStorage = "set_storage"

	// OpSnapshot is the catalog method "snapshot", for Page.Invoke.
	OpSnapshot = "snapshot"

	// OpSpaInfo is the catalog method "spa.info", for Page.Invoke.
	OpSpaInfo = "spa.info"

	// OpSpaNavigate is the catalog method "spa.navigate", for Page.Invoke.
	OpSpaNavigate = "spa.navigate"

	// OpStorage is the catalog method "storage", for Page.Invoke.
	OpStorage = "storage"

	// OpText is the catalog method "text", for Page.Invoke.
	OpText = "text"

	// OpWait is the catalog method "wait", for Page.Invoke.
	OpWait = "wait"

	// OpWasmFind is the catalog method "wasm.find", for Page.Invoke.
	OpWasmFind = "wasm.find"

	// OpWasmInfo is the catalog method "wasm.info", for Page.Invoke.
	OpWasmInfo = "wasm.info"

	// OpWasmRead is the catalog method "wasm.read", for Page.Invoke.
	OpWasmRead = "wasm.read"

	// OpWasmWrite is the catalog method "wasm.write", for Page.Invoke.
	OpWasmWrite = "wasm.write"
)

// CatalogMethods lists every catalog method this SDK was generated against.
var CatalogMethods = []string{
	OpBack,
	OpCaptchaDatadome,
	OpCaptchaDetect,
	OpCaptchaInject,
	OpCaptchaTurnstile,
	OpClearCookies,
	OpClick,
	OpClickShadow,
	OpCloneFrom,
	OpConsole,
	OpContent,
	OpCookies,
	OpDeleteCookie,
	OpDialogAccept,
	OpDialogDismiss,
	OpDoubleClick,
	OpDownloadCancel,
	OpDownloadGet,
	OpDownloadList,
	OpDownloadStart,
	OpDownloadWait,
	OpDumpStorage,
	OpEmulate,
	OpErrors,
	OpEval,
	OpExec,
	OpExists,
	OpFakeCamera,
	OpFetch,
	OpFill,
	OpFind,
	OpForward,
	OpFrameEval,
	OpFrames,
	OpGetAttribute,
	OpGetText,
	OpHeaders,
	OpHover,
	OpInfo,
	OpInterceptAdd,
	OpInterceptList,
	OpInterceptLog,
	OpInterceptRemove,
	OpJSAllow,
	OpJSBlock,
	OpJSList,
	OpJSMode,
	OpJSRemove,
	OpKey,
	OpKeyDown,
	OpKeyUp,
	OpLoadState,
	OpMouseDown,
	OpMouseMove,
	OpMouseUp,
	OpNetworkClear,
	OpNetworkExport,
	OpNetworkLog,
	OpNetworkRecordStart,
	OpNetworkRecordStatus,
	OpNetworkRecordStop,
	OpNetworkShow,
	OpNetworkWait,
	OpObserve,
	OpOpen,
	OpReleaseAllInputs,
	OpReload,
	OpSaveState,
	OpScreenshot,
	OpScriptClear,
	OpScriptRun,
	OpScriptSave,
	OpScriptShow,
	OpScroll,
	OpSelect,
	OpSetCookie,
	OpSetStorage,
	OpSnapshot,
	OpSpaInfo,
	OpSpaNavigate,
	OpStorage,
	OpText,
	OpWait,
	OpWasmFind,
	OpWasmInfo,
	OpWasmRead,
	OpWasmWrite,
}
