//! `rootsum(p, z, f)` (I3c2, docs/design/cas/i3-risch.md, decision 6): Σ f over the roots
//! z of p, read, printed, differentiated and evaluated by p's numeric roots. Where it comes
//! from (∫ of a rational function) is in integrate.rs.

mod common;

use common::{assert_close, p};
use mathcore::{Expr, compile, diff};

fn value(text: &str) -> f64 {
    compile(&p(text), &[]).unwrap_or_else(|e| panic!("{text}: {e}")).eval(&[])
}

#[test]
fn sums_over_the_roots() {
    // ±i: i² + (−i)² = −2; ±√2: 2 + 2 = 4; the cube roots of 1 add up to 0
    assert_close(value("rootsum(z^2 + 1, z, z^2)"), -2.0, 0.0, 1e-14);
    assert_close(value("rootsum(z^2 - 2, z, z^2)"), 4.0, 0.0, 1e-14);
    assert_close(value("rootsum(z^3 - 1, z, z)"), 0.0, 0.0, 1e-14);
    // Σ 1/α over the roots of z³ + z + 1 is −(coefficient of z)/(constant) = −1
    assert_close(value("rootsum(z^3 + z + 1, z, 1/z)"), -1.0, 0.0, 1e-13);
    // with an input: Σ (x − α)⁻¹ over the roots of p is p′(x)/p(x)
    let f = compile(&p("rootsum(z^3 + z + 1, z, 1/(x - z))"), &["x"]).unwrap();
    assert_close(f.eval(&[2.0]), 13.0 / 11.0, 1e-14, 0.0);
}

#[test]
fn read_and_printed_back() {
    let text = "rootsum(z^3 + z + 1, z, z*ln(x - z))";
    assert_eq!(p(text).to_string(), text);
    // z is bound: x is the only free variable, and an outer z is a different one
    assert_eq!(mathcore::free_vars(&p(text)).into_iter().collect::<Vec<_>>(), ["x"]);
    let replaced = mathcore::substitute(&p(text), "x", &p("z + 1")).unwrap();
    assert_eq!(replaced.to_string(), "rootsum(u^3 + u + 1, u, u*ln(z + 1 - u))");
}

#[test]
fn derivatives_are_root_sums() {
    // d/dx Σ α·ln(x − α) = Σ α/(x − α): the roots don't move with x
    let d = diff(&p("rootsum(z^3 + z + 1, z, z*ln(x - z))"), "x").unwrap();
    assert_eq!(d.to_string(), "rootsum(z^3 + z + 1, z, z/(x - z))");
    // the dual numbers agree with it
    let f = compile(&p("rootsum(z^3 + z + 1, z, z*ln(x - z))"), &["x"]).unwrap();
    let g = compile(&d, &["x"]).unwrap();
    assert_close(f.eval_jvp(&[0.7], &[1.0]).1, g.eval(&[0.7]), 1e-14, 1e-14);
}

/// D6 (derivatives.md): when p's coefficients hold x, each root moves with it, by the
/// implicit function theorem (the same one `implicitdiff` uses). This used to be refused
/// ("its roots move"); now it differentiates, guarded by where p has no repeated root.
#[test]
fn a_moving_polynomial_s_roots_move_by_the_implicit_function_theorem() {
    // p(z, x) = z² − z − x has roots r₁ + r₂ = 1, r₁r₂ = −x (Vieta), so Σ z² over them is
    // (r₁ + r₂)² − 2r₁r₂ = 1 + 2x by hand: its derivative in x is the constant 2, however
    // the two roots individually move.
    let d = diff(&p("rootsum(z^2 - z - x, z, z^2)"), "x").unwrap();
    assert_eq!(d.to_string(), "rootsum(-x + z^2 - z, z, 2*z/(2*z - 1)) {4*x + 1 ≠ 0}");
    // the guard is p has a repeated root exactly where 1 + 4x = 0 (the usual quadratic
    // discriminant, up to the constant factor `resultant` leaves in): away from there, cross
    // -checked against the roots moving for real, not just formally. r₁,₂ = (1 ± √(1+4x))/2.
    let Expr::Guarded(sum, _) = &d else { panic!("expected a guarded root sum, got {d}") };
    let Expr::RootSum { body, .. } = sum.as_ref() else { panic!("expected a root sum, got {sum}") };
    let per_root = compile(body, &["z", "x"]).unwrap();
    for x0 in [0.1f64, 0.8, 3.5, 20.0] {
        let d2 = (1.0 + 4.0 * x0).sqrt();
        let (r1, r2) = ((1.0 + d2) / 2.0, (1.0 - d2) / 2.0);
        let total = per_root.eval(&[r1, x0]) + per_root.eval(&[r2, x0]);
        assert_close(total, 2.0, 1e-9, 0.0);
    }
}

