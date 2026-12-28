use eoka_protocol::ScriptArgs;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, CallExpression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_parser::Parser;
use oxc_semantic::{NodeId, Semantic, SemanticBuilder};
use oxc_span::{GetSpan as _, SourceType};

const LONGEST_FUNCTION: usize = 1_000;
const MOST_BRACKETS: usize = 100;

const BUILT_INS: &[&str] = &[
    "AbortController",
    "AbortSignal",
    "Array",
    "Boolean",
    "DOMParser",
    "Date",
    "Error",
    "Headers",
    "JSON",
    "Map",
    "Math",
    "Number",
    "Object",
    "Promise",
    "RegExp",
    "Set",
    "String",
    "TextDecoder",
    "TextEncoder",
    "URL",
    "URLSearchParams",
    "atob",
    "btoa",
    "clearTimeout",
    "decodeURIComponent",
    "encodeURIComponent",
    "isNaN",
    "parseFloat",
    "parseInt",
    "setTimeout",
];

pub(super) fn only_fetches_and_computes(script: &ScriptArgs) -> bool {
    let plain = script.function && !script.raw && !script.no_await && !script.json;
    match (&script.code, &script.file) {
        (Some(code), None) if plain && is_short(code) => leaves_page_alone(code),
        _ => false,
    }
}

fn is_short(function: &str) -> bool {
    let brackets = function
        .bytes()
        .filter(|byte| b"([{".contains(byte))
        .count();
    function.len() <= LONGEST_FUNCTION && brackets <= MOST_BRACKETS
}

fn leaves_page_alone(function: &str) -> bool {
    let allocator = Allocator::default();
    let source = format!("({function}\n)");
    let parsed = Parser::new(&allocator, &source, SourceType::script()).parse();
    if parsed.panicked || !parsed.errors.is_empty() {
        return false;
    }
    let semantic = SemanticBuilder::new().build(&parsed.program).semantic;
    let reaches_out = semantic.nodes().iter().any(|node| {
        matches!(
            node.kind(),
            AstKind::ThisExpression(_)
                | AstKind::ImportExpression(_)
                | AstKind::WithStatement(_)
                | AstKind::DebuggerStatement(_)
        )
    });
    !reaches_out
        && semantic
            .scoping()
            .root_unresolved_references()
            .iter()
            .all(|(name, uses)| {
                uses.iter().all(|id| {
                    let node = semantic.scoping().get_reference(*id).node_id();
                    match name.as_str() {
                        "undefined" => true,
                        "fetch" => call_of(&semantic, node).is_some_and(only_gets),
                        name => BUILT_INS.contains(&name) && is_called(&semantic, node),
                    }
                })
            })
}

fn call_of<'a>(semantic: &Semantic<'a>, callee: NodeId) -> Option<&'a CallExpression<'a>> {
    let span = semantic.nodes().kind(callee).span();
    match semantic.nodes().parent_kind(callee) {
        AstKind::CallExpression(call) if call.callee.span() == span => Some(call),
        _ => None,
    }
}

fn is_called(semantic: &Semantic<'_>, name: NodeId) -> bool {
    let span = semantic.nodes().kind(name).span();
    match semantic.nodes().parent_kind(name) {
        AstKind::CallExpression(_) => call_of(semantic, name).is_some(),
        AstKind::NewExpression(made) => made.callee.span() == span,
        AstKind::StaticMemberExpression(member) if member.object.span() == span => {
            call_of(semantic, semantic.nodes().parent_id(name)).is_some()
        }
        _ => false,
    }
}

