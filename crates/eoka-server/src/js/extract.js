function (options, ...nodes) {
    const closedRoots = new Map();
    for (let i = 0; i + 1 < nodes.length; i += 2) closedRoots.set(nodes[i], nodes[i + 1]);
    const deadline = performance.now() + options.budget_ms;
    const chrome = 'nav,aside,header,footer,[role=navigation],[role=complementary],[role=banner],[role=contentinfo],[role=search],[role=menu],[role=menubar],[role=dialog]';
    const skipped = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'SVG', 'CANVAS', 'OPTION', 'DATALIST', 'SELECT', 'TEXTAREA']);
    let truncated = false;
    let ignoreVisibility = false;
    function shown(element) {
        if (element.hidden) return false;
        if (ignoreVisibility) return true;
        if (element.getAttribute('aria-hidden') === 'true') return false;
        if (typeof element.checkVisibility === 'function') return element.checkVisibility({ visibilityProperty: true }) || getComputedStyle(element).display === 'contents';
        const style = getComputedStyle(element);
        return style.display !== 'none' && style.visibility !== 'hidden';
    }
    function hostCount() {
        let count = 0;
        for (const element of document.querySelectorAll('*')) if (element.tagName.includes('-') && !element.shadowRoot) count++;
        return count;
    }
    function rootOf(element) {
        return element.shadowRoot || closedRoots.get(element) || null;
    }
    function* elementChildren(node) {
        if (node.nodeType === Node.ELEMENT_NODE) {
            if (node.tagName === 'SLOT') {
                const assigned = node.assignedElements({ flatten: true });
                yield* assigned.length ? assigned : node.children;
                return;
            }
            const root = rootOf(node);
            if (root) { yield* root.children; return; }
        }
        yield* node.children;
    }
    function* childNodes(node) {
        if (node.nodeType === Node.ELEMENT_NODE) {
            if (node.tagName === 'SLOT') {
                const assigned = node.assignedNodes({ flatten: true });
                yield* assigned.length ? assigned : node.childNodes;
                return;
            }
            const root = rootOf(node);
            if (root) { yield* root.childNodes; return; }
        }
        yield* node.childNodes;
    }
    function* walk(node, depth = 0) {
        for (const child of elementChildren(node)) {
            if (skipped.has(child.tagName.toUpperCase())) continue;
            yield child;
            if (depth < 64) yield* walk(child, depth + 1);
        }
    }
    function clean(text) {
        return text.replace(/\s+/g, ' ').trim();
    }
    function href(anchor) {
        const raw = anchor.getAttribute('href');
        if (!raw || raw.startsWith('javascript:') || raw === '#') return '';
        let url;
        try { url = new URL(raw, document.baseURI); } catch { return ''; }
        if (url.protocol !== 'http:' && url.protocol !== 'https:' && url.protocol !== 'mailto:' && url.protocol !== 'tel:') return '';
        for (const key of [...url.searchParams.keys()]) if (/^(utm_|fbclid$|gclid$|mc_)/.test(key)) url.searchParams.delete(key);
        if (options.absolute_links || url.origin !== location.origin) return url.href;
        return url.pathname + url.search + url.hash;
    }
    function text(node) {
        if (node.nodeType === Node.TEXT_NODE) return node.textContent;
        if (node.nodeType !== Node.ELEMENT_NODE) return '';
        const tag = node.tagName.toUpperCase();
        if (skipped.has(tag) || !shown(node)) return '';
        if (tag === 'BR') return ' ';
        if (tag === 'IMG') return '';
        if (tag === 'INPUT') return node.type === 'button' || node.type === 'submit' ? node.value : '';
        let result = '';
        for (const child of childNodes(node)) result += text(child);
        return /^(DIV|P|LI|TD|TH|H[1-6]|TR|DT|DD|SECTION|ARTICLE)$/.test(tag) ? ` ${result} ` : result;
    }
    function inChrome(element) {
        if (options.full) return false;
        for (let node = element; node; node = node.parentElement || node.parentNode?.host) {
            if (node.nodeType === Node.ELEMENT_NODE && node.matches(chrome) && !node.closest('main,article,[role=main]')) return true;
        }
        return false;
    }
    function label(element) {
        const caption = element.tagName === 'TABLE' && element.caption ? clean(text(element.caption)) : '';
        if (caption) return caption;
        const aria = element.getAttribute('aria-label') || '';
        if (aria) return clean(aria);
        const labelled = element.getAttribute('aria-labelledby');
        if (labelled) {
            const target = document.getElementById(labelled.split(/\s+/)[0]);
            if (target) return clean(target.textContent);
        }
        for (let node = element; node && node !== document.body; node = node.parentElement) {
            for (let sibling = node.previousElementSibling, steps = 0; sibling && steps < 3; sibling = sibling.previousElementSibling, steps++) {
                const heading = /^H[1-6]$/.test(sibling.tagName) ? sibling : sibling.querySelector('h1,h2,h3,h4,h5,h6');
                if (heading && shown(heading)) return clean(heading.textContent).slice(0, 120);
            }
        }
        return '';
    }
    function selectorOf(element) {
        const parts = [];
        for (let node = element; node && node.nodeType === Node.ELEMENT_NODE && parts.length < 6; node = node.parentElement) {
            if (node.id && /^[A-Za-z][\w-]*$/.test(node.id)) { parts.unshift(`#${node.id}`); return parts.join(' > '); }
            let part = node.tagName.toLowerCase();
            const classes = [...node.classList].filter((name) => /^[A-Za-z][\w-]*$/.test(name) && !/\d{3}/.test(name)).slice(0, 2);
            if (classes.length) part += '.' + classes.join('.');
            const parent = node.parentElement;
            if (parent) {
                const same = [...parent.children].filter((child) => child.tagName === node.tagName);
                if (same.length > 1 && !classes.length) part += `:nth-of-type(${same.indexOf(node) + 1})`;
            }
            parts.unshift(part);
            if (node === document.body) break;
        }
        return parts.join(' > ');
    }
    function stableClasses(element) {
        return [...element.classList].filter((name) => !/\d{2}|^(active|selected|odd|even|first|last|hover|focus|open|current|is-|has-)/i.test(name)).sort().join('.');
    }
    function signature(element) {
        return `${element.tagName}.${stableClasses(element)}`;
    }
    function nameOf(element) {
        const prop = element.getAttribute('itemprop') || element.getAttribute('data-testid') || element.getAttribute('data-test') || element.getAttribute('name');
        if (prop) return prop;
        const word = [...element.classList].find((name) => /^[A-Za-z][A-Za-z_-]{2,30}$/.test(name) && !/^(css|sc|jsx|svelte|ng|v)-/.test(name));
        if (word) return word;
        return element.tagName.toLowerCase();
    }
    function uniqueNames(names) {
        const seen = new Map();
        return names.map((name) => {
            const base = name.replace(/[^\w-]+/g, '_').replace(/-/g, '_').replace(/^_+|_+$/g, '').toLowerCase() || 'value';
            const count = (seen.get(base) || 0) + 1;
            seen.set(base, count);
            return count === 1 ? base : `${base}_${count}`;
        });
    }
    function cellsOf(row) {
        return [...row.children].filter((cell) => cell.tagName === 'TD' || cell.tagName === 'TH');
    }
    const groups = [];
    const fields = {};
    function tableGroup(table) {
        const rows = [...table.rows].filter(shown);
        if (rows.length < 2) return;
        const grid = [];
        const anchors = [];
        const widest = Math.max(...rows.map((row) => cellsOf(row).length));
        rows.forEach((row, y) => {
            grid[y] = grid[y] || [];
            anchors[y] = anchors[y] || [];
            let x = 0;
            for (const cell of cellsOf(row)) {
                while (grid[y][x] !== undefined) x++;
                const value = shown(cell) ? clean(text(cell)) : '';
                const links = [...cell.querySelectorAll('a[href]')].filter(shown);
                const link = links.length === 1 ? href(links[0]) : '';
                const span = Math.max(1, Math.min(cell.colSpan || 1, widest - x));
                const down = Math.min(cell.rowSpan || 1, 50);
                for (let dy = 0; dy < down; dy++) {
                    grid[y + dy] = grid[y + dy] || [];
                    anchors[y + dy] = anchors[y + dy] || [];
                    for (let dx = 0; dx < span; dx++) { grid[y + dy][x + dx] = value; anchors[y + dy][x + dx] = link; }
                }
                x += span;
            }
        });
        const width = Math.max(...grid.map((row) => row.length));
        if (width < 2) return;
        const counts = grid.map((row) => row.filter((cell) => cell).length);
        if (counts.filter((count) => count >= Math.max(2, width / 2)).length < Math.max(2, rows.length * 0.6)) return;
        const keyed = rows.every((row) => { const cells = cellsOf(row); return cells.length === 2 && cells[0].tagName === 'TH' && cells[1].tagName === 'TD'; });
        if (keyed || (width === 2 && rows.length <= 40 && rows.every((row) => cellsOf(row)[0]?.tagName === 'TH'))) {
            for (let y = 0; y < grid.length; y++) {
                const key = clean(grid[y][0] || '').replace(/:$/, '');
                if (key && grid[y][1] && !(key in fields)) fields[key] = grid[y][1];
            }
            return;
        }
        const headRows = table.tHead ? table.tHead.rows.length : (cellsOf(rows[0]).every((cell) => cell.tagName === 'TH') ? 1 : 0);
        const header = headRows ? grid[headRows - 1] : [];
        const body = grid.slice(headRows).map((row) => Array.from({ length: width }, (_, i) => row[i] || ''));
        const bodyLinks = anchors.slice(headRows).map((row) => Array.from({ length: width }, (_, i) => (row && row[i]) || ''));
        const names = Array.from({ length: width }, (_, i) => header[i] || `column_${i + 1}`);
        const columns = [];
        const pick = [];
        for (let i = 0; i < width; i++) {
            if (body.every((row) => !row[i])) continue;
            columns.push(names[i]);
            pick.push((row, r) => row[i]);
            const linked = bodyLinks.filter((row) => row[i]).length;
            if (linked && linked >= body.filter((row) => row[i]).length * 0.5) {
                columns.push(`${names[i]} url`);
                pick.push((row, r) => bodyLinks[r][i]);
            }
        }
        const filled = body.filter((row) => row.some((cell) => cell));
        groups.push({ element: table, kind: 'table', columns, rows: body.map((row, r) => pick.map((get) => get(row, r))).filter((row) => row.some((cell) => cell)), score: filled.length * columns.length * 2 });
    }
    function leaves(item, index, out, path, depth) {
        const ordinals = new Map();
        for (const node of childNodes(item)) {
            if (performance.now() > deadline) { truncated = true; return; }
            if (node.nodeType === Node.TEXT_NODE) {
                const value = clean(node.textContent);
                if (value) out.push({ key: path || `${index}`, value, name: path ? nameFromKey(path) : 'text', label: labelBefore(node) });
                continue;
            }
            if (node.nodeType !== Node.ELEMENT_NODE) continue;
            const tag = node.tagName.toUpperCase();
            if (skipped.has(tag) || !shown(node) || depth > 24) continue;
            const sig = `${tag}.${stableClasses(node)}`;
            const ordinal = (ordinals.get(sig) || 0) + 1;
            ordinals.set(sig, ordinal);
            const key = `${path}/${index}:${sig}#${ordinal}`;
            const name = node.getAttribute('itemprop') || node.getAttribute('data-testid') || (tag === 'TIME' ? 'time' : /^H[1-6]$/.test(tag) ? 'title' : nameFromKey(key) === tag.toLowerCase() && path ? nameFromKey(path) : nameFromKey(key));
            const label = node.getAttribute('itemprop') || node.getAttribute('data-testid') ? '' : labelBefore(node);
            if (tag === 'IMG') {
                if (options.images) {
                    const source = node.currentSrc || node.src;
                    if (source && !source.startsWith('data:')) out.push({ key: `${key}@src`, value: source, name: `${name} image`, label: label && `${label} image` });
                }
                continue;
            }
            if (tag === 'A' || /^H[1-6]$/.test(tag) || tag === 'TIME' || tag === 'DATA' || node.hasAttribute('itemprop')) {
                let value = clean(text(node));
                const anchor = tag === 'A' ? node : [...node.querySelectorAll('a[href]')].filter(shown).length === 1 ? node.querySelector('a[href]') : null;
                const full = clean(anchor?.getAttribute('title') || node.getAttribute('title') || '');
                if (full && /(\.\.\.|…)$/.test(value) && full.startsWith(value.replace(/(\.\.\.|…)$/, '').trim())) value = full;
                if (value) out.push({ key, value, name, label });
                const target = anchor ? href(anchor) : '';
                if (target && value) out.push({ key: `${key}@href`, value: target, name: `${name} url`, label: label && `${label} url` });
                if (tag === 'TIME' && node.getAttribute('datetime')) out.push({ key: `${key}@datetime`, value: node.getAttribute('datetime'), name: 'datetime' });
                continue;
            }
            leaves(node, index, out, key, depth + 1);
        }
    }
    function spaced(node) {
        if (node.nodeType === Node.TEXT_NODE) return node.textContent;
        if (node.nodeType !== Node.ELEMENT_NODE || skipped.has(node.tagName.toUpperCase()) || !shown(node)) return '';
        return [...node.childNodes].map(spaced).join(' ');
    }
    function labelBefore(node) {
        let sibling = node.previousSibling;
        while (sibling && (sibling.nodeType === Node.COMMENT_NODE || (sibling.nodeType === Node.TEXT_NODE && !clean(sibling.textContent)))) sibling = sibling.previousSibling;
        if (!sibling || (sibling.nodeType === Node.ELEMENT_NODE && sibling.querySelector('a[href],img'))) return '';
        const label = clean(spaced(sibling)).replace(/\s*:$/, '');
        return label.length <= 40 && /\p{L}/u.test(label) ? label : '';
    }
    function nameFromKey(key) {
        const last = key.split('/').pop().replace(/^\d+:/, '').replace(/[#@].*/, '');
        const [tag, ...classes] = last.split('.');
        const word = classes.find((name) => /^[A-Za-z][A-Za-z_-]{2,30}$/.test(name) && !/^(css|sc|jsx|svelte|ng)-/.test(name));
        return word || (tag || 'text').toLowerCase();
    }
    function listGroup(container, members) {
        const items = members.map((chunk) => {
            const out = [];
            chunk.forEach((element, index) => leaves(element, index, out, '', 0));
            const values = new Map();
            for (const entry of out) {
                const previous = values.get(entry.key);
                values.set(entry.key, previous ? { ...previous, value: `${previous.value} ${entry.value}` } : entry);
            }
            return values;
        }).filter((values) => values.size);
        if (items.length < 3) return;
        const order = [];
        const presence = new Map();
        for (const values of items) {
            for (const [key, entry] of values) {
                if (!presence.has(key)) { presence.set(key, 0); order.push([key, entry]); }
                presence.set(key, presence.get(key) + 1);
            }
        }
        const kept = [];
        const columnsSeen = [];
        const constant = new Set();
        for (const [key, entry] of order) {
            if (presence.get(key) < Math.max(2, items.length * 0.3)) continue;
            const column = items.map((values) => values.get(key)?.value || '');
            if (new Set(column).size === 1) { constant.add(key); continue; }
            if (key.endsWith('@href') && constant.has(key.slice(0, -5))) continue;
            const joined = column.join('\u0000');
            if (columnsSeen.includes(joined)) continue;
            columnsSeen.push(joined);
            kept.push([key, entry]);
        }
        const keys = kept;
        if (!keys.length) return;
        const labelled = ([key, entry]) => {
            const labels = new Set(items.map((values) => values.get(key)?.label).filter((label) => label !== undefined));
            const [label] = labels;
            return labels.size === 1 && label ? label : entry.name;
        };
        const columns = uniqueNames(keys.map(labelled));
        const rows = items.map((values) => keys.map(([key]) => values.get(key)?.value || ''));
        const length = rows.reduce((sum, row) => sum + row.join('').length, 0) / rows.length;
        const linkOnly = keys.length <= 2 && keys.some(([, entry]) => entry.name.endsWith(' url'));
        groups.push({ element: container, kind: 'list', columns, rows, score: rows.length * Math.min(columns.length, 6) * Math.sqrt(Math.min(length, 400)) / (linkOnly ? 3 : 1) });
    }
    function repeated(container) {
        const children = [...elementChildren(container)].filter((child) => !skipped.has(child.tagName.toUpperCase()) && shown(child));
        if (children.length < 3) return;
        const counts = new Map();
        const first = new Map();
        children.forEach((child, index) => {
            const sig = signature(child);
            counts.set(sig, (counts.get(sig) || 0) + 1);
            if (!first.has(sig)) first.set(sig, index);
        });
        const most = Math.max(...counts.values());
        if (most < 3) return;
        const lead = [...counts].filter(([, count]) => count >= most * 0.8).sort((a, b) => first.get(a[0]) - first.get(b[0]))[0][0];
        const leaders = children.filter((child) => signature(child) === lead);
        if (leaders.length < children.length * 0.3) return;
        const members = [];
        let current = null;
        for (const child of children) {
            if (signature(child) === lead) { current = [child]; members.push(current); continue; }
            if (current && current.length < 4) current.push(child);
        }
        const textful = members.filter((chunk) => chunk.some((element) => clean(element.textContent).length));
        if (textful.length < 3) return;
        if (members.every((chunk) => chunk.every((element) => element.children.length === 0)) && container.tagName !== 'UL' && container.tagName !== 'OL') return;
        listGroup(container, members);
    }
    ignoreVisibility = !shown(document.body || document.documentElement);
    let scope;
    try { scope = options.selector ? document.querySelector(options.selector) : document.body || document.documentElement; } catch { return { found: false, invalid_selector: true, groups: [], fields: {}, structured: [], truncated: false }; }
    if (!scope) return { found: false, groups: [], fields: {}, structured: [], truncated: false };
    const all = [scope, ...walk(scope)];
    for (const element of all) {
        if (performance.now() > deadline) { truncated = true; break; }
        if (element !== scope && inChrome(element)) continue;
        if (element.tagName === 'TABLE') { if (shown(element)) tableGroup(element); continue; }
        if (element.tagName === 'TR' || element.tagName === 'TBODY' && groups.some((group) => group.element === element.parentElement)) continue;
        if (!shown(element)) continue;
        repeated(element);
        if (element.tagName === 'DL') {
            let key = '';
            for (const child of elementChildren(element)) {
                if (child.tagName === 'DT') key = clean(text(child)).replace(/:$/, '');
                else if (child.tagName === 'DD' && key && !(key in fields)) fields[key] = clean(text(child));
            }
        }
    }
    groups.sort((a, b) => b.score - a.score);
    const chosen = [];
    for (const group of groups) {
        if (chosen.length >= options.max_groups) { truncated = true; break; }
        if (chosen.some((other) => other.element.contains(group.element) || group.element.contains(other.element))) continue;
        chosen.push(group);
    }
    chosen.sort((a, b) => (a.element.compareDocumentPosition(b.element) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));
    const headings = [...scope.querySelectorAll('h1')].filter(shown);
    const firstItems = (value) => Array.isArray(value) ? value.slice(0, 3).map(firstItems)
        : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).map(([key, inner]) => [key, firstItems(inner)])) : value;
    const fitted = (entries) => [entries, firstItems(entries)].find((value) => JSON.stringify(value).length <= 8000) || [];
    const structured = [];
    for (const script of document.querySelectorAll('script[type="application/ld+json"]')) {
        try {
            const value = JSON.parse(script.textContent);
            for (const entry of Array.isArray(value) ? value : value['@graph'] || [value]) {
                if (entry && typeof entry === 'object' && !/^(BreadcrumbList|WebSite|WebPage|Organization|SiteNavigationElement|SearchAction|ImageObject)$/.test(String(entry['@type']))) {
                    delete entry['@context'];
                    structured.push(entry);
                }
            }
        } catch { }
    }
    return {
        found: true,
        groups: chosen.map((group) => {
            const rows = group.rows.slice(0, options.max_rows);
            if (group.rows.length > rows.length) truncated = true;
            return { kind: group.kind, name: label(group.element), selector: selectorOf(group.element), count: group.rows.length, columns: group.columns, rows };
        }),
        fields,
        structured: fitted(structured),
        heading: headings.length === 1 ? clean(text(headings[0])) : '',
        truncated,
        hosts: closedRoots.size ? 0 : hostCount(),
    };
}
