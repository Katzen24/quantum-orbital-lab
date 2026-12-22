from __future__ import annotations

import math
from collections.abc import Mapping
from dataclasses import dataclass, field
from functools import lru_cache
from urllib.parse import urlencode

import orbital_engine as engine

MAX_TERMS = 12
MAX_DISPLAY_PRINCIPAL = 12
ORBITAL_LETTERS = "spdf"

PALETTES = {
    "blue-amber": ("#4f9dff", "#ffc247"),
    "blue-coral": ("#4f9dff", "#ff6b6b"),
    "teal-orange": ("#1fc7b6", "#ff8f4a"),
}

DEFAULTS: dict[str, dict] = {
    "harmonics": {
        "view": "single",
        "rows": 3,
        "terms": "3,2,1,0",
        "basis": "real",
        "part": "real",
        "shape": "lobes",
        "relief": 0.35,
        "oscillate": False,
        "colour": "sign",
        "detail": 96,
        "wireframe": False,
    },
    "hydrogen": {
        "n": 3,
        "l": 2,
        "m": 0,
        "z": 1,
        "basis": "real",
        "view": "cloud",
        "points": 60000,
        "probability": 90,
        "cut": False,
    },
    "atoms": {
        "z": 10,
        "model": "scf",
        "target": "whole",
        "m": 0,
        "view": "surface",
        "filling": "averaged",
        "colour": "shell",
        "points": 60000,
        "stretch": True,
        "cut": True,
    },
}

LOOK: dict[str, object] = {"palette": "blue-amber", "axes": True, "spin": True, "plane": "auto"}

CHOICES: dict[str, dict[str, tuple[str, ...]]] = {
    "harmonics": {
        "view": ("single", "table"),
        "basis": ("real", "complex"),
        "part": ("real", "imaginary", "magnitude", "density"),
        "shape": ("lobes", "relief", "sphere"),
        "colour": ("sign", "value"),
    },
    "hydrogen": {"basis": ("real", "complex"), "view": ("cloud", "surface")},
    "atoms": {
        "model": ("scf", "slater"),
        "view": ("cloud", "surface"),
        "filling": ("averaged", "orbitals"),
        "colour": ("shell", "type"),
    },
    "look": {"palette": tuple(PALETTES), "plane": ("auto", "xz", "yz", "xy")},
}

RANGES: dict[str, dict[str, tuple[float, float]]] = {
    "harmonics": {"rows": (1, 6), "relief": (0.05, 0.9), "detail": (16, 512)},
    "hydrogen": {
        "n": (1, MAX_DISPLAY_PRINCIPAL),
        "l": (0, MAX_DISPLAY_PRINCIPAL - 1),
        "m": (-MAX_DISPLAY_PRINCIPAL, MAX_DISPLAY_PRINCIPAL),
        "z": (1, engine.MAX_ATOMIC_NUMBER),
        "points": (1000, 400000),
        "probability": (10, 95),
    },
    "atoms": {"z": (1, engine.MAX_ATOMIC_NUMBER), "m": (-3, 3), "points": (1000, 400000)},
}

Term = tuple[int, int, float, float]


class BadParameter(ValueError):
    pass


@dataclass(frozen=True)
class View:
    mode: str
    values: dict
    look: dict = field(default_factory=lambda: dict(LOOK))

    def link(self) -> str:
        changed = {"mode": self.mode}
        for current, usual in ((self.values, DEFAULTS[self.mode]), (self.look, LOOK)):
            changed |= {key: as_text(value) for key, value in current.items() if value != usual[key]}
        return urlencode(changed)

    def changed(self, **updates: object) -> View:
        texts = {key: as_text(value) for key, value in {**self.values, **self.look}.items()}
        texts |= {key: as_text(value) for key, value in updates.items() if value is not None}
        return parse_view({"mode": self.mode, **texts})


@lru_cache(maxsize=2 * engine.MAX_ATOMIC_NUMBER)
def solved_atom(atomic_number: int, model: str) -> engine.Atom:
    return engine.Atom(atomic_number, model)


@lru_cache(maxsize=1)
def element_list() -> list[dict]:
    return engine.elements()


def as_text(value: object) -> str:
    return str(value).lower() if isinstance(value, bool) else str(value)


def parse_terms(raw: str) -> list[Term]:
    parsed = []
    for chunk in filter(None, raw.split(";")):
        parts = chunk.split(",")
        if not 2 <= len(parts) <= 4:
            raise BadParameter("each term is written as l,m,amplitude,phase")
        try:
            degree, order = int(parts[0]), int(parts[1])
            amplitude = float(parts[2]) if len(parts) > 2 else 1.0
            phase = float(parts[3]) if len(parts) > 3 else 0.0
        except ValueError:
            raise BadParameter(f"cannot read the term '{chunk}'") from None
        if degree < 0 or degree > 10**6 or abs(order) > 10**6:
            raise BadParameter(f"the term '{chunk}' is out of range")
        parsed.append((degree, order, amplitude, math.radians(phase)))
    if not parsed:
        raise BadParameter("terms needs at least one entry such as 3,2,1")
    if len(parsed) > MAX_TERMS:
        raise BadParameter(f"a mix can hold at most {MAX_TERMS} harmonics")
    return parsed


def parse_value(group: str, key: str, raw: str, usual: object) -> object:
    choices = CHOICES[group].get(key)
    if choices:
        if raw not in choices:
            raise BadParameter(f"{key} must be one of {', '.join(choices)}")
        return raw
    if isinstance(usual, bool):
        if raw not in ("true", "false"):
            raise BadParameter(f"{key} must be true or false")
        return raw == "true"
    if not isinstance(usual, int | float):
        return raw
    try:
        value = int(raw) if isinstance(usual, int) else float(raw)
    except ValueError:
        raise BadParameter(f"{key} must be a number") from None
    low, high = RANGES[group][key]
    if not low <= value <= high:
        raise BadParameter(f"{key} must lie between {low} and {high}")
    return value


