//! Special functions (docs/design/special-functions.md): gamma, lgamma, digamma and
//! polygamma (6a), x! (6b), erf, erfc and beta (6c), besselJ (6d). Known values to about
//! 1e-13, the identities they satisfy, and their use in expressions and `diff`.

mod common;

use std::f64::consts::{FRAC_2_SQRT_PI, PI};

use common::{assert_close, p};
use mathcore::{
    MAX_BESSEL_ORDER, MAX_POLYGAMMA_ORDER, bessel_j, beta, compile, diff, digamma, erf, erfc, gamma, lgamma,
    polygamma,
};
use proptest::prelude::*;

// written out: std's own constant is newer than some toolchains this builds on
#[allow(clippy::approx_constant)]
const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;
const ZETA_3: f64 = 1.202_056_903_159_594_3;
const TOL: f64 = 1e-13;

#[test]
fn gamma_known_values() {
    let sqrt_pi = PI.sqrt();
    for (x, expected) in [
        (1.0, 1.0),
        (2.0, 1.0),
        (5.0, 24.0),
        (10.0, 362_880.0),
        (0.5, sqrt_pi),
        (1.5, sqrt_pi / 2.0),
        (-0.5, -2.0 * sqrt_pi),
        (-1.5, 4.0 * sqrt_pi / 3.0),
        (0.1, 9.513_507_698_668_732),
    ] {
        assert_close(gamma(x), expected, TOL, 0.0);
    }
    // Near overflow, raising to the ~170th power multiplies rounding error by ~870.
    assert_close(gamma(170.0), 4.269_068_009_004_705e304, 1e-12, 0.0); // 169!
}

#[test]
fn whole_numbers_are_exact_factorials() {
    let mut factorial = 1.0;
    for n in 1..=30 {
        assert_eq!(gamma(f64::from(n)), factorial, "({n} - 1)!");
        factorial *= f64::from(n);
    }
}

#[test]
fn poles_and_edges() {
    for x in [0.0, -0.0, -1.0, -2.0, -100.0, -1e300, f64::NEG_INFINITY, f64::NAN] {
        assert!(gamma(x).is_nan(), "gamma({x})");
        assert!(lgamma(x).is_nan(), "lgamma({x})");
        assert!(digamma(x).is_nan(), "digamma({x})");
        assert!(polygamma(1.0, x).is_nan(), "polygamma(1, {x})");
    }
    assert_eq!(gamma(172.0), f64::INFINITY);
    assert_eq!(gamma(f64::INFINITY), f64::INFINITY);
    assert_close(gamma(1e-10), 1e10 - EULER_GAMMA, 1e-12, 0.0);
    assert!(gamma(-170.5).abs() < 1e-300, "tiny, not NaN: {}", gamma(-170.5));
}

#[test]
fn lgamma_known_values() {
    for (x, expected) in [
        (1.0, 0.0),
        (2.0, 0.0),
        (0.5, 0.572_364_942_924_700_1),
        (-0.5, 1.265_512_123_484_645_4),
        (10.0, 362_880f64.ln()),
        (1000.0, 5_905.220_423_209_181),
        (1e6, 12_815_504.569_147_612),
    ] {
        assert_close(lgamma(x), expected, TOL, 1e-15);
    }
}

#[test]
fn digamma_known_values() {
    for (x, expected) in [
        (1.0, -EULER_GAMMA),
        (2.0, 1.0 - EULER_GAMMA),
        (0.5, -EULER_GAMMA - 2.0 * 2f64.ln()),
        (-0.5, 0.036_489_973_978_576_52),
        (100.0, 4.600_161_852_738_087),
        (1e-8, -1e8 - EULER_GAMMA),
    ] {
        assert_close(digamma(x), expected, TOL, 1e-15);
    }
}

#[test]
fn polygamma_known_values() {
    let pi2 = PI * PI;
    for (n, x, expected) in [
        (0.0, 1.0, -EULER_GAMMA),
        (1.0, 1.0, pi2 / 6.0),
        (1.0, 0.5, pi2 / 2.0),
        (1.0, -0.5, pi2 / 2.0 + 4.0),
        (2.0, 1.0, -2.0 * ZETA_3),
        (3.0, 1.0, pi2 * pi2 / 15.0),
        (1.0, 1000.0, 0.001_000_500_166_666_666_7),
    ] {
        assert_close(polygamma(n, x), expected, TOL, 0.0);
    }
    assert_eq!(polygamma(1.0, f64::INFINITY), 0.0);
}

