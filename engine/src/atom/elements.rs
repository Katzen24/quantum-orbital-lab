use std::fmt;

use crate::error::EngineError;

pub const MAX_ATOMIC_NUMBER: u32 = 118;
pub const FIRST_PREDICTED_CONFIGURATION: u32 = 103;

const NAMES: [(&str, &str); MAX_ATOMIC_NUMBER as usize] = [
    ("H", "Hydrogen"),
    ("He", "Helium"),
    ("Li", "Lithium"),
    ("Be", "Beryllium"),
    ("B", "Boron"),
    ("C", "Carbon"),
    ("N", "Nitrogen"),
    ("O", "Oxygen"),
    ("F", "Fluorine"),
    ("Ne", "Neon"),
    ("Na", "Sodium"),
    ("Mg", "Magnesium"),
    ("Al", "Aluminium"),
    ("Si", "Silicon"),
    ("P", "Phosphorus"),
    ("S", "Sulfur"),
    ("Cl", "Chlorine"),
    ("Ar", "Argon"),
    ("K", "Potassium"),
    ("Ca", "Calcium"),
    ("Sc", "Scandium"),
    ("Ti", "Titanium"),
    ("V", "Vanadium"),
    ("Cr", "Chromium"),
    ("Mn", "Manganese"),
    ("Fe", "Iron"),
    ("Co", "Cobalt"),
    ("Ni", "Nickel"),
    ("Cu", "Copper"),
    ("Zn", "Zinc"),
    ("Ga", "Gallium"),
    ("Ge", "Germanium"),
    ("As", "Arsenic"),
    ("Se", "Selenium"),
    ("Br", "Bromine"),
    ("Kr", "Krypton"),
    ("Rb", "Rubidium"),
    ("Sr", "Strontium"),
    ("Y", "Yttrium"),
    ("Zr", "Zirconium"),
    ("Nb", "Niobium"),
    ("Mo", "Molybdenum"),
    ("Tc", "Technetium"),
    ("Ru", "Ruthenium"),
    ("Rh", "Rhodium"),
    ("Pd", "Palladium"),
    ("Ag", "Silver"),
    ("Cd", "Cadmium"),
    ("In", "Indium"),
    ("Sn", "Tin"),
    ("Sb", "Antimony"),
    ("Te", "Tellurium"),
    ("I", "Iodine"),
    ("Xe", "Xenon"),
    ("Cs", "Caesium"),
    ("Ba", "Barium"),
    ("La", "Lanthanum"),
    ("Ce", "Cerium"),
    ("Pr", "Praseodymium"),
    ("Nd", "Neodymium"),
    ("Pm", "Promethium"),
    ("Sm", "Samarium"),
    ("Eu", "Europium"),
    ("Gd", "Gadolinium"),
    ("Tb", "Terbium"),
    ("Dy", "Dysprosium"),
    ("Ho", "Holmium"),
    ("Er", "Erbium"),
    ("Tm", "Thulium"),
    ("Yb", "Ytterbium"),
    ("Lu", "Lutetium"),
    ("Hf", "Hafnium"),
    ("Ta", "Tantalum"),
    ("W", "Tungsten"),
    ("Re", "Rhenium"),
    ("Os", "Osmium"),
    ("Ir", "Iridium"),
    ("Pt", "Platinum"),
    ("Au", "Gold"),
    ("Hg", "Mercury"),
    ("Tl", "Thallium"),
    ("Pb", "Lead"),
    ("Bi", "Bismuth"),
    ("Po", "Polonium"),
    ("At", "Astatine"),
    ("Rn", "Radon"),
    ("Fr", "Francium"),
    ("Ra", "Radium"),
    ("Ac", "Actinium"),
    ("Th", "Thorium"),
    ("Pa", "Protactinium"),
    ("U", "Uranium"),
    ("Np", "Neptunium"),
    ("Pu", "Plutonium"),
    ("Am", "Americium"),
    ("Cm", "Curium"),
    ("Bk", "Berkelium"),
    ("Cf", "Californium"),
    ("Es", "Einsteinium"),
    ("Fm", "Fermium"),
    ("Md", "Mendelevium"),
    ("No", "Nobelium"),
    ("Lr", "Lawrencium"),
    ("Rf", "Rutherfordium"),
    ("Db", "Dubnium"),
    ("Sg", "Seaborgium"),
    ("Bh", "Bohrium"),
    ("Hs", "Hassium"),
    ("Mt", "Meitnerium"),
    ("Ds", "Darmstadtium"),
    ("Rg", "Roentgenium"),
    ("Cn", "Copernicium"),
    ("Nh", "Nihonium"),
    ("Fl", "Flerovium"),
    ("Mc", "Moscovium"),
    ("Lv", "Livermorium"),
    ("Ts", "Tennessine"),
    ("Og", "Oganesson"),
];

