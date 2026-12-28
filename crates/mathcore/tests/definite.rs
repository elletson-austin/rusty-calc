//! Definite integrals across singularities and jumps, and to ±inf
//! (docs/design/cas/c3-integration.md).

mod common;

use common::{assert_close, p};
use mathcore::{Compiled, Proof, Verdict, antiderivative, compile, definite, parse};

#[test]
fn nothing_is_substituted_where_its_derivative_is_zero() {
    // u = floor(t), sign(t), |t| + t or t·floor(t) divided by 0: "0.5*floor(t)^2/0"
    for f in ["floor(t)", "ceil(t)", "sign(t)", "floor(t^2)", "abs(t) + t", "t*floor(t)*cos(t*floor(t))"] {
        if let Ok(found) = antiderivative(&p(f), "t") {
            assert!(!found.result.to_string().contains("/0"), "∫ {f} = {}", found.result);
        }
    }
    let message = parse("integrate(floor(t), t)").unwrap_err().message;
    assert!(message.starts_with("no antiderivative found"), "{message}");
}

#[test]
fn an_antiderivative_with_a_step_is_never_subtracted_at_the_ends() {
    // t·ln(floor t) jumps at 2: F(3) − F(1) would be 3 ln 3 for ln 2
    let found = parse("integrate(ln(floor(t)), t, 1, 3)").unwrap().to_string();
    assert_ne!(found, "3*ln(3)");
}

/// ∫ f dt from a to b by the tanh-sinh rule: for an f smooth between them, however it
/// grows at the ends. Shares no code with the exact integral.
fn tanh_sinh(f: &Compiled, a: f64, b: f64) -> f64 {
    let step = 1.0 / 128.0;
    let mut sum = 0.0;
    for k in -640..=640 {
        let s = f64::from(k) * step;
        let u = std::f64::consts::FRAC_PI_2 * s.sinh();
        let weight = std::f64::consts::FRAC_PI_2 * s.cosh() / u.cosh().powi(2);
        // the point, measured from the end it's near
        let from_end = (b - a) / (1.0 + (2.0 * u.abs()).exp());
        let x = if u < 0.0 { a + from_end } else { b - from_end };
        if x != a && x != b {
            sum += weight * f.eval(&[x]);
        }
    }
    sum * step * (b - a) / 2.0
}

/// The exact value of `integrate(f, t, a, b)`, checked against `tanh_sinh` on each of the
/// pieces between `points` (a, b and every point where f isn't smooth).
fn exact(f: &str, points: &[f64], bounds: (&str, &str)) -> String {
    let found = definite(&p(f), "t", &p(bounds.0), &p(bounds.1));
    let value = found.clone().into_found().unwrap_or_else(|| panic!("∫ {f}: {found:?}"));
    let compiled = compile(&p(f), &["t"]).unwrap();
    let numeric: f64 = points.windows(2).map(|w| tanh_sinh(&compiled, w[0], w[1])).sum();
    assert_close(compile(&value, &[]).unwrap().eval(&[]), numeric, 1e-6, 1e-6);
    value.to_string()
}

fn diverges(f: &str, lo: &str, hi: &str) -> bool {
    matches!(definite(&p(f), "t", &p(lo), &p(hi)), Verdict::None(Proof::Diverges))
}

fn undecided(f: &str, lo: &str, hi: &str) -> bool {
    matches!(definite(&p(f), "t", &p(lo), &p(hi)), Verdict::CantTell(_))
}

