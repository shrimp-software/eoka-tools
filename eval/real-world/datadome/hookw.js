// Diagnosis hook (window and worker): logs every API DataDome's check reads.
;(function ddhook() {
  const G = globalThis;
  if (!new RegExp(G.DDHOST || 'captcha-delivery').test(String(G.origin))) return;
  const isWorker = typeof G.document === 'undefined';
  if (!isWorker) setTimeout(() => console.debug('DDLOG', 'HREF', document.URL), 0);
  const logs = [], seen = new Set();
  const bc = new BroadcastChannel('ddlog');
  const show = (v) => { const t = typeof v; if (v === null || t !== 'object' && t !== 'function') return String(v);
    if (t === 'function') return 'fn'; if (Array.isArray(v)) return 'arr' + v.length + ':' + v.slice(0, 8).map(x => typeof x === 'object' && x ? (x.brand ? x.brand + '/' + x.version : 'o') : String(x)).join('|');
    return Object.prototype.toString.call(v); };
  const rec = (k, v) => { k = (isWorker ? 'W.' : '') + k; if (seen.has(k)) return; seen.add(k); const line = k + ' = ' + show(v).slice(0, 300);
    if (isWorker) bc.postMessage(line); else { logs.push(line); console.debug('DDLOG', 'R', line); } };
  if (!isWorker) { bc.onmessage = (e) => { if (!seen.has(e.data)) { seen.add(e.data); logs.push(e.data); console.debug('DDLOG', 'R', e.data); } };
    const flush = () => { if (document.documentElement) document.documentElement.setAttribute('data-ddlog', JSON.stringify(logs)); setTimeout(flush, 300); }; flush(); }
  const getters = (proto, name) => { if (!proto) return; for (const p of Object.getOwnPropertyNames(proto)) {
    const d = Object.getOwnPropertyDescriptor(proto, p); if (!d || !d.get || !d.configurable) continue;
    const g = d.get; Object.defineProperty(proto, p, { ...d, get: function () { const v = g.call(this); rec(name + '.' + p, v); return v; } }); } };
  const methods = (proto, name, list) => { if (!proto) return; for (const p of list) { const f = proto[p]; if (typeof f !== 'function') continue;
    proto[p] = function (...a) { const v = f.apply(this, a); const k = name + '.' + p + '(' + a.map(x => typeof x === 'object' ? show(x) : String(x)).join(',').slice(0, 80) + ')';
      if (v && typeof v.then === 'function') v.then(r => rec(k, r && typeof r === 'object' && !Array.isArray(r) && r.size === undefined ? (r.state || JSON.stringify(r)) : (r && r.size !== undefined ? 'size' + r.size : r)), e => rec(k, 'REJ ' + e.name)); else rec(k, v && typeof v === 'object' && 'matches' in v ? v.matches : v); return v; }; } };
  getters(G.Navigator?.prototype, 'nav'); getters(G.WorkerNavigator?.prototype, 'nav'); getters(G.Screen?.prototype, 'screen');
  getters(G.NetworkInformation?.prototype, 'conn'); getters(G.NavigatorUAData?.prototype, 'uad'); getters(G.Document?.prototype, 'doc');
  getters(G.BaseAudioContext?.prototype, 'audio'); getters(G.AudioContext?.prototype, 'audioctx'); getters(G.Notification, 'Notification');
  getters(G.PerformanceNavigationTiming?.prototype, 'pnt'); getters(G.MemoryInfo?.prototype, 'mem'); getters(G.ScreenOrientation?.prototype, 'orient');
  getters(G.Performance?.prototype, 'perf');
  if (!isWorker) for (const p of ['innerWidth','innerHeight','outerWidth','outerHeight','screenX','screenY','devicePixelRatio','isSecureContext']) {
    const d = Object.getOwnPropertyDescriptor(window, p); if (d && d.get && d.configurable) { const g = d.get; Object.defineProperty(window, p, { ...d, get: function () { const v = g.call(this); rec('win.' + p, v); return v; } }); } }
  for (const [c, n] of [[G.WebGLRenderingContext, 'gl'], [G.WebGL2RenderingContext, 'gl2']]) methods(c?.prototype, n, ['getParameter','getSupportedExtensions','getContextAttributes','getShaderPrecisionFormat','getExtension','readPixels']);
  methods(G.Document?.prototype, 'doc', ['hasFocus']); methods(G, 'g', ['matchMedia','requestIdleCallback']);
  methods(G.Permissions?.prototype, 'perm', ['query']); methods(G.MediaDevices?.prototype, 'md', ['enumerateDevices']);
  methods(G.SpeechSynthesis?.prototype, 'speech', ['getVoices']); methods(G.Keyboard?.prototype, 'kbd', ['getLayoutMap']);
  methods(G.GPU?.prototype, 'gpu', ['requestAdapter']); methods(G.NavigatorUAData?.prototype, 'uad', ['getHighEntropyValues']);
  methods(G.HTMLMediaElement?.prototype, 'media', ['canPlayType']); methods(G.MediaSource, 'mse', ['isTypeSupported']);
  methods(G.FontFaceSet?.prototype, 'fonts', ['check']); methods(G.CSS, 'css', ['supports']);
  methods(G.Date?.prototype, 'date', ['getTimezoneOffset']); methods(G.Intl?.DateTimeFormat?.prototype, 'dtf', ['resolvedOptions']);
  methods(G.HTMLCanvasElement?.prototype, 'canvas', ['toDataURL','getContext']); methods(G.OffscreenCanvas?.prototype, 'ocanvas', ['getContext','convertToBlob']);
  methods(G.CanvasRenderingContext2D?.prototype, 'c2d', ['measureText','getImageData']); methods(G.OffscreenCanvasRenderingContext2D?.prototype, 'oc2d', ['measureText','getImageData']);
  methods(G.Navigator?.prototype, 'nav', ['getBattery','getGamepads','javaEnabled','requestMediaKeySystemAccess','sendBeacon']);
  methods(G.Element?.prototype, 'el', ['getBoundingClientRect','getClientRects']);
  methods(G.OfflineAudioContext?.prototype, 'oac', ['startRendering']);
  if (G.Worker) { const W = G.Worker; G.Worker = function (u, o) { rec('Worker(' + String(u).slice(0, 40) + ')', 'new');
    try { if (String(u).startsWith('blob:')) { const x = new XMLHttpRequest(); x.open('GET', u, false); x.send();
      u = URL.createObjectURL(new Blob(['(' + ddhook.toString() + ')();\n' + x.responseText], { type: 'text/javascript' })); } } catch (e) { rec('workerwrap', 'ERR ' + e); }
    return new W(u, o); }; G.Worker.prototype = W.prototype; }
})();
