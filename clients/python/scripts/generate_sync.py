from __future__ import annotations

import ast
import importlib
import subprocess
import sys
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "src" / "eoka"
TARGET = SOURCE / "sync.py"
sys.path.insert(0, str(ROOT / "src"))

STDLIB = ("typing", "collections.abc", "types", "datetime")
WRAPPED = {"Browser": "_browser", "Page": "_page", "Recording": "_recording"}
MODULE_DOC = '''"""The blocking eoka API: the same classes and methods as ``eoka``, without ``await``.

``launch`` and ``connect`` start a private event loop on a background thread that every
call on that browser runs on, so this API works in scripts, notebooks and threads alike::

    from eoka import expect_url_contains, label, role
    from eoka.sync import launch

    with launch() as browser:
        page = browser.new_page("https://example.com/login")
        page.fill(label("Email"), "ada@example.com")
        page.click(role("button", name="Sign in"), expect=expect_url_contains("/dashboard"))

Locators, expectations, actions, records and errors are the ones ``eoka`` exports.
Interrupting a call (Ctrl-C) cancels it, and an action in flight is cancelled on the server.
"""'''


def names_in(node: ast.AST) -> set[str]:
    return {item.id for item in ast.walk(node) if isinstance(item, ast.Name)}


def call_arguments(args: ast.arguments) -> str:
    parts = [item.arg for item in args.posonlyargs + args.args][1:]
    if args.vararg is not None:
        parts.append(f"*{args.vararg.arg}")
    parts += [f"{item.arg}={item.arg}" for item in args.kwonlyargs]
    if args.kwarg is not None:
        parts.append(f"**{args.kwarg.arg}")
    return ", ".join(parts)


def wrap(expression: str, returns: ast.expr | None) -> str:
    text = ast.unparse(returns) if returns is not None else ""
    if text in WRAPPED:
        return f"{text}._wrap({expression}, self._runner)"
    if text.startswith("list[") and text[5:-1] in WRAPPED:
        return f"[{text[5:-1]}._wrap(item, self._runner) for item in {expression}]"
    return expression


def docstring(node: ast.FunctionDef | ast.AsyncFunctionDef | ast.ClassDef, indent: str) -> list[str]:
    text = ast.get_docstring(node, clean=True)
    if text is None:
        raise SystemExit(f"{getattr(node, 'name', node)} has no docstring")
    text = text.replace("await ", "").replace("``async with``", "``with``").replace("async with", "with")
    lines = text.split("\n")
    if len(lines) == 1:
        return [f'{indent}"""{lines[0]}"""']
    return [f'{indent}"""{lines[0]}', *[f"{indent}{line}" if line else "" for line in lines[1:]], f'{indent}"""']


def member(node: ast.FunctionDef | ast.AsyncFunctionDef, used: set[str]) -> list[str] | None:
    name = node.name
    if name.startswith("_") and name not in ("__aenter__", "__aexit__", "__repr__"):
        return None
    decorators = [ast.unparse(item) for item in node.decorator_list]
    if name == "ops":
        node.returns = ast.parse("ops.SyncOperations", mode="eval").body
    used |= names_in(node.args) | (names_in(node.returns) if node.returns is not None else set())
    if name == "__aenter__":
        return ["    def __enter__(self) -> Self:", *docstring(node, "        "), "        return self"]
    if name == "__aexit__":
        signature = ast.unparse(node.args)
        return [f"    def __exit__({signature}) -> None:", *docstring(node, "        "), "        self.close()"]
    if name == "__repr__":
        return ["    def __repr__(self) -> str:", *docstring(node, "        "), "        return repr(self._inner)"]
    returns = f" -> {ast.unparse(node.returns)}" if node.returns is not None else ""
    lines = [f"    @{item}" for item in decorators]
    lines.append(f"    def {name}({ast.unparse(node.args)}){returns}:")
    lines += docstring(node, "        ")
    if "property" in decorators:
        if name == "ops":
            lines.append("        return self._operations")
        else:
            lines.append(f"        return {wrap(f'self._inner.{name}', node.returns)}")
        return lines
    inner = f"self._inner.{name}({call_arguments(node.args)})"
    if isinstance(node, ast.AsyncFunctionDef):
        inner = f"self._runner.run({inner})"
    if returns == " -> None":
        lines.append(f"        {inner}")
    else:
        lines.append(f"        return {wrap(inner, node.returns)}")
    return lines


def render_class(name: str, module: str, used: set[str]) -> list[str]:
    tree = ast.parse((SOURCE / f"{module}.py").read_text())
    node = next(item for item in tree.body if isinstance(item, ast.ClassDef) and item.name == name)
    lines = [f"class {name}:", *docstring(node, "    "), ""]
    init = next(item for item in node.body if isinstance(item, ast.FunctionDef) and item.name == "__init__")
    lines += [
        f"    _inner: {module}.{name}",
        "    _runner: Runner",
    ]
    if name == "Page":
        lines.append("    _operations: ops.SyncOperations")
    if name == "Browser":
        lines.append("    _closed_with: tuple[BaseException, ...] | None")
    lines += [
        "",
        "    def __init__(self, *args: object, **kwargs: object) -> None:",
        *docstring(init, "        "),
        f"        raise TypeError({init.body[-1].exc.args[0].value!r})"
        if isinstance(init.body[-1], ast.Raise) and isinstance(init.body[-1].exc, ast.Call) and isinstance(init.body[-1].exc.args[0], ast.Constant)
        else "        raise TypeError",
        "",
        "    @classmethod",
        f"    def _wrap(cls, inner: {module}.{name}, runner: Runner) -> {name}:",
        "        wrapper = cls.__new__(cls)",
        "        wrapper._inner = inner",
        "        wrapper._runner = runner",
    ]
    if name == "Page":
        lines.append("        wrapper._operations = ops.SyncOperations(wrapper)")
    if name == "Browser":
        lines.append("        wrapper._closed_with = None")
    lines += ["        return wrapper", ""]
    if name == "Browser":
        lines += [
            "    def close(self) -> None:",
            *docstring(next(item for item in node.body if isinstance(item, ast.AsyncFunctionDef) and item.name == "close"), "        "),
            "        if self._closed_with is not None:",
            "            if self._closed_with:",
            "                raise self._closed_with[0]",
            "            return",
            "        try:",
            "            self._runner.run(self._inner.close())",
            "        except BaseException as error:",
            "            self._closed_with = (error,)",
            "            raise",
            "        else:",
            "            self._closed_with = ()",
            "        finally:",
            "            self._runner.stop()",
            "",
        ]
    for item in node.body:
        if isinstance(item, ast.FunctionDef | ast.AsyncFunctionDef):
            if name == "Browser" and item.name == "close":
                continue
            rendered = member(item, used)
            if rendered is not None:
                lines += rendered + [""]
    if name == "Page":
        used.add("ops")
    return lines