#[test]
fn polygamma_order_must_be_whole_and_in_range() {
    let max = f64::from(MAX_POLYGAMMA_ORDER);
    assert!(polygamma(max, 1.0).is_finite());
    for n in [-1.0, 0.5, max + 1.0, f64::NAN, f64::INFINITY] {
        assert!(polygamma(n, 1.0).is_nan(), "order {n}");
    }
    // far below 0 it comes from the reflection formula: ψ⁽¹⁾ is about π²/sin²(πx) there
    assert_close(polygamma(1.0, -20_000.5), PI * PI - polygamma(1.0, 20_001.5), 1e-12, 0.0);
}

#[test]
fn in_expressions() {
    let f = compile(&p("gamma(x) + lgamma(x) + digamma(x) + polygamma(1, x)"), &["x"]).unwrap();
    assert_close(f.eval(&[1.0]), 1.0 - EULER_GAMMA + PI * PI / 6.0, TOL, 0.0);
    assert_eq!(p("polygamma(2, x)").to_string(), "polygamma(2, x)");
}

#[test]
fn derivatives() {
    let d = |text: &str| diff(&p(text), "x").unwrap().to_string();
    assert_eq!(d("gamma(x)"), "gamma(x)*digamma(x)");
    assert_eq!(d("lgamma(x)"), "digamma(x)");
    assert_eq!(d("digamma(x)"), "polygamma(1, x)");
    assert_eq!(d("polygamma(2, x)"), "polygamma(3, x)");
    assert_eq!(d("polygamma(2, x^2)"), "2*x*polygamma(3, x^2)");
    // the second derivative works out all the way: Γ″ = Γ(ψ² + ψ′)
    let second = compile(&diff(&p("diff(gamma(x), x)"), "x").unwrap(), &["x"]).unwrap();
    let x = 2.5;
    let expected = gamma(x) * (digamma(x).powi(2) + polygamma(1.0, x));
    assert_close(second.eval(&[x]), expected, 1e-12, 0.0);

    let err = diff(&p("polygamma(x, 2)"), "x").unwrap_err().to_string();
    assert!(err.contains("Can't differentiate polygamma() with respect to x"), "{err}");
}

/// A number at least 0.05 from the nearest pole (0, −1, −2, …), where values stay sane.
fn away_from_poles(lo: f64, hi: f64) -> impl Strategy<Value = f64> {
    (lo..hi).prop_filter("near a pole", |x| *x > 0.05 || (x - x.round()).abs() > 0.05)
}

proptest! {
    /// Γ(x + 1) = x·Γ(x)
    #[test]
    fn gamma_recurrence(x in away_from_poles(-30.0, 30.0)) {
        assert_close(gamma(x + 1.0), x * gamma(x), 1e-12, 0.0);
    }

    /// lgamma is ln|Γ| (where Γ doesn't overflow)
    #[test]
    fn lgamma_is_log_of_gamma(x in away_from_poles(-30.0, 150.0)) {
        assert_close(lgamma(x), gamma(x).abs().ln(), 1e-12, 1e-12);
    }

    /// ψ(x + 1) = ψ(x) + 1/x
    #[test]
    fn digamma_recurrence(x in away_from_poles(-30.0, 1e6)) {
        assert_close(digamma(x + 1.0), digamma(x) + 1.0 / x, 1e-11, 1e-11);
    }

    /// ψ⁽ⁿ⁾(x + 1) = ψ⁽ⁿ⁾(x) + (−1)ⁿ n!/xⁿ⁺¹
    #[test]
    fn polygamma_recurrence(n in 1u32..8, x in away_from_poles(-1e4, 100.0)) {
        let factorial: f64 = (1..=n).map(f64::from).product();
        let step = if n % 2 == 0 { 1.0 } else { -1.0 } * factorial / x.powi(n as i32 + 1);
        let (lhs, rhs) = (polygamma(n.into(), x + 1.0), polygamma(n.into(), x) + step);
        assert_close(lhs, rhs, 1e-10, 1e-10 * step.abs());
    }

    /// Each is the derivative of the one before, by central differences.
    #[test]
    fn each_is_the_derivative_of_the_last(x in away_from_poles(-5.0, 20.0)) {
        let h = 1e-5;
        let slope = |f: &dyn Fn(f64) -> f64| (f(x + h) - f(x - h)) / (2.0 * h);
        assert_close(digamma(x), slope(&lgamma), 1e-5, 1e-5);
        assert_close(polygamma(1.0, x), slope(&digamma), 1e-5, 1e-5);
        assert_close(polygamma(2.0, x), slope(&|x| polygamma(1.0, x)), 1e-5, 1e-5);
    }
}

