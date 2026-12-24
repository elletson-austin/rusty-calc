mod common;

use common::{assert_close, p};
use mathcore::{compile, diff, linspace, simplify, substitute, substitute_all};

fn d(text: &str, var: &str) -> String {
    diff(&p(text), var).unwrap().to_string()
}

/// Compare the symbolic derivative to a central finite difference.
fn numeric_check(f_text: &str, var: &str, at: &[(&str, f64)]) {
    let names: Vec<&str> = at.iter().map(|(n, _)| *n).collect();
    let f = compile(&p(f_text), &names).unwrap();
    let df = compile(&diff(&p(f_text), var).unwrap(), &names).unwrap();
    let h = 1e-6;
    let point: Vec<f64> = at.iter().map(|(_, v)| *v).collect();
    let nudged =
        |dir: f64| -> Vec<f64> { at.iter().map(|(n, v)| if *n == var { v + dir * h } else { *v }).collect() };
    let expected = (f.eval(&nudged(1.0)) - f.eval(&nudged(-1.0))) / (2.0 * h);
    assert_close(df.eval(&point), expected, 1e-5, 1e-6);
}

#[test]
fn basic_rules() {
    assert_eq!(d("x^3", "x"), "3*x^2");
    assert_eq!(d("5", "x"), "0");
    assert_eq!(d("x", "x"), "1");
    assert_eq!(d("sin(x)", "x"), "cos(x)");
}

#[test]
fn partial_derivatives_use_the_variable_you_give() {
    assert_eq!(d("x^2*y", "x"), "2*x*y");
    assert_eq!(d("x^2*y", "y"), "x^2");
}

#[test]
fn no_derivative_at_a_kink() {
    // derivatives.md, decision 5: the derivative has no value where the function has a kink
    assert_eq!(d("abs(x)", "x"), "sign(x) {x ≠ 0}");
    assert_eq!(d("sign(x)", "x"), "0 {x ≠ 0}");
    assert_eq!(d("abs(sin(x))", "x"), "cos(x)*sign(sin(x)) {sin(x) ≠ 0}");
    let slope = compile(&diff(&p("abs(x)"), "x").unwrap(), &["x"]).unwrap();
    assert!(slope.eval(&[0.0]).is_nan());
    assert_eq!((slope.eval(&[-2.0]), slope.eval(&[3.0])), (-1.0, 1.0));
    // a kink in another variable: only x's derivative is undefined there
    assert_eq!(d("abs(x) + y", "y"), "1");
}

#[test]
fn mixed_partials_are_equal() {
    let f = p("sin(x*y) + x^3*y^2");
    let fxy = compile(&diff(&diff(&f, "x").unwrap(), "y").unwrap(), &["x", "y"]).unwrap();
    let fyx = compile(&diff(&diff(&f, "y").unwrap(), "x").unwrap(), &["x", "y"]).unwrap();
    for x in linspace(-2.0, 2.0, 7) {
        for y in linspace(-2.0, 2.0, 7) {
            assert_close(fxy.eval(&[x, y]), fyx.eval(&[x, y]), 1e-7, 0.0);
        }
    }
}

#[test]
fn diff_leaves_its_input_alone() {
    let f = p("x^2*y");
    let before = f.clone();
    diff(&f, "x").unwrap();
    assert_eq!(f, before); // also guaranteed by the type: diff takes &Expr
}

#[test]
fn derivatives_match_finite_differences() {
    for f in [
        "sin(x)*cos(x)",
        "x^x",
        "exp(2x)/x",
        "ln(x^2 + 1)",
        "sqrt(x)",
        "cbrt(x)",
        "tan(x)",
        "asin(x/2)",
        "acos(x/2)",
        "atan(x)",
        "sinh(x)",
        "cosh(x)",
        "tanh(x)",
        "asinh(x)",
        "acosh(x + 2)",
        "atanh(x/2)",
        "sec(x)",
        "csc(x)",
        "cot(x)",
        "|x|",
        "2^x",
        "-x^2",
        "log(x)",
        "gamma(x)",
        "gamma(x - 1.5)",
        "x!",
        "asec(x + 1)",
        "asec(x - 2)",
        "acsc(x + 1)",
        "acsc(x - 2)",
        "acot(x)",
        "acot(-x)",
        "sech(x)",
        "csch(x)",
        "coth(x)",
        "asech(x)",
        "acsch(x)",
        "acsch(-x)",
        "acoth(x + 1)",
        "acoth(x - 2)",
        "(2x)!",
        "lgamma(x^2)",
        "digamma(x)",
        "polygamma(2, 3x)",
        "erf(x)",
        "erfc(x^2)",
        "erf(2x - 3)",
        "beta(x, 2)",
        "beta(2.5, x)",
        "beta(x, x)",
        "beta(x - 1.5, 0.5)",
        "besselJ(0, x)",
        "besselJ(3, 2x)",
        "besselJ(-2, x^2)",
        "besselJ(30, 40x)",
    ] {
        numeric_check(f, "x", &[("x", 0.7)]);
    }
}

