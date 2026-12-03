//! Special functions, as plain `f64 → f64` maps: gamma, its logarithm, digamma and
//! polygamma (6a); erf, erfc and beta (6c); Bessel J (6d). Written here (mathcore has no
//! dependencies) from textbook formulas:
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
//!
//! - erf(x): a series of positive terms below |x| = 1.5, and 1 − erfc(x) above.
//! - erfc(x): 1 − erf(x) below 1.5, and a continued fraction above, so it keeps its relative
//!   accuracy into the tail (erfc(10) ≈ 2.09e-45). Both about 1e-16; no loop past 120 steps.
//! - B(a, b) = Γ(a)Γ(b)/Γ(a + b); for big arguments, the three Lanczos forms put together
//!   so their large parts cancel exactly (neither overflow nor lost digits).
//! - Jₙ(x) for whole n: Miller's backward recurrence up to x = 25, Hankel's asymptotic
//!   series past it (with a recurrence to reach n). About 1e-16 absolute; ≤ ~1 400 steps.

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
#[must_use]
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
    let sum = lanczos_sum(x);
    // t^(x + 0.5) in two halves, so it doesn't overflow before e^(−t) brings it down
    let half = t.powf((x + 0.5) / 2.0);
    (2.0 * PI).sqrt() * half * (half * (-t).exp()) * sum
}

/// The Lanczos series c₀ + Σ cₖ/(x + k), for Γ(x + 1) with x ≥ −½.
fn lanczos_sum(x: f64) -> f64 {
    LANCZOS[1..].iter().enumerate().fold(LANCZOS[0], |acc, (i, c)| acc + c / (x + i as f64 + 1.0))
}

/// ln |Γ(x)|: finite where Γ itself overflows (lgamma(1000) ≈ 5905.2).
#[must_use]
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
    let sum = lanczos_sum(x);
    0.5 * (2.0 * PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// ψ(x) = Γ′(x)/Γ(x), the digamma function.
#[must_use]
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
#[must_use]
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

// ---- erf, erfc (6c) -------------------------------------------------------------------

/// Where erf switches from its series to erfc's continued fraction. Each converges in fewer
/// than `MAX_ERF_TERMS` steps on its side (the series in 25 at 1.5, the fraction in 91).
const ERF_SWITCH: f64 = 1.5;
const MAX_ERF_TERMS: u32 = 120;

/// erf(x) = 2/√π ∫₀ˣ e^(−t²) dt. Accurate to about 1e-16 (absolute, and relative for small x).
#[must_use]
pub fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        return -erf(-x);
    }
    if x < ERF_SWITCH { erf_series(x) } else { 1.0 - erfc_fraction(x) }
}

/// erfc(x) = 1 − erf(x), keeping its relative accuracy far into the tail, where 1 − erf(x)
/// would be 0: erfc(10) ≈ 2.09e-45. About 1e-15 relative.
#[must_use]
pub fn erfc(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        return 2.0 - erfc(-x);
    }
    if x < ERF_SWITCH { 1.0 - erf_series(x) } else { erfc_fraction(x) }
}

/// erf(x) for 0 ≤ x < `ERF_SWITCH`, by the series 2/√π e^(−x²) Σ 2ⁿ x²ⁿ⁺¹ / (1·3·…·(2n + 1)):
/// every term is positive, so nothing cancels.
fn erf_series(x: f64) -> f64 {
    let x2 = x * x;
    let (mut term, mut sum) = (x, x);
    for n in 0..MAX_ERF_TERMS {
        term *= 2.0 * x2 / f64::from(2 * n + 3);
        sum += term;
        if term <= sum * 1e-17 {
            break;
        }
    }
    2.0 / PI.sqrt() * exp_neg_square(x) * sum
}

