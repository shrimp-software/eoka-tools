// Generated from the eoka operation catalog by scripts/generate-protocol.mjs. Do not edit.
import type { CallOptions } from "../client.js";
import type { MethodParams, MethodResults } from "./protocol.js";

export const catalogMethods: readonly CatalogMethod[] = ["api.call","api.compile","api.export","api.list","back","captcha.datadome","captcha.detect","captcha.inject","captcha.turnstile","clear_cookies","click","click_shadow","clone_from","console","content","cookies","delete_cookie","dialog.accept","dialog.dismiss","double_click","download.cancel","download.get","download.list","download.start","download.wait","dump_storage","emulate","errors","eval","exec","exists","extract","fake_camera","fetch","fill","find","forward","frame_eval","frames","get_attribute","get_text","headers","hover","info","intercept.add","intercept.list","intercept.log","intercept.remove","js.allow","js.block","js.list","js.mode","js.remove","key","key.down","key.up","live.handoff","live.start","live.stop","live.wait","load_state","mouse.down","mouse.move","mouse.up","network.clear","network.export","network.log","network.record.start","network.record.status","network.record.stop","network.replay","network.show","network.wait","open","read","release_all_inputs","reload","save_state","screenshot","script.clear","script.list","script.run","script.save","script.show","scroll","select","set_cookie","set_storage","snapshot","spa.info","spa.navigate","storage","text","wait","wasm.find","wasm.info","wasm.read","wasm.write"];
/** A method name from the eoka operation catalog. */
export type CatalogMethod = "api.call" | "api.compile" | "api.export" | "api.list" | "back" | "captcha.datadome" | "captcha.detect" | "captcha.inject" | "captcha.turnstile" | "clear_cookies" | "click" | "click_shadow" | "clone_from" | "console" | "content" | "cookies" | "delete_cookie" | "dialog.accept" | "dialog.dismiss" | "double_click" | "download.cancel" | "download.get" | "download.list" | "download.start" | "download.wait" | "dump_storage" | "emulate" | "errors" | "eval" | "exec" | "exists" | "extract" | "fake_camera" | "fetch" | "fill" | "find" | "forward" | "frame_eval" | "frames" | "get_attribute" | "get_text" | "headers" | "hover" | "info" | "intercept.add" | "intercept.list" | "intercept.log" | "intercept.remove" | "js.allow" | "js.block" | "js.list" | "js.mode" | "js.remove" | "key" | "key.down" | "key.up" | "live.handoff" | "live.start" | "live.stop" | "live.wait" | "load_state" | "mouse.down" | "mouse.move" | "mouse.up" | "network.clear" | "network.export" | "network.log" | "network.record.start" | "network.record.status" | "network.record.stop" | "network.replay" | "network.show" | "network.wait" | "open" | "read" | "release_all_inputs" | "reload" | "save_state" | "screenshot" | "script.clear" | "script.list" | "script.run" | "script.save" | "script.show" | "scroll" | "select" | "set_cookie" | "set_storage" | "snapshot" | "spa.info" | "spa.navigate" | "storage" | "text" | "wait" | "wasm.find" | "wasm.info" | "wasm.read" | "wasm.write";
/** The declared fields of a generated params type, without its index signature. */
export type Declared<T> = { [K in keyof T as string extends K ? never : number extends K ? never : K]: T[K] };
/** An operation's input without the page ID, which the page supplies. */
export type CatalogInput<M extends CatalogMethod> = Omit<Declared<MethodParams[M]>, "pageId">;

export interface CatalogPage {
  readonly id: string;
  invoke<M extends CatalogMethod>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]>;
}

