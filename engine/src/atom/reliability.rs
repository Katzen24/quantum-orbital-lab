use crate::atom::elements::{Element, FIRST_PREDICTED_CONFIGURATION};

pub const FINE_STRUCTURE: f64 = 7.297_352_564_3e-3;
pub const CAUTION_CONTRACTION: f64 = 0.05;
pub const UNRELIABLE_CONTRACTION: f64 = 0.10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Caution,
    Unreliable,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Caution => "caution",
            Self::Unreliable => "unreliable",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Assessment {
    pub level: Level,
    pub contraction: f64,
    pub reasons: Vec<String>,
}

pub fn relativistic_contraction(atomic_number: u32) -> f64 {
    let speed = f64::from(atomic_number) * FINE_STRUCTURE;
    1.0 - (1.0 - speed * speed).sqrt()
}

pub fn assess(element: &Element) -> Assessment {
    let contraction = relativistic_contraction(element.atomic_number);
    let level = if contraction >= UNRELIABLE_CONTRACTION || element.has_f_electrons() {
        Level::Unreliable
    } else if contraction >= CAUTION_CONTRACTION {
        Level::Caution
    } else {
        Level::Ok
    };
    let mut reasons = Vec::new();
    if contraction >= CAUTION_CONTRACTION {
        reasons.push(format!(
            "Relativity is left out. At Z = {} the innermost electrons move at about {:.0}% of the speed of light, and a \
             Bohr-model estimate makes the real 1s orbital about {:.0}% smaller than the one drawn here.",
            element.atomic_number,
            100.0 * f64::from(element.atomic_number) * FINE_STRUCTURE,
            100.0 * contraction,
        ));
    }
    if element.has_f_electrons() {
        reasons.push(
            "It has f electrons, which repel each other too strongly for the averaged field used here.".to_owned(),
        );
    }
    if level > Level::Ok && element.irregular {
        reasons.push(
            "Its configuration breaks the usual filling order, a sign of subshells with nearly equal energies that a \
             single configuration describes poorly."
                .to_owned(),
        );
    }
    if element.atomic_number >= FIRST_PREDICTED_CONFIGURATION {
        reasons.push("Its electron configuration is predicted by theory or uncertain, not firmly measured.".to_owned());
    }
    Assessment { level, contraction, reasons }
}
