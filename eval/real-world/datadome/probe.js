return {
  href: location.href, title: document.title,
  captcha: !!document.querySelector('iframe[src*="captcha-delivery"]'),
  dd: window.dd ? JSON.stringify({rt: window.dd.rt, t: window.dd.t, cid: !!window.dd.cid}) : null,
  frame: (document.querySelector('iframe[src*="captcha-delivery"]')?.src || '').replace(/^https:\/\/[^/]+/, '').replace(/(cid|hash|s|e|referer|initialCid)=[^&]*/g, '$1=').slice(0, 200),
  ddCookie: document.cookie.includes('datadome'),
  text: (document.body?.innerText || '').slice(0, 160).replace(/\s+/g, ' '),
  ua: navigator.userAgent, webdriver: navigator.webdriver,
  brands: navigator.userAgentData?.brands?.map(b => b.brand + '/' + b.version).join(', '),
  nav: performance.getEntriesByType('navigation')[0]?.type, hist: history.length,
  win: [innerWidth, innerHeight, outerWidth, outerHeight, screen.width, screen.height].join(','),
};