#[test]
fn what_cannot_be_evaluated_says_so() {
    for (text, why) in [
        ("rootsum(z^3 + z + 1, z, sin(z))", "not sin"),
        ("rootsum((z - 1)^2, z, z)", "repeated root"),
        ("rootsum(z^2 + x, z, z)", "polynomial in its variable"),
        ("rootsum(2, z, z)", "no roots"),
        // two inputs in one ln: its branch can't be shown continuous (I3i; was "more than one variable")
        ("rootsum(z^3 + 1, z, ln(z*x*y))", "several inputs"),
    ] {
        let found = compile(&p(text), &["x", "y"]).map(|_| ());
        let message = found.expect_err(text).message;
        assert!(message.contains(why), "{text}: {message}");
    }
    assert!(mathcore::parse("rootsum(z^2 + 1, z^2, z)").is_err(), "the second argument is a variable");
}

// ---- coverage round (O8j) ---------------------------------------------------------------

#[test]
fn constants_and_a_plain_ln_are_summed_over_the_roots() {
    // Σ π z² over z = ±√2 is π(2 + 2) = 4π
    assert_close(value("rootsum(z^2 - 2, z, pi*z^2)"), 4.0 * std::f64::consts::PI, 1e-14, 0.0);
    // Σ ln(z + 3) = ln((3 + √2)(3 - √2)) = ln 7
    assert_close(value("rootsum(z^2 - 2, z, ln(z + 3))"), 7f64.ln(), 1e-14, 0.0);
    // Σ z⁻¹ = 1/√2 - 1/√2 = 0, and Σ z⁻² = 2·(1/2) = 1
    assert_close(value("rootsum(z^2 - 2, z, z^(-1))"), 0.0, 0.0, 1e-14);
    assert_close(value("rootsum(z^2 - 2, z, z^(-2))"), 1.0, 1e-14, 0.0);
}

#[test]
fn more_of_what_cannot_be_evaluated() {
    for (text, why) in [
        ("rootsum(z^2 - 2, z, z^(1/2))", "a power that isn't a whole number"),
        ("rootsum(z^2 - 2, z, z^100)", "a power that isn't a whole number"),
        ("rootsum(z^2 - 2, z, min(z, 1))", "not min"),
        ("rootsum(z^2 - 2, z, abs(z))", "not abs"),
        ("rootsum(z^2 - 2, z, rootsum(w^2 - 1, w, w*z))", "not rootsum"),
        ("rootsum(z^70 - 2, z, z)", "degree above 64"),
        ("rootsum(z^2 - 2, z, ln(0*z))", "ln of 0"),
        ("rootsum(z^2 - 2, z, i)", "imaginary unit"),
    ] {
        let message = compile(&p(text), &["x"]).map(|_| ()).expect_err(text).message;
        assert!(message.contains(why), "{text}: {message}");
    }
}

/// A function of no variable in the body is a number, however it is written (found by
/// `exact_definite_integrals_match_numeric` at 20 000 cases: ∫ atan((x + sin(1))²) dx has
/// sin(1) in its root sum's ln, which the evaluator refused as "not sin").
#[test]
fn a_function_of_no_variable_in_the_body_is_a_number() {
    let s = 1f64.sin();
    // Σ (z + sin 1)² over ±i: (i + s)² + (−i + s)² = 2s² − 2
    assert_close(value("rootsum(z^2 + 1, z, (z + sin(1))^2)"), 2.0 * s * s - 2.0, 0.0, 1e-13);
    // in an ln of x, as the Risch algorithm writes it
    let f = compile(&p("rootsum(z^2 - 2, z, ln(x + sin(1)*z))"), &["x"]).unwrap();
    let expected = ((3.0 + s * 2f64.sqrt()) * (3.0 - s * 2f64.sqrt())).ln();
    assert_close(f.eval(&[3.0]), expected, 1e-13, 0.0);
    // still refused where it depends on the root or on x
    assert!(compile(&p("rootsum(z^2 + 1, z, sin(z))"), &[]).is_err());
}

#[test]
fn a_part_without_the_root_may_hold_any_function() {
    // I3i: a sum, ln x, eˣ with no z in it is an atom, worked out once per point
    assert_close(value("rootsum(z^2 - 2, z, sum(k, k, 1, 3))"), 12.0, 1e-14, 0.0);
    let f = compile(&p("rootsum(z^2 - 2, z, z^2*ln(x) + e^x)"), &["x"]).unwrap();
    assert_close(f.eval(&[2.0]), 4.0 * 2f64.ln() + 2.0 * 2f64.exp(), 1e-13, 0.0);
    // but not a function of the root
    assert!(compile(&p("rootsum(z^2 - 2, z, sin(z)*ln(x))"), &["x"]).is_err());
}

#[test]
fn ln_of_a_function_of_x_alone_is_an_atom() {
    // was refused as "isn't a polynomial in its variable": ln(1/x) has no z
    let f = compile(&p("rootsum(z^2 - 2, z, ln(1/x))"), &["x"]).unwrap();
    assert_close(f.eval(&[2.0]), -2.0 * 2f64.ln(), 1e-13, 0.0);
}
