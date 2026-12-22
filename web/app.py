from __future__ import annotations

import io
import json
import logging
import secrets
import struct
from dataclasses import asdict
from functools import lru_cache
from urllib.parse import parse_qsl, urlparse

import orbital_engine as engine
import segno
from flask import Flask, Response, jsonify, render_template, request

from web import params, views
from web.config import Settings, load_settings
from web.examples import EXAMPLES, example_list, example_params
from web.live import AGENT_HEADER, AgentBoard
from web.network import shareable_hosts
from web.pictures import picture
from web.translations import translations
from web.views import solved_atom

Payload = tuple[dict, bytes]
MODEL_TYPES = {"glb": "model/gltf-binary", "stl": "model/stl"}


@lru_cache(maxsize=1)
def validation_report() -> list[dict]:
    return engine.validate()


@lru_cache(maxsize=len(EXAMPLES))
def example_picture(name: str) -> bytes:
    link = next((link for key, _, _, link in EXAMPLES if key == name), None)
    if link is None:
        raise params.BadParameter(f"there is no example called '{name}'")
    return picture(views.parse_view(example_params(link)), 176)


def binary(payload: Payload) -> Response:
    meta, buffers = payload
    header = json.dumps(meta).encode()
    header += b" " * (-len(header) % 4)
    body = struct.pack("<I", len(header)) + header + buffers
    return Response(body, mimetype="application/octet-stream")