/** Every catalog operation as a method bound to one page. Inputs and results are the wire types. */
export interface CatalogOperations {
  /** Calls the catalog operation "api.call" on the page. */
  apiCall(input: CatalogInput<"api.call">, options?: CallOptions): Promise<MethodResults["api.call"]>;
  /** Calls the catalog operation "api.compile" on the page. */
  apiCompile(input: CatalogInput<"api.compile">, options?: CallOptions): Promise<MethodResults["api.compile"]>;
  /** Calls the catalog operation "api.export" on the page. */
  apiExport(input: CatalogInput<"api.export">, options?: CallOptions): Promise<MethodResults["api.export"]>;
  /** Calls the catalog operation "api.list" on the page. */
  apiList(input?: CatalogInput<"api.list">, options?: CallOptions): Promise<MethodResults["api.list"]>;
  /** Calls the catalog operation "back" on the page. */
  back(input?: CatalogInput<"back">, options?: CallOptions): Promise<MethodResults["back"]>;
  /** Calls the catalog operation "captcha.datadome" on the page. */
  captchaDatadome(input?: CatalogInput<"captcha.datadome">, options?: CallOptions): Promise<MethodResults["captcha.datadome"]>;
  /** Calls the catalog operation "captcha.detect" on the page. */
  captchaDetect(input?: CatalogInput<"captcha.detect">, options?: CallOptions): Promise<MethodResults["captcha.detect"]>;
  /** Calls the catalog operation "captcha.inject" on the page. */
  captchaInject(input: CatalogInput<"captcha.inject">, options?: CallOptions): Promise<MethodResults["captcha.inject"]>;
  /** Calls the catalog operation "captcha.turnstile" on the page. */
  captchaTurnstile(input?: CatalogInput<"captcha.turnstile">, options?: CallOptions): Promise<MethodResults["captcha.turnstile"]>;
  /** Calls the catalog operation "clear_cookies" on the page. */
  clearCookies(input?: CatalogInput<"clear_cookies">, options?: CallOptions): Promise<MethodResults["clear_cookies"]>;
  /** Calls the catalog operation "click" on the page. */
  click(input: CatalogInput<"click">, options?: CallOptions): Promise<MethodResults["click"]>;
  /** Calls the catalog operation "click_shadow" on the page. */
  clickShadow(input: CatalogInput<"click_shadow">, options?: CallOptions): Promise<MethodResults["click_shadow"]>;
  /** Calls the catalog operation "clone_from" on the page. */
  cloneFrom(input: CatalogInput<"clone_from">, options?: CallOptions): Promise<MethodResults["clone_from"]>;
  /** Calls the catalog operation "console" on the page. */
  console(input?: CatalogInput<"console">, options?: CallOptions): Promise<MethodResults["console"]>;
  /** Calls the catalog operation "content" on the page. */
  content(input?: CatalogInput<"content">, options?: CallOptions): Promise<MethodResults["content"]>;
  /** Calls the catalog operation "cookies" on the page. */
  cookies(input?: CatalogInput<"cookies">, options?: CallOptions): Promise<MethodResults["cookies"]>;
  /** Calls the catalog operation "delete_cookie" on the page. */
  deleteCookie(input: CatalogInput<"delete_cookie">, options?: CallOptions): Promise<MethodResults["delete_cookie"]>;
  /** Calls the catalog operation "dialog.accept" on the page. */
  dialogAccept(input?: CatalogInput<"dialog.accept">, options?: CallOptions): Promise<MethodResults["dialog.accept"]>;
  /** Calls the catalog operation "dialog.dismiss" on the page. */
  dialogDismiss(input?: CatalogInput<"dialog.dismiss">, options?: CallOptions): Promise<MethodResults["dialog.dismiss"]>;
  /** Calls the catalog operation "double_click" on the page. */
  doubleClick(input: CatalogInput<"double_click">, options?: CallOptions): Promise<MethodResults["double_click"]>;
  /** Calls the catalog operation "download.cancel" on the page. */
  downloadCancel(input: CatalogInput<"download.cancel">, options?: CallOptions): Promise<MethodResults["download.cancel"]>;
  /** Calls the catalog operation "download.get" on the page. */
  downloadGet(input: CatalogInput<"download.get">, options?: CallOptions): Promise<MethodResults["download.get"]>;
  /** Calls the catalog operation "download.list" on the page. */
  downloadList(input?: CatalogInput<"download.list">, options?: CallOptions): Promise<MethodResults["download.list"]>;
  /** Calls the catalog operation "download.start" on the page. */
  downloadStart(input: CatalogInput<"download.start">, options?: CallOptions): Promise<MethodResults["download.start"]>;
  /** Calls the catalog operation "download.wait" on the page. */
  downloadWait(input: CatalogInput<"download.wait">, options?: CallOptions): Promise<MethodResults["download.wait"]>;
  /** Calls the catalog operation "dump_storage" on the page. */
  dumpStorage(input?: CatalogInput<"dump_storage">, options?: CallOptions): Promise<MethodResults["dump_storage"]>;
  /** Calls the catalog operation "emulate" on the page. */
  emulate(input?: CatalogInput<"emulate">, options?: CallOptions): Promise<MethodResults["emulate"]>;
  /** Calls the catalog operation "errors" on the page. */
  errors(input?: CatalogInput<"errors">, options?: CallOptions): Promise<MethodResults["errors"]>;
  /** Calls the catalog operation "eval" on the page. */
  eval(input?: CatalogInput<"eval">, options?: CallOptions): Promise<MethodResults["eval"]>;
  /** Calls the catalog operation "exec" on the page. */
  exec(input?: CatalogInput<"exec">, options?: CallOptions): Promise<MethodResults["exec"]>;
  /** Calls the catalog operation "exists" on the page. */
  exists(input: CatalogInput<"exists">, options?: CallOptions): Promise<MethodResults["exists"]>;
  /** Calls the catalog operation "extract" on the page. */
  extract(input?: CatalogInput<"extract">, options?: CallOptions): Promise<MethodResults["extract"]>;
  /** Calls the catalog operation "fake_camera" on the page. */
  fakeCamera(input: CatalogInput<"fake_camera">, options?: CallOptions): Promise<MethodResults["fake_camera"]>;
  /** Calls the catalog operation "fetch" on the page. */
  fetch(input: CatalogInput<"fetch">, options?: CallOptions): Promise<MethodResults["fetch"]>;
  /** Calls the catalog operation "fill" on the page. */
  fill(input: CatalogInput<"fill">, options?: CallOptions): Promise<MethodResults["fill"]>;
  /** Calls the catalog operation "find" on the page. */
  find(input: CatalogInput<"find">, options?: CallOptions): Promise<MethodResults["find"]>;
  /** Calls the catalog operation "forward" on the page. */
  forward(input?: CatalogInput<"forward">, options?: CallOptions): Promise<MethodResults["forward"]>;
  /** Calls the catalog operation "frame_eval" on the page. */
  frameEval(input: CatalogInput<"frame_eval">, options?: CallOptions): Promise<MethodResults["frame_eval"]>;
  /** Calls the catalog operation "frames" on the page. */
  frames(input?: CatalogInput<"frames">, options?: CallOptions): Promise<MethodResults["frames"]>;
  /** Calls the catalog operation "get_attribute" on the page. */
  getAttribute(input: CatalogInput<"get_attribute">, options?: CallOptions): Promise<MethodResults["get_attribute"]>;
  /** Calls the catalog operation "get_text" on the page. */
  getText(input: CatalogInput<"get_text">, options?: CallOptions): Promise<MethodResults["get_text"]>;
  /** Calls the catalog operation "headers" on the page. */
  headers(input: CatalogInput<"headers">, options?: CallOptions): Promise<MethodResults["headers"]>;
  /** Calls the catalog operation "hover" on the page. */
  hover(input: CatalogInput<"hover">, options?: CallOptions): Promise<MethodResults["hover"]>;
  /** Calls the catalog operation "info" on the page. */
  info(input?: CatalogInput<"info">, options?: CallOptions): Promise<MethodResults["info"]>;
  /** Calls the catalog operation "intercept.add" on the page. */
  interceptAdd(input: CatalogInput<"intercept.add">, options?: CallOptions): Promise<MethodResults["intercept.add"]>;
  /** Calls the catalog operation "intercept.list" on the page. */
  interceptList(input?: CatalogInput<"intercept.list">, options?: CallOptions): Promise<MethodResults["intercept.list"]>;
  /** Calls the catalog operation "intercept.log" on the page. */
  interceptLog(input?: CatalogInput<"intercept.log">, options?: CallOptions): Promise<MethodResults["intercept.log"]>;
  /** Calls the catalog operation "intercept.remove" on the page. */
  interceptRemove(input: CatalogInput<"intercept.remove">, options?: CallOptions): Promise<MethodResults["intercept.remove"]>;
  /** Calls the catalog operation "js.allow" on the page. */
  jsAllow(input: CatalogInput<"js.allow">, options?: CallOptions): Promise<MethodResults["js.allow"]>;
  /** Calls the catalog operation "js.block" on the page. */
  jsBlock(input: CatalogInput<"js.block">, options?: CallOptions): Promise<MethodResults["js.block"]>;
  /** Calls the catalog operation "js.list" on the page. */
  jsList(input?: CatalogInput<"js.list">, options?: CallOptions): Promise<MethodResults["js.list"]>;
  /** Calls the catalog operation "js.mode" on the page. */
  jsMode(input: CatalogInput<"js.mode">, options?: CallOptions): Promise<MethodResults["js.mode"]>;
  /** Calls the catalog operation "js.remove" on the page. */
  jsRemove(input: CatalogInput<"js.remove">, options?: CallOptions): Promise<MethodResults["js.remove"]>;
  /** Calls the catalog operation "key" on the page. */
  key(input: CatalogInput<"key">, options?: CallOptions): Promise<MethodResults["key"]>;
  /** Calls the catalog operation "key.down" on the page. */
  keyDown(input: CatalogInput<"key.down">, options?: CallOptions): Promise<MethodResults["key.down"]>;
  /** Calls the catalog operation "key.up" on the page. */
  keyUp(input: CatalogInput<"key.up">, options?: CallOptions): Promise<MethodResults["key.up"]>;
  /** Calls the catalog operation "live.handoff" on the page. */
  liveHandoff(input: CatalogInput<"live.handoff">, options?: CallOptions): Promise<MethodResults["live.handoff"]>;
  /** Calls the catalog operation "live.start" on the page. */
  liveStart(input?: CatalogInput<"live.start">, options?: CallOptions): Promise<MethodResults["live.start"]>;
  /** Calls the catalog operation "live.stop" on the page. */
  liveStop(input?: CatalogInput<"live.stop">, options?: CallOptions): Promise<MethodResults["live.stop"]>;
  /** Calls the catalog operation "live.wait" on the page. */
  liveWait(input?: CatalogInput<"live.wait">, options?: CallOptions): Promise<MethodResults["live.wait"]>;
  /** Calls the catalog operation "load_state" on the page. */
  loadState(input: CatalogInput<"load_state">, options?: CallOptions): Promise<MethodResults["load_state"]>;
  /** Calls the catalog operation "mouse.down" on the page. */
  mouseDown(input: CatalogInput<"mouse.down">, options?: CallOptions): Promise<MethodResults["mouse.down"]>;
  /** Calls the catalog operation "mouse.move" on the page. */
  mouseMove(input: CatalogInput<"mouse.move">, options?: CallOptions): Promise<MethodResults["mouse.move"]>;
  /** Calls the catalog operation "mouse.up" on the page. */
  mouseUp(input: CatalogInput<"mouse.up">, options?: CallOptions): Promise<MethodResults["mouse.up"]>;
  /** Calls the catalog operation "network.clear" on the page. */
  networkClear(input?: CatalogInput<"network.clear">, options?: CallOptions): Promise<MethodResults["network.clear"]>;
  /** Calls the catalog operation "network.export" on the page. */
  networkExport(input: CatalogInput<"network.export">, options?: CallOptions): Promise<MethodResults["network.export"]>;
  /** Calls the catalog operation "network.log" on the page. */
  networkLog(input?: CatalogInput<"network.log">, options?: CallOptions): Promise<MethodResults["network.log"]>;
  /** Calls the catalog operation "network.record.start" on the page. */
  networkRecordStart(input?: CatalogInput<"network.record.start">, options?: CallOptions): Promise<MethodResults["network.record.start"]>;
  /** Calls the catalog operation "network.record.status" on the page. */
  networkRecordStatus(input?: CatalogInput<"network.record.status">, options?: CallOptions): Promise<MethodResults["network.record.status"]>;
  /** Calls the catalog operation "network.record.stop" on the page. */
  networkRecordStop(input?: CatalogInput<"network.record.stop">, options?: CallOptions): Promise<MethodResults["network.record.stop"]>;
  /** Calls the catalog operation "network.replay" on the page. */
  networkReplay(input: CatalogInput<"network.replay">, options?: CallOptions): Promise<MethodResults["network.replay"]>;
  /** Calls the catalog operation "network.show" on the page. */
  networkShow(input: CatalogInput<"network.show">, options?: CallOptions): Promise<MethodResults["network.show"]>;
  /** Calls the catalog operation "network.wait" on the page. */
  networkWait(input?: CatalogInput<"network.wait">, options?: CallOptions): Promise<MethodResults["network.wait"]>;
  /** Calls the catalog operation "open" on the page. */
  open(input: CatalogInput<"open">, options?: CallOptions): Promise<MethodResults["open"]>;
  /** Calls the catalog operation "read" on the page. */
  read(input?: CatalogInput<"read">, options?: CallOptions): Promise<MethodResults["read"]>;
  /** Calls the catalog operation "release_all_inputs" on the page. */
  releaseAllInputs(input?: CatalogInput<"release_all_inputs">, options?: CallOptions): Promise<MethodResults["release_all_inputs"]>;
  /** Calls the catalog operation "reload" on the page. */
  reload(input?: CatalogInput<"reload">, options?: CallOptions): Promise<MethodResults["reload"]>;
  /** Calls the catalog operation "save_state" on the page. */
  saveState(input: CatalogInput<"save_state">, options?: CallOptions): Promise<MethodResults["save_state"]>;
  /** Calls the catalog operation "screenshot" on the page. */
  screenshot(input?: CatalogInput<"screenshot">, options?: CallOptions): Promise<MethodResults["screenshot"]>;
  /** Calls the catalog operation "script.clear" on the page. */
  scriptClear(input?: CatalogInput<"script.clear">, options?: CallOptions): Promise<MethodResults["script.clear"]>;
  /** Calls the catalog operation "script.list" on the page. */
  scriptList(input?: CatalogInput<"script.list">, options?: CallOptions): Promise<MethodResults["script.list"]>;
  /** Calls the catalog operation "script.run" on the page. */
  scriptRun(input?: CatalogInput<"script.run">, options?: CallOptions): Promise<MethodResults["script.run"]>;
  /** Calls the catalog operation "script.save" on the page. */
  scriptSave(input?: CatalogInput<"script.save">, options?: CallOptions): Promise<MethodResults["script.save"]>;
  /** Calls the catalog operation "script.show" on the page. */
  scriptShow(input?: CatalogInput<"script.show">, options?: CallOptions): Promise<MethodResults["script.show"]>;
  /** Calls the catalog operation "scroll" on the page. */
  scroll(input: CatalogInput<"scroll">, options?: CallOptions): Promise<MethodResults["scroll"]>;
  /** Calls the catalog operation "select" on the page. */
  select(input: CatalogInput<"select">, options?: CallOptions): Promise<MethodResults["select"]>;
  /** Calls the catalog operation "set_cookie" on the page. */
  setCookie(input: CatalogInput<"set_cookie">, options?: CallOptions): Promise<MethodResults["set_cookie"]>;
  /** Calls the catalog operation "set_storage" on the page. */
  setStorage(input: CatalogInput<"set_storage">, options?: CallOptions): Promise<MethodResults["set_storage"]>;
  /** Calls the catalog operation "snapshot" on the page. */
  snapshot(input?: CatalogInput<"snapshot">, options?: CallOptions): Promise<MethodResults["snapshot"]>;
  /** Calls the catalog operation "spa.info" on the page. */
  spaInfo(input?: CatalogInput<"spa.info">, options?: CallOptions): Promise<MethodResults["spa.info"]>;
  /** Calls the catalog operation "spa.navigate" on the page. */
  spaNavigate(input: CatalogInput<"spa.navigate">, options?: CallOptions): Promise<MethodResults["spa.navigate"]>;
  /** Calls the catalog operation "storage" on the page. */
  storage(input?: CatalogInput<"storage">, options?: CallOptions): Promise<MethodResults["storage"]>;
  /** Calls the catalog operation "text" on the page. */
  text(input?: CatalogInput<"text">, options?: CallOptions): Promise<MethodResults["text"]>;
  /** Calls the catalog operation "wait" on the page. */
  wait(input?: CatalogInput<"wait">, options?: CallOptions): Promise<MethodResults["wait"]>;
  /** Calls the catalog operation "wasm.find" on the page. */
  wasmFind(input: CatalogInput<"wasm.find">, options?: CallOptions): Promise<MethodResults["wasm.find"]>;
  /** Calls the catalog operation "wasm.info" on the page. */
  wasmInfo(input?: CatalogInput<"wasm.info">, options?: CallOptions): Promise<MethodResults["wasm.info"]>;
  /** Calls the catalog operation "wasm.read" on the page. */
  wasmRead(input: CatalogInput<"wasm.read">, options?: CallOptions): Promise<MethodResults["wasm.read"]>;
  /** Calls the catalog operation "wasm.write" on the page. */
  wasmWrite(input: CatalogInput<"wasm.write">, options?: CallOptions): Promise<MethodResults["wasm.write"]>;
}

