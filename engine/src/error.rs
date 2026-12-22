use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum EngineError {
    #[error("degree {degree} is above the limit of {limit}")]
    DegreeTooHigh { degree: u32, limit: u32 },
    #[error("order {order} must lie between -{degree} and {degree}")]
    OrderOutOfRange { degree: u32, order: i32 },
    #[error("a superposition needs at least one harmonic")]
    NoTerms,
    #[error("the harmonics cancel each other, so there is nothing to draw")]
    ZeroFunction,
    #[error("phases only apply to the complex basis")]
    PhaseInRealBasis,
    #[error("{0} must be a finite number")]
    NotFinite(&'static str),
    #[error("principal quantum number {n} must lie between 1 and {limit}")]
    PrincipalOutOfRange { n: u32, limit: u32 },
    #[error("l = {l} must be smaller than n = {n}")]
    AngularOutOfRange { n: u32, l: u32 },
    #[error("nuclear charge {charge} must lie between {low} and {high}")]
    ChargeOutOfRange { charge: f64, low: f64, high: f64 },
    #[error("element {0} is outside the supported range, hydrogen to krypton")]
    UnknownElement(u32),
    #[error("subshell {0} is not occupied in this atom")]
    EmptySubshell(String),
    #[error("the self-consistent field did not converge for Z = {0}")]
    NotConverged(u32),
    #[error("{name} must lie between {low} and {high}")]
    ParameterOutOfRange { name: &'static str, low: f64, high: f64 },
    #[error("a cloud of points has no surface to export, choose a surface view")]
    NoSurface,
    #[error("unknown {kind} '{value}'")]
    UnknownOption { kind: &'static str, value: String },
}

pub fn check_range(name: &'static str, value: f64, low: f64, high: f64) -> Result<(), EngineError> {
    if value.is_finite() && (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(EngineError::ParameterOutOfRange { name, low, high })
    }
}
