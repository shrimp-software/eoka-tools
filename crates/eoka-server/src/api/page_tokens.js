(async (wanted) => {
  const response = await fetch(wanted.page, { credentials: 'include', headers: { accept: 'text/html' } });
  const page = new DOMParser().parseFromString(await response.text(), 'text/html');
  const found = {};
  for (const name of wanted.metas) {
    const meta = [...page.querySelectorAll('meta')].find((m) => (m.getAttribute('name') || m.getAttribute('property')) === name);
    if (meta) found['meta:' + name] = meta.content;
  }
  for (const name of wanted.inputs) {
    const input = [...page.querySelectorAll('input')].find((i) => i.name === name);
    if (input) found['input:' + name] = input.value;
  }
  return found;
})