fn only_gets(call: &CallExpression<'_>) -> bool {
    match call.arguments.as_slice() {
        [url] => !url.is_spread(),
        [url, Argument::ObjectExpression(options)] => {
            !url.is_spread()
                && options.properties.iter().all(|option| {
                    matches!(option, ObjectPropertyKind::ObjectProperty(option)
                        if !option.computed
                            && !option.key.is_specific_static_name("method")
                            && !option.key.is_specific_static_name("body"))
                })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_that_only_fetches_and_computes_leaves_the_page_alone() {
        for function in [
            "async url => (await fetch(url)).status",
            "url => fetch(url, {headers: {accept: 'text/html'}, credentials: 'include'}).then(r => r.json())",
            "(x) => new Promise(r => setTimeout(() => r(x), 200))",
            "async function load(id) { const { data: [first, ...rest] } = await (await fetch(`/api/${id}`)).json(); return { first, count: rest.length }; }",
            "async url => { const page = new DOMParser().parseFromString(await (await fetch(url)).text(), 'text/html'); return [...page.querySelectorAll('a')].map(a => a.getAttribute('href')); }",
            "async (url, window) => { for (let k = 0; k < 3; k++) { try { return JSON.parse(await (await fetch(url)).text()); } catch (error) { if (k === 2) throw new Error(window + error.message); } } return undefined; }",
            "async urls => Object.fromEntries(await Promise.all(urls.map(async url => [url, (await fetch(url)).ok])))",
        ] {
            assert!(leaves_page_alone(function), "{function}");
        }
    }

    #[test]
    fn a_function_that_may_touch_the_page_or_its_session_does_not() {
        for function in [
            "async id => { document.getElementById(id).click(); await new Promise(r => setTimeout(r, 100)); return document.body.innerText; }",
            "async n => { await fetch('/' + n); total += n; }",
            "async n => { await fetch('/' + n); total = n; }",
            "async n => { await fetch('/' + n); $('#x').remove(); }",
            "async n => { await fetch('/' + n); app.save(n); }",
            "function (n) { return this.app.save(n); }",
            "n => localStorage.setItem('n', n)",
            "n => { with (n) { save(); } }",
            "n => import('/x.js')",
            "n => eval(n)",
            "n => window['doc' + 'ument'].title",
            "n => { Math.last = n; }",
            "n => { JSON = n; }",
            "n => { Object.assign(Math, { n }); }",
            "n => Object.keys(globalThis)",
            "async n => { delete Promise.last; }",
            "url => fetch(url, { method: 'POST' })",
            "url => fetch(url, { 'method': 'POST' })",
            "url => fetch(url, { ['method']: 'POST' })",
            "url => fetch(url, { method() {} })",
            "(url, options) => fetch(url, options)",
            "(url, options) => fetch(url, { ...options })",
            "all => fetch(...all)",
            "urls => urls.map(fetch)",
            "url => navigator.sendBeacon(url)",
            "url => new XMLHttpRequest()",
            "() => performance.now()",
            "() => arguments[0]",
            "not a function (",
            "",
        ] {
            assert!(!leaves_page_alone(function), "{function}");
        }
    }

    #[test]
    fn deep_nesting_is_read_within_half_a_worker_thread_stack() {
        for unit in [
            "(",
            "[",
            "{",
            "!",
            "-",
            "n=>",
            "a?",
            "f(",
            "`${",
            "new ",
            "{a:",
            "class{a=",
            "()=>{",
            "await ",
            "a=",
            "a**",
            "[...",
            "class extends ",
            "if(a)",
        ] {
            let brackets = unit.bytes().filter(|byte| b"([{".contains(byte)).count();
            let deepest = MOST_BRACKETS.checked_div(brackets).unwrap_or(usize::MAX);
            let units = deepest.min(LONGEST_FUNCTION / unit.len());
            let nested = unit.repeat(units);
            let function = nested.clone() + &"n=>".repeat((LONGEST_FUNCTION - nested.len()) / 3);
            assert!(is_short(&function), "{unit}");
            assert!(!is_short(&unit.repeat(LONGEST_FUNCTION + 1)), "{unit}");
            let read = std::thread::Builder::new()
                .stack_size(1024 * 1024)
                .spawn(move || leaves_page_alone(&function));
            assert!(!read.unwrap().join().unwrap(), "{unit}");
        }
    }

    #[test]
    fn only_an_inline_function_is_read() {
        let script = |change: fn(&mut ScriptArgs)| {
            let mut script = ScriptArgs {
                code: Some("n => n".to_owned()),
                function: true,
                ..ScriptArgs::default()
            };
            change(&mut script);
            only_fetches_and_computes(&script)
        };
        assert!(script(|_| {}));
        assert!(!script(|script| script.function = false));
        assert!(!script(|script| script.raw = true));
        assert!(!script(|script| script.no_await = true));
        assert!(!script(|script| script.json = true));
        assert!(!script(|script| script.file = Some("f.js".into())));
        assert!(!script(|script| {
            script.code = Some(format!("n => n{}", " ".repeat(LONGEST_FUNCTION)));
        }));
    }
}
