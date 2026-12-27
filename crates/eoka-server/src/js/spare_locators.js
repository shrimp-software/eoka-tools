function (queries, html) {
  const elements = [];
  let shadows = false;
  const walk = (root) => {
    for (const element of root.querySelectorAll('*')) {
      elements.push(element);
      if (element.shadowRoot) {
        shadows = true;
        walk(element.shadowRoot);
      }
    }
  };
  walk(document);
  const matching = (selector) =>
    shadows
      ? elements.filter((element) => element.matches(selector))
      : Array.from(document.querySelectorAll(selector));
  const search = (query) => {
    switch (query.kind) {
      case 'css':
        return matching(query.selector);
      case 'placeholder':
        return matching('[placeholder]').filter(
          (element) => element.getAttribute('placeholder') === query.text,
        );
      default:
        return [];
    }
  };
  const describe = (element) => ({
    tag: element.tagName.toLowerCase(),
    attributes: element.getAttributeNames().map((name) => [name, element.getAttribute(name)]),
    html: element.outerHTML,
  });
  return queries.map((query) => {
    try {
      const found = search(query);
      if (found.length === 0) return { kind: 'missed' };
      if (found.length > 1) return { kind: 'rejected' };
      if (html === null) return { kind: 'described', element: describe(found[0]) };
      return { kind: found[0].outerHTML === html ? 'confirmed' : 'rejected' };
    } catch {
      return { kind: 'rejected' };
    }
  });
}
