from __future__ import annotations

import math
from typing import Any

from ._errors import as_mapping, invalid
from ._waits import SERVER_WAITS

DEFAULT_CALL_TIMEOUT = 120.0
SERVER_GRACE = 10.0
DEFAULT_ACTION_TIMEOUT = 30.0
DEFAULT_WAIT_TIMEOUT = 30.0
MAX_ACTION_TIMEOUT = 86_400.0
MAX_WAIT = 86_400.0


def seconds(value: Any, name: str, *, maximum: float = MAX_WAIT, minimum: float = 0.001) -> float:
    if isinstance(value, bool) or not isinstance(value, int | float) or not math.isfinite(value):
        raise invalid(f"{name} must be a number of seconds, got {value!r}; leave it out for the default")
    if value <= 0:
        raise invalid(f"{name} must be positive, got {value!r}; leave it out for the default")
    if value < minimum or value > maximum:
        raise invalid(f"{name} must be between {minimum:g} and {maximum:g} seconds, got {value!r}")
    return float(value)


def optional_seconds(value: float | None, name: str = "timeout") -> float | None:
    return None if value is None else seconds(value, name)


def scale_factor(value: Any) -> float:
    if isinstance(value, bool) or not isinstance(value, int | float) or not math.isfinite(value) or not 0 < value <= 16:
        raise invalid(f"device_scale_factor must be a number above 0 and at most 16, such as 1 or 2, got {value!r}")
    return float(value)


def millis(value: float) -> int:
    return max(1, math.ceil(value * 1000))


def requested_server_wait(method: str, params: Any) -> float:
    fields = SERVER_WAITS.get(method)
    if not fields:
        return 0.0
    total = 0.0
    for path, fallback in fields.items():
        value = _field(params, path)
        if isinstance(value, int | float) and not isinstance(value, bool) and value > 0:
            total += value / 1000
        elif value is None:
            total += fallback / 1000
    return min(total, MAX_WAIT)


def _field(params: Any, path: str) -> Any:
    current = params
    for part in path.split("."):
        fields = as_mapping(current)
        if fields is None or part not in fields:
            return None
        current = fields[part]
    return current
