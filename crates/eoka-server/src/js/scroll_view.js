function (direction) {
    const page = document.scrollingElement || document.documentElement;
    const down = direction === 'down' || direction === 'bottom';
    const whole = direction === 'top' || direction === 'bottom';
    const overflow = (element) => element ? getComputedStyle(element).overflowY : 'visible';
    function moves(element) {
        const before = element.scrollTop;
        const height = element === page ? innerHeight : element.clientHeight;
        const top = whole ? (down ? element.scrollHeight : 0) : before + (down ? 0.8 : -0.8) * height;
        element.scrollTo({ top, behavior: 'instant' });
        return element.scrollTop !== before;
    }
    function middle() {
        let hit = document.elementFromPoint(innerWidth / 2, innerHeight / 2);
        while (hit?.shadowRoot) {
            const deeper = hit.shadowRoot.elementFromPoint(innerWidth / 2, innerHeight / 2);
            if (!deeper || deeper === hit) break;
            hit = deeper;
        }
        return hit;
    }
    function box() {
        for (let node = middle(); node; node = node.assignedSlot || node.parentElement || node.getRootNode().host) {
            if (node === page || node.scrollHeight <= node.clientHeight || !/auto|scroll/.test(overflow(node))) continue;
            if (moves(node)) return node.localName + (node.id ? `#${node.id}` : node.classList.length ? `.${node.classList[0]}` : '');
        }
        return '';
    }
    const root = overflow(document.documentElement);
    const locked = /hidden|clip/.test(root === 'visible' ? overflow(document.body) : root);
    const barely = page.scrollHeight - innerHeight < innerHeight * 0.1;
    if (!locked && !barely && moves(page)) return 'page';
    return box() || (moves(page) ? 'page' : '');
}
