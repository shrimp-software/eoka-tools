(() => {
    const KINDS = '[role="dialog"],[role="alertdialog"],dialog,[role="menu"],[role="listbox"],[popover]';
    const above = el => el.parentElement || el.getRootNode().host || null;
    const ancestor = (el, test) => {
        for (let node = el; node && node !== document.body; node = above(node)) if (test(node)) return node;
        return null;
    };
    const onScreen = el => {
        const box = el.getBoundingClientRect();
        return !box.width || !box.height
            || (box.right > 0 && box.bottom > 0 && box.left < innerWidth && box.top < innerHeight);
    };
    const opened = el => ancestor(el, node => node.id
        && document.querySelector(`[aria-expanded="true"][aria-controls~="${CSS.escape(node.id)}"]`));
    const floats = el => ancestor(el, node => ['absolute', 'fixed'].includes(getComputedStyle(node).position))
        && (!ancestor(el, node => node.matches('nav,header,aside,[role="navigation"]')) || opened(el));
    const open = el => {
        if (!el.matches(KINDS) || !el.checkVisibility({ visibilityProperty: true }) || !onScreen(el)) return false;
        return el.matches('dialog,[role="dialog"],[role="alertdialog"],:popover-open') || !!floats(el);
    };
    return el => open(el)
        || (!!el.shadowRoot && Array.from(el.shadowRoot.querySelectorAll(KINDS)).some(inner => inner.querySelector('slot') && open(inner)));
})()