#[test]
fn polygamma_counts_as_expensive() {
    // so a plot of it inside integrals is refused up front instead of hanging the app
    let cheap = compile(&p("sin(x)"), &["x"]).unwrap().cost();
    let costly = compile(&p("polygamma(50, x)"), &["x"]).unwrap().cost();
    assert!(costly >= 100.0 * cheap, "{costly} vs {cheap}");
}

// ---- x! (Step 6b) ----------------------------------------------------------------------

fn value(text: &str) -> f64 {
    compile(&p(text), &[]).unwrap_or_else(|e| panic!("{text}: {e}")).eval(&[])
}

#[test]
fn factorial_is_gamma_of_one_more() {
    assert_eq!(value("5!"), 120.0);
    assert_eq!(value("0!"), 1.0);
    assert_close(value("0.5!"), PI.sqrt() / 2.0, TOL, 0.0); // Γ(3/2)
    assert!(value("(-1)!").is_nan(), "a pole");
    let f = compile(&p("x!"), &["x"]).unwrap();
    assert_close(f.eval(&[3.7]), gamma(4.7), TOL, 0.0);
    assert_eq!(p("factorial(x)"), p("x!"), "the function name works too");
}

#[test]
fn factorial_binds_tighter_than_everything() {
    for (text, same_as) in [
        ("2^3!", "2^(3!)"),
        ("-3!", "-(3!)"),
        ("2x!", "2*(x!)"),
        ("3!x", "(3!)*x"),
        ("x!^2", "(x!)^2"),
        ("(x + 1)!", "factorial(x + 1)"),
        ("|x|!", "factorial(abs(x))"),
        ("sin(x)!", "factorial(sin(x))"),
    ] {
        assert_eq!(p(text), p(same_as), "{text}");
    }
}

#[test]
fn factorial_prints_as_typed() {
    for text in ["x!", "5!", "(x + 1)!", "(-3)!", "(x!)!", "x!^2", "2^x!", "-x!", "(2*x)!", "sin(x)!"] {
        assert_eq!(p(text).to_string(), text);
    }
}

#[test]
fn double_factorial_is_refused() {
    let err = mathcore::parse("x!!").unwrap_err().to_string();
    assert!(err.contains("write (x!)!"), "{err}");
    assert!(mathcore::parse("!x").is_err());
}

#[test]
fn factorial_derivative() {
    let d = diff(&p("x!"), "x").unwrap();
    assert_eq!(d.to_string(), "digamma(x + 1)*x!");
    let f = compile(&d, &["x"]).unwrap();
    assert_close(f.eval(&[2.0]), 2.0 * (1.5 - EULER_GAMMA), TOL, 0.0); // 2!·ψ(3)
}

#[test]
fn nested_factorials_count_toward_the_depth_limit() {
    let nested = |n: usize| format!("{}x{}", "(".repeat(n), ")!".repeat(n));
    let ok = p(&nested(60));
    assert_eq!(p(&ok.to_string()), ok, "prints and reads back");
    let err = mathcore::parse(&nested(150)).unwrap_err().to_string();
    assert!(err.contains("nested too deeply"), "{err}");
}

#[test]
fn subnormal_x_is_a_pole_not_nan() {
    // cot(πx) overflows to ∞ there; the polynomial must still give ±∞, not 0·∞ = NaN
    for n in [1.0, 2.0, 7.0, 50.0] {
        let (above, below) = (polygamma(n, 5e-324), polygamma(n, -5e-324));
        assert!(above.is_infinite() && below.is_infinite(), "order {n}: {above}, {below}");
    }
}

// ---- erf, erfc, beta (Step 6c) ---------------------------------------------------------

#[test]
fn erf_known_values() {
    for (x, expected) in [
        (0.1, 0.112_462_916_018_284_89),
        (0.5, 0.520_499_877_813_046_5),
        (1.0, 0.842_700_792_949_714_9),
        (1.5, 0.966_105_146_475_310_8),
        (2.0, 0.995_322_265_018_952_7),
        (3.0, 0.999_977_909_503_001_4),
    ] {
        assert_close(erf(x), expected, 2e-15, 0.0);
        assert_close(erf(-x), -expected, 2e-15, 0.0);
    }
}

