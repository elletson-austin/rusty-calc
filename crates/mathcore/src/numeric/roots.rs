//! Every complex root of a polynomial, numerically (I3c2): the roots a `rootsum` sums over,
//! and the roots in x of the polynomials its logs take. Durand–Kerner (Weierstrass's
//! method): all roots at once, each moved by p(zᵢ)/Π(zᵢ − zⱼ) until none moves, then each
//! polished by Newton's method on p itself. Converges for square-free polynomials from the
//! usual start, points on a circle the size of the roots, turned so none is real.
//!
//! Bounded: at most `MAX_ROOT_ROUNDS` rounds and `MAX_ROOTS_DEGREE`; `None` past either
//! (the caller says the sum can't be evaluated).

use crate::numeric::complex::Complex;

/// The highest degree whose roots are found.
pub const MAX_ROOTS_DEGREE: usize = 64;

/// The most rounds of Durand–Kerner: degree 64 takes about 100 from this start.
const MAX_ROOT_ROUNDS: usize = 1_000;

/// The roots of Σ cₖ·zᵏ (coefficients lowest power first; the last not 0), each as often as
/// it's a root. `None` for a degree past `MAX_ROOTS_DEGREE`, a zero lead, or no convergence.
pub(crate) fn roots(coefficients: &[Complex<f64>]) -> Option<Vec<Complex<f64>>> {
    let lead = *coefficients.last()?;
    if lead.abs() == 0.0 || coefficients.len() > MAX_ROOTS_DEGREE + 1 {
        return None;
    }
    // monic
    let p: Vec<Complex<f64>> = coefficients.iter().map(|&c| c / lead).collect();
    let n = p.len() - 1;
    if n == 0 {
        return Some(Vec::new());
    }
    // every root has |z| below 1 + max|cₖ| (Cauchy's bound); start on a circle inside it
    let radius = 1.0 + p[..n].iter().map(|c| c.abs()).fold(0.0, f64::max);
    let mut z: Vec<Complex<f64>> = (0..n)
        .map(|k| {
            let angle = std::f64::consts::TAU * (k as f64 + 0.25) / n as f64 + 0.4;
            Complex::new(0.5 * radius * angle.cos(), 0.5 * radius * angle.sin())
        })
        .collect();
    // done when no root moves by more than rounding; close roots (0.3 ± 0.0004i) level off
    // a little above it, so a step that small after the last round is accepted too
    let mut largest_step = f64::INFINITY;
    for _ in 0..MAX_ROOT_ROUNDS {
        largest_step = 0.0;
        for i in 0..n {
            let mut denominator = Complex::new(1.0, 0.0);
            for j in 0..n {
                if j != i {
                    denominator = denominator * (z[i] - z[j]);
                }
            }
            let step = eval(&p, z[i]) / denominator;
            z[i] = z[i] - step;
            largest_step = largest_step.max(step.abs());
        }
        if !largest_step.is_finite() {
            return None;
        }
        if largest_step <= 1e-14 * radius {
            break;
        }
    }
    if largest_step > 1e-8 * radius {
        return None;
    }
    // Newton on p itself: a few steps take each root to the last bits
    let dp: Vec<Complex<f64>> = (1..=n).map(|k| p[k] * Complex::new(k as f64, 0.0)).collect();
    for root in &mut z {
        for _ in 0..3 {
            let slope = eval(&dp, *root);
            if slope.abs() == 0.0 {
                break;
            }
            *root = *root - eval(&p, *root) / slope;
        }
    }
    Some(z)
}

/// p(z) by Horner's rule.
fn eval(p: &[Complex<f64>], z: Complex<f64>) -> Complex<f64> {
    p.iter().rev().fold(Complex::new(0.0, 0.0), |acc, &c| acc * z + c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real(cs: &[f64]) -> Vec<Complex<f64>> {
        cs.iter().map(|&c| Complex::new(c, 0.0)).collect()
    }

    #[test]
    fn roots_of_known_polynomials() {
        // z² + 1: ±i
        let mut r = roots(&real(&[1.0, 0.0, 1.0])).unwrap();
        r.sort_by(|a, b| a.im.total_cmp(&b.im));
        assert!((r[0].im + 1.0).abs() < 1e-15 && r[0].re.abs() < 1e-15, "{r:?}");
        assert!((r[1].im - 1.0).abs() < 1e-15 && r[1].re.abs() < 1e-15, "{r:?}");
        // z³ + z + 1: one real root near −0.6823278038280193
        let r = roots(&real(&[1.0, 1.0, 0.0, 1.0])).unwrap();
        let real_root = r.iter().find(|z| z.im.abs() < 1e-12).unwrap();
        assert!((real_root.re + 0.682_327_803_828_019_3).abs() < 1e-15, "{r:?}");
        // the roots of unity of degree 64: every one a root, to the last bits
        let mut unity = vec![Complex::new(0.0, 0.0); 65];
        unity[0] = Complex::new(-1.0, 0.0);
        unity[64] = Complex::new(1.0, 0.0);
        let r = roots(&unity).unwrap();
        assert_eq!(r.len(), 64);
        for z in r {
            assert!((z.abs() - 1.0).abs() < 1e-13, "{z:?}");
        }
        assert!(roots(&vec![Complex::new(1.0, 0.0); 66]).is_none(), "past MAX_ROOTS_DEGREE");
    }
}