def starter(name: str, used: set[str]) -> list[str]:
    tree = ast.parse((SOURCE / "_browser.py").read_text())
    node = next(item for item in tree.body if isinstance(item, ast.FunctionDef) and item.name == name)
    used |= names_in(node.args)
    doc = docstring(node, "    ")
    doc = [line.replace("; ``await`` the result or use it with ``with``", "; use it with ``with`` or call ``close``") for line in doc]
    return [
        f"def {name}({ast.unparse(node.args)}) -> Browser:",
        *doc,
        "    runner = Runner()",
        "    try:",
        f"        return Browser._wrap(runner.run(_browser.{name}({call_arguments(ast.arguments(posonlyargs=[], args=[ast.arg('self')] + node.args.args, vararg=node.args.vararg, kwonlyargs=node.args.kwonlyargs, kw_defaults=node.args.kw_defaults, kwarg=node.args.kwarg, defaults=node.args.defaults))})._start()), runner)",
        "    except BaseException:",
        "        runner.stop()",
        "        raise",
        "",
    ]


def imports(used: set[str]) -> list[str]:
    lines: list[str] = []
    grouped: dict[str, list[str]] = {}
    skip = set(WRAPPED) | {"self", "Self", "None", "True", "False", "ops"}
    eoka = importlib.import_module("eoka")
    modules = [importlib.import_module(f"eoka.{module}") for module in ("_browser", "_page", "_recording")]
    builtins = set(dir(importlib.import_module("builtins")))
    for name in sorted(used - skip):
        if name in builtins:
            continue
        owner = next((module for module in modules if hasattr(module, name)), None)
        if owner is None:
            raise SystemExit(f"cannot resolve {name}")
        value = getattr(owner, name)
        if isinstance(value, types.ModuleType):
            lines.append(f"import {name}")
            continue
        source = next((stdlib for stdlib in STDLIB if getattr(importlib.import_module(stdlib), name, None) is value), None)
        if source is not None:
            grouped.setdefault(source, []).append(name)
        elif getattr(eoka, name, None) is value:
            grouped.setdefault(".", []).append(name)
        else:
            home = getattr(value, "__module__", None)
            if not isinstance(home, str) or not home.startswith("eoka.") or getattr(importlib.import_module(home), name, None) is not value:
                home = next(
                    (
                        f"eoka.{candidate}"
                        for candidate in ("_timing", "_records", "_actions", "_locators", "_expectations", "_errors")
                        if name in vars(importlib.import_module(f"eoka.{candidate}")) and getattr(importlib.import_module(f"eoka.{candidate}"), name) is value
                    ),
                    owner.__name__,
                )
            grouped.setdefault(home.replace("eoka.", "."), []).append(name)
    for module in sorted(grouped):
        lines.append(f"from {module} import {', '.join(sorted(grouped[module]))}")
    return lines


def render() -> str:
    used: set[str] = set()
    body: list[str] = []
    for name in ("Recording", "Page", "Browser"):
        body += render_class(name, WRAPPED[name], used) + [""]
    body += starter("launch", used) + [""] + starter("connect", used)
    head = [
        "# Generated from the async API by clients/python/scripts/generate_sync.py. Do not edit.",
        MODULE_DOC,
        "",
        "from __future__ import annotations",
        "",
        "from typing import Self",
        "",
        "from . import _browser, _page, _recording, ops",
        "from ._runner import Runner",
        *imports(used),
        "",
        '__all__ = ["Browser", "Page", "Recording", "connect", "launch"]',
        "",
        "",
    ]
    text = "\n".join(head + body).rstrip() + "\n"
    sorted_text = subprocess.run(
        ["ruff", "check", "--quiet", "--select", "I", "--fix", "--stdin-filename", "src/eoka/sync.py", "-"],
        input=text,
        capture_output=True,
        text=True,
        cwd=ROOT,
        check=False,
    ).stdout
    return subprocess.run(
        ["ruff", "format", "--quiet", "--stdin-filename", "src/eoka/sync.py", "-"], input=sorted_text, capture_output=True, text=True, check=True, cwd=ROOT
    ).stdout


def main() -> None:
    rendered = render()
    if "--check" in sys.argv:
        if not TARGET.exists() or TARGET.read_text() != rendered:
            raise SystemExit("src/eoka/sync.py is stale; run python scripts/generate_sync.py")
        return
    TARGET.write_text(rendered)


if __name__ == "__main__":
    main()
