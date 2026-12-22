from __future__ import annotations

from dataclasses import dataclass
from threading import Lock

AGENT_HEADER = "X-Orbital-Agent"


@dataclass(frozen=True)
class AgentView:
    version: int = 0
    link: str = ""
    action: str = ""


class AgentBoard:
    def __init__(self) -> None:
        self._lock = Lock()
        self._current = AgentView()

    def publish(self, link: str, action: str) -> AgentView:
        with self._lock:
            self._current = AgentView(self._current.version + 1, link, action)
            return self._current

    def current(self) -> AgentView:
        return self._current