#[test]
fn erfc_known_values_keep_their_digits_in_the_tail() {
    // relative accuracy all the way out, not 1 − erf (which is 0 past x ≈ 6)
    for (x, expected) in [
        (0.5, 0.479_500_122_186_953_5),
        (1.0, 0.157_299_207_050_285_13),
        (2.0, 4.677_734_981_047_266e-3),
        (3.0, 2.209_049_699_858_544e-5),
        (4.0, 1.541_725_790_028_002e-8),
        (5.0, 1.537_459_794_428_035e-12),
        (10.0, 2.088_487_583_762_545e-45),
        (20.0, 5.395_865_611_607_901e-176),
    ] {
        assert_close(erfc(x), expected, 2e-15, 0.0);
        assert_close(erfc(-x), 2.0 - expected, 2e-15, 0.0);
    }
}

#[test]
fn erf_edges() {
    assert_eq!(erf(0.0), 0.0);
    assert_eq!(erfc(0.0), 1.0);
    assert_eq!(erf(f64::INFINITY), 1.0);
    assert_eq!(erf(f64::NEG_INFINITY), -1.0);
    assert_eq!(erfc(f64::INFINITY), 0.0);
    assert_eq!(erfc(f64::NEG_INFINITY), 2.0);
    assert_eq!(erfc(30.0), 0.0); // below the smallest f64
    assert!(erf(f64::NAN).is_nan() && erfc(f64::NAN).is_nan());
    // near 0, erf(x) ≈ 2x/√π, even for subnormal x
    assert_close(erf(1e-300), FRAC_2_SQRT_PI * 1e-300, 1e-15, 0.0);
    assert!(erf(5e-324) > 0.0);
}

#[test]
fn beta_known_values() {
    for (a, b, expected) in [
        (1.0, 1.0, 1.0),
        (2.0, 3.0, 1.0 / 12.0),
        (0.5, 0.5, PI),
        (1.5, 0.5, PI / 2.0),
        (0.25, 1.0, 4.0),
        // the Γ extension: B(a, 2) = 1/(a(a + 1)) for any a
        (-0.5, 2.0, -4.0),
        (-2.5, 2.0, 1.0 / 3.75),
        // big arguments go through lgamma instead of overflowing: B(a, 1) = 1/a
        (500.0, 1.0, 1.0 / 500.0),
        (1.0, 1e4, 1e-4),
        (1e6, 1.0, 1e-6),
        (2.0, 1e6, 1.0 / (1e6 * (1e6 + 1.0))),
    ] {
        assert_close(beta(a, b), expected, 1e-12, 0.0);
        assert_close(beta(b, a), expected, 1e-12, 0.0);
    }
    // B(200, 200) = Γ(200)²/Γ(400) ≈ 1.3e-121, where Γ(200) alone overflows
    assert_close(beta(200.0, 200.0), (2.0 * lgamma(200.0) - lgamma(400.0)).exp(), 1e-12, 0.0);
}

#[test]
fn beta_poles_and_zeros() {
    // a pole of Γ(a) or Γ(b) is a pole of B: NaN, so a curve breaks there
    for (a, b) in [(0.0, 1.0), (-1.0, 0.5), (2.0, -3.0), (-2.0, -2.0), (f64::NAN, 1.0), (1.0, f64::NAN)] {
        assert!(beta(a, b).is_nan(), "beta({a}, {b})");
    }
    // where only a + b is a pole, Γ(a + b) is infinite and B is 0
    assert_eq!(beta(0.5, -0.5), 0.0);
    assert_eq!(beta(-1.5, -1.5), 0.0);
}

#[test]
fn erf_and_beta_in_expressions() {
    let f = compile(&p("erf(x) + erfc(x) + beta(x, 2)"), &["x"]).unwrap();
    assert_close(f.eval(&[1.0]), 1.5, 1e-15, 0.0);
    // printed as typed; `erfc` is one name, not erf times c
    for text in ["erf(x)", "erfc(x)", "beta(x, 2)", "beta(2, x^2)"] {
        assert_eq!(p(text).to_string(), text);
    }
    assert!(mathcore::parse("beta(x)").is_err());
}

