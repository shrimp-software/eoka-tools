const closedRoots = new Map();
let ignoreVisibility = false;
function shown(element) {
    if (element.hidden) return false;
    if (ignoreVisibility) return true;
    if (element.getAttribute('aria-hidden') === 'true') return false;
    return element.checkVisibility({ visibilityProperty: true }) || getComputedStyle(element).display === 'contents';
}
function hostCount() {
    let count = 0;
    for (const element of document.querySelectorAll('*')) if (element.tagName.includes('-') && !element.shadowRoot) count++;
    return count;
}
function rootOf(element) {
    return element.shadowRoot || closedRoots.get(element) || null;
}
function* children(node) {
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
