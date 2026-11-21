//! Special functions, as plain `f64 → f64` maps: gamma, its logarithm, digamma and
//! polygamma. Written here (mathcore has no dependencies) from textbook formulas:
//!
//! - Γ(x): the Lanczos approximation (g = 7, 9 terms) for x ≥ ½, and the reflection
//!   formula Γ(x)·Γ(1 − x) = π / sin(πx) below that.
//! - ψ(x) = Γ′(x)/Γ(x) and ψ⁽ⁿ⁾(x): move x up with ψ⁽ⁿ⁾(x) = ψ⁽ⁿ⁾(x + 1) − (−1)ⁿ n!/xⁿ⁺¹
//!   until it's large, then use the asymptotic series (Bernoulli numbers B₂ … B₂₀). Below
//!   x = ½ a reflection formula, so no loop runs more than 20 + n steps.
//!
//! Each is accurate to about 1e-13 relative (Γ to 1e-12 near where it overflows, x ≈ 170).
//! The reflection formulas take sin(πx) and tan(πx) of x reduced first, which is exact.
//! Poles (x = 0, −1, −2, …) are undefined: NaN, so curves break there like they do at
//! tan's asymptotes.

use std::f64::consts::PI;

/// Lanczos coefficients for g = 7, n = 9 (the widely published set).
const LANCZOS_G: f64 = 7.0;
const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

/// B₂, B₄, …, B₂₀.
const BERNOULLI: [f64; 10] = [
    1.0 / 6.0,
    -1.0 / 30.0,
    1.0 / 42.0,
    -1.0 / 30.0,
    5.0 / 66.0,
    -691.0 / 2730.0,
    7.0 / 6.0,
    -3617.0 / 510.0,
    43867.0 / 798.0,
    -174611.0 / 330.0,
];

/// The highest polygamma order computed. Its factorials still fit an `f64` with room to
/// spare, and nobody differentiates gamma 50 times.
pub const MAX_POLYGAMMA_ORDER: u32 = 50;

fn is_pole(x: f64) -> bool {
    x <= 0.0 && x == x.floor()
}

/// Γ(x). Γ(n) = (n − 1)! for whole n ≥ 1; overflows to ∞ past x ≈ 171.6.
pub fn gamma(x: f64) -> f64 {
    if x.is_nan() || is_pole(x) || x == f64::NEG_INFINITY {
        return f64::NAN;
    }
    if x < 0.5 {
        let s = sin_pi(x);
        return if s == 0.0 { f64::NAN } else { PI / (s * gamma(1.0 - x)) };
    }
    if x > 171.7 {
        return f64::INFINITY;
    }
    if x == x.floor() {
        // whole numbers exactly: Γ(n) = (n − 1)!, so 5! is 120, not 120.00000000000018
        return (2..x as u32).fold(1.0, |acc, k| acc * f64::from(k));
    }
    let x = x - 1.0;
    let t = x + LANCZOS_G + 0.5;
    let sum = LANCZOS[1..].iter().enumerate().fold(LANCZOS[0], |acc, (i, c)| acc + c / (x + i as f64 + 1.0));
    // t^(x + 0.5) in two halves, so it doesn't overflow before e^(−t) brings it down
    let half = t.powf((x + 0.5) / 2.0);
    (2.0 * PI).sqrt() * half * (half * (-t).exp()) * sum
}

