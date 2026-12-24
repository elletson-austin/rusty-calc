//! Dual numbers (D1, docs/design/derivatives.md): `Compiled::eval_jvp` gives a value and its
//! derivative in a direction, exactly. Random formulas against `diff` are in properties.rs.

mod common;

use common::{assert_close, p};
use mathcore::{Compiled, compile, diff};

fn f(text: &str, inputs: &[&str]) -> Compiled {
    compile(&p(text), inputs).unwrap()
}

/// The derivative of a one-input formula at x.
fn slope(text: &str, x: f64) -> f64 {
    f(text, &["x"]).eval_jvp(&[x], &[1.0]).1
}

#[test]
fn value_and_derivative_in_one_pass() {
    // (3 + ε)² = 9 + 6ε
    assert_eq!(f("x^2", &["x"]).eval_jvp(&[3.0], &[1.0]), (9.0, 6.0));
    assert_close(slope("sin(x)*exp(x)", 0.7), (0.7f64.cos() + 0.7f64.sin()) * 0.7f64.exp(), 1e-15, 0.0);
    assert_close(slope("1/x", 4.0), -1.0 / 16.0, 1e-15, 0.0);
    assert_close(slope("x^x", 2.0), 4.0 * (2f64.ln() + 1.0), 1e-15, 0.0);
    // a negative base with a whole power
    assert_eq!(slope("x^3", -2.0), 12.0);
}

#[test]
fn partial_and_directional_derivatives() {
    // x²y at (1, 2): ∂/∂x = 2xy = 4, ∂/∂y = x² = 1, and along (3, 4): 4·3 + 1·4
    let g = f("x^2*y", &["x", "y"]);
    assert_eq!(g.eval_jvp(&[1.0, 2.0], &[1.0, 0.0]), (2.0, 4.0));
    assert_eq!(g.eval_jvp(&[1.0, 2.0], &[0.0, 1.0]), (2.0, 1.0));
    assert_eq!(g.eval_jvp(&[1.0, 2.0], &[3.0, 4.0]).1, 16.0);
}

#[test]
fn the_rules_are_diffs() {
    // each function's rule is its compiled `diff` (decision 4): they agree exactly
    for (text, x) in [("gamma(x)", 2.5), ("erf(x)", 0.3), ("acoth(x)", 2.0), ("lgamma(x)", 4.2), ("x!", 1.5)]
    {
        let symbolic = compile(&diff(&p(text), "x").unwrap(), &["x"]).unwrap().eval(&[x]);
        assert_eq!(slope(text, x), symbolic, "{text} at {x}");
    }
    // two arguments: ∂/∂x of besselJ(2, x) and beta(x, 3)
    for (text, x) in [("besselJ(2, x)", 1.3), ("beta(x, 3)", 0.8), ("polygamma(1, x)", 2.0)] {
        let symbolic = compile(&diff(&p(text), "x").unwrap(), &["x"]).unwrap().eval(&[x]);
        assert_close(slope(text, x), symbolic, 1e-14, 0.0);
    }
}

#[test]
fn no_derivative_at_a_kink_or_jump() {
    // decision 5
    assert!(slope("abs(x)", 0.0).is_nan());
    assert_eq!((slope("abs(x)", -2.0), slope("abs(x)", 3.0)), (-1.0, 1.0));
    assert!(slope("sign(x)", 0.0).is_nan());
    assert_eq!(slope("sign(x)", 0.5), 0.0);
    assert!(slope("floor(x)", 2.0).is_nan() && slope("ceil(x)", -1.0).is_nan());
    assert_eq!((slope("floor(x)", 2.5), slope("ceil(x)", 0.1)), (0.0, 0.0));
    // √x at 0: an infinite slope, not a number
    assert_eq!(slope("sqrt(x)", 0.0), f64::INFINITY);
}