const FILLING_ORDER: [(u32, u32); 19] = [
    (1, 0),
    (2, 0),
    (2, 1),
    (3, 0),
    (3, 1),
    (4, 0),
    (3, 2),
    (4, 1),
    (5, 0),
    (4, 2),
    (5, 1),
    (6, 0),
    (4, 3),
    (5, 2),
    (6, 1),
    (7, 0),
    (5, 3),
    (6, 2),
    (7, 1),
];

type Move = ((u32, u32), (u32, u32), u32);

const EXCEPTIONS: [(u32, Move); 20] = [
    (24, ((4, 0), (3, 2), 1)),
    (29, ((4, 0), (3, 2), 1)),
    (41, ((5, 0), (4, 2), 1)),
    (42, ((5, 0), (4, 2), 1)),
    (44, ((5, 0), (4, 2), 1)),
    (45, ((5, 0), (4, 2), 1)),
    (46, ((5, 0), (4, 2), 2)),
    (47, ((5, 0), (4, 2), 1)),
    (57, ((4, 3), (5, 2), 1)),
    (58, ((4, 3), (5, 2), 1)),
    (64, ((4, 3), (5, 2), 1)),
    (78, ((6, 0), (5, 2), 1)),
    (79, ((6, 0), (5, 2), 1)),
    (89, ((5, 3), (6, 2), 1)),
    (90, ((5, 3), (6, 2), 2)),
    (91, ((5, 3), (6, 2), 1)),
    (92, ((5, 3), (6, 2), 1)),
    (93, ((5, 3), (6, 2), 1)),
    (96, ((5, 3), (6, 2), 1)),
    (103, ((6, 2), (7, 1), 1)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subshell {
    pub n: u32,
    pub l: u32,
    pub electrons: u32,
}

impl Subshell {
    pub fn capacity(&self) -> u32 {
        4 * self.l + 2
    }

    pub fn orbital_occupations(&self) -> Vec<(i32, u32)> {
        let orbitals = 2 * self.l + 1;
        (0..orbitals)
            .map(|index| {
                let step = index.div_ceil(2) as i32;
                let m = if index % 2 == 1 { step } else { -step };
                let up = u32::from(self.electrons > index);
                let down = u32::from(self.electrons > orbitals + index);
                (m, up + down)
            })
            .collect()
    }
}

impl fmt::Display for Subshell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.n, ["s", "p", "d", "f"][self.l as usize])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub atomic_number: u32,
    pub symbol: &'static str,
    pub name: &'static str,
    pub subshells: Vec<Subshell>,
    pub irregular: bool,
}

impl Element {
    pub fn new(atomic_number: u32) -> Result<Self, EngineError> {
        if !(1..=MAX_ATOMIC_NUMBER).contains(&atomic_number) {
            return Err(EngineError::UnknownElement(atomic_number));
        }
        let (symbol, name) = NAMES[atomic_number as usize - 1];
        let mut remaining = atomic_number;
        let mut subshells = Vec::new();
        for (n, l) in FILLING_ORDER {
            let electrons = remaining.min(4 * l + 2);
            subshells.push(Subshell { n, l, electrons });
            remaining -= electrons;
        }
        let exception = EXCEPTIONS.iter().find(|(z, _)| *z == atomic_number);
        if let Some((_, (from, to, count))) = exception {
            for subshell in &mut subshells {
                if (subshell.n, subshell.l) == *from {
                    subshell.electrons -= count;
                }
                if (subshell.n, subshell.l) == *to {
                    subshell.electrons += count;
                }
            }
        }
        subshells.retain(|subshell| subshell.electrons > 0);
        subshells.sort_by_key(|subshell| (subshell.n, subshell.l));
        Ok(Self { atomic_number, symbol, name, subshells, irregular: exception.is_some() })
    }

    pub fn has_f_electrons(&self) -> bool {
        self.subshells.iter().any(|subshell| subshell.l == 3)
    }

    pub fn configuration(&self) -> String {
        let parts: Vec<String> =
            self.subshells.iter().map(|subshell| format!("{subshell}{}", subshell.electrons)).collect();
        parts.join(" ")
    }
}