def read_group(params: Mapping[str, str], group: str, usual: dict) -> dict:
    return {
        key: parse_value(group, key, params[key], value) if key in params else value for key, value in usual.items()
    }


def parse_view(params: Mapping[str, str]) -> View:
    mode = params.get("mode", "harmonics")
    if mode not in DEFAULTS:
        raise BadParameter(f"mode must be one of {', '.join(DEFAULTS)}")
    view = View(mode, read_group(params, mode, DEFAULTS[mode]), read_group(params, "look", LOOK))
    check_numbers(view)
    return view


def check_numbers(view: View) -> None:
    values = view.values
    if view.mode == "harmonics":
        for degree, order, _, _ in parse_terms(values["terms"]):
            if degree > engine.MAX_SURFACE_DEGREE:
                raise BadParameter(f"l must not be above {engine.MAX_SURFACE_DEGREE}")
            if abs(order) > degree:
                raise BadParameter(f"m must lie between -{degree} and {degree} when l is {degree}")
    elif view.mode == "hydrogen":
        if values["l"] >= values["n"]:
            raise BadParameter(f"l must be smaller than n, so between 0 and {values['n'] - 1}")
        if abs(values["m"]) > values["l"]:
            raise BadParameter(f"m must lie between -{values['l']} and {values['l']}")
    elif values["target"] != "whole":
        n, l = subshell(view)
        if abs(values["m"]) > l:
            raise BadParameter(f"m must lie between -{l} and {l} for {values['target']}")
        occupied = element_list()[values["z"] - 1]["configuration"].split()
        if not any(part.startswith(f"{n}{ORBITAL_LETTERS[l]}") for part in occupied):
            raise BadParameter(f"{values['target']} is empty in this element. It has {' '.join(occupied)}")


def subshell(view: View) -> tuple[int, int]:
    target = view.values["target"]
    if len(target) != 2 or target[0] not in "1234567" or target[1] not in ORBITAL_LETTERS:
        raise BadParameter("target is either whole or a subshell such as 3d")
    return int(target[0]), ORBITAL_LETTERS.index(target[1])


def colouring(view: View) -> str:
    values = view.values
    if view.mode == "atoms" or values["basis"] == "real":
        return values["colour"] if view.mode == "harmonics" else "sign"
    if view.mode == "hydrogen" or values["part"] in ("magnitude", "density"):
        return "phase"
    return values["colour"]


def harmonic_terms(view: View) -> list[Term]:
    terms = parse_terms(view.values["terms"])
    if view.values["basis"] == "real":
        return [(degree, order, amplitude, 0.0) for degree, order, amplitude, _ in terms]
    return terms


def build_scene(view: View, solid: bool = False) -> engine.Scene:
    v = view.values
    if view.mode == "harmonics":
        shape = (v["basis"], v["part"], v["shape"], v["relief"], v["detail"])
        return engine.Scene.harmonic(harmonic_terms(view), *shape)
    if view.mode == "hydrogen":
        state = (v["n"], v["l"], v["m"], float(v["z"]), v["basis"])
        if v["view"] == "cloud" and not solid:
            return engine.Scene.hydrogen_cloud(*state, v["points"])
        return engine.Scene.hydrogen_surface(*state, v["probability"] / 100, 96)
    atom = solved_atom(v["z"], v["model"])
    if v["target"] == "whole":
        if solid:
            raise BadParameter("a whole atom has no single surface. Choose one orbital to get a 3D model")
        return atom.scene(v["filling"], v["points"], v["colour"] == "type", v["stretch"])
    n, l = subshell(view)
    if v["view"] == "cloud" and not solid:
        return atom.orbital_cloud_scene(n, l, v["m"], "real", v["points"])
    return atom.orbital_surface_scene(n, l, v["m"], "real", 0.9, 96)


def section(view: View, half_width: float, size: int = 240) -> tuple[dict, bytes]:
    v, plane = view.values, view.look["plane"]
    if view.mode == "harmonics":
        return engine.harmonic_section(harmonic_terms(view), v["basis"], v["part"], plane)
    if view.mode == "hydrogen":
        state = (v["n"], v["l"], v["m"], float(v["z"]), v["basis"])
        return engine.hydrogen_section(*state, plane, size, half_width)
    atom = solved_atom(v["z"], v["model"])
    if v["target"] == "whole":
        return atom.section(v["filling"], plane, size, half_width, v["stretch"])
    n, l = subshell(view)
    return atom.orbital_section(n, l, v["m"], "real", plane, size, half_width)


def view_name(view: View) -> str:
    v = view.values
    if view.mode == "harmonics":
        terms = parse_terms(v["terms"])
        if len(terms) == 1:
            return f"harmonic l={terms[0][0]} m={terms[0][1]}"
        return f"mix of {len(terms)} harmonics"
    if view.mode == "hydrogen":
        return f"hydrogen n={v['n']} l={v['l']} m={v['m']}"
    name = element_list()[v["z"] - 1]["name"].lower()
    return name if v["target"] == "whole" else f"{name} {v['target']} m={v['m']}"


def warning(view: View) -> dict | None:
    if view.mode != "atoms":
        return None
    element = element_list()[view.values["z"] - 1]
    if element["level"] == "ok":
        return None
    name = element["name"].lower()
    message = {
        "caution": f"Take this simulation of {name} with caution.",
        "unreliable": f"This simulation of {name} is probably wrong.",
    }[element["level"]]
    return {"level": element["level"], "message": message, "reasons": element["reasons"]}
