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
fn different_expressions_are_different_plots() {
    for (a, b) in [
        ("y = x + 1", "y = 1 + x"), // equal values, written differently
        ("y = a*x", "y = 2x"),      // the same only while a = 2
        ("y = x^2", "x = x^2"),     // a different output... (and an invalid one)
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
    ] {
        assert!(same(a, b), "{a} and {b} should be the same plot");
    }
    for (a, b) in [
        ("(cos(t), sin(t))", "(sin(t), cos(t))"),
        ("(cos(t), sin(t))", "(cos(t), sin(t), 0)"),
        ("(cos(t), sin(t))", "(cos(t), sin(t)) for t from 0 to pi"),
        ("(t, t) for t from 0 to k", "(t, t) for t from 0 to 3"),
        ("(cos(t), sin(t))", "y = cos(t)"),
    ] {
        assert!(!same(a, b), "{a} and {b} should be different plots");
    }
}
