from __future__ import annotations

import ast
import re
from html.parser import HTMLParser
from pathlib import Path

import orbital_engine as engine
import pytest

from web.app import create_app
from web.examples import example_list
from web.translations import translations
from web.views import element_list

SCRIPTS = Path(__file__).resolve().parents[1] / "web" / "static" / "js"
LITERAL = r'"(?:[^"\\]|\\.)*"'
SAME_IN_SPANISH = {"English", "Español", "PNG", "GLB", "STL", "Claude Code", "Claude Desktop", "1s", "2p", "4f"}


class Words(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.found: set[str] = set()
        self.skipping = 0

    def handle_starttag(self, tag: str, attributes: list) -> None:
        self.skipping += tag in ("script", "style", "pre", "code")
        self.found |= {value for name, value in attributes if name in ("aria-label", "title", "alt") and value}

    def handle_endtag(self, tag: str) -> None:
        self.skipping -= tag in ("script", "style", "pre", "code")

    def handle_data(self, data: str) -> None:
        if not self.skipping:
            self.found.add(" ".join(data.split()))


def script_phrases() -> set[str]:
    found = set()
    for path in SCRIPTS.glob("*.js"):
        text = path.read_text(encoding="utf-8")
        found |= {ast.literal_eval(match) for match in re.findall(rf"\bt\(\s*({LITERAL})", text)}
        for pair in re.findall(rf"\btn\([^\"]*?({LITERAL}),\s*({LITERAL})", text):
            found |= {ast.literal_eval(match) for match in pair}
        if path.name == "lessons.js":
            data = text[: text.index("export class")]
            found |= {ast.literal_eval(match) for match in re.findall(rf"title: ({LITERAL})", data)}
            found |= {ast.literal_eval(match) for match in re.findall(rf"^\s+({LITERAL}),$", data, re.M)}
            found |= {ast.literal_eval(match) for match in re.findall(rf"\[({LITERAL}), \"mode", data)}
    return found


def page_phrases() -> set[str]:
    words = Words()
    words.feed(create_app().test_client().get("/").text)
    return {text for text in words.found if re.search(r"[A-Za-z]{2}", text)} | {"Quantum Orbital Lab"}


def data_phrases() -> set[str]:
    examples = {text for example in example_list() for text in (example["title"], example["note"])}
    return examples | {element["name"] for element in element_list()} | {check["group"] for check in engine.validate()}


@pytest.mark.parametrize("source", [script_phrases, page_phrases, data_phrases])
def test_every_phrase_has_a_spanish_version(source) -> None:
    missing = source() - translations()["es"]["phrases"].keys() - SAME_IN_SPANISH
    assert not missing, sorted(missing)


def test_sentences_from_the_engine_have_a_spanish_version() -> None:
    spanish = translations()["es"]
    rules = [re.compile(pattern) for pattern, _ in spanish["patterns"]]
    sentences = {reason for element in element_list() for reason in element["reasons"]}
    sentences |= {check["name"] for check in engine.validate()}
    missing = {
        text for text in sentences if text not in spanish["phrases"] and not any(r.fullmatch(text) for r in rules)
    }
    assert not missing, sorted(missing)


def test_translations_keep_placeholders_and_formulas() -> None:
    for english, spanish in translations()["es"]["phrases"].items():
        assert set(re.findall(r"\{\w+\}", english)) == set(re.findall(r"\{\w+\}", spanish)), english
        assert sorted(re.findall(r"\$[^$]+\$", english)) == sorted(re.findall(r"\$[^$]+\$", spanish)), english