export function catalogOperations(page: CatalogPage): CatalogOperations {
  const call = <M extends CatalogMethod>(method: M, input: CatalogInput<M>, options?: CallOptions) =>
    page.invoke(method, { ...input, pageId: page.id } as MethodParams[M], options);
  return {
    apiCall: (input: CatalogInput<"api.call">, options?: CallOptions) => call("api.call", input, options),
    apiCompile: (input: CatalogInput<"api.compile">, options?: CallOptions) => call("api.compile", input, options),
    apiExport: (input: CatalogInput<"api.export">, options?: CallOptions) => call("api.export", input, options),
    apiList: (input: CatalogInput<"api.list"> = {}, options?: CallOptions) => call("api.list", input, options),
    back: (input: CatalogInput<"back"> = {}, options?: CallOptions) => call("back", input, options),
    captchaDatadome: (input: CatalogInput<"captcha.datadome"> = {}, options?: CallOptions) => call("captcha.datadome", input, options),
    captchaDetect: (input: CatalogInput<"captcha.detect"> = {}, options?: CallOptions) => call("captcha.detect", input, options),
    captchaInject: (input: CatalogInput<"captcha.inject">, options?: CallOptions) => call("captcha.inject", input, options),
    captchaTurnstile: (input: CatalogInput<"captcha.turnstile"> = {}, options?: CallOptions) => call("captcha.turnstile", input, options),
    clearCookies: (input: CatalogInput<"clear_cookies"> = {}, options?: CallOptions) => call("clear_cookies", input, options),
    click: (input: CatalogInput<"click">, options?: CallOptions) => call("click", input, options),
    clickShadow: (input: CatalogInput<"click_shadow">, options?: CallOptions) => call("click_shadow", input, options),
    cloneFrom: (input: CatalogInput<"clone_from">, options?: CallOptions) => call("clone_from", input, options),
    console: (input: CatalogInput<"console"> = {}, options?: CallOptions) => call("console", input, options),
    content: (input: CatalogInput<"content"> = {}, options?: CallOptions) => call("content", input, options),
    cookies: (input: CatalogInput<"cookies"> = {}, options?: CallOptions) => call("cookies", input, options),
    deleteCookie: (input: CatalogInput<"delete_cookie">, options?: CallOptions) => call("delete_cookie", input, options),
    dialogAccept: (input: CatalogInput<"dialog.accept"> = {}, options?: CallOptions) => call("dialog.accept", input, options),
    dialogDismiss: (input: CatalogInput<"dialog.dismiss"> = {}, options?: CallOptions) => call("dialog.dismiss", input, options),
    doubleClick: (input: CatalogInput<"double_click">, options?: CallOptions) => call("double_click", input, options),
    downloadCancel: (input: CatalogInput<"download.cancel">, options?: CallOptions) => call("download.cancel", input, options),
    downloadGet: (input: CatalogInput<"download.get">, options?: CallOptions) => call("download.get", input, options),
    downloadList: (input: CatalogInput<"download.list"> = {}, options?: CallOptions) => call("download.list", input, options),
    downloadStart: (input: CatalogInput<"download.start">, options?: CallOptions) => call("download.start", input, options),
    downloadWait: (input: CatalogInput<"download.wait">, options?: CallOptions) => call("download.wait", input, options),
    dumpStorage: (input: CatalogInput<"dump_storage"> = {}, options?: CallOptions) => call("dump_storage", input, options),
    emulate: (input: CatalogInput<"emulate"> = {}, options?: CallOptions) => call("emulate", input, options),
    errors: (input: CatalogInput<"errors"> = {}, options?: CallOptions) => call("errors", input, options),
    eval: (input: CatalogInput<"eval"> = {}, options?: CallOptions) => call("eval", input, options),
    exec: (input: CatalogInput<"exec"> = {}, options?: CallOptions) => call("exec", input, options),
    exists: (input: CatalogInput<"exists">, options?: CallOptions) => call("exists", input, options),
    extract: (input: CatalogInput<"extract"> = {}, options?: CallOptions) => call("extract", input, options),
    fakeCamera: (input: CatalogInput<"fake_camera">, options?: CallOptions) => call("fake_camera", input, options),
    fetch: (input: CatalogInput<"fetch">, options?: CallOptions) => call("fetch", input, options),
    fill: (input: CatalogInput<"fill">, options?: CallOptions) => call("fill", input, options),
    find: (input: CatalogInput<"find">, options?: CallOptions) => call("find", input, options),
    forward: (input: CatalogInput<"forward"> = {}, options?: CallOptions) => call("forward", input, options),
    frameEval: (input: CatalogInput<"frame_eval">, options?: CallOptions) => call("frame_eval", input, options),
    frames: (input: CatalogInput<"frames"> = {}, options?: CallOptions) => call("frames", input, options),
    getAttribute: (input: CatalogInput<"get_attribute">, options?: CallOptions) => call("get_attribute", input, options),
    getText: (input: CatalogInput<"get_text">, options?: CallOptions) => call("get_text", input, options),
    headers: (input: CatalogInput<"headers">, options?: CallOptions) => call("headers", input, options),
    hover: (input: CatalogInput<"hover">, options?: CallOptions) => call("hover", input, options),
    info: (input: CatalogInput<"info"> = {}, options?: CallOptions) => call("info", input, options),
    interceptAdd: (input: CatalogInput<"intercept.add">, options?: CallOptions) => call("intercept.add", input, options),
    interceptList: (input: CatalogInput<"intercept.list"> = {}, options?: CallOptions) => call("intercept.list", input, options),
    interceptLog: (input: CatalogInput<"intercept.log"> = {}, options?: CallOptions) => call("intercept.log", input, options),
    interceptRemove: (input: CatalogInput<"intercept.remove">, options?: CallOptions) => call("intercept.remove", input, options),
    jsAllow: (input: CatalogInput<"js.allow">, options?: CallOptions) => call("js.allow", input, options),
    jsBlock: (input: CatalogInput<"js.block">, options?: CallOptions) => call("js.block", input, options),
    jsList: (input: CatalogInput<"js.list"> = {}, options?: CallOptions) => call("js.list", input, options),
    jsMode: (input: CatalogInput<"js.mode">, options?: CallOptions) => call("js.mode", input, options),
    jsRemove: (input: CatalogInput<"js.remove">, options?: CallOptions) => call("js.remove", input, options),
    key: (input: CatalogInput<"key">, options?: CallOptions) => call("key", input, options),
    keyDown: (input: CatalogInput<"key.down">, options?: CallOptions) => call("key.down", input, options),
    keyUp: (input: CatalogInput<"key.up">, options?: CallOptions) => call("key.up", input, options),
    liveHandoff: (input: CatalogInput<"live.handoff">, options?: CallOptions) => call("live.handoff", input, options),
    liveStart: (input: CatalogInput<"live.start"> = {}, options?: CallOptions) => call("live.start", input, options),
    liveStop: (input: CatalogInput<"live.stop"> = {}, options?: CallOptions) => call("live.stop", input, options),
    liveWait: (input: CatalogInput<"live.wait"> = {}, options?: CallOptions) => call("live.wait", input, options),
    loadState: (input: CatalogInput<"load_state">, options?: CallOptions) => call("load_state", input, options),
    mouseDown: (input: CatalogInput<"mouse.down">, options?: CallOptions) => call("mouse.down", input, options),
    mouseMove: (input: CatalogInput<"mouse.move">, options?: CallOptions) => call("mouse.move", input, options),
    mouseUp: (input: CatalogInput<"mouse.up">, options?: CallOptions) => call("mouse.up", input, options),
    networkClear: (input: CatalogInput<"network.clear"> = {}, options?: CallOptions) => call("network.clear", input, options),
    networkExport: (input: CatalogInput<"network.export">, options?: CallOptions) => call("network.export", input, options),
    networkLog: (input: CatalogInput<"network.log"> = {}, options?: CallOptions) => call("network.log", input, options),
    networkRecordStart: (input: CatalogInput<"network.record.start"> = {}, options?: CallOptions) => call("network.record.start", input, options),
    networkRecordStatus: (input: CatalogInput<"network.record.status"> = {}, options?: CallOptions) => call("network.record.status", input, options),
    networkRecordStop: (input: CatalogInput<"network.record.stop"> = {}, options?: CallOptions) => call("network.record.stop", input, options),
    networkReplay: (input: CatalogInput<"network.replay">, options?: CallOptions) => call("network.replay", input, options),
    networkShow: (input: CatalogInput<"network.show">, options?: CallOptions) => call("network.show", input, options),
    networkWait: (input: CatalogInput<"network.wait"> = {}, options?: CallOptions) => call("network.wait", input, options),
    open: (input: CatalogInput<"open">, options?: CallOptions) => call("open", input, options),
    read: (input: CatalogInput<"read"> = {}, options?: CallOptions) => call("read", input, options),
    releaseAllInputs: (input: CatalogInput<"release_all_inputs"> = {}, options?: CallOptions) => call("release_all_inputs", input, options),
    reload: (input: CatalogInput<"reload"> = {}, options?: CallOptions) => call("reload", input, options),
    saveState: (input: CatalogInput<"save_state">, options?: CallOptions) => call("save_state", input, options),
    screenshot: (input: CatalogInput<"screenshot"> = {}, options?: CallOptions) => call("screenshot", input, options),
    scriptClear: (input: CatalogInput<"script.clear"> = {}, options?: CallOptions) => call("script.clear", input, options),
    scriptList: (input: CatalogInput<"script.list"> = {}, options?: CallOptions) => call("script.list", input, options),
    scriptRun: (input: CatalogInput<"script.run"> = {}, options?: CallOptions) => call("script.run", input, options),
    scriptSave: (input: CatalogInput<"script.save"> = {}, options?: CallOptions) => call("script.save", input, options),
    scriptShow: (input: CatalogInput<"script.show"> = {}, options?: CallOptions) => call("script.show", input, options),
    scroll: (input: CatalogInput<"scroll">, options?: CallOptions) => call("scroll", input, options),
    select: (input: CatalogInput<"select">, options?: CallOptions) => call("select", input, options),
    setCookie: (input: CatalogInput<"set_cookie">, options?: CallOptions) => call("set_cookie", input, options),
    setStorage: (input: CatalogInput<"set_storage">, options?: CallOptions) => call("set_storage", input, options),
    snapshot: (input: CatalogInput<"snapshot"> = {}, options?: CallOptions) => call("snapshot", input, options),
    spaInfo: (input: CatalogInput<"spa.info"> = {}, options?: CallOptions) => call("spa.info", input, options),
    spaNavigate: (input: CatalogInput<"spa.navigate">, options?: CallOptions) => call("spa.navigate", input, options),
    storage: (input: CatalogInput<"storage"> = {}, options?: CallOptions) => call("storage", input, options),
    text: (input: CatalogInput<"text"> = {}, options?: CallOptions) => call("text", input, options),
    wait: (input: CatalogInput<"wait"> = {}, options?: CallOptions) => call("wait", input, options),
    wasmFind: (input: CatalogInput<"wasm.find">, options?: CallOptions) => call("wasm.find", input, options),
    wasmInfo: (input: CatalogInput<"wasm.info"> = {}, options?: CallOptions) => call("wasm.info", input, options),
    wasmRead: (input: CatalogInput<"wasm.read">, options?: CallOptions) => call("wasm.read", input, options),
    wasmWrite: (input: CatalogInput<"wasm.write">, options?: CallOptions) => call("wasm.write", input, options),
  };
}