#[test]
fn erf_and_beta_derivatives() {
    let d = |text: &str, var: &str| compile(&diff(&p(text), var).unwrap(), &["x", "y"]).unwrap();
    let (x, y): (f64, f64) = (0.8, 2.3);
    let gauss = FRAC_2_SQRT_PI * (-x * x).exp();
    assert_close(d("erf(x)", "x").eval(&[x, y]), gauss, 1e-15, 0.0);
    assert_close(d("erfc(x)", "x").eval(&[x, y]), -gauss, 1e-15, 0.0);
    // ∂B/∂a = B·(ψ(a) − ψ(a + b)), and the same in b
    let b = beta(x, y);
    let by_a = b * (digamma(x) - digamma(x + y));
    let by_b = b * (digamma(y) - digamma(x + y));
    assert_close(d("beta(x, y)", "x").eval(&[x, y]), by_a, 1e-13, 0.0);
    assert_close(d("beta(x, y)", "y").eval(&[x, y]), by_b, 1e-13, 0.0);
    assert_close(
        d("beta(x, x)", "x").eval(&[x, y]),
        beta(x, x) * 2.0 * (digamma(x) - digamma(2.0 * x)),
        1e-13,
        0.0,
    );
    // as `show diff(…)` prints them; a constant argument adds no term (and no guard)
    let shown = |text: &str, var: &str| diff(&p(text), var).unwrap().to_string();
    assert_eq!(shown("erf(x)", "x"), "2*exp(-x^2)/sqrt(pi)");
    assert_eq!(shown("erfc(x^2)", "x"), "-4*x*exp(-x^4)/sqrt(pi)");
    assert_eq!(shown("beta(x, 2)", "x"), "beta(x, 2)*(digamma(x) - digamma(x + 2))");
    assert!(!shown("beta(x, y)", "y").contains('{'), "{}", shown("beta(x, y)", "y"));
    // differentiating again goes through polygamma
    let second = d("diff(beta(x, 2), x)", "x").eval(&[x, y]);
    let expected = 2.0 * (x * x + x + 1.0 / 3.0) * 3.0 / (x * (x + 1.0)).powi(3); // (1/(x(x+1)))″
    assert_close(second, expected, 1e-12, 0.0);
}

/// Pairs away from the poles of B (a, b and a + b at least 0.05 from 0, −1, −2, …).
fn beta_args(lo: f64, hi: f64) -> impl Strategy<Value = (f64, f64)> {
    let off = |x: f64| x > 0.05 || (x - x.round()).abs() > 0.05;
    (lo..hi, lo..hi).prop_filter("near a pole", move |(a, b)| off(*a) && off(*b) && off(a + b))
}

proptest! {
    /// erf is odd, erfc is its complement, and erfc(−x) = 2 − erfc(x).
    #[test]
    fn erf_symmetries(x in -8.0..8.0f64) {
        prop_assert_eq!(erf(-x), -erf(x));
        assert_close(erf(x) + erfc(x), 1.0, 0.0, 4.5e-16); // two ulps
        assert_close(erfc(-x), 2.0 - erfc(x), 0.0, 9e-16);
    }

    /// erf is 2/√π ∫₀ˣ e^(−t²) dt (numerically, with the integral `integrate` does).
    #[test]
    fn erf_is_the_integral_of_the_gaussian(x in -3.0..3.0f64) {
        let integral = compile(&p("2/sqrt(pi)*integrate(exp(-t^2), t, 0, x)"), &["x"]).unwrap();
        assert_close(erf(x), integral.eval(&[x]), 1e-13, 1e-15);
    }

    /// Far out, erfc matches its asymptotic series e^(−x²)/(x√π)·(1 − 1/(2x²) + 3/(4x⁴) − …),
    /// a check independent of the continued fraction.
    #[test]
    fn erfc_tail_matches_the_asymptotic_series(x in 8.0..26.0f64) {
        let (mut term, mut sum) = (1.0, 1.0);
        for k in 1..12 {
            term *= -f64::from(2 * k - 1) / (2.0 * x * x);
            sum += term;
        }
        let expected = (-x * x).exp() / (x * PI.sqrt()) * sum;
        assert_close(erfc(x), expected, 1e-13, 0.0);
    }

    /// erf′ = 2/√π e^(−x²), by central differences, on both sides of the switch at 1.5.
    #[test]
    fn erf_slope_is_the_gaussian(x in -4.0..4.0f64) {
        let h = 1e-6;
        let slope = (erf(x + h) - erf(x - h)) / (2.0 * h);
        assert_close(slope, FRAC_2_SQRT_PI * (-x * x).exp(), 1e-7, 1e-9);
    }

    /// B is symmetric and B(a, b) = B(a + 1, b) + B(a, b + 1).
    #[test]
    fn beta_identities((a, b) in beta_args(-20.0, 300.0)) {
        assert_close(beta(a, b), beta(b, a), 1e-12, 0.0);
        let sum = beta(a + 1.0, b) + beta(a, b + 1.0);
        assert_close(beta(a, b), sum, 1e-10, 1e-300);
    }

    /// B(a, b) = ∫₀¹ t^(a−1) (1 − t)^(b−1) dt for a, b ≥ 3 (smooth enough at the ends for
    /// the 64-point rule: near a = 2 its own error is ~1e-8).
    #[test]
    fn beta_is_the_integral(a in 3.0..8.0f64, b in 3.0..8.0f64) {
        let integral = compile(&p("integrate(t^(a - 1)*(1 - t)^(b - 1), t, 0, 1)"), &["a", "b"]).unwrap();
        assert_close(beta(a, b), integral.eval(&[a, b]), 1e-8, 0.0);
    }
}

