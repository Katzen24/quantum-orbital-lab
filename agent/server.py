from __future__ import annotations

from typing import Annotated, Any, Literal

import orbital_engine as engine
from mcp.server import MCPServer
from mcp.server.mcpserver import Image
from mcp.server.mcpserver.exceptions import ToolError
from mcp.types import ToolAnnotations
from pydantic import Field

from agent.page import Page
from web import views
from web.pictures import picture
from web.views import BadParameter, View

INSTRUCTIONS = (
    "Tools of Quantum Orbital Lab, a simulator of spherical harmonics, hydrogen orbitals and atoms. "
    "Each draw tool computes one view, returns its numbers and shows it on the page if the page is open. "
    "change_view and export_image act on the last view drawn. "
    "If an answer has a warning, always tell the user: heavy atoms are probably simulated wrongly. "
    "Lengths are in Bohr radii (a0) and total energies in hartree unless the name says eV."
)
READS = ToolAnnotations(read_only_hint=True, open_world_hint=False)
MOVES_THE_PAGE = ToolAnnotations(
    read_only_hint=False, destructive_hint=False, idempotent_hint=True, open_world_hint=False
)
Amplitudes = Annotated[
    list[tuple[int, int, float]] | None,
    Field(description="More harmonics to add, each as [l, m, amplitude]. The first one always has amplitude 1."),
]


def element_number(element: int | str) -> int:
    known = views.element_list()
    text = str(element).strip()
    if text.isdigit():
        if 1 <= int(text) <= len(known):
            return int(text)
    else:
        for entry in known:
            if text.lower() in (entry["symbol"].lower(), entry["name"].lower()):
                return entry["atomic_number"]
    raise BadParameter(f"there is no element '{element}'. Use an atomic number from 1 to 118, a symbol or a name")


def harmonic_numbers(view: View) -> dict[str, Any]:
    terms = views.harmonic_terms(view)
    basis, part = view.values["basis"], view.values["part"]
    meta, _ = engine.harmonic_surface(terms, basis, part, "lobes", 0.35, 96)
    numbers: dict[str, Any] = {
        "largest_value": round(meta["peak"], 5),
        "integral_of_square": round(meta["integrated_square"], 8),
    }
    if len(terms) == 1:
        degree, order = terms[0][:2]
        numbers |= {
            "zero_lines_through_the_poles": abs(order),
            "zero_lines_around": degree - abs(order),
            "parity": "odd" if degree % 2 else "even",
            "angular_momentum_hbar": round((degree * (degree + 1)) ** 0.5, 4),
        }
    return numbers


def hydrogen_numbers(view: View) -> dict[str, Any]:
    values = view.values
    facts = engine.hydrogen_facts(values["n"], values["l"], float(values["z"]))
    return {
        "energy_ev": round(facts["energy_ev"], 5),
        "energy_hartree": round(facts["energy_hartree"], 7),
        "mean_distance_a0": round(facts["mean_radius"], 5),
        "empty_spheres": facts["radial_nodes"],
        "empty_planes_or_cones": facts["angular_nodes"],
        "states_at_this_energy": facts["degeneracy"],
    }


def atom_numbers(view: View) -> dict[str, Any]:
    summary = views.solved_atom(view.values["z"], view.values["model"]).summary(12.0)
    energies = summary["energies"]
    return {
        "name": summary["name"],
        "symbol": summary["symbol"],
        "atomic_number": summary["atomic_number"],
        "configuration": summary["configuration"],
        "model": "self-consistent field, LDA, no relativity" if energies else "Slater's screening rules",
        "total_energy_hartree": round(energies["total"], 5) if energies else None,
        "subshells": [
            {
                "label": shell["label"],
                "electrons": shell["electrons"],
                "orbital_energy_ev": round(shell["energy_ev"], 3),
                "mean_distance_a0": round(shell["mean_radius"], 4),
            }
            for shell in summary["subshells"]
        ],
    }


NUMBERS = {"harmonics": harmonic_numbers, "hydrogen": hydrogen_numbers, "atoms": atom_numbers}


class Desk:
    def __init__(self, page: Page) -> None:
        self.page = page
        self.view: View | None = None

    def show(self, view: View, action: str) -> dict[str, Any]:
        numbers = NUMBERS[view.mode](view)
        self.view = view
        alert = views.warning(view)
        report: dict[str, Any] = {"view": views.view_name(view)}
        if alert:
            report["warning"] = alert
        return report | {"numbers": numbers, "page": self.page.show(view, action), "link": self.page.link(view)}

    def last(self) -> View:
        if self.view is None:
            raise ToolError("nothing has been drawn yet. Call draw_harmonic, draw_hydrogen_orbital or draw_atom first")
        return self.view


def parsed(**params: object) -> View:
    try:
        return views.parse_view({key: views.as_text(value) for key, value in params.items() if value is not None})
    except BadParameter as error:
        raise ToolError(str(error)) from None


