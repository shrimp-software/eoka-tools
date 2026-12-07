(() => {
  const nav = performance.getEntriesByType('navigation')[0] || {};
  const body = document.body;
  const text = body ? body.innerText || '' : '';
  const html = document.documentElement ? document.documentElement.outerHTML : '';
  const markers = [
    'challenges.cloudflare.com', 'cf-chl', '_cf_chl_opt', 'cf-turnstile', 'cf-error-details',
    'captcha-delivery.com', 'datadome',
    'px-captcha', '_pxAppId', 'perimeterx', 'human-challenge',
    'KPSDK', 'ips.js',
    '_Incapsula_Resource', 'incapsula',
    'errors.edgesuite.net', 'sec-if-cpt', 'sec-cpt', '_abck', 'akam',
    'g-recaptcha', 'recaptcha/api', 'hcaptcha.com', 'arkoselabs', 'funcaptcha',
    'validateCaptcha', 'opfcaptcha'
  ];
  const lower = html.toLowerCase();
  const cells = (selector) => document.querySelectorAll(selector).length;
  const creepjs = () => {
    const lies = location.hostname === 'abrahamjuliot.github.io' && self.Fingerprint && self.Fingerprint.lies;
    if (!lies || typeof lies.totalLies !== 'number') return null;
    return { lies: lies.totalLies, lie_apis: Object.keys(lies.data || {}).slice(0, 40) };
  };
  return {
    url: location.href,
    title: document.title || '',
    status: typeof nav.responseStatus === 'number' ? nav.responseStatus : null,
    ready_state: document.readyState,
    text: text.slice(0, 8000),
    text_length: text.length,
    html_length: html.length,
    markers: markers.filter((m) => lower.includes(m.toLowerCase())),
    frames: Array.from(document.querySelectorAll('iframe')).map((f) => f.src || '').filter(Boolean).slice(0, 20),
    sannysoft: location.hostname === 'bot.sannysoft.com'
      ? {
          passed: cells('td.passed'),
          failed: cells('td.failed'),
          warn: cells('td.warn'),
          failed_rows: Array.from(document.querySelectorAll('td.failed')).map((cell) => {
            const row = cell.closest('tr');
            const name = row && row.cells[0] ? row.cells[0].innerText : cell.id;
            return (name || '').replace(/\s+/g, ' ').trim().slice(0, 60);
          })
        }
      : null,
    webdriver: navigator.webdriver === true,
    user_agent: navigator.userAgent,
    creepjs: creepjs()
  };
})()
