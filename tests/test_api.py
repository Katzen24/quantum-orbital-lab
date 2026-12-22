from __future__ import annotations

import json
import struct

import pytest
from flask.testing import FlaskClient

from web.app import create_app


@pytest.fixture(scope="module")
def client() -> FlaskClient:
    return create_app().test_client()


def unpack(body: bytes) -> tuple[dict, dict]:
    size = struct.unpack_from("<I", body)[0]
    meta = json.loads(body[4 : 4 + size])
    offset = 4 + size
    arrays = {}
    for name, kind, length in meta["layout"]:
        code = "f" if kind == "f32" else "I"
        arrays[name] = struct.unpack_from(f"<{length}{code}", body, offset)
        offset += 4 * length
    assert offset == len(body)
    return meta, arrays


def test_page_loads_without_outside_resources(client: FlaskClient) -> None:
    page = client.get("/").text
    assert "Quantum Orbital Lab" in page
    assert "https://" not in page
    assert client.get("/static/vendor/three.bundle.min.js").status_code == 200


def test_surface_payload_is_complete(client: FlaskClient) -> None:
    response = client.get("/api/harmonics/surface?terms=3,2,1;2,0,0.5&detail=32")
    meta, arrays = unpack(response.data)
    vertices = meta["rows"] * meta["columns"]
    assert len(arrays["positions"]) == len(arrays["normals"]) == 3 * vertices
    assert meta["integrated_square"] == pytest.approx(1.25)
    assert max(abs(v) for v in arrays["re"]) == pytest.approx(1.0)


@pytest.mark.parametrize(
    "path",
    [
        "/api/harmonics/surface",
        "/api/harmonics/surface?terms=2,3",
        "/api/harmonics/surface?terms=-1,0",
        "/api/harmonics/surface?terms=101,0",
        "/api/harmonics/surface?terms=2,1,nan",
        "/api/harmonics/surface?terms=2,1,1,45&basis=real",
        "/api/harmonics/surface?terms=2,1&detail=9999",
        "/api/harmonics/surface?terms=2,1&shape=cube",
        "/api/harmonics/surface?terms=" + ";".join(["1,0"] * 13),
        "/api/hydrogen?n=2&l=2",
        "/api/hydrogen?n=2&l=0&z=inf",
        "/api/hydrogen/cloud?n=2&l=1&m=2",
        "/api/hydrogen/cloud?n=2&points=99999999",
        "/api/hydrogen/surface?n=2&probability=1.5",
        "/api/hydrogen/film?n=2",
        "/api/atoms/0",
        "/api/atoms/119",
        "/api/atoms/10?model=exact",
        "/api/atoms/10?limit=0",
        "/api/atoms/10/cloud?n=3&l=2",
        "/api/atoms/10/whole?filling=random",
    ],
)
def test_bad_requests_get_a_readable_error(client: FlaskClient, path: str) -> None:
    response = client.get(path)
    assert response.status_code == 400
    assert response.json["error"]


def test_hydrogen_views(client: FlaskClient) -> None:
    meta, arrays = unpack(client.get("/api/hydrogen/cloud?n=2&l=1&m=0&points=20000").data)
    assert meta["points"] == 20000
    assert meta["sampled_mean_radius"] == pytest.approx(5.0, rel=0.02)
    assert len(arrays["positions"]) == 60000
    meta, arrays = unpack(client.get("/api/hydrogen/surface?n=2&l=1&m=0&cells=40").data)
    assert max(arrays["indices"]) < len(arrays["re"])
    assert min(arrays["re"]) == -1 and max(arrays["re"]) == 1


def test_same_seed_gives_the_same_cloud(client: FlaskClient) -> None:
    path = "/api/atoms/6/whole?points=5000&seed="
    assert client.get(path + "4").data == client.get(path + "4").data
    assert client.get(path + "4").data != client.get(path + "5").data


@pytest.mark.parametrize("model", ["scf", "slater"])
def test_atom_views(client: FlaskClient, model: str) -> None:
    summary = client.get(f"/api/atoms/26?model={model}").json
    assert summary["symbol"] == "Fe"
    assert sum(s["electrons"] for s in summary["subshells"]) == 26
    assert (summary["energies"] is None) == (model == "slater")
    meta, _ = unpack(client.get(f"/api/atoms/26/surface?model={model}&n=3&l=2&m=1&cells=40").data)
    assert meta["triangles"] > 1000


def test_heavy_nuclei_carry_a_warning(client: FlaskClient) -> None:
    levels = {e["atomic_number"]: e["level"] for e in client.get("/api/elements").json}
    assert len(levels) == 118
    assert {levels[z] for z in range(1, 43)} == {"ok"}
    assert {levels[z] for z in range(43, 58)} == {"caution"}
    assert {levels[z] for z in range(58, 119)} == {"unreliable"}
    gold = client.get("/api/atoms/79").json
    assert gold["level"] == "unreliable"
    assert "Relativity" in gold["reasons"][0]
