(() => {
  if (!/captcha-delivery|datadome/.test(location.host)) return;
  const log = console.debug.bind(console), seen = new Map();
  log('DDLOG', 'HREF', location.href);
  const show = (v) => { try { if (v === null || v === undefined || typeof v !== 'object' && typeof v !== 'function') return String(v);
    if (typeof v === 'function') return 'fn'; if (Array.isArray(v) || v.length !== undefined) return 'len' + v.length + ':' + Array.from(v).slice(0, 8).map(x => typeof x === 'object' ? (x && (x.name || x.kind || x.type)) : String(x)).join('|');
    return Object.prototype.toString.call(v); } catch (e) { return 'ERR'; } };
  const rec = (k, v) => { if (!seen.has(k)) { seen.set(k, 1); log('DDLOG', 'R', k, '=', show(v).slice(0, 300)); } };
  const getters = (proto, name) => { if (!proto) return; for (const p of Object.getOwnPropertyNames(proto)) {
    const d = Object.getOwnPropertyDescriptor(proto, p); if (!d || !d.get || !d.configurable) continue;
    const g = d.get; Object.defineProperty(proto, p, { ...d, get: function () { const v = g.call(this); rec(name + '.' + p, v); return v; } }); } };
  const methods = (proto, name, list) => { if (!proto) return; for (const p of list) { const f = proto[p]; if (typeof f !== 'function') continue;
    proto[p] = function (...a) { const v = f.apply(this, a); const k = name + '.' + p + '(' + a.map(x => typeof x === 'object' ? show(x) : String(x)).join(',').slice(0, 80) + ')';
      if (v && typeof v.then === 'function') v.then(r => rec(k, r && typeof r === 'object' && !Array.isArray(r) && r.size === undefined ? (r.state || r.matches || JSON.stringify(r)) : (r && r.size !== undefined ? 'size' + r.size : r)), e => rec(k, 'REJ ' + e.name)); else rec(k, v && typeof v === 'object' && 'matches' in v ? v.matches : v); return v; }; } };
  getters(Navigator.prototype, 'nav'); getters(Screen.prototype, 'screen'); getters(window.ScreenOrientation?.prototype, 'orient');
  getters(window.NetworkInformation?.prototype, 'conn'); getters(window.NavigatorUAData?.prototype, 'uad'); getters(Document.prototype, 'doc');
  getters(window.Notification, 'Notification'); getters(window.BatteryManager?.prototype, 'battery'); getters(window.BaseAudioContext?.prototype, 'audio');
  getters(window.AudioContext?.prototype, 'audioctx'); getters(window.VisualViewport?.prototype, 'vv'); getters(window.PerformanceNavigationTiming?.prototype, 'pnt');
  getters(window.MemoryInfo?.prototype, 'mem'); getters(window.UserActivation?.prototype, 'uact'); getters(window.History?.prototype, 'history');
  for (const p of ['innerWidth','innerHeight','outerWidth','outerHeight','screenX','screenY','screenLeft','screenTop','devicePixelRatio','isSecureContext','crossOriginIsolated','origin','length','closed','name','opener']) {
    const d = Object.getOwnPropertyDescriptor(window, p); if (d && d.get && d.configurable) { const g = d.get; Object.defineProperty(window, p, { ...d, get: function () { const v = g.call(this); rec('win.' + p, v); return v; } }); } }
  methods(window.WebGLRenderingContext?.prototype, 'gl', ['getParameter','getSupportedExtensions','getContextAttributes','getShaderPrecisionFormat','getExtension']);
  methods(window.WebGL2RenderingContext?.prototype, 'gl2', ['getParameter','getSupportedExtensions','getContextAttributes','getShaderPrecisionFormat','getExtension']);
  methods(Document.prototype, 'doc', ['hasFocus']); methods(window, 'win', ['matchMedia']);
  methods(window.Permissions?.prototype, 'perm', ['query']); methods(window.MediaDevices?.prototype, 'md', ['enumerateDevices']);
  methods(window.SpeechSynthesis?.prototype, 'speech', ['getVoices']); methods(window.Keyboard?.prototype, 'kbd', ['getLayoutMap']);
  methods(window.GPU?.prototype, 'gpu', ['requestAdapter']); methods(window.NavigatorUAData?.prototype, 'uad', ['getHighEntropyValues']);
  methods(window.HTMLMediaElement?.prototype, 'media', ['canPlayType']); methods(window.MediaSource, 'mse', ['isTypeSupported']);
  methods(window.FontFaceSet?.prototype, 'fonts', ['check']); methods(window.CSS, 'css', ['supports']);
  methods(Date.prototype, 'date', ['getTimezoneOffset']); methods(window.Intl?.DateTimeFormat?.prototype, 'dtf', ['resolvedOptions']);
  methods(window.HTMLCanvasElement?.prototype, 'canvas', ['toDataURL']); methods(window.CanvasRenderingContext2D?.prototype, 'c2d', ['measureText','isPointInPath']);
  methods(window.Element?.prototype, 'el', ['attachShadow']); methods(window, 'win', ['requestIdleCallback','getScreenDetails','queryLocalFonts']);
  methods(window.Navigator?.prototype, 'nav', ['getBattery','getGamepads','javaEnabled','requestMediaKeySystemAccess','getInstalledRelatedApps','sendBeacon','vibrate']);
  const W = window.Worker; window.Worker = function (u, o) { rec('Worker(' + String(u).slice(0, 60) + ')', 'new'); return new W(u, o); }; window.Worker.prototype = W.prototype;
})()