def create_app(settings: Settings | None = None) -> Flask:
    app = Flask(__name__)
    board = AgentBoard()
    settings = settings or load_settings()
    instance = secrets.token_hex(8)
    app.json.sort_keys = False

    @app.errorhandler(ValueError)
    def bad_request(error: ValueError) -> tuple[Response, int]:
        return jsonify(error=str(error)), 400

    @app.after_request
    def add_headers(response: Response) -> Response:
        response.headers["Cache-Control"] = "no-cache"
        response.headers["X-Content-Type-Options"] = "nosniff"
        return response

    @app.get("/")
    def index() -> str:
        boot = {
            "limits": {
                "surfaceDegree": engine.MAX_SURFACE_DEGREE,
                "principal": views.MAX_DISPLAY_PRINCIPAL,
                "terms": views.MAX_TERMS,
                "bohrPm": engine.BOHR_PM,
            },
            "defaults": {**views.DEFAULTS, "view": views.LOOK},
            "choices": views.CHOICES,
            "palettes": views.PALETTES,
            "elements": views.element_list(),
            "examples": example_list(),
            "publicUrl": settings.public_url,
            "instance": instance,
            "translations": translations(),
        }
        return render_template("index.html", boot=boot)

    @app.get("/healthz")
    def health() -> Response:
        return jsonify(status="ok")

    @app.get("/api/instance")
    def instance_id() -> Response:
        response = jsonify(id=instance)
        response.headers["Access-Control-Allow-Origin"] = "*"
        return response

    @app.get("/api/addresses")
    def addresses() -> Response:
        return jsonify(hosts=shareable_hosts(settings.computer_name, settings.in_container))

    @app.get("/api/elements")
    def elements() -> Response:
        return jsonify(views.element_list())

    @app.get("/api/validation")
    def validation() -> Response:
        return jsonify(validation_report())

    @app.get("/api/section")
    def section() -> Response:
        view = views.parse_view(request.args)
        return binary(views.section(view, params.number(request.args, "half_width", 10.0)))

    @app.get("/api/picture.png")
    def view_picture() -> Response:
        size = params.integer(request.args, "size", 720, 64, 1600)
        return Response(picture(views.parse_view(request.args), size), mimetype="image/png")

    @app.get("/api/examples/<name>.png")
    def example(name: str) -> Response:
        return Response(example_picture(name), mimetype="image/png")

    @app.get("/api/model.<kind>")
    def model(kind: str) -> Response:
        if kind not in MODEL_TYPES:
            raise params.BadParameter("the model is either glb or stl")
        view = views.parse_view(request.args)
        scene = views.build_scene(view, solid=True)
        name = views.view_name(view)
        if kind == "stl":
            data = scene.stl(params.number(request.args, "millimetres", 80.0))
        else:
            data = scene.glb(*views.PALETTES[view.look["palette"]], views.colouring(view), name)
        headers = {"Content-Disposition": f'attachment; filename="{name.replace(" ", "-").replace("=", "")}.{kind}"'}
        return Response(data, mimetype=MODEL_TYPES[kind], headers=headers)

    @app.get("/api/qr.svg")
    def qr_code() -> Response:
        text = request.args.get("text", "")
        if urlparse(text).scheme not in ("http", "https") or len(text) > 1200:
            raise params.BadParameter("text must be a web address of at most 1200 characters")
        image = io.BytesIO()
        segno.make(text, error="l", micro=False).save(
            image, kind="svg", scale=4, border=3, light="#fff", dark="#10151e"
        )
        return Response(image.getvalue(), mimetype="image/svg+xml")

    @app.get("/api/agent")
    def agent_view() -> Response:
        return jsonify(asdict(board.current()))

    @app.post("/api/agent")
    def publish_agent_view() -> tuple[Response, int] | Response:
        if request.remote_addr not in ("127.0.0.1", "::1") or AGENT_HEADER not in request.headers:
            return jsonify(error="only the agent server on this computer can do that"), 403
        sent = request.get_json(silent=True) or {}
        view = views.parse_view(dict(parse_qsl(str(sent.get("link", "")))))
        return jsonify(asdict(board.publish(view.link(), str(sent.get("action", ""))[:200])))

    @app.get("/api/harmonics/surface")
    def harmonic_surface() -> Response:
        args = request.args
        return binary(
            engine.harmonic_surface(
                views.parse_terms(args.get("terms", "")),
                args.get("basis", "real"),
                args.get("part", "real"),
                args.get("shape", "lobes"),
                params.number(args, "relief", 0.35),
                params.integer(args, "detail", 96, 16, 512),
            )
        )

    @app.get("/api/harmonics/value")
    def harmonic_value() -> Response:
        args = request.args
        re, im = engine.harmonic_value(
            views.parse_terms(args.get("terms", "")),
            args.get("basis", "real"),
            params.number(args, "theta", 0.0),
            params.number(args, "phi", 0.0),
        )
        return jsonify(re=re, im=im)

    @app.get("/api/hydrogen")
    def hydrogen_facts() -> Response:
        args = request.args
        n = params.integer(args, "n", 1, 1, engine.MAX_PRINCIPAL)
        return jsonify(engine.hydrogen_facts(n, params.integer(args, "l", 0), params.number(args, "z", 1.0)))

    @app.get("/api/hydrogen/<view>")
    def hydrogen_view(view: str) -> Response:
        args = request.args
        state = (
            params.integer(args, "n", 1, 1, views.MAX_DISPLAY_PRINCIPAL),
            params.integer(args, "l", 0),
            params.integer(args, "m", 0, -1000, 1000),
            params.number(args, "z", 1.0),
            args.get("basis", "real"),
        )
        return orbital_view(view, engine.hydrogen_cloud, engine.hydrogen_isosurface, state)

    @app.get("/api/atoms/<int:atomic_number>")
    def atom_summary(atomic_number: int) -> Response:
        atom = solved_atom(atomic_number, request.args.get("model", "scf"))
        limit = params.number(request.args, "limit", 12.0)
        if not 0.1 <= limit <= 80:
            raise params.BadParameter("limit must lie between 0.1 and 80")
        return jsonify(atom.summary(limit))

    @app.get("/api/atoms/<int:atomic_number>/whole")
    def atom_cloud(atomic_number: int) -> Response:
        args = request.args
        atom = solved_atom(atomic_number, args.get("model", "scf"))
        points = params.integer(args, "points", 60_000)
        return binary(atom.cloud(args.get("filling", "averaged"), points, params.integer(args, "seed", 1)))

    @app.get("/api/atoms/<int:atomic_number>/<view>")
    def atom_orbital(atomic_number: int, view: str) -> Response:
        args = request.args
        atom = solved_atom(atomic_number, args.get("model", "scf"))
        state = (
            params.integer(args, "n", 1, 1, 7),
            params.integer(args, "l", 0, 0, 3),
            params.integer(args, "m", 0, -3, 3),
            args.get("basis", "real"),
        )
        return orbital_view(view, atom.orbital_cloud, atom.orbital_isosurface, state)

    def orbital_view(view, cloud, isosurface, state: tuple) -> Response:
        args = request.args
        if view == "cloud":
            return binary(cloud(*state, params.integer(args, "points", 60_000), params.integer(args, "seed", 1)))
        if view == "surface":
            cells = params.integer(args, "cells", 96, 24, 200)
            return binary(isosurface(*state, params.number(args, "probability", 0.9), cells))
        raise params.BadParameter("the view is either cloud or surface")

    return app


def main() -> None:
    from waitress import serve

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
    logging.getLogger("waitress.queue").setLevel(logging.ERROR)
    settings = load_settings()
    logging.info("open http://localhost:%d", settings.port)
    serve(create_app(settings), host=settings.host, port=settings.port, threads=settings.threads)


if __name__ == "__main__":
    main()
