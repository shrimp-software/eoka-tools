return {
  href: location.href, title: document.title,
  captcha: !!document.querySelector('iframe[src*="captcha-delivery"]'),
  ddCookie: document.cookie.includes('datadome'),
  text: (document.body?.innerText || '').slice(0, 160).replace(/\s+/g, ' '),
  ua: navigator.userAgent, webdriver: navigator.webdriver,
  brands: navigator.userAgentData?.brands?.map(b => b.brand + '/' + b.version).join(', '),
  win: [innerWidth, innerHeight, outerWidth, outerHeight, screen.width, screen.height].join(','),
};
