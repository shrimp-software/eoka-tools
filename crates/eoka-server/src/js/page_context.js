(() => {
    let truncated = false;
    let visited = 0;
    const deadline = performance.now() + 250;
    const excluded = 'script,style,noscript,template,input,textarea,select,option,[contenteditable]:not([contenteditable="false"])';
    function clip(value, max) {
        const bounded = String(value).slice(0, max).replace(/[\uD800-\uDBFF]$/, '');
        if (String(value).length > max) truncated = true;
        return bounded.replace(/[\u0000-\u001f\u007f-\u009f]/g, ' ').replace(/\s+/g, ' ').trim();
    }
    function parentOf(node) {
        return node.parentElement || node.parentNode?.host || null;
    }
    function* nodes(root, show, depth = 0) {
        const walker = document.createTreeWalker(root, show | NodeFilter.SHOW_ELEMENT);
        while (walker.nextNode()) {
            const node = walker.currentNode;
            if (node.nodeType === Node.TEXT_NODE || show & NodeFilter.SHOW_ELEMENT) yield node;
            if (node.shadowRoot && depth < 16) yield* nodes(node.shadowRoot, show, depth + 1);
        }
    }
    function visible(el) {
        for (let node = el; node; node = parentOf(node)) {
            if (node.matches(excluded) || node.hidden || node.getAttribute('aria-hidden') === 'true') return false;
            const style = getComputedStyle(node);
            if (style.display === 'none' || style.visibility === 'hidden' || Number(style.opacity) === 0) return false;
        }
        return el.getClientRects().length > 0;
    }
    function text(root, limit) {
        let result = '';
        for (const node of nodes(root, NodeFilter.SHOW_TEXT)) {
            if (++visited > 10000 || performance.now() > deadline) { truncated = true; break; }
            const parent = parentOf(node);
            if (!parent || !visible(parent)) continue;
            result += ' ' + clip(node.textContent, limit - result.length + 1);
            if (result.length > limit) break;
        }
        if (visited > 10000 || performance.now() > deadline) truncated = true;
        return clip(result, limit);
    }
    function collect(selector) {
        const values = [];
        for (const node of nodes(document.body || document.documentElement, NodeFilter.SHOW_ELEMENT)) {
            if (++visited > 10000 || performance.now() > deadline) { truncated = true; break; }
            if (!node.matches(selector) || !visible(node)) continue;
            const value = text(node, 256);
            if (!value || values.includes(value)) continue;
            if (values.length === 5) { truncated = true; break; }
            values.push(value);
        }
        return values;
    }
    const headings = collect('h1,h2,h3,h4,h5,h6,[role="heading"]');
    const messages = collect('[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]');
    const candidate = document.querySelector('main,[role="main"]');
    const main = candidate && visible(candidate) ? candidate : null;
    return {
        tab_id: '',
        url: clip(location.href, 4096),
        title: clip(document.title, 512),
        ready_state: document.readyState,
        http_status: performance.getEntriesByType('navigation')[0]?.responseStatus,
        headings,
        messages,
        text_excerpt: text(main || document.body || document.documentElement, 2000),
        truncated
    };
})()
