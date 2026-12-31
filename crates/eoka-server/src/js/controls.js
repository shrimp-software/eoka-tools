(() => {
    const CONTROL = new Set(['button', 'link', 'textbox', 'searchbox', 'combobox', 'listbox', 'checkbox', 'radio',
        'switch', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'slider', 'spinbutton', 'treeitem']);
    const FROM_CONTENT = new Set(['button', 'link', 'option', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio',
        'checkbox', 'radio', 'switch', 'treeitem']);
    const CHECKABLE = new Set(['checkbox', 'radio', 'switch', 'menuitemcheckbox', 'menuitemradio']);
    const NOT_EDITABLE = new Set(['button', 'checkbox', 'radio', 'slider']);
    const NATIVE = new Set(['input', 'textarea', 'select', 'button', 'option']);
    const squash = s => (s || '').replace(/\s+/g, ' ').trim();
    const implicitRole = el => {
        switch (el.localName) {
            case 'a': case 'area': return el.hasAttribute('href') ? 'link' : null;
            case 'button': return 'button';
            case 'input':
                switch ((el.getAttribute('type') || '').toLowerCase()) {
                    case 'hidden': case 'color':
                        return null;
                    case 'button': case 'submit': case 'reset': case 'image': case 'file': return 'button';
                    case 'checkbox': return 'checkbox';
                    case 'radio': return 'radio';
                    case 'range': return 'slider';
                    case 'number': return 'spinbutton';
                    case 'search': return el.hasAttribute('list') ? 'combobox' : 'searchbox';
                    default: return el.hasAttribute('list') ? 'combobox' : 'textbox';
                }
            case 'textarea': return 'textbox';
            case 'select': return el.multiple || el.size > 1 ? 'listbox' : 'combobox';
            case 'option': return 'option';
            default: return el.isContentEditable && !el.parentElement?.isContentEditable ? 'textbox' : null;
        }
    };
    const FOCUSABLE = 'a[href], button, input, select, textarea, [tabindex]';
    const roleOf = el => {
        const explicit = el.getAttribute('role');
        if (explicit) {
            for (const token of explicit.trim().toLowerCase().split(/\s+/)) {
                if (token === 'presentation' || token === 'none') {
                    return el.matches(FOCUSABLE) ? implicitRole(el) : null;
                }
                if (token) return token;
            }
        }
        return implicitRole(el);
    };
    const shown = el => el.checkVisibility({ visibilityProperty: true });
    const contents = el => getComputedStyle(el).display === 'contents';
    const childrenOf = el => {
        const assigned = el.localName === 'slot' ? el.assignedNodes({ flatten: true }) : [];
        return assigned.length ? assigned : (el.shadowRoot || el).childNodes;
    };
    const generated = (el, pseudo) => {
        const content = getComputedStyle(el, pseudo).content;
        if (!content || content === 'none' || content === 'normal') return '';
        const strings = content.match(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/g);
        return strings ? strings.map(part => part.slice(1, -1).replace(/\\(.)/g, '$1')).join('') : '';
    };
    const ownContent = (el, visited) => {
        let out = generated(el, '::before');
        for (const child of childrenOf(el)) out += alternative(child, visited);
        return out + generated(el, '::after');
    };
    let treeName = false;
    const alternative = (node, visited) => {
        if (node.nodeType === Node.TEXT_NODE) return node.data;
        if (node.nodeType !== Node.ELEMENT_NODE || visited.has(node)) return '';
        visited.add(node);
        const el = node;
        const tag = el.localName;
        if (tag === 'script' || tag === 'style' || tag === 'template') return '';
        if (el.getAttribute('aria-hidden') === 'true' || (tag !== 'option' && !shown(el) && !contents(el))) return '';
        if (treeName && (el.getAttribute('role') === 'group' || el.getAttribute('role') === 'treeitem')) return '';
        const label = squash(el.getAttribute('aria-label'));
        if (label) return ` ${label} `;
        switch (tag) {
            case 'img': case 'area': return ` ${el.getAttribute('alt') || el.getAttribute('title') || ''} `;
            case 'input': {
                const type = (el.getAttribute('type') || '').toLowerCase();
                if (type === 'button' || type === 'submit' || type === 'reset') return ` ${el.value} `;
                if (type === 'image') return ` ${el.getAttribute('alt') || ''} `;
                if (type === 'checkbox' || type === 'radio' || type === 'hidden' || type === 'file') return '';
                return ` ${el.value} `;
            }
            case 'textarea': return ` ${el.value} `;
            case 'select': return ` ${Array.from(el.selectedOptions, option => option.text).join(' ')} `;
            case 'br': return ' ';
            case 'svg': {
                const title = Array.from(el.children).find(child => child.localName === 'title');
                return title ? ` ${title.textContent} ` : '';
            }
        }
        const out = ownContent(el, visited);
        const display = tag === 'slot' ? 'contents' : getComputedStyle(el).display;
        return display.startsWith('inline') || display === 'contents' ? out : ` ${out} `;
    };
    const contentOf = (el, skip) => {
        return squash(ownContent(el, new Set([el, skip])));
    };
    const referenced = (el, attribute) => {
        const ids = (el.getAttribute(attribute) || '').split(/\s+/).filter(Boolean);
        if (!ids.length) return '';
        const root = el.getRootNode();
        return squash(ids.map(id => {
            const target = root.getElementById?.(id) || document.getElementById(id);
            if (!target) return '';
            return squash(target.getAttribute('aria-label'))
                || (target.hidden ? squash(target.textContent) : contentOf(target))
                || squash(target.textContent);
        }).join(' '));
    };
    const labelsOf = new Map();
    const collectLabels = root => {
        for (const label of root.querySelectorAll('label')) {
            const control = label.control;
            if (!control) continue;
            const labels = labelsOf.get(control);
            if (labels) labels.push(label);
            else labelsOf.set(control, [label]);
        }
    };
    const nameOf = (el, role) => {
        const labelledby = referenced(el, 'aria-labelledby');
        if (labelledby) return labelledby;
        const label = squash(el.getAttribute('aria-label'));
        if (label) return label;
        const tag = el.localName;
        const type = (el.getAttribute('type') || '').toLowerCase();
        if (tag === 'input' && (type === 'button' || type === 'submit' || type === 'reset')) {
            return squash(el.value) || (type === 'submit' ? 'Submit' : type === 'reset' ? 'Reset' : '');
        }
        if (tag === 'input' && type === 'image') return squash(el.getAttribute('alt')) || squash(el.value) || 'Submit';
        const labels = labelsOf.get(el);
        if (labels) {
            const text = squash(labels.map(owner => contentOf(owner, el)).join(' '));
            if (text) return text;
        }
        if ((tag === 'img' || tag === 'area') && squash(el.getAttribute('alt'))) return squash(el.getAttribute('alt'));
        if (FROM_CONTENT.has(role)) {
            treeName = role === 'treeitem';
            const text = contentOf(el);
            treeName = false;
            if (text) return text;
        }
        return squash(el.getAttribute('title'))
            || squash(el.getAttribute('placeholder') || el.getAttribute('aria-placeholder'));
    };
    const truthy = value => value != null && value !== 'false' && value !== '';
    const tristate = value => value === 'true' ? true : value === 'false' ? false : null;
    const checkedOf = (el, role) => {
        if (!CHECKABLE.has(role)) return null;
        if (el.localName === 'input' && (el.type === 'checkbox' || el.type === 'radio')) {
            return el.indeterminate ? null : el.checked;
        }
        const aria = el.getAttribute('aria-checked');
        if (aria === 'mixed') return null;
        return tristate(aria) ?? (role === 'radio' ? null : false);
    };
    const VALUED = new Set(['textbox', 'searchbox', 'combobox', 'spinbutton', 'slider']);
    const valueOf = el => {
        const tag = el.localName;
        if (tag === 'select') return Array.from(el.selectedOptions, option => option.text).join(', ');
        if (tag === 'textarea') return el.value;
        if (tag !== 'input') return '';
        return el.type === 'password' ? '\u2022'.repeat(el.value.length) : el.value;
    };
    let focused = document.activeElement;
    while (focused?.shadowRoot?.activeElement) focused = focused.shadowRoot.activeElement;
    const elements = [];
    const controls = [];
    let hosts = [];
    const HOSTS = new Set(['article', 'aside', 'blockquote', 'body', 'div', 'footer', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6',
        'header', 'main', 'nav', 'p', 'section', 'span']);
    const mayHostClosedRoot = el => el.localName.includes('-')
        ? el.matches(':defined')
        : HOSTS.has(el.localName)
            && !Array.prototype.some.call(el.childNodes, child => child.nodeType === Node.ELEMENT_NODE
                || (child.nodeType === Node.TEXT_NODE && child.data.trim()))
            && (el.offsetWidth > 0 || el.offsetHeight > 0);
    const MAX_LAYERS = 4095;
    let layers = 0;
    const visit = (root, hiddenAbove, inertAbove, layerAbove) => {
        for (let el = root.firstElementChild; el; el = el.nextElementSibling) {
            const hidden = hiddenAbove || el.getAttribute('aria-hidden') === 'true';
            const inert = inertAbove || el.inert;
            const layer = !hidden && !inert && isOpenLayer(el) ? Math.min(++layers, MAX_LAYERS) : layerAbove;
            const role = hidden || inert ? null : roleOf(el);
            if (role && CONTROL.has(role) && (el.localName === 'option' ? !el.closest('datalist') && shown(el.closest('select') || el) : shown(el))) {
                const tag = el.localName;
                const native = NATIVE.has(tag);
                const ariaInvalid = el.getAttribute('aria-invalid');
                const invalid = (ariaInvalid != null && ariaInvalid !== 'false') || (native && el.matches(':user-invalid'));
                const checked = checkedOf(el, role);
                let expanded = tristate(el.getAttribute('aria-expanded'));
                if (expanded === null && tag === 'select' && role === 'combobox') expanded = false;
                const flags = (el === focused ? 1 : 0)
                    | ((native && el.matches(':disabled')) || el.closest('[aria-disabled="true"]') ? 2 : 0)
                    | (((tag === 'input' || tag === 'textarea') && el.readOnly) || truthy(el.getAttribute('aria-readonly')) ? 4 : 0)
                    | (el.isContentEditable || (tag === 'input' && !NOT_EDITABLE.has(role)) || tag === 'textarea' ? 8 : 0)
                    | ((native && el.required) || truthy(el.getAttribute('aria-required')) ? 16 : 0)
                    | (invalid ? 32 : 0)
                    | (checked === true ? 64 : checked === false ? 128 : 0)
                    | (expanded === true ? 256 : expanded === false ? 512 : 0);
                const inSelect = tag === 'option' && !!el.closest('select');
                const control = [role, nameOf(el, role), flags | (inSelect ? 1024 : 0) | (layer << 16), null,
                    VALUED.has(role) || (tag === 'select' && role === 'listbox') ? valueOf(el) || null : null,
                    tag === 'select' ? Array.from(el.options, option => squash(option.label || option.text)) : null];
                if (invalid) {
                    control[3] = el.validationMessage || referenced(el, 'aria-errormessage') || referenced(el, 'aria-describedby') || null;
                }
                elements.push(el);
                controls.push(control);
            }
            if (el.shadowRoot) {
                collectLabels(el.shadowRoot);
                visit(el.shadowRoot, hidden, inert, layer);
            } else if (!hidden && !inert && mayHostClosedRoot(el)) {
                hosts.push(el);
            }
            if (el.firstElementChild) visit(el, hidden, inert, layer);
        }
    };
    const closedRoots = new Map();
    const MAX_REPORTED_HOSTS = 256;
    const scan = (...roots) => {
        for (const root of roots) {
            if (root !== document && root.host) closedRoots.set(root.host, root);
            collectLabels(root);
            visit(root, false, false, 0);
        }
        const report = { listed: JSON.stringify(controls), hosts: hosts.slice(0, MAX_REPORTED_HOSTS) };
        hosts = [];
        return report;
    };
    const report = scan(document);
    const SKIP = new Set(['script', 'style', 'template', 'noscript', 'head', 'meta', 'link', 'title', 'datalist']);
    const STRUCTURE = {
        article: 'article', aside: 'complementary', blockquote: 'blockquote', br: 'LineBreak', canvas: 'Canvas',
        code: 'code', dd: 'definition', del: 'deletion', details: 'group', dialog: 'dialog', dt: 'term',
        em: 'emphasis', fieldset: 'group', figure: 'figure', form: 'form', h1: 'heading', h2: 'heading',
        h3: 'heading', h4: 'heading', h5: 'heading', h6: 'heading', hr: 'separator', iframe: 'Iframe',
        img: 'image', ins: 'insertion', label: 'LabelText', li: 'listitem', main: 'main', mark: 'mark',
        menu: 'list', meter: 'meter', nav: 'navigation', ol: 'list', output: 'status', p: 'paragraph',
        progress: 'progressbar', search: 'search', strong: 'strong', sub: 'subscript', sup: 'superscript',
        table: 'table', td: 'cell', time: 'time', tr: 'row', ul: 'list', video: 'Video', audio: 'Audio',
    };
    const NAMED_BY_CONTENT = new Set(['heading', 'cell', 'columnheader', 'rowheader', 'term', 'tooltip']);
    const structureOf = el => {
        const explicit = (el.getAttribute('role') || '').trim().toLowerCase().split(/\s+/)[0];
        if (explicit) return explicit === 'none' || explicit === 'presentation' ? null : explicit;
        const tag = el.localName;
        switch (tag) {
            case 'header': case 'footer':
                return el.parentElement?.closest('article,aside,main,nav,section')
                    ? null : tag === 'header' ? 'banner' : 'contentinfo';
            case 'section':
                return el.hasAttribute('aria-label') || el.hasAttribute('aria-labelledby') ? 'region' : null;
            case 'th': return el.getAttribute('scope') === 'row' ? 'rowheader' : 'columnheader';
            case 'img': return el.getAttribute('alt') === '' ? null : 'image';
            case 'svg':
                return el.hasAttribute('aria-label') || Array.from(el.children).some(child => child.localName === 'title')
                    ? 'image' : null;
            default: return STRUCTURE[tag] || null;
        }
    };
    const structureName = (el, role) => {
        const labelledby = referenced(el, 'aria-labelledby');
        if (labelledby) return labelledby;
        const label = squash(el.getAttribute('aria-label'));
        if (label) return label;
        if (role === 'image') {
            if (el.localName === 'svg') {
                const title = Array.from(el.children).find(child => child.localName === 'title');
                return squash(title?.textContent);
            }
            return squash(el.getAttribute('alt')) || squash(el.getAttribute('title'));
        }
        if (NAMED_BY_CONTENT.has(role)) return el.querySelector('table') ? '' : contentOf(el);
        if (role === 'table' || role === 'figure' || role === 'group') {
            const caption = Array.from(el.children)
                .find(child => child.localName === { table: 'caption', figure: 'figcaption' }[el.localName]
                    || (el.localName === 'fieldset' && child.localName === 'legend'));
            if (caption) return contentOf(caption);
        }
        return '';
    };
    const quote = text => JSON.stringify(text);
    const FLAG_WORDS = [[2, 'disabled'], [16, 'required'], [1, 'focused'], [64, 'checked'],
        [256, 'expanded'], [512, 'collapsed'], [32, 'invalid']];
    const snapshot = (refs, all, base) => {
        const position = new Map(elements.map((el, index) => [el, index]));
        const labels = new Map(refs);
        const lines = [];
        const indent = depth => '  '.repeat(depth);
        const line = (depth, label, role, name, extra) => {
            lines.push(`${indent(depth)}${label ? `${label} ` : ''}${role}${name ? ` ${quote(name)}` : ''}${extra}`);
        };
        const text = (node, depth) => {
            const raw = node.data;
            const body = squash(raw);
            if (!body) return;
            const before = /^\s/.test(raw) && node.previousSibling ? ' ' : '';
            const after = /\s$/.test(raw) && node.nextSibling ? ' ' : '';
            line(depth, '', 'StaticText', before + body + after, '');
        };
        const children = node => {
            if (node.nodeType === Node.ELEMENT_NODE) {
                const shadow = node.shadowRoot || closedRoots.get(node);
                if (shadow) return shadow.childNodes;
                if (node.localName === 'slot') {
                    const assigned = node.assignedNodes({ flatten: true });
                    if (assigned.length) return assigned;
                }
            }
            return node.childNodes;
        };
        const walk = (parent, depth, visible) => {
            for (const node of children(parent)) {
                if (node.nodeType === Node.TEXT_NODE) {
                    if (visible) text(node, depth);
                    continue;
                }
                if (node.nodeType !== Node.ELEMENT_NODE) continue;
                const el = node;
                const tag = el.localName;
                if (SKIP.has(tag) || el.getAttribute('aria-hidden') === 'true') continue;
                const shownHere = el.checkVisibility({ visibilityProperty: true });
                if (!shownHere && !el.checkVisibility() && !contents(el)) continue;
                const index = position.get(el);
                const control = index === undefined ? null : controls[index];
                let role;
                let name = '';
                let extra = '';
                if (control) {
                    role = control[0];
                    name = control[1];
                    if (VALUED.has(role)) {
                        const value = valueOf(el);
                        if (value) extra += ` value=${quote(value)}`;
                    }
                    for (const [flag, word] of FLAG_WORDS) {
                        if (control[2] & flag) extra += ` ${word}`;
                    }
                } else {
                    role = structureOf(el);
                    if (role) name = structureName(el, role);
                }
                const emitted = shownHere && (role ? role !== 'LineBreak' || all : all);
                if (emitted) line(depth, control ? labels.get(index) : '', role || 'generic', name, extra);
                const inner = emitted ? depth + 1 : depth;
                if (tag === 'select') {
                    const popup = el.multiple || el.size > 1 ? inner : inner + 1;
                    if (popup !== inner) line(inner, '', 'MenuListPopup', '', '');
                    for (const option of el.options) {
                        const at = position.get(option);
                        const flags = (option.selected ? ' selected' : '') + (option.disabled ? ' disabled' : '');
                        line(popup, at === undefined ? '' : labels.get(at), 'option', squash(option.label || option.text), flags);
                    }
                    continue;
                }
                if (tag === 'input' || tag === 'textarea' || tag === 'iframe') continue;
                walk(el, inner, shownHere);
            }
        };
        const title = squash(document.title);
        line(base, '', 'RootWebArea', title, document.hasFocus() ? ' focused' : '');
        walk(document.body || document.documentElement, base + 1, true);
        return lines.join('\n');
    };
    const LABELLED = new Set(['button', 'link', 'textbox', 'searchbox', 'combobox', 'listbox', 'checkbox', 'radio',
        'switch', 'slider', 'spinbutton']);
    const ROW_ROLES = new Set(['row', 'listitem', 'article']);
    const MAX_ROW_LINES = 40;
    const MAX_ROW_TEXT = 1000;
    const LABEL_LINES = 6;
    const UNREAD = new Set(['script', 'style', 'template', 'noscript', 'select', 'textarea']);
    const linesOf = root => {
        const lines = [];
        let pending = '';
        const flush = () => {
            const line = squash(pending);
            if (/[\p{L}\p{N}]/u.test(line)) lines.push(line);
            pending = '';
        };
        const read = el => {
            for (const child of childrenOf(el)) {
                if (lines.length > MAX_ROW_LINES) return;
                if (child.nodeType === Node.TEXT_NODE) pending += child.data;
                if (child.nodeType !== Node.ELEMENT_NODE) continue;
                flush();
                if (UNREAD.has(child.localName) || !(shown(child) || contents(child))) continue;
                read(child);
                flush();
            }
        };
        read(root);
        flush();
        return lines;
    };
    const inProse = (row, name) => (row.innerText || '').split(/[\n\t]+/).map(squash)
        .some(line => line !== name && line.includes(name));
    const textFollows = el => el.nextSibling?.nodeType === Node.TEXT_NODE && /[\p{L}\p{N}]/u.test(el.nextSibling.data);
    const composedParent = el => el.parentElement || el.getRootNode().host || null;
    const looksLikeSiblings = el => {
        const kindOf = node => node.classList[0] || (node.localName.includes('-') ? node.localName : '');
        const kind = kindOf(el);
        return !!kind && !!el.parentElement && Array.prototype.some.call(el.parentElement.children,
            peer => peer !== el && peer.localName === el.localName && kindOf(peer) === kind);
    };
    const peerKey = index => JSON.stringify(controls[index].slice(0, 2));
    let peersHeld = null;
    const heldBy = (index, el) => {
        if (!peersHeld) {
            peersHeld = new Map();
            controls.forEach((_, at) => {
                const key = peerKey(at);
                if (!peersHeld.has(key)) peersHeld.set(key, []);
                peersHeld.get(key).push(at);
            });
        }
        const key = peerKey(index);
        if (Array.isArray(peersHeld.get(key))) {
            const counts = new Map();
            for (const at of peersHeld.get(key)) {
                for (let up = elements[at]; up; up = composedParent(up)) counts.set(up, (counts.get(up) || 0) + 1);
            }
            peersHeld.set(key, counts);
        }
        return peersHeld.get(key).get(el) || 0;
    };
    const rowLines = index => {
        const control = elements[index];
        const own = new Set([...linesOf(control), controls[index][1]]);
        let bare = null;
        let nearest = null;
        for (let el = composedParent(control); el && el !== document.body; el = composedParent(el)) {
            const row = ROW_ROLES.has(structureOf(el));
            if (!row && !looksLikeSiblings(el)) continue;
            const lines = linesOf(el);
            if (lines.length > MAX_ROW_LINES || lines.reduce((sum, line) => sum + line.length, 0) > MAX_ROW_TEXT) break;
            const others = lines.filter(line => !own.has(line));
            if (!others.length) {
                if (row && lines.length) bare ||= { el, lines, others };
                continue;
            }
            const held = heldBy(index, el);
            if (nearest && held !== nearest.held) break;
            nearest = { el, lines, others, held };
            if (row) break;
        }
        return nearest || bare;
    };
    const rowTexts = indexes => {
        const seen = new Map();
        return indexes.map((index, at) => {
            const found = rowLines(index);
            if (!found) return { row: indexes.length + at, lines: [], has_more: false };
            if (!seen.has(found.el)) seen.set(found.el, seen.size);
            return { row: seen.get(found.el), lines: found.lines, has_more: found.others.length > 0 };
        });
    };
    const counting = values => values.every((value, at) => /^\W*\d+\W*$/.test(value)
        && (!at || parseInt(value.replace(/\D/g, ''), 10) - parseInt(values[at - 1].replace(/\D/g, ''), 10) === 1));
    const rowLabels = indexes => {
        const groups = new Map();
        for (const index of indexes) {
            const [role, name, flags] = controls[index];
            if (!LABELLED.has(role) || flags & 1024 || (name && heldBy(index, document.documentElement) < 2)) continue;
            const row = rowLines(index);
            if (!row || (name && role === 'link' && textFollows(elements[index]) && inProse(row.el, name))) continue;
            const others = row.others.filter(line => line.length > 2);
            if (!others.length) continue;
            if (!groups.has(peerKey(index))) groups.set(peerKey(index), []);
            groups.get(peerKey(index)).push([index, others]);
        }
        const labels = new Map();
        for (const group of groups.values()) {
            const rows = Array.from(new Map(group.map(([, others]) => [others.join('\n'), others])).values());
            const tells = at => {
                const column = rows.map(others => others[at]);
                return column.every(Boolean) && new Set(column).size === column.length
                    && !(column.length > 1 && counting(column));
            };
            const at = Math.max(Array.from({ length: LABEL_LINES }, (_, line) => line).findIndex(tells), 0);
            for (const [index, others] of group) labels.set(index, others[at] ?? others[0]);
        }
        return indexes.map(index => labels.get(index) ?? null);
    };
    return Object.assign(Object.create({ elements, controls, scan, snapshot, rowTexts, rowLabels }), report);
})()