/// erfc(x) for x ≥ `ERF_SWITCH`, by the continued fraction
/// erfc(x) = e^(−x²)/√π · 1/(x + ½/(x + 1/(x + (3/2)/(x + 2/(x + …))))),
/// worked out from the top down (Lentz's method), so it can stop once it has converged.
fn erfc_fraction(x: f64) -> f64 {
    if x > 27.0 {
        return 0.0; // below the smallest f64 (and ∞ would make the fraction ∞/∞)
    }
    const TINY: f64 = 1e-300; // stands in for 0, which Lentz's method would divide by
    let (mut value, mut c, mut d) = (x, x, 0.0);
    for k in 1..=MAX_ERF_TERMS {
        let a = f64::from(k) / 2.0;
        d = x + a * d;
        c = x + a / c;
        d = if d == 0.0 { 1.0 / TINY } else { 1.0 / d };
        if c == 0.0 {
            c = TINY;
        }
        let step = c * d;
        value *= step;
        if (step - 1.0).abs() < 1e-16 {
            break;
        }
    }
    exp_neg_square(x) / (PI.sqrt() * value)
}

/// e^(−x²) for 0 ≤ x ≤ 27, without x²'s rounding error, which e^ would multiply by x² (up
/// to 1e-13 relative at x = 26): x = h + r with h on a grid of 1/16, so h² is exact, and
/// x² = h² + r(x + h).
fn exp_neg_square(x: f64) -> f64 {
    let h = (x * 16.0).trunc() / 16.0;
    (-(h * h)).exp() * (-((x - h) * (x + h))).exp()
}

// ---- beta (6c) ------------------------------------------------------------------------

/// Below this size, Γ(a), Γ(b) and Γ(a + b) are worked out directly: their products stay
/// inside 1e±170, far from overflow and underflow. Past it, through lgamma.
const BETA_DIRECT: f64 = 60.0;

/// B(a, b) = Γ(a)Γ(b)/Γ(a + b), for every a and b (the Γ extension past the integral
/// ∫₀¹ t^(a−1)(1 − t)^(b−1) dt, which needs a, b > 0). A pole of Γ(a) or Γ(b) is a pole
/// (NaN, even where the limit along one axis exists, like B(−2, 1) → −½); where only
/// a + b is a pole, Γ(a + b) is infinite and B is 0. About 1e-13 relative for arguments
/// up to a few thousand, then slowly worse: B's own sensitivity to rounding in a and b grows
/// with their size.
#[must_use]
pub fn beta(a: f64, b: f64) -> f64 {
    let sum = a + b;
    if a.is_nan() || b.is_nan() || is_pole(a) || is_pole(b) || a == f64::INFINITY || b == f64::INFINITY {
        return f64::NAN;
    }
    if is_pole(sum) {
        return 0.0;
    }
    if [a, b, sum].iter().all(|x| x.abs() <= BETA_DIRECT) {
        return gamma(a) / gamma(sum) * gamma(b);
    }
    let (small, big) = if a < b { (a, b) } else { (b, a) };
    if small >= 0.5 {
        return beta_lanczos(small, big);
    }
    if small >= -BETA_DIRECT {
        // B(a, b) = B(a + 1, b)·(a + b)/a, stepping the small one up to ½ (at most 61 steps;
        // no step divides by 0: a and a + b aren't whole numbers, or they'd be poles)
        let (mut small, mut factor) = (small, 1.0);
        while small < 0.5 {
            factor *= (small + big) / small;
            small += 1.0;
        }
        return factor * beta_lanczos(small, big);
    }
    // far out on the negative side: the logarithms, which lose digits as they grow
    let sign = gamma_sign(a) * gamma_sign(b) * gamma_sign(sum);
    sign * (lgamma(a) + lgamma(b) - lgamma(sum)).exp()
}

