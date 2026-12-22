from __future__ import annotations

import json
import urllib.error
import urllib.request

from web.config import load_settings
from web.live import AGENT_HEADER
from web.views import View

TIMEOUT = 2.0


class Page:
    def __init__(self, address: str | None = None) -> None:
        settings = load_settings()
        self.address = address or f"http://127.0.0.1:{settings.port}"
        self.public = settings.public_url or f"http://localhost:{settings.port}"
        self._opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def link(self, view: View) -> str:
        return f"{self.public}/#{view.link()}"

    def show(self, view: View, action: str) -> str:
        body = json.dumps({"link": view.link(), "action": action}).encode()
        headers = {"Content-Type": "application/json", AGENT_HEADER: "1"}
        request = urllib.request.Request(f"{self.address}/api/agent", body, headers)
        try:
            with self._opener.open(request, timeout=TIMEOUT):
                return "The open page now shows this view."
        except urllib.error.HTTPError as error:
            return f"The page refused the view (HTTP {error.code}). The link still opens it."
        except OSError:
            return "The page is not running, so nothing was shown there. The numbers and the image work without it."
