from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path

ENV_FILE = Path(__file__).resolve().parents[1] / ".env"


@dataclass(frozen=True)
class Settings:
    host: str
    port: int
    threads: int
    public_url: str
    computer_name: str = ""
    in_container: bool = False


def read_env_file(path: Path) -> dict[str, str]:
    if not path.is_file():
        return {}
    lines = (line.strip() for line in path.read_text(encoding="utf-8-sig").splitlines())
    pairs = (line.split("=", 1) for line in lines if "=" in line and not line.startswith("#"))
    return {key.strip(): value.strip().strip("\"'") for key, value in pairs}


def load_settings(path: Path = ENV_FILE) -> Settings:
    values = {**read_env_file(path), **os.environ}
    return Settings(
        host=values.get("HOST") or "0.0.0.0",
        port=int(values.get("PORT") or 8000),
        threads=int(values.get("THREADS") or 4),
        public_url=(values.get("PUBLIC_URL") or "").rstrip("/"),
        computer_name=values.get("COMPUTER_NAME") or "",
        in_container=values.get("IN_CONTAINER") == "true",
    )