// ---- besselJ (Step 6d) -----------------------------------------------------------------

#[test]
fn bessel_known_values() {
    for (n, x, expected) in [
        (0.0, 1.0, 0.765_197_686_557_966_6),
        (0.0, 2.0, 0.223_890_779_141_235_67),
        (0.0, 5.0, -0.177_596_771_314_338_3),
        (0.0, 10.0, -0.245_935_764_451_348_35),
        (1.0, 1.0, 0.440_050_585_744_933_5),
        (1.0, 2.0, 0.576_724_807_756_873_4),
        (1.0, 5.0, -0.327_579_137_591_465_23),
        (1.0, 10.0, 0.043_472_746_168_861_44),
        (2.0, 1.0, 0.114_903_484_931_900_47),
        (5.0, 1.0, 2.497_577_302_112_344e-4),
        (10.0, 1.0, 2.630_615_123_687_453e-10),
        (5.0, 10.0, -0.234_061_528_186_793_63),
        (10.0, 10.0, 0.207_486_106_633_358_87),
        // past x = 25, Hankel's asymptotic series
        (0.0, 100.0, 0.019_985_850_304_223_122),
        (1.0, 100.0, -0.077_145_352_014_112_16),
        (0.0, 1000.0, 0.024_786_686_152_420_176),
    ] {
        assert_close(bessel_j(n, x), expected, 1e-15, 1e-16);
    }
}

#[test]
fn bessel_zeros() {
    // the first zeros of J₀ and J₁: a drum's first modes
    for (n, zero) in
        [(0.0, 2.404_825_557_695_773), (0.0, 5.520_078_110_286_311), (1.0, 3.831_705_970_207_512_4)]
    {
        assert!(bessel_j(n, zero).abs() < 1e-15, "J{n}({zero}) = {}", bessel_j(n, zero));
    }
}

#[test]
fn bessel_symmetries_and_edges() {
    assert_eq!(bessel_j(0.0, 0.0), 1.0);
    assert_eq!(bessel_j(3.0, 0.0), 0.0);
    for (n, x) in [(3.0, 2.5), (4.0, 7.0), (7.0, 40.0)] {
        let sign = if n % 2.0 == 0.0 { 1.0 } else { -1.0 };
        assert_eq!(bessel_j(-n, x), sign * bessel_j(n, x), "J₋ₙ = (−1)ⁿ Jₙ");
        assert_eq!(bessel_j(n, -x), sign * bessel_j(n, x), "Jₙ(−x) = (−1)ⁿ Jₙ(x)");
    }
    // the order is a whole number up to MAX_BESSEL_ORDER, else NaN
    let max = f64::from(MAX_BESSEL_ORDER);
    for n in [0.5, max + 1.0, -max - 1.0, f64::NAN, f64::INFINITY] {
        assert!(bessel_j(n, 1.0).is_nan(), "order {n}");
    }
    assert!(bessel_j(0.0, f64::NAN).is_nan());
    assert_eq!(bessel_j(2.0, f64::INFINITY), 0.0);
    // too small for an f64 is 0, not NaN; huge x is still bounded by √(2/(πx))
    assert_eq!(bessel_j(max, 1.0), 0.0);
    assert!(bessel_j(max, 1500.0).is_finite());
    let far = bessel_j(3.0, 1e10);
    assert!(far.abs() <= (2.0 / (PI * 1e10)).sqrt(), "{far}");
}

