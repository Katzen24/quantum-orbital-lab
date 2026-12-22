use std::f64::consts::PI;

const A: f64 = 0.031_090_7;
const X0: f64 = -0.104_98;
const B: f64 = 3.727_44;
const C: f64 = 12.935_2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExchangeCorrelation {
    pub energy: f64,
    pub potential: f64,
}

pub fn local_density(density: f64) -> ExchangeCorrelation {
    if density < 1e-30 {
        return ExchangeCorrelation::default();
    }
    let exchange = -0.75 * (3.0 * density / PI).cbrt();
    let wigner_seitz = (3.0 / (4.0 * PI * density)).cbrt();
    let (correlation, slope) = vosko_wilk_nusair(wigner_seitz.sqrt());
    ExchangeCorrelation {
        energy: exchange + correlation,
        potential: 4.0 / 3.0 * exchange + correlation - wigner_seitz.sqrt() * slope / 6.0,
    }
}

fn vosko_wilk_nusair(x: f64) -> (f64, f64) {
    let q = (4.0 * C - B * B).sqrt();
    let poly = x * x + B * x + C;
    let poly0 = X0 * X0 + B * X0 + C;
    let angle = (q / (2.0 * x + B)).atan();
    let ratio = B * X0 / poly0;
    let energy = A
        * ((x * x / poly).ln() + 2.0 * B / q * angle
            - ratio * (((x - X0).powi(2) / poly).ln() + 2.0 * (B + 2.0 * X0) / q * angle));
    let bend = q * q + (2.0 * x + B).powi(2);
    let slope = A
        * (2.0 / x
            - (2.0 * x + B) / poly
            - 4.0 * B / bend
            - ratio * (2.0 / (x - X0) - (2.0 * x + B) / poly - 4.0 * (B + 2.0 * X0) / bend));
    (energy, slope)
}
