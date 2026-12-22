from __future__ import annotations

import json
from pathlib import Path

from mpmath import mp, mpf

TARGET = Path(__file__).resolve().parents[1] / "engine" / "tests" / "reference_values.json"

HARMONICS = [
    (0, 0),
    (1, 0),
    (1, 1),
    (2, 1),
    (3, 2),
    (5, 5),
    (10, 3),
    (40, 17),
    (100, 0),
    (100, 60),
    (400, 250),
    (1000, 1),
    (1000, 900),
    (2000, 0),
    (2000, 1200),
    (2000, 2000),
]
ANGLES = [0.001, 0.2, 0.9, 1.5, 2.2, 3.1]
RADIALS = [(1, 0), (2, 0), (2, 1), (3, 1), (4, 3), (7, 2), (12, 5), (30, 0), (60, 20), (60, 59)]
FRACTIONS = [0.01, 0.1, 0.35, 0.7, 1.0]


def hypergeometric_polynomial(degree: int, b: int, c: int, x: mpf) -> mpf:
    total = term = mpf(1)
    for k in range(degree):
        term *= mpf((k - degree) * (b + k)) / ((c + k) * (k + 1)) * x
        total += term
    return total


def legendre(degree: int, order: int, theta: float) -> mpf:
    angle = mpf(theta)
    norm = mp.sqrt((2 * degree + 1) / (4 * mp.pi) * mp.factorial(degree + order) / mp.factorial(degree - order))
    power = (mp.sin(angle) / 2) ** order / mp.factorial(order)
    return (
        norm * power * hypergeometric_polynomial(degree - order, degree + order + 1, order + 1, mp.sin(angle / 2) ** 2)
    )


def radial(n: int, l: int, r: float) -> mpf:
    rho = 2 * mpf(r) / n
    degree = n - l - 1
    norm = mp.sqrt((mpf(2) / n) ** 3 * mp.factorial(degree) / (2 * n * mp.factorial(n + l)))
    total = mpf(0)
    for k in range(degree + 1):
        total += (-1) ** k * mp.binomial(n + l, degree - k) * rho**k / mp.factorial(k)
    return norm * mp.exp(-rho / 2) * rho**l * total


def main() -> None:
    mp.dps = 1800
    harmonics = [
        {"degree": degree, "order": order, "theta": theta, "value": float(legendre(degree, order, theta))}
        for degree, order in HARMONICS
        for theta in ANGLES
    ]
    mp.dps = 120
    radials = [
        {"n": n, "l": l, "r": fraction * 2 * n * n, "value": float(radial(n, l, fraction * 2 * n * n))}
        for n, l in RADIALS
        for fraction in FRACTIONS
    ]
    TARGET.write_text(json.dumps({"harmonics": harmonics, "radials": radials}, indent=1) + "\n")
    print(f"wrote {len(harmonics)} harmonic and {len(radials)} radial values to {TARGET}")


if __name__ == "__main__":
    main()
