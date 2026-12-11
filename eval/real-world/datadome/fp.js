const out = {};
const safe = async (k, f) => { try { out[k] = await f(); } catch (e) { out[k] = 'ERR ' + (e && e.name); } };
const n = navigator;
for (const k of ['hardwareConcurrency','deviceMemory','platform','vendor','language','maxTouchPoints','cookieEnabled','doNotTrack','webdriver','pdfViewerEnabled','onLine','appVersion','productSub'])
  await safe('nav.' + k, () => n[k]);
await safe('nav.languages', () => n.languages.join(','));
await safe('nav.plugins', () => [...n.plugins].map(p => p.name).join('|'));
await safe('nav.mimeTypes', () => n.mimeTypes.length);
await safe('nav.connection', () => n.connection && [n.connection.effectiveType, n.connection.rtt, n.connection.downlink, n.connection.saveData, n.connection.type].join(','));
await safe('nav.uad', async () => JSON.stringify(await n.userAgentData.getHighEntropyValues(['architecture','bitness','model','platformVersion','wow64','formFactors','fullVersionList'])));
for (const k of ['width','height','availWidth','availHeight','availTop','availLeft','colorDepth','pixelDepth','isExtended'])
  await safe('screen.' + k, () => screen[k]);
await safe('screen.orientation', () => screen.orientation.type + ',' + screen.orientation.angle);
for (const k of ['outerWidth','outerHeight','innerWidth','innerHeight','screenX','screenY','devicePixelRatio'])
  await safe('win.' + k, () => window[k]);
await safe('win.visualViewport', () => [visualViewport.width, visualViewport.height, visualViewport.scale].join(','));
await safe('doc.hasFocus', () => document.hasFocus());
await safe('doc.visibility', () => document.visibilityState);
await safe('notif.permission', () => Notification.permission);
for (const p of ['notifications','geolocation','camera','microphone','clipboard-read','persistent-storage','midi','background-sync'])
  await safe('perm.' + p, async () => (await n.permissions.query({ name: p })).state);
for (const q of ['(prefers-color-scheme: dark)','(hover: hover)','(pointer: fine)','(any-pointer: coarse)','(color-gamut: p3)','(dynamic-range: high)','(prefers-reduced-motion: reduce)','(forced-colors: active)','(display-mode: browser)','(display-mode: fullscreen)','(monochrome)','(inverted-colors: inverted)','(prefers-contrast: more)','(scripting: enabled)','(update: fast)'])
  await safe('mq.' + q, () => matchMedia(q).matches);
await safe('gl', () => { const c = document.createElement('canvas').getContext('webgl'); const d = c.getExtension('WEBGL_debug_renderer_info');
  return [c.getParameter(d.UNMASKED_VENDOR_WEBGL), c.getParameter(d.UNMASKED_RENDERER_WEBGL), c.getParameter(c.MAX_TEXTURE_SIZE), c.getParameter(c.MAX_RENDERBUFFER_SIZE), c.getSupportedExtensions().length, c.getParameter(c.ALIASED_LINE_WIDTH_RANGE).join('-'), c.getContextAttributes().antialias].join(' | '); });
