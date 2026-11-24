//! Conditions in braces, the domain in the tree (Track C, C2c′): the examples. The rules
//! for every input (results keep the input's holes, printing reads back) are in
//! properties.rs; deep inputs in stress.rs.

mod common;

use common::p;
use mathcore::{Condition, Expr, compile, diff, expand, factor, parse, simplify};

fn at(text: &str, x: f64) -> f64 {
    compile(&p(text), &["x"]).unwrap().eval(&[x])
}

fn read_back(text: &str) -> String {
    p(text).to_string()
}

#[test]
fn conditions_read_and_print() {
    assert_eq!(read_back("x {x ≠ 0}"), "x {x ≠ 0}");
    assert_eq!(read_back("x {x != 0}"), "x {x ≠ 0}");
    assert_eq!(read_back("x {x != 1}"), "x {x - 1 ≠ 0}");
    assert_eq!(read_back("sqrt(x) {0 <= x <= 1}"), "sqrt(x) {0 ≤ x ≤ 1}");
    assert_eq!(read_back("x {x > 0}{y < 2}"), "x {x > 0}{y < 2}");
    assert_eq!(read_back("1 {tan(x) defined}"), "1 {tan(x) defined}");
    // the same condition twice is one
    assert_eq!(read_back("x {x ≠ 0}{x ≠ 0}"), "x {x ≠ 0}");
}

#[test]
fn conditions_go_to_the_top() {
    assert_eq!(read_back("(x {x ≠ 0}) + 1"), "x + 1 {x ≠ 0}");
    assert_eq!(read_back("sin(x {x ≠ 0})"), "sin(x) {x ≠ 0}");
    assert_eq!(read_back("(x {x > 0})*(y {y > 0})"), "x*y {x > 0}{y > 0}");
    assert_eq!(read_back("((x {x ≠ 0}) {x ≠ 1})"), "x {x ≠ 0}{x - 1 ≠ 0}");
    // on an integral's body, a condition on the integration variable stays there
    assert_eq!(read_back("integrate(t {t ≠ 0}{x > 0}, t, 0, 1)"), "integrate(t {t ≠ 0}, t, 0, 1) {x > 0}");
}

#[test]
fn a_failed_condition_has_no_value() {
    assert!(at("x {x ≠ 0}", 0.0).is_nan());
    assert_eq!(at("x {x ≠ 0}", 2.0), 2.0);
    assert!(at("x {0 < x < 1}", 1.0).is_nan());
    assert_eq!(at("x {0 < x ≤ 1}", 1.0), 1.0);
    assert!(at("1 {ln(x) defined}", -1.0).is_nan());
    assert_eq!(at("1 {ln(x) defined}", 1.0), 1.0);
}

#[test]
fn expand_and_factor_keep_what_cancelled() {
    let shown = |e: Expr| e.to_string();
    assert_eq!(shown(expand(&p("x^2/x")).unwrap()), "x {x ≠ 0}");
    assert_eq!(shown(factor(&p("x^2/x")).unwrap()), "x {x ≠ 0}");
    assert_eq!(shown(factor(&p("x^3/x - x")).unwrap()), "x*(x - 1) {x ≠ 0}");
    // nothing lost, nothing added
    assert_eq!(shown(expand(&p("(x + 1)^2")).unwrap()), "x^2 + 2*x + 1");
    assert_eq!(shown(factor(&p("(x^2 - 1)/(x + 1)")).unwrap()), "(x - 1)*(x + 1)/(x + 1)");
    // what a plot of it shows: a hole at 0
    assert!(at("expand(x^2/x)", 0.0).is_nan());
    assert!(at("factor(x^2/x)", 0.0).is_nan());
    // factoring twice keeps the hole the first one kept apart
    assert_eq!(shown(factor(&p("factor((x^2 - 1)/(x + 1))")).unwrap()), "x - 1 {x + 1 ≠ 0}");
}

#[test]
fn simplify_keeps_written_conditions() {
    assert_eq!(simplify(&p("x {x ≠ 0}")).to_string(), "x {x ≠ 0}");
    assert_eq!(simplify(&p("x^2/x {x > 1}")).to_string(), "x {x ≠ 0}{x > 1}");
    // printed and read back, the same
    let s = simplify(&p("ln(x) - ln(x) + x/x"));
    assert_eq!(simplify(&s.to_expr()), s);
}

#[test]
fn guards_print_in_lowest_terms() {
    assert_eq!(simplify(&p("(x^2 - 1)/(x^2 - 1)")).to_string(), "1 {x - 1 ≠ 0}{x + 1 ≠ 0}");
}

#[test]
fn derivatives_keep_their_conditions() {
    assert_eq!(diff(&p("x^2 {x > 0}"), "x").unwrap().to_string(), "2*x {x > 0}");
    assert_eq!(diff(&p("1 {y ≠ 0}"), "x").unwrap().to_string(), "0 {y ≠ 0}");
}

#[test]
fn conditions_are_part_of_what_a_plot_means() {
    assert_ne!(mathcore::meaning("y = x"), mathcore::meaning("y = x {x ≠ 0}"));
    assert_eq!(mathcore::meaning("y = x {x ≠ 0}"), mathcore::meaning("y = x^2/x"));
}

#[test]
fn bad_conditions_are_errors() {
    for text in ["x {x}", "x {x = 0}", "x {", "x {x ≠ 0", "x {x < }", "x {defined}"] {
        assert!(parse(text).is_err(), "{text}");
    }
    let chain = format!("x {{{}}}", ["x"; 10].join(" < "));
    assert!(parse(&chain).is_err());
    let many = format!("x {}", "{x ≠ 0}".repeat(40));
    assert!(parse(&many).is_err());
    let _ = Condition::Defined(Expr::int(1)); // the type is public
}