/// ln |Γ(x)|: finite where Γ itself overflows (lgamma(1000) ≈ 5905.2).
pub fn lgamma(x: f64) -> f64 {
    if x.is_nan() || is_pole(x) || x == f64::NEG_INFINITY {
        return f64::NAN;
    }
    if x < 0.5 {
        // ln|Γ(x)| = ln(π / |sin πx|) − ln|Γ(1 − x)|
        let s = sin_pi(x).abs();
        return if s == 0.0 { f64::NAN } else { (PI / s).ln() - lgamma(1.0 - x) };
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    let x = x - 1.0;
    let t = x + LANCZOS_G + 0.5;
    let sum = LANCZOS[1..].iter().enumerate().fold(LANCZOS[0], |acc, (i, c)| acc + c / (x + i as f64 + 1.0));
    0.5 * (2.0 * PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// ψ(x) = Γ′(x)/Γ(x), the digamma function.
pub fn digamma(x: f64) -> f64 {
    if x.is_nan() || is_pole(x) || x == f64::NEG_INFINITY {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x < 0.5 {
        // ψ(1 − x) − ψ(x) = π cot(πx)
        let t = tan_pi(x);
        return if t == 0.0 { f64::NAN } else { digamma(1.0 - x) - PI / t };
    }
    // ψ(x) = ψ(x + 1) − 1/x, up to x ≥ 10 (at most 10 steps from x ≥ ½)
    let (mut x, mut acc) = (x, 0.0);
    while x < 10.0 {
        acc -= 1.0 / x;
        x += 1.0;
    }
    // ψ(x) ~ ln x − 1/(2x) − Σ B₂ₖ / (2k x²ᵏ)
    let x2 = x * x;
    let mut series = 0.0;
    let mut power = x2; // x^(2k)
    for (k, b) in (1..).zip(BERNOULLI) {
        series += b / (2.0 * f64::from(k) * power);
        power *= x2;
    }
    acc + x.ln() - 0.5 / x - series
}

/// ψ⁽ⁿ⁾(x), the n-th derivative of ψ (polygamma(0, x) is ψ, polygamma(1, x) is trigamma).
/// `n` must be a whole number from 0 to `MAX_POLYGAMMA_ORDER`; anything else is NaN.
pub fn polygamma(n: f64, x: f64) -> f64 {
    if !(n.fract() == 0.0 && (0.0..=f64::from(MAX_POLYGAMMA_ORDER)).contains(&n)) {
        return f64::NAN;
    }
    if n == 0.0 {
        return digamma(x);
    }
    if x.is_nan() || is_pole(x) || x == f64::NEG_INFINITY {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    let order = n as i32; // 1..=50, checked above
    if x < 0.5 {
        // ψ⁽ⁿ⁾(x) = (−1)ⁿ ψ⁽ⁿ⁾(1 − x) − π dⁿ/dxⁿ cot(πx), so no loop runs long for very
        // negative x
        let sign = if order % 2 == 0 { 1.0 } else { -1.0 };
        return sign * polygamma(n, 1.0 - x) - PI.powi(order + 1) * cot_derivative_poly(order, x);
    }

    // ψ⁽ⁿ⁾(x) = (−1)ⁿ⁺¹ n! Σₖ 1/(x + k)ⁿ⁺¹: the first terms summed directly (at most
    // 20 + n of them, since x ≥ ½ here)…
    let threshold = 20.0 + n;
    let (mut y, mut direct) = (x, 0.0);
    while y < threshold {
        direct += y.powi(-(order + 1));
        y += 1.0;
    }
    // …the rest by its asymptotic series at y:
    // (n−1)!/yⁿ + n!/(2yⁿ⁺¹) + Σ B₂ₖ (2k+n−1)! / ((2k)! y²ᵏ⁺ⁿ), all divided by n! here
    let factorial = |m: i32| (1..=m).fold(1.0, |acc, i| acc * f64::from(i));
    let n_fact = factorial(order);
    let mut tail = factorial(order - 1) / y.powi(order) + n_fact / (2.0 * y.powi(order + 1));
    for (k, b) in (1..).zip(BERNOULLI) {
        tail += b * factorial(2 * k + order - 1) / (factorial(2 * k) * y.powi(2 * k + order));
    }
    let sign = if order % 2 == 1 { 1.0 } else { -1.0 }; // (−1)ⁿ⁺¹
    sign * (n_fact * direct + tail)
}

/// Pₙ(cot πx), where dⁿ/dxⁿ cot(πx) = πⁿ Pₙ(cot πx). With c = cot πx, c′ = −π(1 + c²), so
/// P₀(c) = c and Pₖ₊₁(c) = −(1 + c²) Pₖ′(c): polynomials of degree k + 1, built up to n.
fn cot_derivative_poly(n: i32, x: f64) -> f64 {
    const LEN: usize = MAX_POLYGAMMA_ORDER as usize + 2; // degree n + 1 at most
    let c = 1.0 / tan_pi(x);
    // coefficients, lowest power first; P_k has degree k + 1
    let mut coeffs = [0.0; LEN];
    coeffs[1] = 1.0; // P₀(c) = c
    for k in 0..n as usize {
        // P_{k+1}[j] = −(j+1)·P_k[j+1] − (j−1)·P_k[j−1]: P_k′ times −(1 + c²)
        let mut next = [0.0; LEN];
        for (j, slot) in next.iter_mut().enumerate().take(k + 3) {
            let from_one = coeffs.get(j + 1).map_or(0.0, |a| (j + 1) as f64 * a);
            let from_c2 = if j >= 2 { (j - 1) as f64 * coeffs[j - 1] } else { 0.0 };
            *slot = -from_one - from_c2;
        }
        coeffs = next;
    }
    // Horner's rule, starting from the leading coefficient: starting from 0 would give
    // 0·∞ = NaN when c overflows (x within ~1e-308 of 0)
    let (leading, rest) = coeffs[..n as usize + 2].split_last().expect("at least two coefficients");
    rest.iter().rev().fold(*leading, |acc, a| acc * c + a)
}

/// sin(πx), exact in its argument: x − round(x) has no rounding error, while π·x for
/// x ≈ 7000 would already be off by 1e-12, which matters right beside a pole.
fn sin_pi(x: f64) -> f64 {
    let k = x.round();
    let s = (PI * (x - k)).sin();
    if k % 2.0 == 0.0 { s } else { -s }
}

/// tan(πx), exact in its argument like `sin_pi` (tan repeats every 1).
fn tan_pi(x: f64) -> f64 {
    (PI * (x - x.round())).tan()
}
