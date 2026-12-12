(() => {
    const CHANNEL = '__EOKA_CHANNEL__';
    const MAX_CONSOLE = 200;
    const MAX_ERRORS = 100;
    const apply = Reflect.apply;
    const now = Date.now;
    const push = Array.prototype.push;
    const splice = Array.prototype.splice;
    const map = Array.prototype.map;
    const join = Array.prototype.join;
    const stringify = JSON.stringify;
    const addListener = EventTarget.prototype.addEventListener;
    const dispatch = EventTarget.prototype.dispatchEvent;
    const CustomEventCtor = CustomEvent;
    const ErrorCtor = Error;
    const console_ = console;
    const consoleEntries = [];
    const errorEntries = [];
    const bounded = (list, entry, max) => {
        apply(push, list, [entry]);
        if (list.length > max) apply(splice, list, [0, list.length - max]);
    };
    const format = (value) => {
        if (value === undefined) return 'undefined';
        if (value === null) return 'null';
        try {
            if (value instanceof ErrorCtor) return String(value.stack || value.message || value);
            if (typeof value === 'object') return stringify(value);
            return String(value);
        } catch (_) {
            try { return String(value); } catch (_) { return '[unserializable]'; }
        }
    };
    const LEVELS = ['log', 'warn', 'error', 'info', 'debug'];
    for (const level of LEVELS) {
        const original = console_[level];
        if (typeof original !== 'function') continue;
        console_[level] = new Proxy(original, {
            apply(target, receiver, args) {
                bounded(consoleEntries, { level, args, ts: apply(now, Date, []) }, MAX_CONSOLE);
                return apply(target, receiver, args);
            },
        });
    }
    apply(addListener, window, ['error', (event) => {
        bounded(errorEntries, {
            message: event.message || '',
            source: event.filename || '',
            line: event.lineno || 0,
            col: event.colno || 0,
            error: event.error,
            ts: apply(now, Date, []),
        }, MAX_ERRORS);
    }, true]);
    apply(addListener, window, ['unhandledrejection', (event) => {
        bounded(errorEntries, { message: null, error: event.reason, source: '', line: 0, col: 0, ts: apply(now, Date, []) }, MAX_ERRORS);
    }]);
    apply(addListener, document, [CHANNEL, (event) => {
        const request = event.detail;
        let answer;
        let clearing = request === 'console-clear' ? '*' : null;
        for (const level of LEVELS) if (request === 'console-clear-' + level) clearing = level;
        if (request === 'console' || clearing) {
            answer = apply(map, consoleEntries, [(entry) => ({
                level: entry.level,
                text: apply(join, apply(map, entry.args, [format]), [' ']),
                ts: entry.ts,
            })]);
            for (let i = consoleEntries.length - 1; clearing && i >= 0; i--) {
                if (clearing === '*' || consoleEntries[i].level === clearing) apply(splice, consoleEntries, [i, 1]);
            }
        } else if (request === 'errors' || request === 'errors-clear') {
            answer = apply(map, errorEntries, [(entry) => {
                const error = entry.error;
                const isError = error instanceof ErrorCtor;
                return {
                    message: entry.message !== null ? entry.message
                        : isError ? String(error.message) : format(error),
                    source: entry.source,
                    line: entry.line,
                    col: entry.col,
                    stack: isError && error.stack ? String(error.stack) : '',
                    ts: entry.ts,
                };
            }]);
            if (request === 'errors-clear') apply(splice, errorEntries, [0, errorEntries.length]);
        } else {
            return;
        }
        apply(dispatch, document, [new CustomEventCtor(CHANNEL + '-answer', { detail: stringify(answer) })]);
    }]);
})();
