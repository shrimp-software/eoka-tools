function (options) {
    const deadline = performance.now() + options.budget_ms;
    const chrome = 'nav,aside,header,footer,[role=navigation],[role=complementary],[role=banner],[role=contentinfo],[role=search],[role=menu],[role=menubar],[role=dialog]';
    const sources = [];
    const refs = new Map();
    let truncated = false;
    function parse(text) {
        try { return JSON.parse(text); } catch { return undefined; }
    }
    function isPlain(value) {
        return value !== null && typeof value === 'object' && !Array.isArray(value);
    }
    function unflatten(table) {
        const done = new Map();
        function at(index) {
            if (index === -1) return undefined;
            if (index < 0) return null;
            if (done.has(index)) return done.get(index);
            const raw = table[index];
            if (Array.isArray(raw)) {
                if (typeof raw[0] === 'string') {
                    const [tag, ...rest] = raw;
                    if (/^(Reactive|ShallowReactive|Ref|ShallowRef|Object)$/.test(tag)) return at(rest[0]);
                    if (tag === 'Date') return rest[0];
                    if (tag === 'Set') return rest.map(at);
                    return null;
                }
                const list = [];
                done.set(index, list);
                for (const item of raw) list.push(at(item));
                return list;
            }
            if (isPlain(raw)) {
                const object = {};
                done.set(index, object);
                for (const [key, item] of Object.entries(raw)) object[key] = at(item);
                return object;
            }
            return raw;
        }
        return Array.isArray(table) ? at(0) : undefined;
    }
    function literalEnd(text, start, unclosed) {
        if (unclosed.has(start)) return -1;
        const open = text[start];
        const close = open === '{' ? '}' : ']';
        const opened = [];
        for (let i = start; i < text.length; i++) {
            const character = text[i];
            if (character === '"' || character === "'") {
                for (i++; i < text.length && text[i] !== character; i++) if (text[i] === '\\') i++;
            } else if (character === open) opened.push(i);
            else if (character === close) {
                opened.pop();
                if (!opened.length) return i + 1;
            }
        }
        for (const position of opened) unclosed.add(position);
        return -1;
    }
    function stringLiteral(text, start) {
        const quote = text[start];
        let body = '';
        for (let i = start + 1; i < text.length && text[i] !== quote; i++) {
            const character = text[i];
            if (character === '\\') {
                const next = text[++i];
                if (next === "'") body += "'";
                else if (next === 'x') { body += `\\u00${text.slice(i + 1, i + 3)}`; i += 2; }
                else body += `\\${next}`;
            } else body += character === '"' ? '\\"' : character;
        }
        return parse(`"${body}"`);
    }
    function assignments(text, script) {
        const unclosed = new Set();
        const pattern = /(?:^|[;\s,(])(?:window|self|globalThis)(?:\.([A-Za-z_$][\w$]*)|\[\s*["']([\w$]+)["']\s*\])\s*=\s*|(?:^|[;\s])(?:var|let|const)\s+([A-Za-z_$][\w$]*)\s*=\s*/g;
        for (let match; (match = pattern.exec(text));) {
            const name = match[1] || match[2] || match[3];
            const start = pattern.lastIndex;
            let value;
            if (text[start] === '{' || text[start] === '[') {
                const end = literalEnd(text, start, unclosed);
                if (end < 0) continue;
                value = parse(text.slice(start, end));
                pattern.lastIndex = end;
            } else if (text.startsWith('JSON.parse(', start) && /["']/.test(text[start + 11])) {
                const inner = stringLiteral(text, start + 11);
                value = typeof inner === 'string' ? parse(inner) : undefined;
            }
            if (value && typeof value === 'object') sources.push({ name, value, script });
        }
    }
    function flight(chunks) {
        const text = chunks.join('');
        for (const line of text.split('\n')) {
            const match = /^[0-9a-f]+:([[{].*)$/.exec(line);
            const value = match && parse(match[1]);
            if (value && typeof value === 'object') sources.push({ name: 'self.__next_f', value });
        }
    }
    const chunks = [];
    for (const script of document.querySelectorAll('script:not([src])')) {
        if (performance.now() > deadline) { truncated = true; break; }
        const type = (script.getAttribute('type') || '').toLowerCase();
        const text = script.textContent;
        if (text.length > 8_000_000) continue;
        if (type === 'application/json') {
            const value = parse(text);
            const nuxt = script.id === '__NUXT_DATA__' || script.hasAttribute('data-nuxt-data');
            const name = script.id || (nuxt ? '__NUXT_DATA__' : 'application/json');
            const root = nuxt ? unflatten(value) : value;
            if (root && typeof root === 'object') sources.push({ name, value: root });
            continue;
        }
        if (type && !/^(text|application)\/(javascript|ecmascript)$|^module$/.test(type)) continue;
        if (text.includes('self.__next_f.push(')) {
            for (const match of text.matchAll(/self\.__next_f\.push\((\[\s*1\s*,\s*"(?:[^"\\]|\\.)*"\s*\])\)/g)) {
                const pushed = parse(match[1]);
                if (pushed) chunks.push(pushed[1]);
            }
            continue;
        }
        assignments(text, script);
    }
    if (chunks.length) flight(chunks);
    function findCaches(value, depth) {
        if (!isPlain(value) || depth > 4) return;
        if (isPlain(value.ROOT_QUERY)) {
            for (const [key, entry] of Object.entries(value)) refs.set(key, entry);
            return;
        }
        for (const inner of Object.values(value)) findCaches(inner, depth + 1);
    }
    for (const source of sources) findCaches(source.value, 0);
    function resolve(value) {
        for (let hops = 0; hops < 4 && isPlain(value) && typeof value.__ref === 'string' && refs.has(value.__ref); hops++) value = refs.get(value.__ref);
        return value;
    }
    function hidden(key) {
        return key.startsWith('__') || key.startsWith('$');
    }
    function scalar(value) {
        if (value === null || value === undefined) return '';
        if (typeof value === 'number') return Number.isFinite(value) ? String(value) : '';
        if (typeof value === 'boolean') return String(value);
        if (typeof value !== 'string') return null;
        if (value === '$undefined' || /^\$[A-Za-z@]/.test(value) && !value.startsWith('$D')) return '';
        let text = value.startsWith('$D') ? value.slice(2) : value.startsWith('$$') ? value.slice(1) : value;
        if (text.includes('<')) text = text.replace(/<[^>]*>/g, ' ');
        text = text.replace(/\s+/g, ' ').trim();
        return text.length > 500 ? `${text.slice(0, 500)}…` : text;
    }
    function labelOf(value) {
        value = resolve(value);
        const direct = scalar(value);
        if (direct !== null) return direct;
        if (!isPlain(value)) return '';
        for (const key of ['name', 'title', 'label', 'text', 'value']) {
            const found = scalar(resolve(value[key]));
            if (found) return found;
        }
        return '';
    }
    function cells(record, prefix, depth, out) {
        for (const [key, raw] of Object.entries(record)) {
            if (hidden(key)) continue;
            const value = resolve(raw);
            const name = prefix ? `${prefix}.${key}` : key;
            const text = scalar(value);
            if (text !== null) { if (text) out.set(name, text); continue; }
            if (Array.isArray(value)) {
                const parts = value.slice(0, 5).map(labelOf).filter(Boolean);
                if (parts.length) out.set(name, parts.join(', '));
                continue;
            }
            if (isPlain(value) && depth < 2) cells(value, name, depth + 1, out);
        }
        return out;
    }
    const members = new Set();
    function records(items) {
        if (items.length < 2) return null;
        const objects = items.map(resolve).filter(isPlain);
        if (objects.length < items.length * 0.8) return null;
        if (!objects.every((item) => isPlain(resolve(item.node)))) return shares(objects);
        for (const item of objects) members.add(item);
        return shares(objects.map((item) => resolve(item.node)));
    }
    function shares(unwrapped) {
        const counts = new Map();
        for (const item of unwrapped) for (const key of Object.keys(item)) if (!hidden(key)) counts.set(key, (counts.get(key) || 0) + 1);
        const shared = [...counts.values()].filter((count) => count >= unwrapped.length * 0.6).length;
        return shared >= 2 ? unwrapped : null;
    }
    const buckets = new Map();
    const objects = [];
    const seen = new Set();
    let visits = 0;
    function collect(key, items) {
        const bucket = buckets.get(key) || [];
        bucket.push(...items);
        buckets.set(key, bucket);
        for (const item of items) members.add(item);
    }
    function walk(value, path, depth) {
        value = resolve(value);
        if (value === null || typeof value !== 'object' || seen.has(value) || depth > 40) return;
        if (++visits > 300_000 || (visits % 1000 === 0 && performance.now() > deadline)) { truncated = true; return; }
        seen.add(value);
        if (Array.isArray(value)) {
            const found = records(value);
            if (found) collect(path, found);
            value.forEach((item) => walk(item, `${path}[]`, depth + 1));
            return;
        }
        objects.push({ value, path });
        const entries = Object.entries(value).filter(([key]) => !hidden(key));
        const values = entries.map(([, inner]) => resolve(inner));
        if (values.length >= 3) {
            const typed = new Map();
            for (const inner of values) {
                if (isPlain(inner) && typeof inner.__typename === 'string') {
                    const items = typed.get(inner.__typename);
                    if (items) items.push(inner);
                    else typed.set(inner.__typename, [inner]);
                }
            }
            if (typed.size) {
                for (const [type, items] of typed) if (items.length >= 3 && records(items)) collect(`${path}.${type}:*`, items);
            } else {
                const found = records(values);
                if (found && found.length >= 3) collect(`${path}.*`, found);
            }
        }
        for (const [key, inner] of entries) walk(inner, path ? `${path}.${key}` : key, depth + 1);
    }
    for (const source of sources) walk(source.value, source.name, 0);
    if (!buckets.size && !objects.length) return { groups: [], truncated };
    const scope = document.body || document.documentElement;
    let page = scope.innerText || scope.textContent || '';
    if (!options.full) {
        for (const element of scope.querySelectorAll(chrome)) {
            if (element.closest('main,article,[role=main]') || !element.innerText) continue;
            page = page.replace(element.innerText, ' ');
        }
    }
    page = page.replace(/\s+/g, ' ').toLowerCase();
    const texts = new Set();
    for (const element of scope.querySelectorAll('*')) {
        const text = element.textContent;
        if (text.length <= 300) texts.add(text.replace(/\s+/g, ' ').trim().toLowerCase());
    }
    function rendered(text) {
        const needle = text.replace(/\s+/g, ' ').trim().toLowerCase();
        return needle.length > 300 ? page.includes(needle.slice(0, 40)) : texts.has(needle);
    }
    function visible(text, strict) {
        const needle = text.toLowerCase().slice(0, 40).trim();
        if (/^-?[\d.,]+$/.test(needle)) {
            if (strict || needle.replace(/\D/g, '').length < 2) return false;
            const escaped = needle.replace(/[.]/g, '\\.');
            return new RegExp(`(^|[^\\d.,])${escaped}($|[^\\d])`).test(page);
        }
        if (needle.length < (strict ? 4 : 2)) return false;
        return page.includes(needle);
    }
    function linkish(name) {
        return /(url|href|link|permalink|uri)$/i.test(name.split('.').pop());
    }
    function imagery(name) {
        return /image|img|thumbnail|photo|avatar|logo|picture|icon/i.test(name);
    }
    function shownColumn(name, hits, rendered, numeric) {
        if (imagery(name)) return options.images && linkish(name);
        const share = numeric.has(name) ? 0.6 : 0.3;
        return linkish(name) || hits >= Math.max(1, Math.ceil(rendered * share));
    }
    const lists = (options.lists || []).map((selector) => (document.querySelector(selector)?.textContent || '').replace(/\s+/g, ' ').toLowerCase());
    const groups = [];
    for (const [path, items] of buckets) {
        if (performance.now() > deadline) { truncated = true; break; }
        const rows = items.map((item) => cells(item, '', 0, new Map()));
        const presence = new Map();
        for (const row of rows) for (const key of row.keys()) presence.set(key, (presence.get(key) || 0) + 1);
        const columns = [...presence.keys()].filter((key) => presence.get(key) >= Math.max(2, rows.length * 0.3));
        const distinct = (key) => new Set(rows.map((row) => row.get(key) || '')).size;
        const identifying = new Set(columns.filter((key) => !linkish(key) && distinct(key) >= rows.length * 0.8));
        const nameShown = (row) => [...identifying].map((key) => row.get(key)).find((value) => value && visible(value, true) && rendered(value));
        const sample = rows.slice(0, 100);
        const found = new Map();
        let shownRows = 0;
        let misses = 0;
        const hits = new Map(columns.map((key) => [key, 0]));
        for (const [index, row] of sample.entries()) {
            const name = nameShown(row);
            if (name) found.set(index, name.replace(/\s+/g, ' ').trim().toLowerCase());
            else { if (++misses >= 10 && !shownRows) break; continue; }
            shownRows++;
            for (const key of columns) if (row.has(key) && !linkish(key) && visible(row.get(key), false)) hits.set(key, hits.get(key) + 1);
        }
        if (shownRows < Math.min(2, rows.length)) continue;
        const inside = (list) => [...found.values()].filter((name) => list.includes(name)).length;
        const list = lists.findIndex((text) => inside(text) >= shownRows * 0.6);
        const scattered = list < 0 && found.size < (Math.max(...found.keys()) + 1) * 0.8;
        const kept = [];
        const byValues = new Map();
        const total = (key) => rows.reduce((sum, row) => sum + (row.get(key) || '').length + (/[A-Z ]/.test(row.get(key) || '') ? 2 : 0), 0);
        for (const key of columns) {
            const values = rows.map((row) => row.get(key) || '');
            if (rows.length >= 3 && new Set(values).size === 1) continue;
            const joined = values.map((value) => value.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '')).join('\u0000');
            const twin = byValues.get(joined);
            if (twin !== undefined) {
                if (total(key) > total(kept[twin])) kept[twin] = key;
                continue;
            }
            byValues.set(joined, kept.length);
            kept.push(key);
        }
        const numeric = new Set(kept.filter((key) => rows.every((row) => /^-?[\d.,]*$/.test(row.get(key) || ''))));
        const shown = kept.map((key) => shownColumn(key, hits.get(key), shownRows, numeric));
        if (!shown.some(Boolean)) continue;
        const given = scattered ? rows.filter(nameShown) : rows;
        const table = given.map((row) => kept.map((key) => row.get(key) || ''));
        const shownCount = shown.filter(Boolean).length;
        const length = table.slice(0, 100).reduce((sum, row) => sum + row.filter((_, i) => shown[i]).join('').length, 0) / Math.min(table.length, 100);
        const extra = [...presence.keys()].filter((key) => !kept.includes(key) && !linkish(key));
        groups.push({
            name: path, count: given.length, columns: kept, shown, rows: table.slice(0, options.max_rows),
            known: given.slice(0, options.max_rows).map((row) => extra.map((key) => row.get(key)).filter(Boolean)),
            list: list < 0 ? null : list,
            score: rows.length * Math.min(shownCount, 6) * Math.sqrt(Math.min(length, 400)),
        });
    }
    groups.sort((a, b) => b.score - a.score);
    function distinctKeys(row, keys) {
        const kept = new Map();
        for (const key of keys) {
            const value = row.get(key);
            const normal = value.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');
            const twin = kept.get(normal);
            if (twin === undefined || value.length + (/[A-Z ]/.test(value) ? 2 : 0) > row.get(twin).length + (/[A-Z ]/.test(row.get(twin)) ? 2 : 0)) kept.set(normal, key);
        }
        return keys.filter((key) => [...kept.values()].includes(key));
    }
    const candidates = [];
    for (const { value, path } of objects) {
        if (members.has(value) || path.includes('[]') || performance.now() > deadline) continue;
        const row = cells(value, '', 0, new Map());
        if (row.size < 3 || row.size > 80) continue;
        const shownKeys = [...row.keys()].filter((key) => visible(row.get(key), true));
        if (shownKeys.length >= 3) candidates.push({ row, shownKeys });
    }
    const best = Math.max(0, ...candidates.map((candidate) => candidate.shownKeys.length));
    const entity = candidates.filter((candidate) => candidate.shownKeys.length >= best * 0.8).sort((a, b) => a.row.size - b.row.size)[0];
    return {
        groups: groups.map(({ score, ...group }) => group),
        entity: entity && {
            fields: Object.fromEntries(entity.row),
            shown: distinctKeys(entity.row, [...entity.row.keys()].filter((key) => !imagery(key) && (entity.shownKeys.includes(key) || linkish(key)))),
        },
        truncated,
    };
}
