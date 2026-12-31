(() => {
  const pairs = (entries) => entries.filter(([name, value]) => name && typeof value === 'string' && value.length >= 8);
  const storage = (area) => {
    try { return Array.from(area, (_, i) => area.key(i)).map((key) => [key, area.getItem(key)]); } catch { return []; }
  };
  return {
    metas: pairs([...document.querySelectorAll('meta[name], meta[property]')].map((m) => [m.getAttribute('name') || m.getAttribute('property'), m.content])),
    inputs: pairs([...document.querySelectorAll('input[type=hidden][name]')].map((i) => [i.name, i.value])),
    storage: pairs([...storage(localStorage), ...storage(sessionStorage)]),
  };
})()
