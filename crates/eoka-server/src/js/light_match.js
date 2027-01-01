((selector, attribute, longest) => {
  for (const element of document.querySelectorAll('*')) {
    if (element.shadowRoot) return null;
  }
  let match;
  try {
    match = document.querySelector(selector);
  } catch {
    return null;
  }
  if (!match) return null;
  const value = attribute === null ? match.textContent || '' : match.getAttribute(attribute);
  return value !== null && value.length > longest ? null : { value };
})
