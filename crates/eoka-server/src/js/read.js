function (options, ...nodes) {
    const frameOwners = new Map();
    const closedRoots = new Map();
    for (let i = 0; i < options.frames.length; i++) frameOwners.set(nodes[i], options.frames[i]);
    for (let i = options.frames.length; i + 1 < nodes.length; i += 2) closedRoots.set(nodes[i], nodes[i + 1]);
    const deadline = performance.now() + options.budget_ms;
    const skipped = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'META', 'LINK', 'SVG', 'CANVAS', 'INPUT', 'SELECT', 'TEXTAREA', 'BUTTON', 'OPTION', 'DATALIST', 'OBJECT', 'EMBED', 'AUDIO', 'VIDEO', 'MAP', 'DIALOG']);
    const blocks = new Set(['ADDRESS', 'ARTICLE', 'ASIDE', 'BLOCKQUOTE', 'BODY', 'CENTER', 'DD', 'DETAILS', 'DIV', 'DL', 'DT', 'FIELDSET', 'FIGCAPTION', 'FIGURE', 'FOOTER', 'FORM', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'HEADER', 'HGROUP', 'HR', 'LI', 'MAIN', 'NAV', 'OL', 'P', 'PRE', 'SECTION', 'SUMMARY', 'TABLE', 'TBODY', 'TD', 'TFOOT', 'TH', 'THEAD', 'TR', 'UL', 'CAPTION', 'LEGEND', 'MENU', 'IFRAME', 'FRAME', 'FRAMESET', 'BR']);
    const chrome = 'nav,aside,[role=navigation],[role=complementary],[role=banner],[role=contentinfo],[role=search],[role=dialog],[role=alertdialog],[aria-modal=true]';
    const unlikely = /-ad-|\bads?\b|banner|breadcrumb|combx|comment|community|consent|cookie|disqus|footer|gdpr|header|menu|newsletter|related|remark|replies|rss|share|shoutbox|sidebar|skip|social|sponsor|subscribe|promo|popup|modal|pagination|pager|toolbar/i;
    const discussion = '.comment,.comments,#comments,.comment-list,.commentlist,#disqus_thread,[id^=comment-]';
    const maybe = /and|article|body|column|content|main|post|story|entry|text/i;
    let truncated = false;
    let images = 0;
    function parentOf(node) {
        return node.assignedSlot || node.parentElement || node.parentNode?.host || null;
    }
    function hostCount() {
        let count = 0;
        for (const element of document.querySelectorAll('*')) if (element.tagName.includes('-') && !element.shadowRoot) count++;
        return count;
    }
    function rootOf(element) {
        return element.shadowRoot || closedRoots.get(element) || null;
    }
    let ignoreVisibility = false;
    function shown(element) {
        if (ignoreVisibility) return !element.hidden;
        if (element.hidden || element.getAttribute('aria-hidden') === 'true') return false;
        if (typeof element.checkVisibility === 'function') return element.checkVisibility({ visibilityProperty: true }) || getComputedStyle(element).display === 'contents';
        const style = getComputedStyle(element);
        return style.display !== 'none' && style.visibility !== 'hidden';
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
    function boilerplateTag(element) {
        if (element.matches(chrome)) return true;
        const tag = element.tagName;
        return (tag === 'HEADER' || tag === 'FOOTER') && !element.closest('article,main,[role=main]');
    }
    function boilerplate(element) {
        if (roots.includes(element) || (best && element.contains(best))) return false;
        if (boilerplateTag(element)) return true;
        const tag = element.tagName;
        if (tag === 'BODY' || tag === 'TABLE' || tag === 'A' || tag === 'MAIN' || tag === 'ARTICLE') return false;
        const label = `${typeof element.className === 'string' ? element.className : ''} ${element.id}`;
        if (unlikely.test(label) && !maybe.test(label) && textOf(element).length < rootLength * 0.3) return true;
        if (!article || !/^(DIV|SECTION|UL|OL|TABLE|FORM|ASIDE)$/.test(tag)) return false;
        const length = textOf(element).length;
        if (length >= rootLength * 0.25 || linkDensity(element, length) <= 0.6) return false;
        return ![...element.querySelectorAll('p')].some((paragraph) => /[.!?。]/.test(textOf(paragraph)) && textOf(paragraph).length > 80);
    }
    function textOf(element) {
        return (element.textContent || '').replace(/\s+/g, ' ').trim();
    }
    function linkDensity(element, length) {
        if (!length) return 0;
        let links = 0;
        for (const anchor of element.querySelectorAll('a')) links += textOf(anchor).length;
        return Math.min(1, links / length);
    }
    function classWeight(element) {
        const label = `${typeof element.className === 'string' ? element.className : ''} ${element.id}`;
        let weight = 0;
        if (/article|body|content|entry|main|page|post|story|text|blog/i.test(label)) weight += 25;
        if (/-ad-|hidden|banner|combx|comment|contact|foot|footer|footnote|gdpr|masthead|media|meta|outbrain|promo|related|scroll|share|shoutbox|sidebar|skyscraper|sponsor|shopping|tags|widget|social|nav|menu/i.test(label)) weight -= 25;
        return weight;
    }
    function pickRoot() {
        const body = document.body || document.documentElement;
        if (options.selector) {
            let root;
            try { root = document.querySelector(options.selector); } catch { return { invalid: true }; }
            return { root, roots: [root], article: false };
        }
        if (options.full) return { root: body, roots: [body], article: false };
        const scores = new Map();
        let total = 0;
        function credit(element, amount) {
            if (!element || element === document.documentElement) return;
            if (!scores.has(element)) {
                const tag = element.tagName;
                const base = tag === 'DIV' || tag === 'ARTICLE' || tag === 'MAIN' ? 5 : tag === 'PRE' || tag === 'TD' || tag === 'BLOCKQUOTE' ? 3 : /^(FORM|OL|UL|DL|LI)$/.test(tag) ? -3 : /^H[1-6]$/.test(tag) ? -5 : 0;
                scores.set(element, base + classWeight(element));
            }
            scores.set(element, scores.get(element) + amount);
        }
        for (const paragraph of body.querySelectorAll('p,pre,td,blockquote,li,div,section')) {
            if (performance.now() > deadline) break;
            if (paragraph.tagName === 'DIV' || paragraph.tagName === 'SECTION') {
                let own = 0;
                for (const child of paragraph.childNodes) if (child.nodeType === Node.TEXT_NODE) own += child.textContent.trim().length;
                if (own < 25) continue;
            }
            const text = textOf(paragraph);
            if (text.length < (paragraph.tagName === 'LI' ? 80 : 25) || paragraph.closest(chrome) || paragraph.closest(discussion) || !shown(paragraph)) continue;
            const score = 1 + (text.match(/[,，、]/g) || []).length + Math.min(Math.floor(text.length / 100), 3);
            total += score;
            credit(paragraph.parentElement, score);
            credit(paragraph.parentElement?.parentElement, score / 2);
            credit(paragraph.parentElement?.parentElement?.parentElement, score / 3);
        }
        let best = null;
        let top = 0;
        for (const [element, score] of scores) {
            const final = score * (1 - linkDensity(element, textOf(element).length));
            scores.set(element, final);
            if (final > top) { best = element; top = final; }
        }
        if (!best) return { root: body, roots: [body], article: false };
        const alternatives = [...scores].filter(([element, score]) => element !== best && score >= top * 0.75).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([element]) => element);
        if (alternatives.length >= 3) {
            for (let ancestor = best.parentElement; ancestor && ancestor !== body; ancestor = ancestor.parentElement) {
                if (alternatives.filter((element) => ancestor.contains(element)).length >= 3) { best = ancestor; break; }
            }
        }
        for (let parent = best.parentElement, last = scores.get(best) || 0; parent && parent !== body; parent = parent.parentElement) {
            const score = scores.get(parent);
            if (score === undefined) continue;
            if (score < top / 3) break;
            if (score > last) best = parent;
            last = score;
        }
        while (best.parentElement && best.parentElement !== body && best.parentElement.children.length === 1) best = best.parentElement;
        let held = 0;
        for (const paragraph of best.querySelectorAll('p,pre,td,blockquote')) held += textOf(paragraph).length;
        let all = 0;
        for (const paragraph of body.querySelectorAll('p,pre,td,blockquote')) if (!paragraph.closest(chrome) && !paragraph.closest(discussion)) all += textOf(paragraph).length;
        if (all && held / all >= 0.25) {
            const siblings = [];
            for (const sibling of best.parentElement ? best.parentElement.children : [best]) {
                if (sibling === best) { siblings.push(sibling); continue; }
                if (!shown(sibling) || boilerplateTag(sibling)) continue;
                const text = textOf(sibling);
                const density = linkDensity(sibling, text.length);
                const kin = sibling.tagName === best.tagName && typeof sibling.className === 'string' && sibling.className === best.className;
                if ((kin && text.length && density < 0.5) || (scores.get(sibling) || 0) >= Math.max(10, top * 0.2)
                    || (sibling.tagName === 'P' && ((text.length > 80 && density < 0.25) || (text.length > 0 && density === 0 && /\.( |$)/.test(text))))) siblings.push(sibling);
            }
            return { root: best, roots: siblings, article: true, best };
        }
        const main = [...document.querySelectorAll('main,[role=main]')].find(shown);
        return { root: main || body, roots: [main || body], article: false, best };
    }
    function href(anchor) {
        const raw = anchor.getAttribute('href');
        if (!raw || raw.startsWith('javascript:')) return '';
        let url;
        try { url = new URL(raw, document.baseURI); } catch { return ''; }
        if (url.protocol !== 'http:' && url.protocol !== 'https:' && url.protocol !== 'mailto:') return '';
        for (const key of [...url.searchParams.keys()]) if (/^(utm_|fbclid$|gclid$|mc_)/.test(key)) url.searchParams.delete(key);
        if (url.origin === location.origin && url.pathname === location.pathname && url.search === location.search) return '';
        if (options.absolute_links || url.origin !== location.origin) return url.href;
        return url.pathname + url.search + url.hash;
    }
    function escape(text) {
        return text.replace(/([\\`*_[\]])/g, '\\$1');
    }
    function fence(text, least) {
        const longest = Math.max(0, ...(text.match(/`+/g) || []).map((run) => run.length));
        return '`'.repeat(Math.max(least, longest + 1));
    }
    let pending = '';
    function flushLine() {
        const line = pending.replace(/[ \t]+/g, ' ').trim();
        pending = '';
        return line;
    }
    const lines = [];
    let blank = true;
    function emit(line, prefix) {
        if (!line) return;
        lines.push(prefix + line);
        blank = false;
    }
    function gap(prefix) {
        if (!blank) { lines.push(prefix.trimEnd()); blank = true; }
    }
    function inline(node, state) {
        if (performance.now() > deadline) { truncated = true; return ''; }
        if (node.nodeType === Node.TEXT_NODE) return node.textContent.replace(/\s+/g, ' ');
        if (node.nodeType !== Node.ELEMENT_NODE) return '';
        const element = node;
        const tag = element.tagName.toUpperCase();
        if (skipped.has(tag) || !shown(element)) return '';
        if (tag === 'BR') return '\n';
        if (tag === 'IMG') {
            const alt = (element.getAttribute('alt') || '').replace(/\s+/g, ' ').trim();
            if (options.images) {
                const source = element.currentSrc || element.src;
                if (source && !source.startsWith('data:')) { images++; return `![${escape(alt)}](${source})`; }
            }
            return state.link && alt ? alt : '';
        }
        let content = '';
        for (const child of children(element)) content += inline(child, tag === 'A' ? { ...state, link: true } : state);
        if (tag === 'A' && !state.link && options.links) {
            const text = content.replace(/\s+/g, ' ').trim();
            const target = href(element);
            if (!text) return '';
            if (!target) return content;
            if (target === text || target === `mailto:${text}`) return `<${target}>`;
            return `[${text}](${target})`;
        }
        if (tag === 'CODE' || tag === 'KBD' || tag === 'SAMP') {
            const text = content.replace(/\s+/g, ' ').trim();
            if (!text || state.pre) return content;
            const ticks = fence(text, 1);
            const pad = text.startsWith('`') || text.endsWith('`') ? ' ' : '';
            return ticks + pad + text + pad + ticks;
        }
        if (tag === 'SUP' && /^\[?\d+\]?$/.test(content.trim()) && element.querySelector('a[href^="#"]')) return '';
        return content;
    }
    function cells(row) {
        return [...row.children].filter((cell) => cell.tagName === 'TD' || cell.tagName === 'TH');
    }
    function dataTable(table) {
        if (table.querySelector('table')) return false;
        if (table.getAttribute('role') === 'presentation') return false;
        const rows = [...table.rows];
        if (rows.length < 2) return false;
        const widths = rows.map((row) => cells(row).length);
        const width = Math.max(...widths);
        if (width < 2) return false;
        return [...table.querySelectorAll('td,th')].every((cell) => !cell.querySelector('p,div p,ul,ol,h1,h2,h3,h4,h5,h6,blockquote,pre'));
    }
    function cellText(cell, state) {
        let content = '';
        for (const child of children(cell)) content += inline(child, state);
        return content.replace(/\s+/g, ' ').trim().replace(/\|/g, '\\|');
    }
    function table(element, prefix, state) {
        const grid = [];
        const rows = [...element.rows].filter(shown);
        rows.forEach((row, y) => {
            grid[y] = grid[y] || [];
            let x = 0;
            for (const cell of cells(row)) {
                while (grid[y][x] !== undefined) x++;
                const text = shown(cell) ? cellText(cell, state) : '';
                const span = Math.min(cell.colSpan || 1, 50);
                const down = Math.min(cell.rowSpan || 1, 50);
                for (let dy = 0; dy < down; dy++) {
                    grid[y + dy] = grid[y + dy] || [];
                    for (let dx = 0; dx < span; dx++) grid[y + dy][x + dx] = dy === 0 && dx === 0 ? text : (dy > 0 ? text : '');
                }
                x += span;
            }
        });
        const width = Math.max(...grid.map((row) => row.length));
        const used = Array.from({ length: width }, (_, i) => grid.some((row) => row[i]));
        const filled = grid.filter((row) => row.some((cell) => cell)).map((row) => Array.from({ length: width }, (_, i) => row[i] || '').filter((_, i) => used[i]));
        if (!filled.length) return;
        const caption = element.caption ? cellText(element.caption, state) : '';
        gap(prefix);
        if (caption) { emit(caption, prefix); gap(prefix); }
        const header = rows[0] && cells(rows[0]).every((cell) => cell.tagName === 'TH') || element.tHead;
        const head = header ? filled.shift() : filled[0].map(() => '');
        emit(`| ${head.join(' | ')} |`, prefix);
        emit(`|${head.map(() => ' --- ').join('|')}|`, prefix);
        for (const row of filled) emit(`| ${row.join(' | ')} |`, prefix);
        gap(prefix);
    }
    function block(node, prefix, state, root) {
        if (performance.now() > deadline) { truncated = true; return; }
        if (node.nodeType === Node.TEXT_NODE) { pending += node.textContent; return; }
        if (node.nodeType !== Node.ELEMENT_NODE) return;
        const element = node;
        const tag = element.tagName.toUpperCase();
        if (frameOwners.has(element)) {
            const line = flushLine();
            emit(line, prefix);
            gap(prefix);
            lines.push(`${prefix}\u0000frame:${frameOwners.get(element)}\u0000`);
            blank = false;
            gap(prefix);
            return;
        }
        if (skipped.has(tag) || !shown(element)) return;
        if (!options.full && boilerplate(element)) return;
        if (tag === 'SLOT') { for (const child of children(element)) block(child, prefix, state, root); return; }
        const isBlock = blocks.has(tag) || rootOf(element) || (tag.includes('-') && getComputedStyle(element).display !== 'inline') || element.getAttribute('role') === 'heading';
        if (!isBlock) { pending += inline(element, state); return; }
        emit(flushLine(), prefix);
        const heading = /^H[1-6]$/.test(tag) ? Number(tag[1]) : element.getAttribute('role') === 'heading' ? Number(element.getAttribute('aria-level')) || 2 : 0;
        if (heading) {
            gap(prefix);
            const text = inline(element, state).replace(/\s+/g, ' ').trim().replace(/^#+\s*/, '').replace(/\s*[¶#]$/, '');
            emit(text && `${'#'.repeat(Math.min(heading, 6))} ${text}`, prefix);
            gap(prefix);
            return;
        }
        if (tag === 'TABLE' && dataTable(element)) { table(element, prefix, state); return; }
        if (tag === 'PRE') {
            gap(prefix);
            const language = (element.querySelector('code')?.className || element.className || '').match(/(?:lang|language)-([\w+#-]+)/)?.[1] || '';
            const body = (element.innerText || element.textContent).replace(/\n$/, '');
            const ticks = fence(body, 3);
            emit(ticks + language, prefix);
            for (const line of body.split('\n')) lines.push(prefix + line);
            emit(ticks, prefix);
            gap(prefix);
            return;
        }
        if (tag === 'UL' || tag === 'OL' || tag === 'MENU') {
            gap(prefix);
            let index = tag === 'OL' ? Number(element.getAttribute('start')) || 1 : 0;
            for (const item of children(element)) {
                if (item.nodeType !== Node.ELEMENT_NODE || !shown(item)) continue;
                const marker = index ? `${index++}. ` : '- ';
                const start = lines.length;
                block(item, prefix + ' '.repeat(marker.length), { ...state, list: true }, root);
                emit(flushLine(), prefix + ' '.repeat(marker.length));
                const body = lines.splice(start).filter((line) => line.trim());
                if (!body.length) { if (index) index--; continue; }
                lines.push(prefix + marker + body[0].slice(prefix.length + marker.length));
                for (const rest of body.slice(1)) lines.push(rest);
                blank = false;
            }
            gap(prefix);
            return;
        }
        if (tag === 'BLOCKQUOTE') {
            gap(prefix);
            for (const child of children(element)) block(child, prefix + '> ', state, root);
            emit(flushLine(), prefix + '> ');
            gap(prefix);
            return;
        }
        if (tag === 'DT') {
            emit(flushLine(), prefix);
            const text = inline(element, state).replace(/\s+/g, ' ').trim();
            pending = text ? `${text}: ` : '';
            return;
        }
        if (tag === 'DD') {
            for (const child of children(element)) pending += inline(child, state);
            emit(flushLine(), prefix);
            return;
        }
        if (tag === 'BR') { emit(flushLine(), prefix); return; }
        if (tag === 'HR') { gap(prefix); return; }
        const paragraph = tag === 'P' || tag === 'SECTION' || tag === 'ARTICLE' || tag === 'FIGURE' || tag === 'DL' || tag === 'DETAILS';
        if (paragraph) gap(prefix);
        for (const child of children(element)) block(child, prefix, state, root);
        emit(flushLine(), prefix);
        if (paragraph || tag === 'TABLE') gap(prefix);
    }
    ignoreVisibility = !shown(document.body || document.documentElement);
    const { root, roots, article, best, invalid } = pickRoot();
    if (invalid) return { markdown: '', truncated: false, found: false, invalid_selector: true, url: location.href, title: document.title };
    if (!root) return { markdown: '', truncated: false, found: false, url: location.href, title: document.title };
    const rootLength = roots.reduce((sum, each) => sum + textOf(each).length, 0);
    for (const each of roots) { block(each, '', {}, each); emit(flushLine(), ''); gap(''); }
    emit(flushLine(), '');
    const deduped = [];
    for (const line of lines) {
        const previous = deduped[deduped.length - 1];
        if (line === '' && (previous === undefined || previous === '')) continue;
        deduped.push(line);
    }
    while (deduped.length && deduped[deduped.length - 1] === '') deduped.pop();
    let markdown = deduped.join('\n');
    const title = document.title.replace(/\s+/g, ' ').trim();
    if (options.title && title && !markdown.startsWith('# ')) markdown = `# ${title}\n\n${markdown}`;
    return { markdown, truncated, found: true, images, hosts: closedRoots.size ? 0 : hostCount(), url: location.href, title };
}
