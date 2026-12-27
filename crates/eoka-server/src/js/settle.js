(() => {
    if (window !== window.top) return;
    const ACTIVE = new Set(['script', 'iframe', 'frame', 'object', 'embed', 'fencedframe', 'portal', 'animate', 'set', 'animateMotion', 'animateTransform']);
    const LINKS = new Set(['href', 'xlink:href', 'action', 'formaction']);
    const active = node => {
        if (node.nodeType !== Node.ELEMENT_NODE) return false;
        if (ACTIVE.has(node.localName)) return true;
        for (const name of node.getAttributeNames()) {
            if (name.startsWith('on')) return true;
            if (name === 'http-equiv' && /refresh/i.test(node.getAttribute(name))) return true;
            if (LINKS.has(name) && /s\s*c\s*r\s*i\s*p\s*t\s*:/i.test(node.getAttribute(name))) return true;
        }
        return false;
    };
    const animates = animation => animation.playState === 'running'
        && Number.isFinite(animation.effect?.getComputedTiming().endTime);
    let inert = true;
    let probes = 0;
    const inspect = records => {
        for (const { addedNodes } of records) {
            if (![...addedNodes].some(active)) continue;
            inert = false;
            return observer.disconnect();
        }
    };
    const observer = new MutationObserver(inspect);
    observer.observe(document, { childList: true, subtree: true });
    const timersUnused = () => {
        const id = setTimeout(() => {}, 0);
        clearTimeout(id);
        probes += 1;
        return id === probes;
    };
    globalThis.settled = () => {
        inspect(observer.takeRecords());
        return inert
            && !globalThis.injected
            && document.readyState === 'complete'
            && document.contentType === 'text/html'
            && window.opener === null
            && !navigator.userActivation.isActive
            && !navigator.serviceWorker?.controller
            && timersUnused()
            && !document.getAnimations().some(animates)
            && ![...document.querySelectorAll('*')].some(element => element.shadowRoot);
    };
})()
