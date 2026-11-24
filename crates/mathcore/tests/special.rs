//! Special functions (docs/design/special-functions.md, 6a): gamma, lgamma, digamma,
//! polygamma. Known values to about 1e-13, the identities they satisfy, and their use in
//! expressions and `diff`.

mod common;

use std::f64::consts::PI;

use common::{assert_close, p};
use mathcore::{MAX_POLYGAMMA_ORDER, compile, diff, digamma, gamma, lgamma, polygamma};
use proptest::prelude::*;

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
