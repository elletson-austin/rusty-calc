mod common;

use common::{assert_close, p};
use mathcore::{compile, diff, linspace, simplify, substitute};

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

#[test]
fn min_and_max_have_no_derivative() {
    assert!(diff(&p("max(x, 1)"), "x").unwrap_err().message.contains("max()"));
    assert_eq!(d("max(y, 1)", "x"), "0"); // but they're constant in other variables
}

#[test]
fn substitute_respects_bound_variables() {
    // √t isn't defined everywhere, so this stays an integral when read (C3, decision 5)
    let f = p("integrate(sqrt(t)*x, t, 0, t)");
    let replaced = substitute(&f, "t", &p("5")).unwrap();
    assert_eq!(replaced, p("integrate(sqrt(t)*x, t, 0, 5)"));
}

#[test]
fn substitute_works_out_derivatives_first() {
    // ∂/∂x (x^2*y) at x = 3 is 6y, not ∂/∂x of 9y
    let replaced = substitute(&p("diff(x^2*y, x)"), "x", &p("3")).unwrap();
    assert_eq!(simplify(&replaced).to_string(), "6*y");
}
