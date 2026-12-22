use std::f64::consts::PI;

const RADIX_BITS: i32 = 480;

fn radix() -> f64 {
    2f64.powi(RADIX_BITS)
}

fn half_radix() -> f64 {
    2f64.powi(RADIX_BITS / 2)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LegendreSample {
    pub value: f64,
    pub theta_derivative: f64,
    pub value_over_sine: f64,
}

#[derive(Clone, Copy, Debug)]
struct Scaled {
    mantissa: f64,
    exponent: i32,
}

impl Scaled {
    fn to_f64(self) -> f64 {
        match self.exponent {
            0 => self.mantissa,
            -1 => self.mantissa * 2f64.powi(-RADIX_BITS),
            _ => 0.0,
        }
    }
}

fn scaled_power(base: f64, exponent: u32) -> Scaled {
    let shrink_limit = 1.0 / half_radix();
    let grow = radix();
    let mut mantissa = 1.0;
    let mut scale = 0;
    for _ in 0..exponent {
        mantissa *= base;
        if mantissa < shrink_limit {
            if mantissa == 0.0 {
                return Scaled { mantissa: 0.0, exponent: 0 };
            }
            mantissa *= grow;
            scale -= 1;
        }
    }
    Scaled { mantissa, exponent: scale }
}

#[derive(Clone, Debug)]
pub struct Legendre {
    degree: u32,
    order: u32,
    seed: f64,
    steps: Vec<(f64, f64)>,
    lowering: f64,
}

impl Legendre {
    pub fn new(degree: u32, order: u32) -> Self {
        assert!(order <= degree);
        let m = f64::from(order);
        let seed = (1..=order).fold((0.25 / PI).sqrt(), |product, k| {
            let k = f64::from(k);
            product * ((2.0 * k + 1.0) / (2.0 * k)).sqrt()
        });
        let steps = (order + 1..=degree)
            .map(|l| {
                let l = f64::from(l);
                let gap = (l - m) * (l + m);
                let forward = ((2.0 * l - 1.0) * (2.0 * l + 1.0) / gap).sqrt();
                let back = if l - m < 1.5 {
                    0.0
                } else {
                    ((2.0 * l + 1.0) * (l - 1.0 - m) * (l - 1.0 + m) / ((2.0 * l - 3.0) * gap)).sqrt()
                };
                (forward, back)
            })
            .collect();
        let l = f64::from(degree);
        let lowering =
            if degree > order { ((2.0 * l + 1.0) / (2.0 * l - 1.0) * (l - m) * (l + m)).sqrt() } else { 0.0 };
        Self { degree, order, seed, steps, lowering }
    }

    pub fn degree(&self) -> u32 {
        self.degree
    }

    pub fn order(&self) -> u32 {
        self.order
    }

    pub fn sample(&self, theta: f64) -> LegendreSample {
        let (sine, cosine) = theta.sin_cos();
        self.sample_at(cosine, sine)
    }

    pub fn sample_at(&self, cosine: f64, sine: f64) -> LegendreSample {
        let l = f64::from(self.degree);
        if self.order == 0 {
            let (current, _) = self.climb(cosine, Scaled { mantissa: self.seed, exponent: 0 });
            let derivative = if self.degree == 0 {
                0.0
            } else {
                -(l * (l + 1.0)).sqrt() * Legendre::new(self.degree, 1).sample_at(cosine, sine).value
            };
            return LegendreSample { value: current, theta_derivative: derivative, value_over_sine: 0.0 };
        }
        let power = scaled_power(sine, self.order - 1);
        let start = Scaled { mantissa: power.mantissa * self.seed, exponent: power.exponent };
        let (current, previous) = self.climb(cosine, start);
        LegendreSample {
            value: current * sine,
            theta_derivative: l * cosine * current - self.lowering * previous,
            value_over_sine: current,
        }
    }

    fn climb(&self, cosine: f64, start: Scaled) -> (f64, f64) {
        let upper = half_radix();
        let shrink = 1.0 / radix();
        let mut current = start.mantissa;
        let mut previous = 0.0;
        let mut exponent = start.exponent;
        for &(forward, back) in &self.steps {
            let next = forward * cosine * current - back * previous;
            previous = current;
            current = next;
            if exponent < 0 && current.abs() > upper {
                current *= shrink;
                previous *= shrink;
                exponent += 1;
            }
        }
        (Scaled { mantissa: current, exponent }.to_f64(), Scaled { mantissa: previous, exponent }.to_f64())
    }
}