#[test]
fn partial_derivative_numerically() {
    numeric_check("x^2*sin(y) + exp(x*y)", "y", &[("x", 0.3), ("y", 1.1)]);
}

#[test]
fn diff_inside_an_expression_with_explicit_variable() {
    let f = compile(&p("diff(x^2*y, y)"), &["x", "y"]).unwrap();
    assert_close(f.eval(&[3.0, 5.0]), 9.0, 1e-12, 0.0);
}

#[test]
fn single_variable_diff_needs_no_variable() {
    let f = compile(&p("diff(x^3)"), &["x"]).unwrap();
    assert_close(f.eval(&[2.0]), 12.0, 1e-12, 0.0);
}

#[test]
fn diff_refuses_to_guess_the_variable() {
    let err = compile(&p("diff(x*y)"), &["x", "y"]).unwrap_err();
    assert!(err.message.contains("needs a variable"), "{err}");
}

#[test]
fn nested_diff() {
    let f = compile(&p("diff(diff(x^4, x), x)"), &["x"]).unwrap();
    assert_close(f.eval(&[1.0]), 12.0, 1e-12, 0.0);
}

#[test]
fn fundamental_theorem_of_calculus() {
    // d/dx ∫_0^x t^2 dt = x^2
    assert_eq!(d("integrate(t^2, t, 0, x)", "x"), "x^2");
}

/// Until D4 `diff` refused min and max; now it gives the piecewise one, with no value
/// where the two sides meet (a kink, decision 5) unless both change alike.
#[test]
fn min_and_max_follow_whichever_side_is_taken() {
    assert_eq!(d("max(x, 1)", "x"), "{1 < x: 1, x < 1: 0}");
    assert_eq!(d("min(x, 1)", "x"), "{x < 1: 1, 1 < x: 0}");
    assert_eq!(d("max(y, 1)", "x"), "0"); // constant in other variables, as before
    assert_eq!(d("min(x + 1, x + 1)", "x"), "1"); // both sides change alike: no kink
    // polygamma's order is still no place for a derivative
    assert!(diff(&p("polygamma(x, 2)"), "x").unwrap_err().message.contains("polygamma()"));
}

#[test]
fn substitute_respects_bound_variables() {
    // 1/t has a hole at 0, inside [-1, 5], so this stays an integral when read (C3, decision
    // 5; with √t, defined on all of [0, 5], it is worked out since the intervals of the
    // guards decide it)
    let f = p("integrate(x/t, t, -1, t)");
    let replaced = substitute(&f, "t", &p("5")).unwrap();
    assert_eq!(replaced, p("integrate(x/t, t, -1, 5)"));
}

#[test]
fn substitute_works_out_derivatives_first() {
    // ∂/∂x (x^2*y) at x = 3 is 6y, not ∂/∂x of 9y
    let replaced = substitute(&p("diff(x^2*y, x)"), "x", &p("3")).unwrap();
    assert_eq!(simplify(&replaced).to_string(), "6*y");
}

#[test]
fn leibniz_rule_for_variable_bounds() {
    // d/dx ∫_x^(x²) √t dt = √(x²)·2x - √x  (f(b) b' - f(a) a')
    let f = compile(&diff(&p("integrate(sqrt(t), t, x, x^2)"), "x").unwrap(), &["x"]).unwrap();
    for x in [0.5, 1.5, 2.0] {
        assert_close(f.eval(&[x]), 2.0 * x * x - x.sqrt(), 1e-12, 0.0);
    }
    // bounds that don't move give nothing
    assert_eq!(d("integrate(sqrt(t), t, 0, 1)", "x"), "0");
}

#[test]
fn an_integrand_that_moves_with_the_variable_is_refused() {
    let err = diff(&p("integrate(sqrt(t)*x, t, 0, x)"), "x").unwrap_err();
    assert!(err.message.contains("integrand depends on x"), "{err}");
}

#[test]
fn polygamma_has_no_derivative_in_its_order() {
    assert!(diff(&p("polygamma(x, 2)"), "x").unwrap_err().message.contains("polygamma()"));
    assert_eq!(d("polygamma(x, 2)", "y"), "0");
    assert_eq!(d("polygamma(2, x)", "x"), "polygamma(3, x)");
}

#[test]
fn derivative_of_a_sum_in_its_parameter() {
    // d/dx Σ_{k=1}^3 k x^k = Σ k² x^(k-1): at x = 2, 1 + 2·2·2 + 3·3·4 = 45
    let f = compile(&diff(&p("sum(k*x^k, k, 1, 3)"), "x").unwrap(), &["x"]).unwrap();
    assert_close(f.eval(&[2.0]), 45.0, 1e-12, 0.0);
    // its own index isn't a variable of it
    assert_eq!(d("sum(k*x^k, k, 1, 3)", "k"), "0");
}

