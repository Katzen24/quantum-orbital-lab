from __future__ import annotations

import asyncio
import json
import sys
from collections.abc import Iterator
from pathlib import Path
from threading import Thread
from typing import Any
from urllib.request import urlopen

import pytest
from mcp.client import Client
from mcp.client.stdio import StdioServerParameters, stdio_client
from werkzeug.serving import make_server

from agent.page import Page
from agent.server import create_server
from web.app import create_app

ROOT = Path(__file__).resolve().parents[1]
OFFLINE = "http://127.0.0.1:9"


def talk(*calls: tuple[str, dict], page: str = OFFLINE) -> list[Any]:
    async def session() -> list[Any]:
        async with Client(create_server(Page(page))) as client:
            return [await client.call_tool(name, arguments) for name, arguments in calls]

    return asyncio.run(session())


def answer(result: Any) -> dict:
    assert not result.is_error, result.content
    return json.loads(result.content[0].text)


@pytest.fixture
def running_page() -> Iterator[str]:
    server = make_server("127.0.0.1", 0, create_app())
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{server.port}"
    server.shutdown()
    thread.join()


def test_the_server_offers_exactly_the_agreed_tools() -> None:
    async def names() -> dict[str, dict]:
        async with Client(create_server(Page(OFFLINE))) as client:
            return {tool.name: tool.input_schema for tool in (await client.list_tools()).tools}

    tools = asyncio.run(names())
    assert set(tools) == {"draw_harmonic", "draw_hydrogen_orbital", "draw_atom", "change_view", "export_image"}
    parameters = {key for schema in tools.values() for key in schema["properties"]}
    assert not {key for key in parameters if any(word in key for word in ("path", "file", "url", "command"))}


def test_harmonics_report_their_zero_lines_and_norm() -> None:
    single, mix = talk(
        ("draw_harmonic", {"l": 5, "m": -3}),
        ("draw_harmonic", {"l": 0, "m": 0, "add": [[1, 0, 2.0]]}),
    )
    numbers = answer(single)["numbers"]
    assert (numbers["zero_lines_through_the_poles"], numbers["zero_lines_around"]) == (3, 2)
    assert numbers["integral_of_square"] == pytest.approx(1)
    assert answer(mix)["numbers"]["integral_of_square"] == pytest.approx(5)


def test_hydrogen_reports_the_exact_energy() -> None:
    (result,) = talk(("draw_hydrogen_orbital", {"n": 3, "l": 1, "m": 0}))
    report = answer(result)
    assert report["numbers"]["energy_hartree"] == pytest.approx(-1 / 18, abs=1e-6)
    assert report["numbers"]["mean_distance_a0"] == pytest.approx(12.5)
    assert "mode=hydrogen" in report["link"]


@pytest.mark.parametrize(
    ("element", "number", "level"),
    [(10, 10, None), ("Ag", 47, "caution"), ("gold", 79, "unreliable"), ("118", 118, "unreliable")],
)
def test_atoms_carry_the_heavy_nucleus_warning(element: int | str, number: int, level: str | None) -> None:
    drawn, changed, image = talk(
        ("draw_atom", {"element": element}),
        ("change_view", {"colour": "type"}),
        ("export_image", {"size": 128}),
    )
    assert answer(drawn)["numbers"]["atomic_number"] == number
    for report in (answer(drawn), answer(changed)):
        assert report.get("warning", {}).get("level") == level
    assert ("Warning" in image.content[0].text) == (level is not None)


def test_the_image_comes_inside_the_answer() -> None:
    _, result = talk(("draw_hydrogen_orbital", {"n": 2, "l": 1}), ("export_image", {"size": 200}))
    assert result.content[1].type == "image"
    assert result.content[1].mime_type == "image/png"
    assert result.content[1].data.startswith("iVBORw0KGgo")


@pytest.mark.parametrize(
    ("calls", "reason"),
    [
        ([("draw_harmonic", {"l": 2, "m": 3})], "between -2 and 2"),
        ([("draw_harmonic", {"l": 2, "m": 1, "add": [[200, 0, 1]]})], "above 100"),
        ([("draw_hydrogen_orbital", {"n": 2, "l": 2})], "smaller than n"),
        ([("draw_atom", {"element": "kryptonite"})], "no element"),
        ([("draw_atom", {"element": 119})], "no element"),
        ([("draw_atom", {"element": 6, "orbital": "3d"})], "3d is empty"),
        ([("change_view", {"cut": True})], "nothing has been drawn"),
        ([("export_image", {})], "nothing has been drawn"),
        ([("draw_harmonic", {"l": 1, "m": 0}), ("change_view", {"cut": True})], "cannot be changed"),
        ([("draw_atom", {"element": 6}), ("change_view", {"drawing": "surface"})], "always drawn as a cloud"),
        ([("draw_atom", {"element": 6}), ("change_view", {})], "at least one thing"),
    ],
)
def test_mistakes_get_a_reason_the_agent_can_act_on(calls: list, reason: str) -> None:
    result = talk(*calls)[-1]
    assert result.is_error
    assert reason in result.content[0].text


def test_an_open_page_receives_the_view(running_page: str) -> None:
    calls = [("draw_atom", {"element": "Au"}), ("change_view", {"palette": "teal-orange", "cut": False})]
    last = answer(talk(*calls, page=running_page)[-1])
    assert "now shows" in last["page"]
    with urlopen(f"{running_page}/api/agent") as response:
        board = json.load(response)
    assert board["version"] == 2
    assert board["link"] == "mode=atoms&z=79&cut=false&palette=teal-orange"


def test_it_works_without_the_page() -> None:
    assert "not running" in answer(talk(("draw_atom", {"element": 1}))[0])["page"]


def test_the_configured_command_speaks_mcp() -> None:
    async def session() -> dict:
        command = StdioServerParameters(command=sys.executable, args=["-m", "agent"], cwd=ROOT, env={"PORT": "9"})
        async with Client(stdio_client(command)) as client:
            return answer(await client.call_tool("draw_atom", {"element": "Ne"}))

    assert asyncio.run(session())["numbers"]["total_energy_hartree"] == pytest.approx(-128.23348, abs=1e-4)