#[test]
fn an_input_that_does_not_move_changes_nothing() {
    // ∂/∂y of |x| + y at x = 0 is 1, though |x| has no derivative in x there
    assert_eq!(f("abs(x) + y", &["x", "y"]).eval_jvp(&[0.0, 5.0], &[0.0, 1.0]), (5.0, 1.0));
    assert!(f("abs(x) + y", &["x", "y"]).eval_jvp(&[0.0, 5.0], &[1.0, 0.0]).1.is_nan());
}

#[test]
fn moving_at_rate_zero_is_still_moving() {
    // the tip of a cone: x² + y² moves at rate 0 at the origin, and √ has an infinite
    // rate there, so the slope is ∞·0, no number; not the 0 that dropping it would give
    let cone = f("sqrt(x^2 + y^2)", &["x", "y"]);
    assert!(cone.gradient_at(&[0.0, 0.0]).iter().all(|g| g.is_nan()));
    let away = cone.gradient_at(&[3.0, 4.0]);
    assert_close(away[0], 0.6, 1e-15, 0.0);
    assert_close(away[1], 0.8, 1e-15, 0.0);
    // a rate of 0 times a finite rate is 0: sin(x²) at 0
    assert_eq!(slope("sin(x^2)", 0.0), 0.0);
}

#[test]
fn a_zeroth_power_does_not_move() {
    // x⁰ is 1 wherever it's defined, a constant: so e⁷²⁹·x⁰ (∞ times it) has derivative
    // 0, as `diff` says, not ∞·0. Built by hand: reading would fold x⁰ to 1 first.
    use mathcore::{BinOp, Expr, Func};
    let x_to_0 = Expr::bin(BinOp::Pow, Expr::var("x"), Expr::int(0));
    let e = Expr::bin(BinOp::Mul, Expr::call(Func::Exp, Expr::int(729)), x_to_0);
    let (value, slope) = compile(&e, &["x"]).unwrap().eval_jvp(&[0.5], &[1.0]);
    assert_eq!(value, f64::INFINITY);
    assert_eq!(slope, 0.0);
    assert_eq!(diff(&e, "x").unwrap().to_string(), "0");
}

#[test]
fn min_and_max_by_duals_and_by_diff() {
    // `diff` refused these until D4; now both paths answer, and agree (D4's tests below)
    assert_eq!(diff(&p("min(x, 1)"), "x").unwrap().to_string(), "{x < 1: 1, 1 < x: 0}");
    assert_eq!((slope("min(x, 1)", 0.5), slope("min(x, 1)", 2.0)), (1.0, 0.0));
    assert_eq!((slope("max(x^2, 1)", 2.0), slope("max(x^2, 1)", 0.5)), (4.0, 0.0));
    // a tie is a kink, unless both sides change alike
    assert!(slope("min(x, 1)", 1.0).is_nan());
    assert!(slope("max(x, 2x - 1)", 1.0).is_nan(), "slopes 1 and 2 meet at x = 1");
    assert_eq!(slope("min(x + 1, x + 1)", 0.0), 1.0);
}

#[test]
fn integrals_carry_their_derivatives() {
    // ∫₀ˣ t·x dt = x³/2: x in the bound and in the integrand (Leibniz plus under the sign)
    assert_close(slope("integrate(t*x, t, 0, x)", 2.0), 6.0, 1e-12, 0.0);
    // ∫₀¹ sin(x·t) dt, differentiated under the integral sign: ∫₀¹ t·cos(x·t) dt
    let expected = f("integrate(t*cos(x*t), t, 0, 1)", &["x"]).eval(&[0.8]);
    assert_close(slope("integrate(sin(x*t), t, 0, 1)", 0.8), expected, 1e-12, 0.0);
}

