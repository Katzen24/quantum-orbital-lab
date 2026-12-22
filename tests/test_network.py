from __future__ import annotations

import pytest
from flask.testing import FlaskClient

from web import network
from web.app import create_app
from web.config import Settings


def test_home_addresses_come_first_and_the_rest_are_dropped() -> None:
    found = ["172.20.0.1", "8.8.8.8", "192.168.1.20", "127.0.0.1", "10.0.0.4", "192.168.1.20", "169.254.3.3"]
    assert network.home_addresses(found) == ["192.168.1.20", "10.0.0.4", "172.20.0.1"]


def test_outside_docker_the_outgoing_address_is_offered(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(network, "outgoing_address", lambda: ["192.168.1.20"])
    assert network.shareable_hosts("ignored", False) == ["192.168.1.20"]


def test_in_docker_the_container_address_is_never_offered(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(network, "outgoing_address", lambda: ["172.18.0.2"])
    monkeypatch.setattr(network, "resolved_addresses", lambda name: ["172.18.0.2", "192.168.1.20"])
    assert network.shareable_hosts("LAPTOP-1", True) == ["192.168.1.20", "laptop-1.local"]
    assert network.shareable_hosts("", True) == []
    assert network.shareable_hosts("evil.example/x", True) == []


def test_a_page_can_recognise_its_own_server() -> None:
    settings = Settings("0.0.0.0", 8000, 4, "")
    first: FlaskClient = create_app(settings).test_client()
    second: FlaskClient = create_app(settings).test_client()
    response = first.get("/api/instance")
    assert response.headers["Access-Control-Allow-Origin"] == "*"
    assert f'"instance": "{response.json["id"]}"' in first.get("/").text
    assert response.json["id"] != second.get("/api/instance").json["id"]
    assert "Access-Control-Allow-Origin" not in first.get("/api/elements").headers
