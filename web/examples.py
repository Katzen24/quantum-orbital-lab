from __future__ import annotations

from math import sqrt
from urllib.parse import parse_qsl


def mix(*terms: tuple[int, int, float]) -> str:
    return ";".join(f"{degree},{order},{round(amplitude, 10)},0" for degree, order, amplitude in terms)


CUBIC = mix((4, 0, sqrt(7 / 12)), (4, 4, sqrt(5 / 12)))
ICOSAHEDRAL = mix((6, 0, sqrt(11) / 5), (6, 5, -sqrt(14) / 5))
HYBRID = mix((0, 0, 0.5), (1, 0, sqrt(3) / 2))

EXAMPLES = [
    ("flower", "Flower", "Eight petals, the shape of l = 3 and m = 2.", "mode=harmonics"),
    ("ring", "Ring", "Two lobes and a ring, the shape of l = 2 and m = 0.", "mode=harmonics&terms=2,0,1,0"),
    ("cube", "Cube", "The only l = 4 mix that looks the same along x, y and z.", f"mode=harmonics&terms={CUBIC}"),
    (
        "football",
        "Football",
        "Twelve bumps at the corners of an icosahedron, as in many viruses.",
        f"mode=harmonics&terms={ICOSAHEDRAL}&shape=relief",
    ),
    (
        "hybrid",
        "Hybrid",
        "An s and a p shape added: one side grows.",
        f"mode=harmonics&terms={HYBRID}",
    ),
    (
        "ripples",
        "Ripples",
        "l = 30: fifteen zero lines through the poles and fifteen around.",
        "mode=harmonics&terms=30,15,1,0&shape=relief&relief=0.2",
    ),
    ("ground", "1s", "Hydrogen at rest, the most common atom in the universe.", "mode=hydrogen&n=1&l=0"),
    ("dumbbell", "2p", "The dumbbell of chemistry books.", "mode=hydrogen&n=2&l=1&view=surface"),
    ("onion", "3s, cut", "Three layers with empty spheres between them.", "mode=hydrogen&n=3&l=0&cut=true"),
    ("nested", "4d, cut", "A small copy of the shape hides inside the big one.", "mode=hydrogen&n=4&l=2&cut=true"),
    ("eight", "4f", "Eight lobes, one towards each corner of a cube.", "mode=hydrogen&n=4&l=3&m=-2&view=surface"),
    (
        "orbit",
        "Giant ring",
        "n = 10 with the largest l and m: the closest a cloud gets to an orbit.",
        "mode=hydrogen&n=10&l=9&m=9&basis=complex",
    ),
    ("neon", "Neon", "Two full shells. That is why neon does not react.", "mode=atoms&z=10"),
    ("carbon", "Carbon", "Four electrons in the outer shell, the basis of life.", "mode=atoms&z=6&filling=orbitals"),
    ("iron", "Iron 3d", "One of the orbitals that make iron magnetic.", "mode=atoms&z=26&target=3d&m=2&cut=false"),
    ("krypton", "Krypton", "Four shells, cut open like an onion.", "mode=atoms&z=36&points=150000"),
    ("gold", "Gold", "Too heavy for this model. Read the warning.", "mode=atoms&z=79&points=150000"),
    ("oganesson", "Oganesson", "The heaviest element known, and the least reliable.", "mode=atoms&z=118&points=150000"),
]


def example_params(link: str) -> dict[str, str]:
    return dict(parse_qsl(link))


def example_list() -> list[dict[str, str]]:
    return [{"id": name, "title": title, "note": note, "link": link} for name, title, note, link in EXAMPLES]