def create_server(page: Page | None = None) -> MCPServer:
    server = MCPServer("quantum-orbital-lab", instructions=INSTRUCTIONS, version="1.0.0")
    desk = Desk(page or Page())

    @server.tool(
        title="Draw a spherical harmonic",
        description="Compute a spherical harmonic Y(l, m), or a mix of several, and return its properties.",
        annotations=MOVES_THE_PAGE,
    )
    def draw_harmonic(
        l: Annotated[int, Field(description="Degree: total number of zero lines", ge=0, le=engine.MAX_SURFACE_DEGREE)],
        m: Annotated[int, Field(description="Order, from -l to l: how many zero lines pass through the poles")],
        add: Amplitudes = None,
        shape: Annotated[
            Literal["lobes", "relief", "sphere"],
            Field(description="lobes: distance is strength. relief: bumps on a ball. sphere: colours on a ball"),
        ] = "lobes",
        complex_form: Annotated[bool, Field(description="Use the complex form and colour by phase")] = False,
    ) -> dict[str, Any]:
        mix = [(l, m, 1.0), *(add or [])]
        terms = ";".join(f"{degree},{order},{amplitude},0" for degree, order, amplitude in mix)
        form = {"basis": "complex", "part": "magnitude"} if complex_form else {}
        view = parsed(mode="harmonics", terms=terms, shape=shape, **form)
        return desk.show(view, f"drew the {views.view_name(view)}")

    @server.tool(
        title="Draw a hydrogen orbital",
        description="Compute the exact state (n, l, m) of an atom with one electron and return energy, size and nodes.",
        annotations=MOVES_THE_PAGE,
    )
    def draw_hydrogen_orbital(
        n: Annotated[int, Field(description="Level", ge=1, le=views.MAX_DISPLAY_PRINCIPAL)],
        l: Annotated[int, Field(description="Shape, from 0 to n-1: 0 is s, 1 is p, 2 is d, 3 is f")],
        m: Annotated[int, Field(description="Direction, from -l to l")] = 0,
        protons: Annotated[int, Field(description="Charge of the nucleus", ge=1, le=118)] = 1,
        drawing: Annotated[Literal["cloud", "surface"], Field(description="Dots or a closed surface")] = "cloud",
        cut: Annotated[bool, Field(description="Cut it open to see inside")] = False,
    ) -> dict[str, Any]:
        view = parsed(mode="hydrogen", n=n, l=l, m=m, z=protons, view=drawing, cut=cut)
        return desk.show(view, f"drew {views.view_name(view)}")

    @server.tool(
        title="Draw an atom",
        description=(
            "Solve a neutral atom from hydrogen to oganesson and return its shells and energies. "
            "Heavy atoms come with a warning that must reach the user."
        ),
        annotations=MOVES_THE_PAGE,
    )
    def draw_atom(
        element: Annotated[int | str, Field(description="Atomic number, symbol or English name")],
        orbital: Annotated[str, Field(description="whole, or one occupied subshell such as 3d")] = "whole",
        m: Annotated[int, Field(description="Direction of that orbital, from -l to l")] = 0,
    ) -> dict[str, Any]:
        try:
            number = element_number(element)
        except BadParameter as error:
            raise ToolError(str(error)) from None
        view = parsed(mode="atoms", z=number, target=orbital, m=m, cut=orbital == "whole")
        return desk.show(view, f"drew {views.view_name(view)}")

    @server.tool(
        title="Change the view",
        description="Change how the last view is drawn, not what is computed. Give only what should change.",
        annotations=MOVES_THE_PAGE,
    )
    def change_view(
        palette: Annotated[Literal[tuple(views.PALETTES)] | None, Field(description="Colours of the signs")] = None,
        cut: Annotated[bool | None, Field(description="Cut open an orbital or atom")] = None,
        shape: Annotated[Literal["lobes", "relief", "sphere"] | None, Field(description="Harmonics only")] = None,
        drawing: Annotated[
            Literal["cloud", "surface"] | None, Field(description="Hydrogen, or one orbital of an atom")
        ] = None,
        colour: Annotated[
            Literal["sign", "value", "shell", "type"] | None,
            Field(description="Harmonics: sign or value. Atoms: shell or type"),
        ] = None,
        axes: Annotated[bool | None, Field(description="Show the axes on the page")] = None,
        spin: Annotated[bool | None, Field(description="Turn slowly on the page")] = None,
    ) -> dict[str, Any]:
        view = desk.last()
        asked = {"palette": palette, "cut": cut, "shape": shape, "view": drawing, "colour": colour}
        asked = {key: value for key, value in (asked | {"axes": axes, "spin": spin}).items() if value is not None}
        if not asked:
            raise ToolError("say at least one thing to change")
        allowed = {**view.values, **view.look}
        if view.mode == "harmonics":
            allowed.pop("view")
        if view.values.get("target") == "whole" and drawing == "surface":
            raise ToolError("a whole atom is always drawn as a cloud. Draw one orbital to get a surface")
        unknown = [key for key in asked if key not in allowed]
        if unknown:
            raise ToolError(f"{', '.join(unknown)} cannot be changed in the {view.mode} view")
        try:
            changed = view.changed(**asked)
        except BadParameter as error:
            raise ToolError(str(error)) from None
        return desk.show(changed, f"changed {', '.join(asked)} of {views.view_name(changed)}")

    @server.tool(
        title="Export an image",
        description="Render the last view as a PNG and return it in the answer. Nothing is written to disk.",
        annotations=READS,
        structured_output=False,
    )
    def export_image(
        size: Annotated[int, Field(description="Side in pixels", ge=128, le=1200)] = 640,
    ) -> list[str | Image]:
        view = desk.last()
        alert = views.warning(view)
        caption = views.view_name(view) + (f". Warning: {alert['message']}" if alert else "")
        return [caption, Image(data=picture(view, size), format="png")]

    return server
