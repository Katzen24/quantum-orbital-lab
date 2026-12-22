use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct GaussLegendre {
    pub nodes: Vec<f64>,
    pub weights: Vec<f64>,
}

impl GaussLegendre {
    pub fn new(count: usize) -> Self {
        let mut nodes = vec![0.0; count];
        let mut weights = vec![0.0; count];
        let n = count as f64;
        for i in 0..count.div_ceil(2) {
            let mut x = (PI * (i as f64 + 0.75) / (n + 0.5)).cos();
            let mut slope = 1.0;
            for _ in 0..100 {
                let (value, derivative) = legendre_with_slope(count, x);
                slope = derivative;
                let step = value / derivative;
                x -= step;
                if step.abs() < 1e-16 {
                    slope = legendre_with_slope(count, x).1;
                    break;
                }
            }
            if count % 2 == 1 && i == count / 2 {
                x = 0.0;
                slope = legendre_with_slope(count, x).1;
            }
            let weight = 2.0 / ((1.0 - x * x) * slope * slope);
            nodes[i] = -x;
            nodes[count - 1 - i] = x;
            weights[i] = weight;
            weights[count - 1 - i] = weight;
        }
        Self { nodes, weights }
    }
}

fn legendre_with_slope(degree: usize, x: f64) -> (f64, f64) {
    let mut previous = 0.0;
    let mut current = 1.0;
    for k in 1..=degree {
        let k = k as f64;
        let next = ((2.0 * k - 1.0) * x * current - (k - 1.0) * previous) / k;
        previous = current;
        current = next;
    }
    let slope = degree as f64 * (x * current - previous) / (x * x - 1.0);
    (current, slope)
}
