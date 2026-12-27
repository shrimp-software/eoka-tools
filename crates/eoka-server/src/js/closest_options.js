function ({ wanted, byValue, byLabel, longerThan, limit }, select) {
    if (select.localName !== 'select') return null;
    const enabled = Array.from(select.options)
        .filter(option => !option.disabled && !option.closest('optgroup[disabled]'))
        .map(option => ({ value: option.value, label: option.text.trim() }));
    if (enabled.length <= longerThan) return null;
    const matches = entry => {
        const values = byValue ? enabled.filter(option => option.value === entry) : [];
        return values.length || !byLabel ? values.length : enabled.filter(option => option.label === entry).length;
    };
    const missed = wanted.find(entry => matches(entry) !== 1);
    if (missed === undefined) return null;
    const fold = text => text.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase()
        .replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
    const pairs = text => {
        const characters = Array.from(` ${text} `);
        return new Set(characters.slice(1).map((character, index) => characters[index] + character));
    };
    const entry = fold(missed);
    const entryPairs = pairs(entry);
    const closeness = text => {
        const candidate = fold(text);
        if (!candidate || !entry) return 0;
        if (candidate === entry) return 4;
        if (candidate.startsWith(entry)) return 3;
        if (` ${candidate}`.includes(` ${entry}`)) return 2;
        const candidatePairs = pairs(candidate);
        let shared = 0;
        for (const pair of candidatePairs) if (entryPairs.has(pair)) shared++;
        const alike = 2 * shared / (candidatePairs.size + entryPairs.size);
        return candidate.includes(entry) || (candidate.length > 2 && ` ${entry} `.includes(` ${candidate} `))
            ? 1 + alike : alike;
    };
    const ranked = enabled
        .map(option => ({ ...option, score: Math.max(closeness(option.label), closeness(option.value)) }))
        .sort((one, other) => other.score - one.score);
    const similar = ranked.filter(option => option.score > 0.2);
    const picked = (similar.length ? similar : enabled).slice(0, limit);
    const labels = new Map();
    for (const { label } of enabled) labels.set(label, (labels.get(label) || 0) + 1);
    return {
        missed,
        total: enabled.length,
        similar: similar.length > 0,
        options: picked.map(({ label, value }) => ({
            label: label.slice(0, 200),
            value: !byLabel || labels.get(label) > 1 ? value.slice(0, 200) : null,
        })),
    };
}