#[test]
fn split_where_the_integrand_is_singular() {
    for (f, lo, hi) in [
        ("1/t", "-1", "1"),
        ("1/t^2", "-1", "1"),
        ("1/(t - 1)^2", "0", "2"),
        ("1/(t^2 - 2)", "0", "2"),
        ("tan(t)", "0", "2"),
        ("1/t", "1", "-2"),
        ("1/(e^t - 1)", "-1", "1"),
    ] {
        assert!(diverges(f, lo, hi), "∫ {f} from {lo} to {hi}");
    }
    assert_eq!(exact("1/sqrt(abs(t))", &[-1.0, 0.0, 1.0], ("-1", "1")), "4");
    assert_eq!(exact("1/sqrt(abs(t))", &[1.0, 0.0, -1.0], ("1", "-1")), "-4");
    let _ = exact("1/cbrt(t)", &[-1.0, 0.0, 8.0], ("-1", "8"));
    assert_eq!(exact("ln(abs(t))", &[-1.0, 0.0, 1.0], ("-1", "1")), "-2");
    let root = std::f64::consts::PI;
    let _ = exact("1/sqrt(abs(t - pi))", &[0.0, root, 4.0], ("0", "4"));
}

#[test]
fn an_antiderivative_that_jumps_is_read_on_each_side() {
    // atan(tan(t/2)·…) jumps at π and 3π where f is continuous
    let pi = std::f64::consts::PI;
    let _ = exact("1/(2 + cos(t))", &[0.0, 7.0], ("0", "7"));
    let _ = exact("1/(2 + cos(t))", &[0.0, 12.0], ("0", "12"));
    let _ = exact("1/(5 + 4*sin(t))", &[0.0, 7.0], ("0", "7"));
    assert_eq!(exact("1/(2 + cos(t))", &[0.0, 2.0 * pi], ("0", "2pi")), "2*pi*sqrt(3)/3");
}

#[test]
fn split_where_a_step_or_an_absolute_value_changes() {
    assert_eq!(exact("abs(t)", &[-1.0, 0.0, 2.0], ("-1", "2")), "2.5");
    assert_eq!(exact("floor(t)", &[0.0, 1.0, 2.0], ("0", "2")), "1");
    assert_eq!(exact("ceil(t)", &[0.0, 1.0, 2.0], ("0", "2")), "3");
    assert_eq!(exact("sign(t)", &[-1.0, 0.0, 2.0], ("-1", "2")), "1");
    assert_eq!(exact("t*floor(t)", &[-2.0, -1.0, 0.0, 1.0, 1.5], ("-2", "1.5")), "4.125");
    assert_eq!(exact("abs(t^2 - 1)", &[0.0, 1.0, 2.0], ("0", "2")), "2");
    let pi = std::f64::consts::PI;
    assert_eq!(exact("abs(sin(t))", &[0.0, pi, 2.0 * pi], ("0", "2pi")), "4");
    let roots = [0.0, 1.0, 2.0_f64.sqrt(), 3.0_f64.sqrt(), 2.0];
    let _ = exact("floor(t^2)", &roots, ("0", "2"));
    let _ = exact("ln(floor(t))", &[1.0, 2.0, 3.0], ("1", "3"));
    let _ = exact("abs(floor(t) - 1)", &[0.0, 1.0, 2.0, 3.0], ("0", "3"));
}

#[test]
fn what_is_not_shown_stays_undecided() {
    for (f, lo, hi) in [
        // no value left of 0: not an integral, so not a divergent one
        ("ln(t)", "-1", "1"),
        ("1/(t*sqrt(t))", "-1", "1"),
        // more jumps than are listed, and points that depend on a letter
        ("floor(t)", "0", "1000"),
        ("1/(t - a)", "0", "1"),
        ("abs(t)", "0", "a"),
        // a pole at a root of a quintic isn't found, and nothing is claimed
        ("1/(t^5 + t - 1)", "0", "1"),
    ] {
        assert!(undecided(f, lo, hi), "∫ {f} from {lo} to {hi}");
    }
}

#[test]
fn a_guard_of_the_integrand_is_not_put_into_an_end() {
    // t/t is 1 where t ≠ 0: F's guard can't be read at 0, F can
    assert_eq!(exact("t/t", &[0.0, 1.0], ("0", "1")), "1");
    assert_eq!(exact("t/abs(t)", &[-1.0, 0.0, 5.0], ("-1", "5")), "4");
}
