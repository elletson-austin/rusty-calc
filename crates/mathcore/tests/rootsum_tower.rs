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
fn atan_over_negative_x_and_the_substitution_route() {
    check(
        "((2*x*atan(x) + 3*x^2)/(1 + x^2) - 2*atan(x)^2 - 3*x*atan(x))/(atan(x)^3 - x^2*atan(x) - x^3)",
        &[-0.37, -1.7],
        (-4.0, -0.2),
    );
    // I3c2's route (u = ln x): a single ln x in the log's argument
    check("1/(x*(ln(x)^3 - ln(x) - 1))", &[0.5, 2.0, 5.0], (0.05, 3.5));
}

#[test]
fn a_branch_that_cannot_be_told_is_refused_with_a_reason() {
    // several terms in the imaginary part, and no way to follow the argument: sin has no
    // bound over a step, and a second input leaves no line to follow
    for (text, inputs) in [
        ("rootsum(z^3 - z - 1, z, ln(z*x*sin(x) + z^2 + x + 1))", vec!["x"]),
        ("rootsum(z^3 - z - 1, z, ln(z*y*ln(x) + z^2 + x + 1))", vec!["x", "y"]),
    ] {
        let e = compile(&p(text), &inputs).unwrap_err();
        assert!(e.message.contains("continuous"), "{}", e.message);
    }
    // the argument is defined nowhere a path would start
    let e = compile(&p("rootsum(z^3 - z - 1, z, ln(z*ln(-1 - x^2) + z^2*ln(-2 - x^2) + x))"), &["x"])
        .unwrap_err();
    assert!(e.message.contains("can't tell the branch"), "{}", e.message);
}

/// Σ α·ln(g − α·h) over the roots of z³ − z − 1 differentiates to
/// (g′(2g + 3h)h − h′(2g² + 3gh))/(g³ − gh² − h³): that integrand, for g and h in different
/// functions of x, so that the log's argument mixes them (refused before the unwound log).
fn mixed(g: &str, dg: &str, h: &str, dh: &str) -> String {
    format!(
        "(({dg})*(2*({g}) + 3*({h}))*({h}) - ({dh})*(2*({g})^2 + 3*({g})*({h})))/(({g})^3 - ({g})*({h})^2 - ({h})^3)"
    )
}

#[test]
fn two_terms_in_the_imaginary_part() {
    // Im(ln x − α(x + atan x)) has x and atan x
    check(&mixed("ln(x)", "1/x", "x + atan(x)", "1 + 1/(1 + x^2)"), &[0.5, 2.0, 4.0], (0.02, 8.0));
    check(&mixed("ln(x)", "1/x", "x - 1", "1"), &[0.5, 2.0, 4.0], (0.02, 8.0));
    check(&mixed("x", "1", "e^x + x", "e^x + 1"), &[-3.0, 0.5, 2.0], (-6.0, 6.0));
}

#[test]
fn an_argument_that_crosses_the_negative_reals() {
    // at x = 1 (where ln x = 0) each is a negative number: the principal log would jump there
    check(&mixed("x - 2", "1", "ln(x)", "1/x"), &[0.5, 2.0, 4.0], (0.02, 8.0));
    check(&mixed("-x", "-1", "ln(x)", "1/x"), &[0.5, 2.0, 4.0], (0.02, 8.0));
    check(&mixed("atan(x) - 1", "1/(1 + x^2)", "x", "1"), &[-3.0, 0.5, 2.0], (-6.0, 6.0));
    check(&mixed("e^x", "e^x", "x + 1", "1"), &[-3.0, 0.5, 2.0], (-6.0, 6.0));
}

#[test]
fn an_argument_that_winds_more_than_once() {
    // ln((ln x − α(x − 2))⁴) turns four times as far: it differs from 4·ln(…) by a constant
    let four = compile(&p("rootsum(z^3 - z - 1, z, z*ln((ln(x) - z*(x - 2))^4))"), &["x"]).unwrap();
    let one = compile(&p("4*rootsum(z^3 - z - 1, z, z*ln(ln(x) - z*(x - 2)))"), &["x"]).unwrap();
    let constant = four.eval(&[1.0]) - one.eval(&[1.0]);
    for i in 1..=2000 {
        let x = 0.004 * f64::from(i);
        // the real root's ln has a singularity where ln x = α(x − 2), near 2.768, where S⁴
        // written out loses its digits
        if (x - 2.768).abs() < 0.05 {
            continue;
        }
        let (a, b) = (four.eval(&[x]), one.eval(&[x]));
        assert_close(a - b, constant, 1e-6, 1e-6);
    }
    // the far ends of the domain are reached
    for x in [1e-9, 1e-3, 1e3, 1e9] {
        assert!(four.eval(&[x]).is_finite(), "{x}");
    }
}

#[test]
fn a_value_depends_on_x_alone() {
    // the same number whatever order the points come in, and from a fresh compile; NaN
    // outside the atoms' domain
    let text = "rootsum(z^3 - z - 1, z, z*ln(x - 2 - z*ln(x)))";
    let (f, g) = (compile(&p(text), &["x"]).unwrap(), compile(&p(text), &["x"]).unwrap());
    let points = [7.5, 0.01, 1.0, 1.0001, 300.0, 0.3];
    let forward: Vec<f64> = points.iter().map(|&x| f.eval(&[x])).collect();
    let backward: Vec<f64> = points.iter().rev().map(|&x| g.eval(&[x])).collect();
    assert!(forward.iter().zip(backward.iter().rev()).all(|(a, b)| a.to_bits() == b.to_bits()));
    assert!(f.eval(&[-1.0]).is_nan() && f.eval(&[0.0]).is_nan());
}

#[test]
fn a_zero_of_the_argument_where_the_logs_cancel_is_stepped_over() {
    // at x = 1, g = h = 0: every ln has a singularity, the sum none (the roots add to 0).
    // At x = 0, the same for g = x, h = atan x, and for h = x, g = atan x
    check(&mixed("ln(x)", "1/x", "x - 1", "1"), &[0.5, 2.0], (0.6, 1.503));
    check(&mixed("x", "1", "atan(x)", "1/(1 + x^2)"), &[-2.0, 2.0], (-3.0, 3.003));
    check(&mixed("atan(x)", "1/(1 + x^2)", "x", "1"), &[-2.0, 2.0], (-3.0, 3.003));
}
