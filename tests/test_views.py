from __future__ import annotations

import json
import struct
from urllib.parse import parse_qsl

import pytest
from flask.testing import FlaskClient

from web import views
from web.app import create_app
from web.config import Settings
from web.examples import EXAMPLES, example_params
from web.live import AGENT_HEADER

PNG = b"\x89PNG\r\n\x1a\n"


@pytest.fixture(scope="module")
def client() -> FlaskClient:
    return create_app().test_client()


@pytest.mark.parametrize("link", [link for _, _, _, link in EXAMPLES])
def test_example_links_survive_a_round_trip(link: str) -> None:
    view = views.parse_view(example_params(link))
    assert views.parse_view(dict(parse_qsl(view.link()))) == view


@pytest.mark.parametrize("name", [name for name, _, _, _ in EXAMPLES])
def test_every_example_has_a_picture(client: FlaskClient, name: str) -> None:
    response = client.get(f"/api/examples/{name}.png")
    assert response.data.startswith(PNG)
    assert struct.unpack(">II", response.data[16:24]) == (176, 176)


@pytest.mark.parametrize(
    "link",
    [
        "mode=molecules",
        "mode=harmonics&terms=2,3,1,0",
        "mode=harmonics&terms=1,0,nan,0",
        "mode=harmonics&shape=cube",
        "mode=hydrogen&n=2&l=2",
        "mode=hydrogen&n=13",
        "mode=hydrogen&points=99999999",
        "mode=hydrogen&cut=yes",
        "mode=atoms&z=119",
        "mode=atoms&z=6&target=3d",
        "mode=atoms&z=26&target=3d&m=3",
        "mode=atoms&palette=grey",
    ],
)
def test_broken_links_get_a_readable_error(client: FlaskClient, link: str) -> None:
    response = client.get(f"/api/picture.png?{link}")
    assert response.status_code == 400
    assert response.json["error"]


@pytest.mark.parametrize("plane", ["auto", "xz", "yz", "xy"])
def test_sections_follow_the_chosen_plane(client: FlaskClient, plane: str) -> None:
    body = client.get(f"/api/section?mode=hydrogen&n=2&l=1&m=0&half_width=12&plane={plane}").data
    size = struct.unpack_from("<I", body)[0]
    meta = json.loads(body[4 : 4 + size])
    values = struct.unpack_from("<57600f", body, 4 + size)
    assert meta["plane"][0] == ("horizontal" if plane == "xy" else "vertical")
    assert max(values) == pytest.approx(0 if plane == "xy" else 1, abs=0.01)


def test_models_can_be_downloaded(client: FlaskClient) -> None:
    stl = client.get("/api/model.stl?mode=harmonics&terms=2,0,1,0&millimetres=50")
    assert len(stl.data) == 84 + 50 * struct.unpack_from("<I", stl.data, 80)[0]
    assert "harmonic-l2-m0.stl" in stl.headers["Content-Disposition"]
    glb = client.get("/api/model.glb?mode=atoms&z=26&target=3d&m=1").data
    assert glb[:4] == b"glTF"
    assert struct.unpack_from("<I", glb, 8)[0] == len(glb)
    assert client.get("/api/model.stl?mode=atoms&z=26").status_code == 400
    assert client.get("/api/model.exe?mode=harmonics").status_code == 400


def test_qr_codes_only_hold_web_addresses(client: FlaskClient) -> None:
    assert b"<svg" in client.get("/api/qr.svg?text=http://192.168.1.20:8000/%23mode%3Datoms").data
    assert client.get("/api/qr.svg?text=javascript:alert(1)").status_code == 400


def test_the_page_knows_the_shared_address() -> None:
    settings = Settings("127.0.0.1", 8000, 4, "http://192.168.1.20:8000")
    assert '"publicUrl": "http://192.168.1.20:8000"' in create_app(settings).test_client().get("/").text


def test_only_a_local_agent_can_move_the_page() -> None:
    client = create_app().test_client()
    order = {"link": "mode=atoms&z=79", "action": "drew gold"}
    headers = {AGENT_HEADER: "1"}
    outside = {"REMOTE_ADDR": "192.168.1.50"}
    assert client.post("/api/agent", json=order).status_code == 403
    assert client.post("/api/agent", json=order, headers=headers, environ_overrides=outside).status_code == 403
    assert client.get("/api/agent").json["version"] == 0
    assert client.post("/api/agent", json=order, headers=headers).status_code == 200
    assert client.post("/api/agent", json={"link": "mode=atoms&z=500"}, headers=headers).status_code == 400
    assert client.get("/api/agent").json == {"version": 1, "link": "mode=atoms&z=79", "action": "drew gold"}
