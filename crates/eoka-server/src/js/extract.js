function (options, ...nodes) {
    for (const root of nodes) closedRoots.set(root.host, root);
    const deadline = performance.now() + options.budget_ms;
    const chrome = 'nav,aside,header,footer,[role=navigation],[role=complementary],[role=banner],[role=contentinfo],[role=search],[role=menu],[role=menubar],[role=dialog]';
    const skipped = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'SVG', 'CANVAS', 'OPTION', 'DATALIST', 'SELECT', 'TEXTAREA']);
    const gridRoles = new Set(['grid', 'table', 'treegrid']);
    const cellRoles = new Set(['gridcell', 'cell', 'rowheader', 'columnheader']);
    const blocks = new Set(['DIV', 'P', 'LI', 'TD', 'TH', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'TR', 'DT', 'DD', 'SECTION', 'ARTICLE']);
    let truncated = false;
    function plain(node) {
        return node.tagName !== 'SLOT' && !rootOf(node);
    }
    function* elementChildren(node) {
        for (const child of children(node)) if (child.nodeType === Node.ELEMENT_NODE) yield child;
    }
    function descend(node, into, depth = 0) {
        function visit(child) {
            if (skipped.has(child.tagName.toUpperCase())) return;
            into.push(child);
            if (depth < 64) descend(child, into, depth + 1);
        }
        if (plain(node)) for (let child = node.firstElementChild; child; child = child.nextElementSibling) visit(child);
        else for (const child of elementChildren(node)) visit(child);
        return into;
    }
    function clean(text) {
        const trimmed = text.trim();
        return /[^\S ]|  /.test(trimmed) ? trimmed.replace(/\s+/g, ' ') : trimmed;
    }
    function href(anchor) {
        const raw = anchor.getAttribute('href');
        if (!raw || raw.startsWith('javascript:') || raw === '#') return '';
        if (isLocalPath(raw)) return raw;
        let url;
        try { url = new URL(raw, document.baseURI); } catch { return ''; }
        if (url.protocol !== 'http:' && url.protocol !== 'https:' && url.protocol !== 'mailto:' && url.protocol !== 'tel:') return '';
        for (const key of [...url.searchParams.keys()]) if (/^(utm_|fbclid$|gclid$|mc_)/.test(key)) url.searchParams.delete(key);
        if (url.origin !== location.origin) return url.href;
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
        for (const child of children(node)) result += text(child);
        return blocks.has(tag) ? ` ${result} ` : result;
    }
    const framed = new Map();
    function inChrome(element) {
        if (options.full || !element) return false;
        let inside = framed.get(element);
        if (inside === undefined) {
            inside = element.matches(chrome) && !element.closest('main,article,[role=main]') || inChrome(element.parentElement || element.parentNode?.host);
            framed.set(element, inside);
        }
        return inside;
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
    function selects(selector, element) {
        const root = element.getRootNode();
        const found = root.querySelectorAll(selector);
        return found.length === 1 && found[0] === element;
    }
    function selectorOf(element) {
        const short = shortSelector(element);
        if (selects(short, element)) return short;
        const parts = [];
        for (let node = element; node && node !== document.documentElement; node = node.parentElement) {
            const id = `#${CSS.escape(node.id)}`;
            if (node.id && selects(id, node)) { parts.unshift(id); break; }
            const tag = CSS.escape(node.localName);
            const same = [...node.parentNode.children].filter((child) => child.localName === node.localName);
            parts.unshift(same.length > 1 ? `${tag}:nth-of-type(${same.indexOf(node) + 1})` : tag);
        }
        return parts.join(' > ');
    }
    function shortSelector(element) {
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
    const classesOf = new Map();
    function stableClasses(element) {
        const given = element.getAttribute('class');
        if (!given) return '';
        let stable = classesOf.get(given);
        if (stable === undefined) classesOf.set(given, stable = settledClasses(element));
        return stable;
    }
    function settledClasses(element) {
        return [...element.classList].filter((name) => !/\d{2}|^(active|selected|odd|even|first|last|hover|focus|open|current|is-|has-)/i.test(name)).sort().join('.');
    }
    function signature(element) {
        return `${element.tagName}.${stableClasses(element)}`;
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
    const groups = [];
    const fields = {};
    function readCell(cell) {
        const links = cell.firstElementChild ? [...cell.querySelectorAll('a[href]')].filter(shown) : [];
        return { value: shown(cell) ? clean(text(cell)) : '', link: links.length === 1 ? href(links[0]) : '' };
    }
    function tableGroup(table, head) {
        const headed = head ? [...head.rows].filter(shown) : [];
        const rows = [...headed, ...[...table.rows].filter(shown)];
        if (rows.length < 2) return;
        const grid = [];
        const anchors = [];
        const widest = Math.max(...rows.map((row) => cellsOf(row).length));
        const left = rowsLeft(rows);
        rows.forEach((row, y) => {
            grid[y] = grid[y] || [];
            anchors[y] = anchors[y] || [];
            let x = 0;
            for (const cell of cellsOf(row)) {
                while (grid[y][x] !== undefined) x++;
                const { value, link } = readCell(cell);
                const span = Math.max(1, Math.min(cell.colSpan || 1, widest - x));
                const down = Math.min(cell.rowSpan || left[y], left[y]);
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
        const named = head || table.tHead?.rows.length || cellsOf(rows[0]).length && cellsOf(rows[0]).every((cell) => cell.tagName === 'TH');
        if (!named && counts.filter((count) => count >= Math.max(2, width / 2)).length < Math.max(2, rows.length * 0.6)) return;
        const keyed = rows.every((row) => { const cells = cellsOf(row); return cells.length === 2 && cells[0].tagName === 'TH' && cells[1].tagName === 'TD'; });
        if (keyed || (!head && width === 2 && rows.length <= 40 && rows.every((row) => cellsOf(row)[0]?.tagName === 'TH'))) {
            for (let y = 0; y < grid.length; y++) {
                const key = clean(grid[y][0] || '').replace(/:$/, '');
                if (key && grid[y][1] && !(key in fields)) fields[key] = grid[y][1];
            }
            return;
        }
        const headRows = head ? headed.length : table.tHead ? table.tHead.rows.length : (cellsOf(rows[0]).every((cell) => cell.tagName === 'TH') ? 1 : 0);
        let lastNamed = headRows - 1;
        while (lastNamed > 0 && !grid[lastNamed]?.some((name) => name)) lastNamed--;
        const header = headRows ? grid[lastNamed] : [];
        const body = grid.slice(headRows).map((row) => Array.from({ length: width }, (_, i) => row[i] || ''));
        const bodyLinks = anchors.slice(headRows).map((row) => Array.from({ length: width }, (_, i) => (row && row[i]) || ''));
        tabulate(table, Array.from({ length: width }, (_, i) => header[i]), body, bodyLinks);
    }
    function tabulate(element, header, body, bodyLinks, unseen = {}) {
        const names = Array.from(header, (name, i) => name || `column_${i + 1}`);
        const columns = [];
        const pick = [];
        for (let i = 0; i < names.length; i++) {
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
        groups.push({ element, kind: 'table', headed: header.some((name) => name), lines: () => [...element.rows], ...unseen, columns, rows: body.map((row, r) => pick.map((get) => get(row, r))).filter((row) => row.some((cell) => cell)), score: filled.length * columns.length * 2 });
    }
    function* owned(node, wanted) {
        for (const child of elementChildren(node)) {
            const role = child.getAttribute('role');
            if (wanted(role)) yield child;
            else if (child.tagName !== 'TABLE' && !skipped.has(child.tagName.toUpperCase()) && !gridRoles.has(role) && !child.hidden && child.getAttribute('aria-hidden') !== 'true') yield* owned(child, wanted);
        }
    }
    function gridLines(grid) {
        const lines = [];
        const byIndex = new Map();
        for (const row of owned(grid, (role) => role === 'row')) {
            if (performance.now() > deadline) { truncated = true; break; }
            if (!shown(row)) continue;
            const cells = new Map();
            let next = 1;
            let header = true;
            for (const cell of owned(row, (role) => cellRoles.has(role))) {
                const given = Number(cell.getAttribute('aria-colindex'));
                while (cells.has(next)) next++;
                const column = given > 0 && !cells.has(given) ? given : next;
                const span = Number(cell.getAttribute('aria-colspan')) || 1;
                cells.set(column, { ...readCell(cell), span, down: Number(cell.getAttribute('aria-rowspan')) || 1 });
                next = column + span;
                if (cell.getAttribute('role') !== 'columnheader') header = false;
            }
            if (!cells.size) continue;
            const index = Number(row.getAttribute('aria-rowindex')) || 0;
            if (index && !byIndex.has(index)) byIndex.set(index, []);
            const peers = byIndex.get(index) || [];
            const rest = peers.find((line) => line.header === header && [...cells.keys()].every((column) => !line.cells.has(column)));
            if (rest) {
                for (const [column, cell] of cells) rest.cells.set(column, cell);
                continue;
            }
            const line = { index, header, cells };
            lines.push(line);
            peers.push(line);
        }
        return lines;
    }
    function gridGroup(grid) {
        const lines = gridLines(grid);
        const columns = [...new Set(lines.flatMap((line) => [...line.cells.keys()]))].sort((a, b) => a - b);
        if (columns.length < 2) return false;
        const start = Math.max(0, lines.findIndex((line) => line.header));
        const end = start + lines.slice(start).findIndex((line) => !line.header);
        const heads = lines.slice(start, end < start ? lines.length : end);
        const body = lines.filter((line) => !heads.includes(line));
        if (new Set(body.map((line) => line.index || null)).size === body.length) body.sort((a, b) => a.index - b.index);
        function across(line) {
            let held = null;
            let until = 0;
            return columns.map((column) => {
                const cell = line.cells.get(column);
                if (cell) { held = cell; until = column + cell.span; }
                return column < until ? held : null;
            });
        }
        const hanging = columns.map(() => ({ cell: null, left: 0 }));
        const cells = body.map((line) => across(line).map((cell, i) => {
            if (cell) hanging[i] = { cell, left: cell.down };
            return hanging[i].left-- > 0 ? hanging[i].cell : null;
        }));
        if (!cells.some((row) => row.some((cell) => cell?.value))) return true;
        const names = heads.map(across);
        const header = columns.map((_, i) => names.findLast((row) => row[i]?.value)?.[i].value);
        const unread = Math.max(0, Number(grid.getAttribute('aria-rowcount')) - lines.length) || 0;
        const partial = Number(grid.getAttribute('aria-colcount')) > columns.length;
        const drawn = () => unread ? [] : [...owned(grid, (role) => role === 'row')];
        tabulate(grid, header, cells.map((row) => row.map((cell) => cell?.value || '')), cells.map((row) => row.map((cell) => cell?.link || '')), { unread, partial, lines: drawn });
        return true;
    }
    function leaves(item, index, out, path, depth) {
        const ordinals = new Map();
        for (const node of children(item)) {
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
    const namesOf = new Map();
    function nameFromKey(key) {
        let name = namesOf.get(key);
        if (name === undefined) namesOf.set(key, name = lastName(key));
        return name;
    }
    function lastName(key) {
        const last = key.split('/').pop().replace(/^\d+:/, '').replace(/[#@].*/, '');
        const [tag, ...classes] = last.split('.');
        const word = classes.find((name) => /^[A-Za-z][A-Za-z_-]{2,30}$/.test(name) && !/^(css|sc|jsx|svelte|ng)-/.test(name));
        return word || (tag || 'text').toLowerCase();
    }
    function shortValues(values) {
        const kept = [];
        let room = 200;
        for (const value of values) {
            if (!value || value.length > 80 || value.length > room) continue;
            kept.push(value);
            room -= value.length;
        }
        return kept.join(' | ');
    }
    function listGroup(container, members) {
        const items = [];
        let unread = 0;
        for (const [read, chunk] of members.entries()) {
            const out = [];
            chunk.forEach((element, index) => leaves(element, index, out, '', 0));
            if (performance.now() > deadline && items.length >= 3) { truncated = true; unread = members.length - read; break; }
            const values = new Map();
            for (const entry of out) {
                const previous = values.get(entry.key);
                values.set(entry.key, previous ? { ...previous, value: `${previous.value} ${entry.value}` } : entry);
            }
            if (values.size) items.push(values);
        }
        if (items.length < 3) return;
        const order = [];
        const presence = new Map();
        for (const values of items) {
            for (const [key, entry] of values) {
                if (!presence.has(key)) { presence.set(key, 0); order.push([key, entry]); }
                presence.set(key, presence.get(key) + 1);
            }
        }
        const keys = [];
        const columnsSeen = [];
        const constant = new Set();
        const rare = [];
        for (const [key, entry] of order) {
            if (presence.get(key) < Math.max(2, items.length * 0.3)) { if (!key.includes('@')) rare.push(key); continue; }
            const column = items.map((values) => values.get(key)?.value || '');
            if (new Set(column).size === 1 && (key.includes('@') || !/\d/.test(column[0]))) { constant.add(key); continue; }
            if (key.endsWith('@href') && constant.has(key.slice(0, -5))) continue;
            const joined = column.join('\u0000');
            if (columnsSeen.includes(joined)) continue;
            columnsSeen.push(joined);
            keys.push([key, entry]);
        }
        if (!keys.length) return;
        const labelled = ([key, entry]) => {
            const labels = new Set(items.map((values) => values.get(key)?.label).filter((label) => label !== undefined));
            const [label] = labels;
            return labels.size === 1 && label ? label : entry.name;
        };
        const columns = keys.map(labelled);
        const rows = items.map((values) => keys.map(([key]) => values.get(key)?.value || ''));
        const length = rows.reduce((sum, row) => sum + row.join('').length, 0) / rows.length;
        const linkOnly = keys.length <= 2 && keys.some(([, entry]) => entry.name.endsWith(' url'));
        const constants = [...constant].filter((key) => !key.includes('@')).map((key) => items.find((values) => values.has(key)).get(key).value);
        const score = rows.length * Math.min(columns.length, 6) * Math.sqrt(Math.min(length, 400)) / (linkOnly ? 3 : 1);
        const inTable = (key) => /:(?:TABLE|THEAD|TBODY|TFOOT|CAPTION)\./.test(key);
        const isHeading = (key) => /:H[1-6]\.[^/]*$/.test(key) || /^\d+$/.test(key) && members.every((chunk) => /^(H[1-6]|TABLE)$/.test(chunk[key]?.tagName || 'TABLE'));
        const shownKeys = [...keys.map(([key]) => key), ...rare];
        const tabular = shownKeys.some(inTable) && shownKeys.every((key) => inTable(key) || isHeading(key));
        if (rare.length) {
            const extras = items.map((values) => shortValues(rare.map((key) => values.get(key)?.value || '')));
            if (extras.some((extra) => extra)) {
                columns.push('other');
                extras.forEach((extra, i) => rows[i].push(extra));
            }
        }
        groups.push({ element: container, kind: 'list', unread, constants, tabular, lines: () => members.map(([first]) => first), columns: uniqueNames(columns), rows, score });
    }
    function alike(child, model) {
        if (child.tagName !== model.tagName) return false;
        const names = stableClasses(model).split('.').filter(Boolean);
        const shape = (element) => new Set([...elementChildren(element)].map(signature));
        const own = shape(child);
        const wanted = shape(model);
        const shared = [...own].filter((part) => wanted.has(part)).length;
        if (!names.length) return shared > 0 && shared === own.size && shared === wanted.size;
        return names.some((name) => child.classList.contains(name)) && shared * 2 >= Math.max(own.size, wanted.size);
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
        const model = children[first.get(lead)];
        const kin = new Map([[lead, true]]);
        function leads(child) {
            const own = signature(child);
            if (!kin.has(own)) kin.set(own, alike(child, model));
            return kin.get(own);
        }
        const leaders = children.filter(leads);
        if (leaders.length < children.length * 0.3) return;
        const members = [];
        let current = null;
        for (const child of children) {
            if (leads(child)) { current = [child]; members.push(current); continue; }
            if (current && current.length < 4) current.push(child);
        }
        const textful = members.filter((chunk) => chunk.some((element) => clean(element.textContent).length || rootOf(element)));
        if (textful.length < 3) return;
        if (members.every((chunk) => chunk.every((element) => element.children.length === 0 && !rootOf(element))) && container.tagName !== 'UL' && container.tagName !== 'OL') return;
        listGroup(container, members);
    }
    function scrollerOf(element) {
        const page = document.scrollingElement || document.documentElement;
        for (let node = element; node && node !== page && node !== document.body; node = node.parentElement || node.getRootNode().host) {
            if (node.scrollHeight > node.clientHeight + 1 && /auto|scroll|hidden/.test(getComputedStyle(node).overflowY)) return node;
        }
        return page;
    }
    function extent(boxes) {
        return { top: Math.min(...boxes.map((box) => box.top)), bottom: Math.max(...boxes.map((box) => box.bottom)) };
    }
    function sized(element) {
        const { height, minHeight, paddingTop, paddingBottom } = element.style;
        return [height, minHeight, paddingTop, paddingBottom].some((value) => /[1-9][\d.]*px\)?$/.test(value));
    }
    function leavesRoom(lines) {
        const filled = (element) => element.textContent.trim() || rootOf(element) || element.matches('img,svg,canvas,video,iframe,input') || element.querySelector('img,svg,canvas,video,iframe,input');
        const drawn = lines.filter((line) => line.textContent.trim() && shown(line));
        const siblings = new Map();
        for (const line of drawn) {
            const together = siblings.get(line.parentElement);
            if (together) together.push(line);
            else siblings.set(line.parentElement, [line]);
        }
        const [container, rows] = [...siblings].sort((a, b) => b[1].length - a[1].length)[0] || [null, []];
        if (rows.length < 3) return false;
        const scroller = scrollerOf(container);
        const boxed = scroller !== document.scrollingElement;
        const height = boxed ? scroller.clientHeight : innerHeight;
        const top = boxed ? scroller.getBoundingClientRect().top + scroller.clientTop : 0;
        let content = extent(rows.map((row) => row.getBoundingClientRect()));
        const slack = Math.max(60, (content.bottom - content.top) / rows.length);
        function beyond(boxes) {
            if (!boxes.length) return false;
            const reach = extent([content, ...boxes]);
            const from = Math.max(reach.top, top);
            const to = Math.min(reach.bottom, top + height);
            const inView = to > from;
            if (inView && (content.top > from + slack || content.bottom < to - slack)) return false;
            return Math.max(content.top - reach.top, reach.bottom - content.bottom) > height * (inView ? 0.5 : 2);
        }
        const own = new Set(rows);
        let inner = null;
        for (let node = container, climbed = 0; node && node !== document.body && climbed < 6; inner = node, node = node.parentElement, climbed++) {
            const spacers = [];
            const others = [];
            for (const child of node.children) {
                if (child === inner || own.has(child) || !child.offsetHeight) continue;
                const box = child.getBoundingClientRect();
                if (filled(child)) others.push(box);
                else if ((sized(child) || [...child.children].some(sized)) && (!climbed || boxed || box.top < content.bottom && box.bottom > content.top)) spacers.push(box);
            }
            if (beyond(spacers)) return true;
            if (node === scroller) break;
            content = extent([content, ...others]);
            if (sized(node) && beyond([node.getBoundingClientRect()])) return true;
        }
        return false;
    }
    ignoreVisibility = !shown(document.body || document.documentElement);
    let scope;
    try { scope = options.selector ? document.querySelector(options.selector) : document.body || document.documentElement; } catch { return { found: false, invalid_selector: true, groups: [], fields: {}, structured: [], truncated: false }; }
    if (!scope) return { found: false, groups: [], fields: {}, structured: [], truncated: false };
    const all = descend(scope, [scope]);
    const tables = options.selector ? [...document.querySelectorAll('table')] : all.filter((element) => element.tagName === 'TABLE');
    const heads = splitHeads(tables.filter(shown));
    const spent = new Set(heads.values());
    for (const element of all) {
        if (performance.now() > deadline) { truncated = true; break; }
        if (spent.has(element)) continue;
        if (element.childElementCount < 3 && plain(element) && !['TABLE', 'DL'].includes(element.tagName) && !gridRoles.has(element.getAttribute('role'))) continue;
        if (element !== scope && inChrome(element)) continue;
        if (element.tagName === 'TABLE') { if (shown(element)) tableGroup(element, heads.get(element)); continue; }
        if (gridRoles.has(element.getAttribute('role')) && shown(element) && gridGroup(element)) {
            for (const inner of descend(element, [])) spent.add(inner);
            continue;
        }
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
    const headedTables = groups.filter((group) => group.headed);
    const candidates = groups.filter((group) => {
        const inside = group.tabular ? headedTables.filter((table) => group.element.contains(table.element)).length : 0;
        return !inside || inside > options.max_groups;
    });
    candidates.sort((a, b) => b.score - a.score);
    const chosen = [];
    for (const group of candidates) {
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
            const count = group.rows.length + (group.unread || 0);
            const partial = group.partial || count <= rows.length && leavesRoom(group.lines());
            if (count > rows.length || partial) truncated = true;
            return { kind: group.kind, partial, constants: group.constants || [], name: label(group.element), selector: selectorOf(group.element), count, columns: group.columns, rows };
        }),
        fields,
        structured: fitted(structured),
        heading: headings.length === 1 ? clean(text(headings[0])) : '',
        truncated,
        hosts: closedRoots.size ? 0 : hostCount(),
    };
}
