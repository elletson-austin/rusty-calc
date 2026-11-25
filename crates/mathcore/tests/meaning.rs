//! `meaning`: whether two plot texts are the same plot, however they're written.

use mathcore::meaning;

fn same(a: &str, b: &str) -> bool {
    meaning(a) == meaning(b)
}

#[test]
fn spacing_parentheses_and_the_inferred_side_dont_matter() {
    for (a, b) in [
        ("y=x^2", "y = x^2"),
        ("y = x^2", "x^2"),
        ("y = x^2", "y = (x^2)"),
        ("y = 2x", "y = 2*x"),
        ("y = 2x", "y=2.0x"),
        ("x = y^2", "y^2"), // inferred: x = y^2
        ("z = x*y", "x*y"),
        ("z = x*y", "z = xy"),
        ("  y = sin( x )  ", "y=sin(x)"),
        ("y = 5!", "y = factorial(5)"),
    ] {
        assert!(same(a, b), "{a} and {b} should be the same plot");
    }
}

#[test]
fn the_same_canonical_form_is_the_same_plot() {
    for (a, b) in [
        ("y = x + 1", "y = 1 + x"),
        ("y = 2x + x", "y = 3x"),
        ("y = x*x", "y = x^2"),
        ("z = x*y*x", "z = y*x^2"),
        ("y = 0.1x + 0.2x", "y = 0.3x"),
        ("y = 1/x + 1/x", "y = 2/x"), // nothing cancelled: no guard
        ("y = 2(x + 1)", "y = 2x + 2"),
        ("y = sin(x + x)", "y = sin(2x)"),
        ("y = 1/2 x", "y = 0.5x"),
        ("x*y - y*x + x", "z = x"), // the output is inferred from the text as written
        ("y = x/x", "y = x^2/x^2"), // both 1 {x ≠ 0}: the same, holes and all
        // compared expanded (C2 decision 3)
        ("y = (x + 1)^2", "y = x^2 + 2x + 1"),
        ("y = sin(2(x + 1))", "y = sin(2x + 2)"),
        ("z = (x - y)*(x + y)", "z = x^2 - y^2"),
        ("y = (x + 1)^2/x", "y = x + 2 + 1/x"),
    ] {
        assert!(same(a, b), "{a} and {b} should be the same plot");
    }
}

#[test]
fn what_cancelled_keeps_plots_apart() {
    for (a, b) in [
        ("y = x/x", "y = 1"),           // a hole at 0
        ("y = x^2/x", "y = x"),         // the same hole
        ("y = ln(x) - ln(x)", "y = 0"), // defined only for x > 0
    ] {
        assert!(!same(a, b), "{a} and {b} should be different plots");
    }
}

#[test]
fn different_expressions_are_different_plots() {
    for (a, b) in [
        ("y = a*x", "y = 2x"),                       // the same only while a = 2
        ("y = 0.1x", "y = approx(0.1)*x"),           // exact and approximate numbers differ
        ("y = 1/(x + 1)^2", "y = 1/(x^2 + 2x + 1)"), // denominators aren't expanded
        ("y = (x + 1)^2/(x + 1)", "y = x + 1"),      // ...and holes still count
        ("y = x^2", "x = x^2"),                      // a different output... (and an invalid one)
        ("y = x^2", "z = x^2"),
        ("x^2", "y^2"),
        ("y = x", "y = x^2"),
    ] {
        assert!(!same(a, b), "{a} and {b} should be different plots");
    }
}

#[test]
fn defined_names_are_matched_as_written() {
    // undefined here, so `a` and `rho` read as letters, the same way in both texts
    assert!(same("y = a*x", "y=ax"));
    assert!(same("y = rho*x", "y = rhox"));
    // a call with several arguments doesn't parse without definitions: compared as text
    // without spaces
    assert!(same("y = f(x, 2)", "y=f(x,2)"));
    assert!(!same("y = f(x, 2)", "y = f(2, x)"));
}

#[test]
fn parametric_curves() {
    for (a, b) in [
        ("(cos(t),sin(t))", "(cos(t), sin(t))"),
        ("(cos(t), sin(t))", "( cos(t) , sin(t) )"),
        ("(cos(t), sin(t))", "(cos(t), sin(t)) for t from 0 to 2*pi"), // the default range
        ("(cos(t), sin(t)) for t from 0 to 2pi", "(cos(t), sin(t)) FOR t FROM 0 TO 2*pi"),
        ("(t, t) for t from -1 to 1", "(t,t) for  t  from  -1  to  1"),
        ("(t, t) for t from 0 to k", "(t, t) for t from 0 to k"),
        ("(t + 1, t*t)", "(1 + t, t^2)"),
        ("(t, t) for t from 0 to k + k", "(t, t) for t from 0 to 2k"),
        ("(cos(t), sin(t)) for t from 0 to 2pi", "(cos(t), sin(t)) for t from 0 to pi + pi"),
        ("(t, t) for t from 1/2 to 1", "(t, t) for t from 0.5 to 1"),
    ] {
        assert!(same(a, b), "{a} and {b} should be the same plot");
    }
    for (a, b) in [
        ("(cos(t), sin(t))", "(sin(t), cos(t))"),
        ("(cos(t), sin(t))", "(cos(t), sin(t), 0)"),
        ("(cos(t), sin(t))", "(cos(t), sin(t)) for t from 0 to pi"),
        // ends are compared exactly (O2): this decimal is a fraction near 2π, not 2π
        ("(cos(t), sin(t))", "(cos(t), sin(t)) for t from 0 to 6.283185307179586"),
        ("(t, t) for t from 0 to k", "(t, t) for t from 0 to 3"),
        ("(cos(t), sin(t))", "y = cos(t)"),
    ] {
        assert!(!same(a, b), "{a} and {b} should be different plots");
    }
}