/// B(a, b) for a, b ≥ ½, from the Lanczos forms of Γ(a), Γ(b) and Γ(a + b) put together so
/// that their big parts cancel exactly instead of in rounded logarithms: lgamma(1) +
/// lgamma(10⁴) − lgamma(10⁴ + 1) would lose 1e-11 of B(1, 10⁴) = 10⁻⁴. With t = a + b + g − ½,
/// ln B = ½ ln 2π − (g − ½) + (a − ½) ln(1 − b/t) + (b − ½) ln(1 − a/t) − ½ ln t
///        + ln(S(a)·S(b)/S(a + b)),  S being the Lanczos sum.
fn beta_lanczos(a: f64, b: f64) -> f64 {
    let t = a + b + LANCZOS_G - 0.5;
    // ln(1 − u/t), where 1 − u/t = (the other argument + g − ½)/t: ln_1p while u/t is small,
    // the quotient once it's near 1 (where 1 − u/t would cancel)
    let ln_one_minus = |u: f64, other: f64| {
        if u < 0.5 * t { (-u / t).ln_1p() } else { ((other + LANCZOS_G - 0.5) / t).ln() }
    };
    let sums = lanczos_sum(a - 1.0) * lanczos_sum(b - 1.0) / lanczos_sum(a + b - 1.0);
    let log = 0.5 * (2.0 * PI).ln() - (LANCZOS_G - 0.5)
        + (a - 0.5) * ln_one_minus(b, a)
        + (b - 0.5) * ln_one_minus(a, b)
        - 0.5 * t.ln()
        + sums.ln();
    log.exp()
}

/// The sign of Γ(x) away from its poles: positive for x > 0, then alternating between
/// them, negative on (−1, 0).
fn gamma_sign(x: f64) -> f64 {
    if x > 0.0 || x.floor().rem_euclid(2.0) == 0.0 { 1.0 } else { -1.0 }
}

// ---- besselJ (6d) ---------------------------------------------------------------------

/// The highest Bessel order computed (either sign). Its backward recurrence starts near
/// n + √(160n) ≈ 1 400, which bounds every loop below.
pub const MAX_BESSEL_ORDER: u32 = 1000;

/// Up to here, Jₙ(x) comes from Miller's backward recurrence alone; past it, J₀ and J₁ come
/// from Hankel's asymptotic series (converged to 1e-17 within ~25 terms there).
const BESSEL_SMALL_X: f64 = 25.0;

/// Jₙ(x), the Bessel function of the first kind, for a whole order n (|n| up to
/// `MAX_BESSEL_ORDER`; anything else is NaN) and every x. J₋ₙ = (−1)ⁿ Jₙ and
/// Jₙ(−x) = (−1)ⁿ Jₙ(x). Accurate to about 1e-16 absolute (so relative, except right beside
/// its zeros):
///
/// - x ≤ 25: Miller's backward recurrence J₍ₖ₋₁₎ = (2k/x) Jₖ − J₍ₖ₊₁₎ from far above n
///   (where Jₖ is negligible), scaled so that J₀ + 2(J₂ + J₄ + …) = 1.
/// - x > 25: J₀ and J₁ from Hankel's asymptotic series; for n < x the forward recurrence
///   (stable there), else the backward one, scaled to match J₀ or J₁.
#[must_use]
pub fn bessel_j(n: f64, x: f64) -> f64 {
    let max = f64::from(MAX_BESSEL_ORDER);
    if !(n.fract() == 0.0 && (-max..=max).contains(&n)) || x.is_nan() {
        return f64::NAN;
    }
    let order = n.abs() as u32; // whole and at most 1000, checked above
    let odd = order % 2 == 1;
    // J₋ₙ = (−1)ⁿ Jₙ, and Jₙ(−x) = (−1)ⁿ Jₙ(x): the two signs cancel when both flip
    let flip = odd && ((n < 0.0) != (x < 0.0));
    let value = bessel_j_whole(order, x.abs());
    if flip { -value } else { value }
}