await safe('gl2', () => !!document.createElement('canvas').getContext('webgl2'));
await safe('gpu', async () => { const a = await n.gpu?.requestAdapter(); return a ? JSON.stringify([a.info?.vendor, a.info?.architecture, a.features.size, a.isFallbackAdapter]) : String(a); });
await safe('canvas', () => { const c = document.createElement('canvas'); c.width = 200; c.height = 50; const x = c.getContext('2d'); x.font = '16px Arial'; x.fillStyle = '#f60'; x.fillRect(10,10,100,20); x.fillStyle = '#069'; x.fillText('Cwm fjordbank 😃', 2, 15); const s = c.toDataURL(); let h = 0; for (const ch of s) h = (h * 31 + ch.charCodeAt(0)) | 0; return h; });
await safe('audio', () => { const a = new AudioContext(); const r = [a.sampleRate, a.baseLatency, a.destination.maxChannelCount, a.state].join(','); a.close(); return r; });
await safe('voices', () => speechSynthesis.getVoices().length);
await safe('media', async () => (await n.mediaDevices.enumerateDevices()).map(d => d.kind + ':' + !!d.label).join(','));
await safe('fonts', () => ['Arial','Helvetica','Times New Roman','Noto Color Emoji','Apple Color Emoji','Segoe UI','DejaVu Sans','Liberation Sans','Ubuntu','Roboto'].filter(f => document.fonts.check('12px "' + f + '"')).join(','));
await safe('codecs', () => ['video/mp4; codecs="avc1.42E01E"','video/webm; codecs="vp9"','audio/mp4; codecs="mp4a.40.2"','video/mp4; codecs="hev1.1.6.L93.B0"','audio/mpeg','video/mp4; codecs="av01.0.05M.08"'].map(t => document.createElement('video').canPlayType(t) || '-').join(','));
await safe('mse', () => ['video/mp4; codecs="avc1.42E01E"','video/webm; codecs="vp9"'].map(t => MediaSource.isTypeSupported(t)).join(','));
await safe('drm', async () => { try { await n.requestMediaKeySystemAccess('com.widevine.alpha', [{ initDataTypes: ['cenc'], videoCapabilities: [{ contentType: 'video/mp4; codecs="avc1.42E01E"' }] }]); return 'widevine'; } catch (e) { return 'none'; } });
await safe('tz', () => Intl.DateTimeFormat().resolvedOptions().timeZone + ' ' + new Date().getTimezoneOffset());
await safe('intl', () => Intl.DateTimeFormat().resolvedOptions().locale + ' ' + Intl.NumberFormat().resolvedOptions().locale);
await safe('mem', () => performance.memory && performance.memory.jsHeapSizeLimit);
await safe('storage', async () => (await n.storage.estimate()).quota);
await safe('battery', async () => { const b = await n.getBattery(); return [b.charging, b.level, b.chargingTime, b.dischargingTime].join(','); });
await safe('chrome', () => window.chrome ? Object.keys(window.chrome).join(',') : 'none');
await safe('chrome.runtime', () => typeof window.chrome?.runtime);
await safe('apis', () => ['share','contacts','bluetooth','usb','hid','serial','xr','keyboard','wakeLock','virtualKeyboard','windowControlsOverlay','ink','scheduling','login','credentials','managed','presentation','userActivation','clipboard','locks','gpu','ml','storageBuckets','devicePosture','protectedAudience'].filter(k => k in n).join(','));
await safe('wapis', () => ['showOpenFilePicker','documentPictureInPicture','queryLocalFonts','getScreenDetails','SharedWorker','PaymentRequest','BarcodeDetector','FaceDetector','TextDetector','EyeDropper','IdleDetector','launchQueue','Sanitizer','webkitSpeechRecognition','SpeechRecognition','Translator','LanguageModel','Summarizer'].filter(k => k in window).join(','));
await safe('kbd', async () => { const m = await n.keyboard.getLayoutMap(); return m.size + ' ' + [...m.keys()].sort().join(','); });
for (const q of ['(any-hover: hover)','(any-hover: none)','(any-pointer: fine)','(any-pointer: none)','(pointer: none)','(hover: none)'])
  await safe('mq.' + q, () => matchMedia(q).matches);
await safe('worker', () => new Promise((res) => { const src = `const c = new OffscreenCanvas(8, 8).getContext('webgl'); const d = c && c.getExtension('WEBGL_debug_renderer_info');
  postMessage([navigator.userAgent, navigator.platform, navigator.hardwareConcurrency, navigator.deviceMemory, navigator.language, Intl.DateTimeFormat().resolvedOptions().timeZone, d ? c.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'nogl', JSON.stringify(navigator.userAgentData && navigator.userAgentData.brands)].join(' ~ '));`;
  const w = new Worker(URL.createObjectURL(new Blob([src], { type: 'text/javascript' }))); w.onmessage = (e) => res(e.data); w.onerror = (e) => res('ERR ' + e.message); setTimeout(() => res('timeout'), 4000); }));
await safe('stack', () => { try { null.x } catch (e) { return e.stack.split('\n').length + ' ' + e.message; } });
await safe('perfnav', () => performance.getEntriesByType('navigation')[0]?.type);
await safe('histlen', () => history.length);
await safe('ua', () => n.userAgent);
await safe('rtc', async () => { const pc = new RTCPeerConnection(); pc.createDataChannel(''); await pc.setLocalDescription(await pc.createOffer()); await new Promise(r => setTimeout(r, 1500)); const c = (pc.localDescription.sdp.match(/a=candidate:.*/g) || []).map(l => l.split(' ')[7] + '/' + l.split(' ')[2]); pc.close(); return c.join(','); });
await safe('webglhash', () => { const c = document.createElement('canvas'); c.width=64; c.height=64; const g = c.getContext('webgl', {preserveDrawingBuffer:true}); g.clearColor(0.2,0.4,0.6,1); g.clear(g.COLOR_BUFFER_BIT); const px = new Uint8Array(4); g.readPixels(1,1,1,1,g.RGBA,g.UNSIGNED_BYTE,px); return px.join(','); });
return out;
