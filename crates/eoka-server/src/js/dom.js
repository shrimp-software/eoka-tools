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
function children(node) {
    if (node.nodeType === Node.ELEMENT_NODE) {
        if (node.tagName === 'SLOT') {
            const assigned = node.assignedNodes({ flatten: true });
            return assigned.length ? assigned : node.childNodes;
        }
        const root = rootOf(node);
        if (root) return root.childNodes;
    }
    return node.childNodes;
}
const localBase = /^https?:/.test(document.baseURI) && new URL(document.baseURI).origin === location.origin;
function isLocalPath(raw) {
    return localBase && /^(?:\/[\w-]+(?:\.[\w-]+)*)+\/?$/.test(raw);
}
function cellsOf(row) {
    return [...row.children].filter((cell) => cell.tagName === 'TD' || cell.tagName === 'TH');
}
function rowsLeft(rows) {
    const left = [];
    for (let y = rows.length - 1; y >= 0; y--) left[y] = rows[y + 1]?.parentNode === rows[y].parentNode ? left[y + 1] + 1 : 1;
    return left;
}
function columnCount(row) {
    return cellsOf(row).reduce((sum, cell) => sum + cell.colSpan, 0);
}
function headOf(table, previous) {
    if (!previous?.tHead || table.tHead?.rows.length || previous.rows.length !== previous.tHead.rows.length) return null;
    const headRow = [...previous.rows].find(shown);
    const row = [...table.rows].find(shown);
    if (!headRow || !row || cellsOf(row).every((cell) => cell.tagName === 'TH')) return null;
    const extra = columnCount(headRow) - columnCount(row);
    if (extra !== 0 && extra !== 1) return null;
    let shared = table.parentElement;
    for (let climbed = 1; shared && climbed < 6 && !shared.contains(previous); climbed++) shared = shared.parentElement;
    if (!shared?.contains(previous)) return null;
    const left = (cell) => cell.getBoundingClientRect().left;
    const edges = [...previous.rows].flatMap(cellsOf).map(left);
    return cellsOf(row).map(left).every((x) => edges.some((edge) => Math.abs(edge - x) <= 2)) ? previous : null;
}
function splitHeads(tables) {
    const heads = new Map();
    tables.forEach((table, i) => {
        const head = headOf(table, tables[i - 1]);
        if (head) heads.set(table, head);
    });
    return heads;
}
