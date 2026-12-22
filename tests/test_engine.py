from __future__ import annotations

import math

import orbital_engine as engine
import pytest
from scipy.integrate import quad
from scipy.special import sph_harm_y


@pytest.mark.parametrize(("degree", "order"), [(0, 0), (1, -1), (3, 2), (7, -5), (25, 11), (60, 60), (80, -3)])
def test_complex_harmonics_agree_with_scipy(degree: int, order: int) -> None:
    for theta, phi in [(0.3, 0.1), (1.2, 2.5), (2.9, 5.7)]:
        re, im = engine.harmonic_value([(degree, order, 1.0, 0.0)], "complex", theta, phi)
        expected = sph_harm_y(degree, order, theta, phi)
        assert abs(complex(re, im) - expected) < 1e-12


@pytest.mark.parametrize(("n", "l"), [(1, 0), (2, 1), (5, 2), (9, 0)])
def test_radial_functions_are_normalised_according_to_scipy(n: int, l: int) -> None:
    norm, _ = quad(lambda r: (r * engine.hydrogen_radial(n, l, 1.0, r)) ** 2, 0, 5 * n * n + 40, limit=400)
    assert norm == pytest.approx(1.0, abs=1e-9)


def test_hydrogen_facts_use_the_rydberg_energy() -> None:
    facts = engine.hydrogen_facts(3, 1, 2.0)
    assert facts["energy_hartree"] == pytest.approx(-4 / 18)
    assert facts["energy_ev"] == pytest.approx(-6.0470, abs=1e-4)
    assert (facts["radial_nodes"], facts["angular_nodes"], facts["degeneracy"]) == (1, 1, 18)


def test_every_check_of_the_accuracy_report_passes() -> None:
    report = engine.validate()
    assert len(report) == 8
    assert all(check["passes"] for check in report), report


def test_atom_curves_hold_every_electron() -> None:
    summary = engine.Atom(18, "scf").summary(14.0)
    radii = summary["radii"]
    total = [sum(values) for values in zip(*(s["density"] for s in summary["subshells"]), strict=True)]
    electrons = sum(0.5 * (radii[i + 1] - radii[i]) * (total[i + 1] + total[i]) for i in range(len(radii) - 1))
    assert electrons == pytest.approx(18, abs=0.05)
    assert math.isclose(summary["energies"]["total"], -525.946195, abs_tol=2e-6)