#[test]
fn bessel_in_expressions() {
    let f = compile(&p("besselJ(0, x)^2 + 2besselJ(1, x)^2"), &["x"]).unwrap();
    let x = 1.3;
    assert_close(f.eval(&[x]), bessel_j(0.0, x).powi(2) + 2.0 * bessel_j(1.0, x).powi(2), 1e-15, 0.0);
    for text in ["besselJ(0, x)", "besselJ(n, 2*x)"] {
        assert_eq!(p(text).to_string(), text);
    }
    assert!(mathcore::parse("besselJ(x)").is_err());
}

#[test]
fn bessel_derivatives() {
    let shown = |text: &str| diff(&p(text), "x").unwrap().to_string();
    assert_eq!(shown("besselJ(0, x)"), "-besselJ(1, x)");
    let x = 2.7;
    for n in [1.0, 2.0, 5.0, -3.0] {
        let d = compile(&diff(&p(&format!("besselJ({n}, x)")), "x").unwrap(), &["x"]).unwrap();
        let expected = (bessel_j(n - 1.0, x) - bessel_j(n + 1.0, x)) / 2.0;
        assert_close(d.eval(&[x]), expected, 1e-14, 1e-16);
    }
    let err = diff(&p("besselJ(x, 2)"), "x").unwrap_err().to_string();
    assert!(err.contains("Can't differentiate besselJ() with respect to x"), "{err}");
}

#[test]
fn bessel_counts_as_expensive() {
    // its backward recurrence runs ~1 400 steps at the highest order: 53× sin, measured
    let cheap = compile(&p("sin(x)"), &["x"]).unwrap().cost();
    let costly = compile(&p("besselJ(1000, x)"), &["x"]).unwrap().cost();
    assert!(costly >= 30.0 * cheap, "{costly} vs {cheap}");
}

proptest! {
    /// J₍ₙ₋₁₎ + J₍ₙ₊₁₎ = (2n/x) Jₙ, across every switch between methods (x = 25, n = x).
    #[test]
    fn bessel_recurrence(n in 1u32..60, x in 0.1..200.0f64) {
        let n = f64::from(n);
        let (below, here, above) = (bessel_j(n - 1.0, x), bessel_j(n, x), bessel_j(n + 1.0, x));
        let scale = below.abs() + above.abs() + here.abs();
        assert_close(below + above, 2.0 * n / x * here, 0.0, 1e-14 * scale + 1e-300);
    }

    /// J₀ + 2(J₂ + J₄ + …) = 1. Past x = 25 nothing uses this, so there it's a real check.
    #[test]
    fn bessel_even_orders_sum_to_one(x in 0.0..300.0f64) {
        let top = (x as u32 + 100) / 2;
        let sum: f64 = bessel_j(0.0, x) + (1..=top).map(|k| 2.0 * bessel_j(f64::from(2 * k), x)).sum::<f64>();
        assert_close(sum, 1.0, 0.0, 1e-13);
    }

    /// Bessel's integral: Jₙ(x) = 1/π ∫₀^π cos(nτ − x sin τ) dτ (by `integrate`).
    #[test]
    fn bessel_is_bessels_integral(n in 0u32..10, x in 0.0..15.0f64) {
        let text = format!("integrate(cos({n}t - x*sin(t)), t, 0, pi)/pi");
        let integral = compile(&p(&text), &["x"]).unwrap();
        assert_close(bessel_j(f64::from(n), x), integral.eval(&[x]), 0.0, 1e-13);
    }

    /// Jₙ solves Bessel's equation x²y″ + xy′ + (x² − n²)y = 0 (derivatives through `diff`).
    #[test]
    fn bessel_solves_bessels_equation(n in 0u32..20, x in 0.5..60.0f64) {
        let f = p(&format!("besselJ({n}, x)"));
        let d1 = diff(&f, "x").unwrap();
        let d2 = diff(&d1, "x").unwrap();
        let at = |e: &mathcore::Expr| compile(e, &["x"]).unwrap().eval(&[x]);
        let n = f64::from(n);
        let residual = x * x * at(&d2) + x * at(&d1) + (x * x - n * n) * at(&f);
        assert_close(residual, 0.0, 0.0, 1e-12 * (x * x + n * n));
    }
}
