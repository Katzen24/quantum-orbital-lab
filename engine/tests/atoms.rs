use orbital_engine::atom::elements::{Element, MAX_ATOMIC_NUMBER};
use orbital_engine::atom::reliability::{assess, relativistic_contraction, Level};
use orbital_engine::atom::view::{AtomView, Filling, Model};
use orbital_engine::atom::{slater, solve};
use orbital_engine::validation::atomic_energy_error;
use rayon::prelude::*;

type Levels = &'static [(u32, u32, f64)];

#[test]
fn total_energies_match_the_nist_tables() {
    assert!(atomic_energy_error().unwrap() < 2e-6);
}

#[test]
fn orbital_energies_match_the_nist_tables() {
    let tables: [(u32, Levels); 3] = [
        (18, &[(1, 0, -113.800134), (2, 0, -10.794172), (2, 1, -8.443439), (3, 0, -0.883384), (3, 1, -0.382330)]),
        (26, &[(1, 0, -254.225505), (3, 2, -0.295049), (4, 0, -0.197978)]),
        (92, &[(1, 0, -3689.355141), (4, 3, -15.027460), (5, 3, -0.366543), (6, 2, -0.143190), (7, 0, -0.130948)]),
    ];
    for (z, levels) in tables {
        let atom = solve(z).unwrap();
        for &(n, l, expected) in levels {
            let energy = atom.find(n, l).unwrap().energy;
            assert!((energy - expected).abs() < 2e-6, "Z={z} n={n} l={l}: {energy} vs {expected}");
        }
    }
}

#[test]
fn every_element_converges_and_keeps_its_electrons() {
    (1..=MAX_ATOMIC_NUMBER).into_par_iter().for_each(|z| {
        let atom = solve(z).unwrap();
        let electrons: f64 = atom
            .subshells
            .iter()
            .map(|s| f64::from(s.subshell.electrons) * atom.mesh.integrate(|i| s.reduced[i].powi(2)))
            .sum();
        assert!((electrons - f64::from(z)).abs() < 1e-8, "Z={z}: {electrons}");
        assert!(atom.subshells.iter().all(|s| s.energy < 0.0), "Z={z}");
    });
}

#[test]
fn configurations_add_up_and_cover_the_known_exceptions() {
    for z in 1..=MAX_ATOMIC_NUMBER {
        let element = Element::new(z).unwrap();
        assert_eq!(element.subshells.iter().map(|s| s.electrons).sum::<u32>(), z);
        assert!(element.subshells.iter().all(|s| s.electrons <= s.capacity()));
    }
    let ending = |z: u32| Element::new(z).unwrap().configuration();
    assert_eq!(ending(24), "1s2 2s2 2p6 3s2 3p6 3d5 4s1");
    assert!(ending(46).ends_with("4p6 4d10"));
    assert!(ending(79).ends_with("4f14 5s2 5p6 5d10 6s1"));
    assert!(ending(92).ends_with("5f3 6s2 6p6 6d1 7s2"));
    assert!(ending(103).ends_with("5f14 6s2 6p6 7s2 7p1"));
    assert!(Element::new(0).is_err() && Element::new(119).is_err());
}

#[test]
fn hund_filling_singly_occupies_before_pairing() {
    let nitrogen = Element::new(7).unwrap();
    let oxygen = Element::new(8).unwrap();
    assert_eq!(nitrogen.subshells[2].orbital_occupations(), vec![(0, 1), (1, 1), (-1, 1)]);
    assert_eq!(oxygen.subshells[2].orbital_occupations(), vec![(0, 2), (1, 1), (-1, 1)]);
}

#[test]
fn slater_charges_match_the_textbook_examples() {
    let zinc = Element::new(30).unwrap();
    let charge = |n: u32, l: u32| {
        let subshell = zinc.subshells.iter().find(|s| s.n == n && s.l == l).unwrap();
        slater::effective_charge(&zinc, subshell)
    };
    assert!((charge(1, 0) - 29.70).abs() < 1e-12);
    assert!((charge(2, 1) - 25.85).abs() < 1e-12);
    assert!((charge(3, 1) - 18.75).abs() < 1e-12);
    assert!((charge(3, 2) - 8.85).abs() < 1e-12);
    assert!((charge(4, 0) - 4.35).abs() < 1e-12);
}

#[test]
fn warnings_start_at_the_documented_elements() {
    let level = |z: u32| assess(&Element::new(z).unwrap()).level;
    let first = |wanted: Level| (1..=MAX_ATOMIC_NUMBER).find(|&z| level(z) >= wanted);
    assert_eq!(first(Level::Caution), Some(43));
    assert_eq!(first(Level::Unreliable), Some(58));
    assert!((58..=MAX_ATOMIC_NUMBER).all(|z| level(z) == Level::Unreliable));
    assert!(relativistic_contraction(59) < 0.10 && relativistic_contraction(60) >= 0.10);
    assert_eq!(assess(&Element::new(79).unwrap()).reasons.len(), 3);
    assert_eq!(assess(&Element::new(118).unwrap()).reasons.len(), 3);
    assert!(assess(&Element::new(24).unwrap()).reasons.is_empty());
}

#[test]
fn atom_cloud_counts_electrons_per_subshell() {
    let argon = AtomView::build(18, Model::SelfConsistent).unwrap();
    for filling in [Filling::Averaged, Filling::Orbitals] {
        let cloud = argon.cloud(filling, 180_000, 3).unwrap();
        for (index, view) in argon.subshells.iter().enumerate() {
            let count = cloud.subshell.iter().filter(|&&s| s as usize == index).count() as f64;
            let expected = 10_000.0 * f64::from(view.subshell.electrons);
            assert!((count / expected - 1.0).abs() < 0.04, "{}: {count} vs {expected}", view.subshell);
        }
    }
}