#[test]
fn conditions_are_checked_on_the_value() {
    // x {x > 0}: the value and slope where it holds, nothing where it doesn't
    assert_eq!(f("x^2 {x > 0}", &["x"]).eval_jvp(&[3.0], &[1.0]), (9.0, 6.0));
    let (value, slope) = f("x^2 {x > 0}", &["x"]).eval_jvp(&[-3.0], &[1.0]);
    assert!(value.is_nan() && slope.is_nan());
}

// --- D3: a jump has no derivative in the symbolic path either ---------------------

/// `floor` and `ceil` are flat between whole numbers and jump at them, so their
/// derivative is 0 off ℤ and has no value on it. The dual path said so from the start
/// (NaN at a whole number); `diff` could not, because "x is not a whole number" had no
/// condition (decision 5's own note). `Condition::NotInteger` says it, so both paths
/// agree — before this, `diff(floor(x))` was a bare 0, claiming a derivative at every
/// whole number.
#[test]
fn a_jump_has_no_derivative_in_either_path() {
    assert_eq!(diff(&p("floor(x)"), "x").unwrap().to_string(), "0 {x not in Z}");
    assert_eq!(diff(&p("ceil(x)"), "x").unwrap().to_string(), "0 {x not in Z}");
    // the condition is on the argument, as the jump is
    assert_eq!(diff(&p("floor(2*x)"), "x").unwrap().to_string(), "0 {2*x not in Z}");
    assert_eq!(diff(&p("floor(x^2)"), "x").unwrap().to_string(), "0 {x^2 not in Z}");
}

/// What the guard means, where the dual path already had it: no value on ℤ, 0 off it.
#[test]
fn the_jump_guard_agrees_with_the_dual_path() {
    let formula = diff(&p("floor(x)"), "x").unwrap();
    let compiled = compile(&formula, &["x"]).unwrap();
    for whole in [-2.0, -1.0, 0.0, 1.0, 3.0] {
        assert!(compiled.eval(&[whole]).is_nan(), "no derivative at {whole}");
    }
    for between in [-1.5, 0.25, 2.75] {
        assert_eq!(compiled.eval(&[between]), 0.0, "flat at {between}");
    }
}

// --- D4: min and max differentiate to a piecewise ---------------------------------

/// `diff` refused `min` and `max` (so only the dual path had them, D1), yet the answer is
/// a piecewise one that `diff` already knows how to build: min(a, b) follows whichever
/// side is smaller, and has no derivative where they meet (decision 5's kink).
#[test]
fn min_and_max_differentiate_to_a_piecewise() {
    assert_eq!(diff(&p("min(x, x^2)"), "x").unwrap().to_string(), "{x < x^2: 1, x^2 < x: 2*x}");
    assert_eq!(diff(&p("max(x, x^2)"), "x").unwrap().to_string(), "{x^2 < x: 1, x < x^2: 2*x}");
    // a side that doesn't move is still a side
    assert_eq!(diff(&p("max(x, 1)"), "x").unwrap().to_string(), "{1 < x: 1, x < 1: 0}");
}

/// The piecewise answer agrees with the dual path, including having no value at the kink.
#[test]
fn the_min_derivative_agrees_with_the_dual_path() {
    let formula = diff(&p("min(x, x^2)"), "x").unwrap();
    let by_formula = compile(&formula, &["x"]).unwrap();
    let by_duals = compile(&p("min(x, x^2)"), &["x"]).unwrap();
    for x in [-2.0, -0.5, 0.25, 0.75, 2.0, 3.0] {
        let (a, b) = (by_formula.eval(&[x]), by_duals.eval_jvp(&[x], &[1.0]).1);
        assert!((a - b).abs() < 1e-12, "min′ at {x}: {a} vs {b}");
    }
    // x = 0 and x = 1 are kinks: neither path has a derivative there
    for kink in [0.0, 1.0] {
        assert!(by_formula.eval(&[kink]).is_nan(), "formula at {kink}");
        assert!(by_duals.eval_jvp(&[kink], &[1.0]).1.is_nan(), "duals at {kink}");
    }
}