/// Jₙ(x) for x ≥ 0.
fn bessel_j_whole(n: u32, x: f64) -> f64 {
    if x == 0.0 {
        return if n == 0 { 1.0 } else { 0.0 };
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x <= BESSEL_SMALL_X {
        let down = bessel_backward(n, x);
        return down.n / down.even_sum;
    }
    let (j0, j1) = (bessel_hankel(0, x), bessel_hankel(1, x));
    if f64::from(n) < x {
        // forward: J₍ₖ₊₁₎ = (2k/x) Jₖ − J₍ₖ₋₁₎, at most n ≤ 1000 steps
        let (mut below, mut here) = (j0, j1);
        if n == 0 {
            return j0;
        }
        for k in 1..n {
            let above = 2.0 * f64::from(k) / x * here - below;
            below = here;
            here = above;
        }
        return here;
    }
    // n ≥ x (so x < 1000): backward, scaled by whichever of J₀, J₁ isn't near a zero
    let down = bessel_backward(n, x);
    if j0.abs() > j1.abs() { down.n / down.zero * j0 } else { down.n / down.one * j1 }
}

/// What one run of the backward recurrence gives, all off by the same unknown factor.
struct Backward {
    n: f64,
    zero: f64,
    one: f64,
    /// J₀ + 2(J₂ + J₄ + …), which is exactly 1 for the true values.
    even_sum: f64,
}

/// Miller's backward recurrence for Jₙ(x), x > 0: start at an even k far enough above n and
/// x that Jₖ is negligible, with an arbitrary tiny value, and recur down to 0. Rescaled as it
/// grows so it never overflows; at most ~1 400 steps.
fn bessel_backward(n: u32, x: f64) -> Backward {
    let reach = f64::from(n).max(x);
    let start = (reach + (160.0 * reach).sqrt()) as u32 + 10; // x < 1000 here, so it fits
    let start = start + start % 2;
    let (mut above, mut here) = (0.0, 1e-300); // J₍ₖ₊₁₎ and Jₖ, at k = start
    let mut out = Backward { n: 0.0, zero: 0.0, one: 0.0, even_sum: 0.0 };
    for k in (0..=start).rev() {
        if k == n {
            out.n = here;
        }
        if k == 1 {
            out.one = here;
        }
        if k == 0 {
            out.zero = here;
            out.even_sum += here;
            break;
        }
        if k % 2 == 0 {
            out.even_sum += 2.0 * here;
        }
        let below = 2.0 * f64::from(k) / x * here - above;
        above = here;
        here = below;
        if here.abs() > 1e250 {
            const SHRINK: f64 = 1e-250;
            here *= SHRINK;
            above *= SHRINK;
            out.n *= SHRINK;
            out.one *= SHRINK;
            out.even_sum *= SHRINK;
        }
    }
    out
}

/// J₀(x) or J₁(x) for x > 25, by Hankel's asymptotic expansion:
/// J_ν(x) = √(2/(πx)) (P cos χ − Q sin χ), χ = x − (ν/2 + ¼)π, where P and Q take the
/// even and odd terms of Σ aₖ/xᵏ, aₖ = (4ν² − 1²)(4ν² − 3²)…(4ν² − (2k−1)²)/(k! 8ᵏ), with
/// alternating signs. Summed while the terms shrink (it diverges eventually), at most 60.
fn bessel_hankel(nu: u32, x: f64) -> f64 {
    let mu = 4.0 * f64::from(nu * nu);
    let (mut p, mut q, mut term, mut last) = (1.0, 0.0, 1.0_f64, f64::INFINITY);
    for k in 1..=60u32 {
        let odd = f64::from(2 * k - 1);
        term *= (mu - odd * odd) / (f64::from(k) * 8.0 * x);
        if term.abs() >= last || term.abs() < 1e-17 {
            break;
        }
        last = term.abs();
        match k % 4 {
            1 => q += term,
            2 => p -= term,
            3 => q -= term,
            _ => p += term,
        }
    }
    // cos χ and sin χ from sin x and cos x, which are reduced exactly: x − π/4 would round
    let (s, c) = x.sin_cos();
    let r = std::f64::consts::FRAC_1_SQRT_2;
    let (cos_chi, sin_chi) = if nu == 0 { ((c + s) * r, (s - c) * r) } else { ((s - c) * r, -(s + c) * r) };
    (2.0 / (PI * x)).sqrt() * (p * cos_chi - q * sin_chi)
}
