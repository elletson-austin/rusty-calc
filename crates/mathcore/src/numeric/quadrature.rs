//! Gauss–Legendre quadrature: ∫ from -1 to 1 of f ≈ Σ wᵢ f(xᵢ).
//!
//! With n nodes it's exact for polynomials up to degree 2n − 1, and very accurate for
//! smooth functions. The nodes are the roots of the Legendre polynomial Pₙ.

use std::sync::LazyLock;

/// Number of nodes `integrate()` uses (the same as the Python version).
pub const NODE_COUNT: usize = 64;

/// The 64-node rule, worked out once on first use. It's a constant table, not state.
pub static GAUSS_LEGENDRE_64: LazyLock<Rule> = LazyLock::new(|| gauss_legendre(NODE_COUNT));

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub nodes: Vec<f64>,
    pub weights: Vec<f64>,
}

/// A range with an infinite end, as a finite one: the change of variable for the 64-node rule.
/// The rule's node `x` in (-1, 1) stands for `offset` past the finite end (or past 0, when
/// both ends are infinite), and its weight is times `jacobian`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unbounded {
    /// [a, ∞): t = a + (1 - s)/s, s = (x + 1)/2.
    Above,
    /// (-∞, b]: t = b - (1 - s)/s.
    Below,
    /// (-∞, ∞): t = x/(1 - x²).
    Line,
}

impl Unbounded {
    /// `(offset, jacobian)` at the node `x`: t = base + offset, dt = jacobian·dx.
    #[must_use]
    pub(crate) fn at(self, x: f64) -> (f64, f64) {
        let s = 0.5 * (x + 1.0);
        match self {
            Unbounded::Above => ((1.0 - s) / s, 0.5 / (s * s)),
            Unbounded::Below => (-(1.0 - s) / s, 0.5 / (s * s)),
            Unbounded::Line => {
                let rest = (1.0 - x) * (1.0 + x);
                (x / rest, (1.0 + x * x) / (rest * rest))
            }
        }
    }
}

/// The n-node rule on [-1, 1], with each root of Pₙ found by Newton's method.
#[must_use]
pub fn gauss_legendre(n: usize) -> Rule {
    let mut nodes = Vec::with_capacity(n);
    let mut weights = Vec::with_capacity(n);
    let nf = n as f64;
    for i in 0..n {
        // a good first guess for the i-th root (Tricomi's approximation)
        let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (nf + 0.5)).cos();
        for _ in 0..100 {
            let (p, dp) = legendre(n, x);
            let step = p / dp;
            x -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        let (_, dp) = legendre(n, x);
        nodes.push(x);
        weights.push(2.0 / ((1.0 - x * x) * dp * dp));
    }
    Rule { nodes, weights }
}

/// Pₙ(x) and Pₙ'(x), from the three-term recurrence.
fn legendre(n: usize, x: f64) -> (f64, f64) {
    let (mut prev, mut p) = (1.0, x); // P₀, P₁
    for k in 2..=n {
        let k = k as f64;
        (prev, p) = (p, ((2.0 * k - 1.0) * x * p - (k - 1.0) * prev) / k);
    }
    let derivative = n as f64 * (x * p - prev) / (x * x - 1.0);
    (p, derivative)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integrate(rule: &Rule, f: impl Fn(f64) -> f64) -> f64 {
        rule.nodes.iter().zip(&rule.weights).map(|(x, w)| w * f(*x)).sum()
    }

    #[test]
    fn weights_add_up_to_the_interval_length() {
        let total: f64 = GAUSS_LEGENDRE_64.weights.iter().sum();
        assert!((total - 2.0).abs() < 1e-13, "{total}");
    }

    #[test]
    fn nodes_are_distinct_and_inside_the_interval() {
        let mut nodes = GAUSS_LEGENDRE_64.nodes.clone();
        nodes.sort_by(f64::total_cmp);
        assert!(nodes.windows(2).all(|w| w[0] < w[1]));
        assert!(nodes.iter().all(|x| x.abs() < 1.0));
    }

    #[test]
    fn exact_for_high_degree_polynomials() {
        // ∫_{-1}^{1} x^126 dx = 2/127, and odd powers integrate to 0
        let even = integrate(&GAUSS_LEGENDRE_64, |x| x.powi(126));
        assert!((even - 2.0 / 127.0).abs() < 1e-13, "{even}");
        let odd = integrate(&GAUSS_LEGENDRE_64, |x| x.powi(127));
        assert!(odd.abs() < 1e-13, "{odd}");
    }

    #[test]
    fn small_rules_match_known_values() {
        let rule = gauss_legendre(2); // nodes ±1/√3, weights 1
        let mut nodes = rule.nodes.clone();
        nodes.sort_by(f64::total_cmp);
        assert!((nodes[1] - 1.0 / 3f64.sqrt()).abs() < 1e-15);
        assert!(rule.weights.iter().all(|w| (w - 1.0).abs() < 1e-14));
    }
}
