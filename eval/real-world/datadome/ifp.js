const mq = q => matchMedia(q).matches ? 1 : 0;
let kbd = 'x'; try { kbd = (await navigator.keyboard.getLayoutMap()).size; } catch (e) { kbd = 'ERR'; }
return JSON.stringify({
  scr: [screen.width, screen.height, screen.availWidth, screen.availHeight, screen.colorDepth, devicePixelRatio].join(','),
  win: [innerWidth, innerHeight, outerWidth, outerHeight, screenX, screenY].join(','),
  ptr: ['(pointer: fine)', '(hover: hover)', '(any-pointer: fine)', '(any-hover: hover)', '(any-pointer: none)', '(any-hover: none)'].map(mq).join(''),
  ua: navigator.userAgent, plat: navigator.platform, uad: navigator.userAgentData && [navigator.userAgentData.platform, navigator.userAgentData.mobile, navigator.userAgentData.brands.map(b => b.brand + '/' + b.version).join(';')].join('|'),
  cores: navigator.hardwareConcurrency, mem: navigator.deviceMemory, touch: navigator.maxTouchPoints, wd: navigator.webdriver,
  lang: navigator.languages.join(','), tz: Intl.DateTimeFormat().resolvedOptions().timeZone, kbd,
  vis: document.visibilityState, focus: document.hasFocus(),
});
