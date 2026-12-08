from __future__ import annotations

import importlib.util
import re
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
BLOCK = re.compile(r"```python\n(.*?)```", re.DOTALL)
PRELUDE = "import eoka\n\n"


def _snippets() -> list[str]:
    return BLOCK.findall((ROOT / "README.md").read_text(encoding="utf-8"))


def test_readme_has_snippets() -> None:
    assert len(_snippets()) >= 8


@pytest.mark.parametrize("index", range(len(_snippets())))
def test_snippet_compiles(index: int) -> None:
    compile(PRELUDE + _snippets()[index], f"README snippet {index}", "exec")


@pytest.mark.skipif(importlib.util.find_spec("mypy") is None, reason="mypy is not installed")
def test_snippets_type_check(tmp_path: Path) -> None:
    files = []
    for index, snippet in enumerate(_snippets()):
        path = tmp_path / f"readme_snippet_{index}.py"
        path.write_text(PRELUDE + snippet, encoding="utf-8")
        files.append(str(path))
    result = subprocess.run(
        [sys.executable, "-m", "mypy", "--config-file", str(ROOT / "pyproject.toml"), "--no-incremental", *files],
        capture_output=True,
        text=True,
        check=False,
        cwd=tmp_path,
        env={"MYPYPATH": str(ROOT / "src"), "PATH": "/usr/bin:/bin"},
    )
    assert result.returncode == 0, result.stdout + result.stderr
