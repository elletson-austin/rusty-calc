//! `rootsum` over a tower (I3i): the answers of I3h, whose coefficients hold ln x, eˣ or
//! atan x, evaluate, and are continuous (no jump of a complex log's branch cut) and real.

mod common;

use common::{assert_close, p};
use mathcore::{antiderivative, compile, diff};

/// ∫ f dx evaluated at `points`; checks F′ = f there (compiled derivative, and a central
/// difference), and that F has no jump between neighbouring samples of `grid`.
fn check(text: &str, points: &[f64], grid: (f64, f64)) {
    let f = p(text);
    let found = antiderivative(&f, "x").unwrap_or_else(|e| panic!("∫ {text}: {e}")).result;
    assert!(found.to_string().contains("rootsum"), "{found}");
    let big_f = compile(&found, &["x"]).unwrap_or_else(|e| panic!("{found}: {e}"));
    let d_f = compile(&diff(&found, "x").unwrap(), &["x"]).unwrap_or_else(|e| panic!("D {found}: {e}"));
    let integrand = compile(&f, &["x"]).unwrap();
    for &x in points {
        let h = 1e-5 * (1.0 + x.abs());
        let numeric = (big_f.eval(&[x + h]) - big_f.eval(&[x - h])) / (2.0 * h);
        assert_close(numeric, integrand.eval(&[x]), 1e-6, 1e-6);
        assert_close(d_f.eval(&[x]), integrand.eval(&[x]), 1e-9, 1e-9);
    }
    // continuity: neighbouring samples differ by at most what the slope allows
    let n = 2000;
    let step = (grid.1 - grid.0) / f64::from(n);
    let mut previous = big_f.eval(&[grid.0]);
    let mut largest_slope: f64 = 0.0;
    for i in 1..=n {
        let x = grid.0 + step * f64::from(i);
        let now = big_f.eval(&[x]);
        let slope = integrand.eval(&[x]).abs().max(integrand.eval(&[x - step]).abs());
        largest_slope = largest_slope.max(slope);
        assert!((now - previous).abs() <= 3.0 * step * slope + 1e-9, "jump at {x}: {previous} -> {now}");
        previous = now;
    }
}

#[test]
fn a_cubic_in_ln_x_and_x() {
    check(
        "(2*ln(x) + 3*x - 2*ln(x)^2 - 3*x*ln(x))/(ln(x)^3 - x^2*ln(x) - x^3)",
        &[0.37, 0.61, 1.7, 3.2],
        (0.05, 6.0),
    );
}

#[test]
fn the_same_over_e_to_the_x_and_atan_x() {
    check(
        "(2*x*e^(2*x) + 3*x^2*e^x - 2*e^(2*x) - 3*x*e^x)/(e^(3*x) - x^2*e^x - x^3)",
        &[0.37, 1.7, 3.2],
        (0.3, 3.5),
    );
    check(
        "((2*x*atan(x) + 3*x^2)/(1 + x^2) - 2*atan(x)^2 - 3*x*atan(x))/(atan(x)^3 - x^2*atan(x) - x^3)",
        &[0.37, 0.8, 1.7, 3.2],
        (0.2, 4.0),
    );
}

#[test]
fn one_function_of_x_beside_the_root() {
    // ln x, eˣ alone: the continuous branch of ln(w − r) in w
    check("1/(x*ln(x)^3 + x*ln(x) + x)", &[0.37, 1.7, 3.2], (0.05, 8.0));
    check("e^x/(e^(3*x) - e^x - 1)", &[0.7, 1.7, 3.2], (0.45, 5.0));
    check("1/(e^(3*x) - e^x - 1)", &[0.7, 1.7, 3.2], (0.45, 5.0));
    check("1/(e^(3*x) - e^x - 1)", &[-0.7, -1.7, 0.2], (-5.0, 0.3));
}

#[test]
fn a_rootsum_typed_by_hand_is_real_and_continuous() {
    // Σ α·ln(ln x − α) over the roots of z³ − z − 1: ln x − α crosses no cut for the complex
    // pair (Im is constant), and the real root's ln is ln|·|
    let f = compile(&p("rootsum(z^3 - z - 1, z, z*ln(ln(x) - z))"), &["x"]).unwrap();
    let mut previous = f.eval(&[0.01]);
    for i in 1..650 {
        let x = 0.01 + f64::from(i) * 0.005;
        let now = f.eval(&[x]);
        assert!(now.is_finite() && (now - previous).abs() < 0.2, "jump at {x}: {previous} -> {now}");
        previous = now;
    }
}

#[test]
fn a_branch_that_cannot_be_shown_continuous_is_refused_with_a_reason() {
    // the imaginary part of x² + z·x + z² ... has several terms: can't tell, not a wrong number
    let e = compile(&p("rootsum(z^3 - z - 1, z, ln(z*x*ln(x) + z^2 + x + 1))"), &["x"]).unwrap_err();
    assert!(e.message.contains("continuous"), "{}", e.message);
}

#[test]
fn atan_over_negative_x_and_the_substitution_route() {
    check(
        "((2*x*atan(x) + 3*x^2)/(1 + x^2) - 2*atan(x)^2 - 3*x*atan(x))/(atan(x)^3 - x^2*atan(x) - x^3)",
        &[-0.37, -1.7],
        (-4.0, -0.2),
    );
    // I3c2's route (u = ln x): a single ln x in the log's argument
    check("1/(x*(ln(x)^3 - ln(x) - 1))", &[0.5, 2.0, 5.0], (0.05, 3.5));
}
