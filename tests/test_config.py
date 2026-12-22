from __future__ import annotations

from pathlib import Path

import pytest

from web.config import load_settings


def test_shell_variables_win_over_the_env_file(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("HOST", "PORT", "THREADS", "PUBLIC_URL"):
        monkeypatch.delenv(name, raising=False)
    env = tmp_path / ".env"
    env.write_text("# comment\nPORT=9001\nTHREADS = '2'\nPUBLIC_URL=http://192.168.1.20:9001/\n", encoding="utf-8")
    assert load_settings(env).port == 9001
    assert load_settings(env).threads == 2
    assert load_settings(env).public_url == "http://192.168.1.20:9001"
    monkeypatch.setenv("PORT", "9100")
    assert load_settings(env).port == 9100
    assert load_settings(tmp_path / "missing").host == "0.0.0.0"
