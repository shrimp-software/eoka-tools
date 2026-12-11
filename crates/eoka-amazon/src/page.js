(html, address) => {
  const document = html === null ? window.document : new DOMParser().parseFromString(html, 'text/html');
  const location = new URL(address ?? window.location.href);
  const text = (node) => (node ? (node.innerText ?? node.textContent ?? '') : '').replace(/\s+/g, ' ').trim();
  const first = (root, selectors) => {
    for (const selector of selectors) {
      const node = root.querySelector(selector);
      if (node && text(node)) return text(node);
    }
    return null;
  };
  const amount = /((?:[A-Z]{1,3})?[$£€¥₹]\s?\d[\d.,]*)/;
  const labelled = (value, label) => {
    const match = value.match(new RegExp(`${label}\\s*:?\\s*${amount.source}`, 'i'));
    return match ? match[1].replace(/\s/g, '') : null;
  };
  const body = text(document.body);
  const account = text(document.querySelector('#nav-link-accountList-nav-line-1, #nav-link-accountList'));
  const page = { url: location.href, signedIn: account !== '' && !/sign in/i.test(account) };
  const path = location.pathname;

  if (document.querySelector('form[action*="validateCaptcha"]')) return { ...page, kind: 'captcha' };
  if (/\/ap\/|\/ax\/claim/.test(path) || document.querySelector('#ap_email, #ap_password')) {
    return { ...page, kind: 'signin' };
  }
  if (/thankyou/i.test(path) || /order placed, thank/i.test(body)) {
    const order = body.match(/\d{3}-\d{7}-\d{7}/);
    return { ...page, kind: 'placed', order: order ? order[0] : null, text: body.slice(0, 1500) };
  }
  const placeOrder = [
    '#turbo-checkout-pyo-button',
    'input[name="placeYourOrder1"]',
    '#submitOrderButtonId input',
    '#bottomSubmitOrderButtonId input',
    '#placeOrder',
  ].find((selector) => document.querySelector(selector));
  if (placeOrder) {
    return {
      ...page,
      kind: 'checkout',
      button: placeOrder,
      total: labelled(body, 'order total') ?? labelled(body, 'total'),
      text: body.slice(0, 3000),
    };
  }
  if (document.querySelector('#turbo-checkout-iframe')) return { ...page, kind: 'turbo' };

  const listed = [...document.querySelectorAll('[data-component-type="s-search-result"][data-asin]')]
    .filter((card) => /^[A-Z0-9]{10}$/.test(card.dataset.asin))
    .map((card) => ({
      asin: card.dataset.asin,
      title: (first(card, ['h2']) ?? card.querySelector('h2')?.getAttribute('aria-label') ?? '').replace(/^Sponsored Ad - /, '') || null,
      price: first(card, ['.a-price:not([data-a-strike]) .a-offscreen']),
      rating: first(card, ['.a-icon-alt']),
      prime: card.querySelector('.a-icon-prime, [aria-label="Amazon Prime"]') !== null,
      sponsored: card.querySelector('.puis-sponsored-label-text, .s-sponsored-label-text') !== null,
    }));
  if (listed.length > 0) {
    const organic = new Set(listed.filter((card) => !card.sponsored).map((card) => card.asin));
    const seen = new Set();
    const items = listed.filter((card) => {
      if (seen.has(card.asin) || (card.sponsored && organic.has(card.asin))) return false;
      seen.add(card.asin);
      return true;
    });
    return { ...page, kind: 'results', items: items.slice(0, 20) };
  }

  if (document.querySelector('#productTitle')) {
    return {
      ...page,
      kind: 'product',
      title: first(document, ['#productTitle']),
      price: first(document, ['#corePrice_feature_div .a-offscreen', '.priceToPay .a-offscreen', '#price_inside_buybox']),
      availability: first(document, ['#availability']),
      buyNow: document.querySelector('#buy-now-button') !== null,
    };
  }

  const cards = [...document.querySelectorAll('.order-card, .js-order-card')];
  if (cards.length > 0 || /order-history/.test(path)) {
    return {
      ...page,
      kind: 'orders',
      orders: cards.slice(0, 10).map((card) => {
        const value = text(card);
        const id = value.match(/\d{3}-\d{7}-\d{7}/);
        const placed = value.match(/order placed\s+([A-Z][a-z]+ \d{1,2}, \d{4})/i);
        const items = [...new Set([...card.querySelectorAll('.yohtmlc-product-title, .yohtmlc-item a.a-link-normal')]
          .map(text).filter(Boolean))];
        return {
          id: id ? id[0] : null,
          placed: placed ? placed[1] : null,
          total: labelled(value, 'total'),
          status: first(card, ['.delivery-box__primary-text', '.yohtmlc-shipment-status-primaryText']),
          items,
        };
      }),
    };
  }

  return { ...page, kind: 'other', title: document.title };
}
