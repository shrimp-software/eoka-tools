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
                    case 'hidden': case 'color': case 'date': case 'datetime-local': case 'month': case 'time': case 'week':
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
            default: return null;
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
    const generated = (el, pseudo) => {
        const content = getComputedStyle(el, pseudo).content;
        if (!content || content === 'none' || content === 'normal') return '';
        const strings = content.match(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/g);
        return strings ? strings.map(part => part.slice(1, -1).replace(/\\(.)/g, '$1')).join('') : '';
    };
    const ownContent = (el, visited) => {
        let out = generated(el, '::before');
        for (const child of (el.shadowRoot || el).childNodes) out += alternative(child, visited);
        return out + generated(el, '::after');
    };
    const alternative = (node, visited) => {
        if (node.nodeType === Node.TEXT_NODE) return node.data;
        if (node.nodeType !== Node.ELEMENT_NODE || visited.has(node)) return '';
        visited.add(node);
        const el = node;
        const tag = el.localName;
        if (tag === 'script' || tag === 'style' || tag === 'template') return '';
        if (el.getAttribute('aria-hidden') === 'true' || (tag !== 'option' && !shown(el))) return '';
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
            const text = contentOf(el);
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
    const visit = (root, hiddenAbove, inertAbove) => {
        for (let el = root.firstElementChild; el; el = el.nextElementSibling) {
            const hidden = hiddenAbove || el.getAttribute('aria-hidden') === 'true';
            const inert = inertAbove || el.inert;
            const role = hidden || inert ? null : roleOf(el);
            if (role && CONTROL.has(role) && (el.localName === 'option' ? !el.closest('datalist') : shown(el))) {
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
                const control = [role, nameOf(el, role), flags];
                if (invalid) {
                    const message = el.validationMessage || referenced(el, 'aria-errormessage') || referenced(el, 'aria-describedby');
                    if (message) control.push(message);
                }
                elements.push(el);
                controls.push(control);
            }
            if (el.shadowRoot) {
                collectLabels(el.shadowRoot);
                visit(el.shadowRoot, hidden, inert);
            } else if (!hidden && !inert && mayHostClosedRoot(el)) {
                hosts.push(el);
            }
            if (el.firstElementChild) visit(el, hidden, inert);
        }
    };
    const scan = root => {
        collectLabels(root);
        visit(root, false, false);
    };
    scan(document);
    return {
        elements,
        controls,
        scan,
        takeHosts() {
            const taken = hosts;
            hosts = [];
            return taken;
        },
    };
})()
