from __future__ import annotations

import math

from werkzeug.datastructures import MultiDict

from web.views import BadParameter


def integer(args: MultiDict, name: str, default: int | None = None, low: int = 0, high: int = 2**32 - 1) -> int:
    raw = args.get(name)
    if raw is None and default is not None:
        return default
    try:
        value = int(raw or "")
    except ValueError:
        raise BadParameter(f"{name} must be a whole number") from None
    if not low <= value <= high:
        raise BadParameter(f"{name} must lie between {low} and {high}")
    return value


def number(args: MultiDict, name: str, default: float) -> float:
    try:
        value = float(args.get(name, default))
    except ValueError:
        raise BadParameter(f"{name} must be a number") from None
    if not math.isfinite(value):
        raise BadParameter(f"{name} must be a finite number")
    return value