#[test]
fn derivative_of_a_root_sum_whose_polynomial_is_free_of_the_variable() {
    // d/dx Σ_{z² = 2} z²x = Σ z² = 4 (the polynomial has no x, so its roots don't move)
    let f = compile(&diff(&p("rootsum(z^2 - 2, z, z^2*x)"), "x").unwrap(), &[]).unwrap();
    assert_close(f.eval(&[]), 4.0, 1e-9, 0.0);
    let g = compile(&p("rootsum(z^2 - 2, z, z^2*x)"), &["x"]).unwrap();
    assert_close(g.eval(&[3.0]), 12.0, 1e-9, 0.0);
}

#[test]
fn a_root_sum_whose_polynomial_moves_with_the_variable_uses_the_implicit_function_theorem() {
    // Σ_{z² = −x} z² = −2x, so d/dx is −2: the derivative used to treat the roots as fixed
    // and answer 0 (found by the coverage round), then to refuse ("its roots move"). Now it
    // differentiates by the implicit function theorem (D6, derivatives.md): −2 at each root
    // (fixed, independent of x), guarded by where z² + x has no repeated root (x ≠ 0).
    assert_eq!(
        diff(&p("rootsum(z^2 + x, z, z^2)"), "x").unwrap().to_string(),
        "rootsum(x + z^2, z, -1) {x ≠ 0}"
    );
    // z³ − x's roots move too; its derivative in x is a new root sum over the same roots,
    // guarded by where z³ − x has no repeated root (x ≠ 0 — a triple root only at x = 0)
    assert_eq!(
        diff(&p("rootsum(z^3 - x, z, z^2)"), "x").unwrap().to_string(),
        "rootsum(-x + z^3, z, 2/(3*z)) {x ≠ 0}"
    );
    // a polynomial free of y still differentiates in y (p doesn't move, the fixed case)
    assert!(diff(&p("rootsum(z^2 + x, z, z*y)"), "y").is_ok());
}

#[test]
fn substitute_renames_a_bound_variable_that_would_capture() {
    // x → z into Σ_z z·x must not become Σ_z z·z
    assert_eq!(
        substitute(&p("rootsum(z^2+1, z, z*x)"), "x", &p("z")).unwrap().to_string(),
        "rootsum(u^2 + 1, u, u*z)"
    );
    assert_eq!(substitute(&p("sum(k*x, k, 1, 3)"), "x", &p("k")).unwrap().to_string(), "sum(u*k, u, 1, 3)");
    // x → t into ∫₀¹ exp(x·t²) dt (held: no elementary antiderivative) must not become
    // ∫₀¹ exp(t³) dt (O9f C: it did, while the others
    // renamed)
    let integral = substitute(&p("integrate(exp(x*t^2), t, 0, 1)"), "x", &p("t")).unwrap();
    assert_eq!(integral.to_string(), "integrate(exp(t*u^2), u, 0, 1)");
    // the bound variable itself isn't replaced
    assert_eq!(substitute(&p("rootsum(z^2+1, z, z*x)"), "z", &p("5")).unwrap(), p("rootsum(z^2+1, z, z*x)"));
}

#[test]
fn substitute_all_replaces_together_and_avoids_capture() {
    use std::collections::BTreeMap;
    let both = BTreeMap::from([("x".to_string(), p("z")), ("y".to_string(), p("z + 1"))]);
    let f = substitute_all(&p("rootsum(z^2 - 2, z, z*x + y)"), &both).unwrap();
    // Σ over u² = 2 of (u·z + z + 1) = 0·z + 2(z + 1): 8 at z = 3
    assert_close(compile(&f, &["z"]).unwrap().eval(&[3.0]), 8.0, 1e-9, 0.0);
    // ∫_0^t s·t ds = t³/2: 4 at t = 2 (the integral's own t isn't the one put in)
    let h = substitute_all(
        &p("integrate(t*x, t, 0, y)"),
        &BTreeMap::from([("x".to_string(), p("t")), ("y".to_string(), p("t"))]),
    )
    .unwrap();
    assert_close(compile(&h, &["t"]).unwrap().eval(&[2.0]), 4.0, 1e-9, 0.0);
    // a bound z in a root sum isn't an outer z
    let k = substitute_all(
        &p("rootsum(z^2 - 2, z, z*x)"),
        &BTreeMap::from([("z".to_string(), p("3")), ("x".to_string(), p("5"))]),
    )
    .unwrap();
    assert_eq!(k, p("rootsum(z^2 - 2, z, z*5)"));
}

#[test]
fn a_renamed_bound_variable_isnt_replaced_by_a_value_for_its_new_name() {
    use std::collections::BTreeMap;
    // x → t renames ∫₀¹ x·t dt's t to u, the first free name, and u has a value of its own
    let values = BTreeMap::from([("x".to_string(), p("t")), ("u".to_string(), p("5"))]);
    for (text, expected) in [
        ("integrate(exp(x*t^2), t, 0, u)", "integrate(exp(t*u^2), u, 0, 5)"),
        ("sum(x*t, t, 0, u)", "sum(t*u, u, 0, 5)"),
        ("rootsum(t^2 - 2, t, x*t)", "rootsum(u^2 - 2, u, t*u)"),
    ] {
        assert_eq!(substitute_all(&p(text), &values).unwrap().to_string(), expected, "{text}");
    }
}
