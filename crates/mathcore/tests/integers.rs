//! ℤ in the CAS (C4c, docs/design/cas/c4-solving.md, decisions 4 and 5): `{n in Z}` is a
//! guard like `{x ≠ 0}`, read from `{n ∈ ℤ}` too; compiled, a value only at whole numbers;
//! Canon reads it: sin(π·n) = 0, cos(π·n) = (−1)ⁿ, (−1)^(2n) = 1. Printing then reading
//! back is in properties.rs (the random conditions include it).

mod common;

use common::p;
use mathcore::{Condition, Expr, compile, parse, simplify};

/// The simplified text with its guards, as `show` prints it.
fn s(text: &str) -> String {
    simplify(&p(text)).to_string()
}

#[test]
fn it_reads_from_either_spelling_and_prints_in_ascii() {
    let guarded = Expr::guarded(Expr::var("n"), vec![Condition::Integer(Expr::var("n"))]);
    assert_eq!(parse("n {n in Z}"), Ok(guarded.clone()));
    assert_eq!(parse("n {n ∈ ℤ}"), Ok(guarded.clone()));
    assert_eq!(parse("n {n ∈ Z}"), Ok(guarded.clone()));
    assert_eq!(parse("n{n in ℤ}"), Ok(guarded.clone()));
    // spacing never matters, as anywhere else
    assert_eq!(parse("n{ninZ}"), Ok(guarded.clone()));
    assert_eq!(parse("n{n inℤ}"), Ok(guarded.clone()));
    assert_eq!(p("x{2x+1inZ}").to_string(), "x {2*x + 1 in Z}");
    // egui's default fonts have no ℤ: it prints in ASCII until front U's math font
    assert_eq!(guarded.to_string(), "n {n in Z}");
    // any expression can be said to be whole, and it reads back
    let e = p("x {2*x + 1 in Z}{x > 0}");
    assert_eq!(e.to_string(), "x {2*x + 1 in Z}{x > 0}");
    assert_eq!(p(&e.to_string()), e);
}

#[test]
fn in_is_a_word_only_inside_braces() {
    // outside braces, and inside a longer word, `in` is still i·n (or sin)
    assert_eq!(p("in").to_string(), "i*n");
    assert_eq!(p("x {sin(x) > 0}").to_string(), "x {sin(x) > 0}");
    assert_eq!(p("x {xin ≠ 0}").to_string(), "x {x*i*n ≠ 0}");
    assert_eq!(p("x {2in ≠ 0}").to_string(), "x {2*i*n ≠ 0}");
}

#[test]
fn a_set_other_than_z_is_an_error() {
    for text in ["n {n in R}", "n {n in}", "n {n ∈ 2}", "n {in Z}", "n {n in Z Z}"] {
        assert!(parse(text).is_err(), "{text} should be refused");
    }
    let message = parse("n {n in Q}").unwrap_err().message;
    assert!(message.contains("Z"), "{message}");
}

#[test]
fn guards_are_lifted_to_the_top() {
    // written inside, it ends up at the top like any guard
    assert_eq!(p("sin(pi*n {n in Z}) + 1").to_string(), "sin(pi*n) + 1 {n in Z}");
    assert_eq!(p("(-1)^(n {n in Z})").to_string(), "(-1)^n {n in Z}");
}

#[test]
fn compiled_it_has_a_value_only_at_whole_numbers() {
    let f = compile(&p("n^2 {n in Z}"), &["n"]).unwrap();
    assert_eq!(f.eval(&[3.0]), 9.0);
    assert_eq!(f.eval(&[-2.0]), 4.0);
    assert_eq!(f.eval(&[0.0]), 0.0);
    assert!(f.eval(&[0.5]).is_nan());
    assert!(f.eval(&[2.000_001]).is_nan());
    assert!(f.eval(&[f64::NAN]).is_nan());
    assert!(f.eval(&[f64::INFINITY]).is_nan());
    let g = compile(&p("x {x/2 in Z}"), &["x"]).unwrap();
    assert_eq!(g.eval(&[4.0]), 4.0);
    assert!(g.eval(&[3.0]).is_nan());
}

#[test]
fn trig_at_whole_multiples_of_pi() {
    assert_eq!(s("sin(pi*n) {n in Z}"), "0 {n in Z}");
    assert_eq!(s("sin(-3*pi*n) {n in Z}"), "0 {n in Z}");
    assert_eq!(s("tan(pi*n) {n in Z}"), "0 {n in Z}");
    assert_eq!(s("cos(pi*n) {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("cos(2*pi*n) {n in Z}"), "1 {n in Z}");
    assert_eq!(s("cos(3*pi*n) {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("sec(pi*n) {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("cos(pi*(n + 1)) {n in Z}"), "-(-1)^n {n in Z}");
    assert_eq!(s("cos(pi*n + pi*k) {n in Z}{k in Z}"), "(-1)^k*(-1)^n {k in Z}{n in Z}");
    // shifts by whole multiples of π (decision 5)
    assert_eq!(s("sin(x + 2*pi*n) {n in Z}"), "sin(x) {n in Z}");
    assert_eq!(s("sin(x + pi*n) {n in Z}"), "(-1)^n*sin(x) {n in Z}");
    assert_eq!(s("cos(x - pi*n) {n in Z}"), "(-1)^n*cos(x) {n in Z}");
    assert_eq!(s("tan(x + pi*n) {n in Z}"), "tan(x) {n in Z}");
    assert_eq!(s("sin(pi/2 + pi*n) {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("cos(pi + 2*pi*n) {n in Z}"), "-1 {n in Z}");
    // csc and cot at π·n have no value: unchanged
    assert_eq!(s("csc(pi*n) {n in Z}"), "csc(pi*n) {n in Z}");
}

#[test]
fn only_whole_variables_and_whole_multiples_count() {
    // no guard, or a guard on another variable: nothing is known about n
    assert_eq!(s("sin(pi*n)"), "sin(pi*n)");
    assert_eq!(s("sin(pi*n) {k in Z}"), "sin(pi*n) {k in Z}");
    // a half turn per n isn't a whole multiple of π
    assert_eq!(s("sin(pi*n/2) {n in Z}"), "sin(pi*n/2) {n in Z}");
    // n² is whole too, but only linear sums are read
    assert_eq!(s("sin(pi*n^2) {n in Z}"), "sin(pi*n^2) {n in Z}");
    // a guard on an expression says nothing about its variables
    assert_eq!(s("sin(pi*n) {2*n in Z}"), "sin(pi*n) {2*n in Z}");
}

#[test]
fn powers_of_minus_one() {
    assert_eq!(s("(-1)^n {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("(-1)^(2*n) {n in Z}"), "1 {n in Z}");
    assert_eq!(s("(-1)^(n + 1) {n in Z}"), "-(-1)^n {n in Z}");
    assert_eq!(s("(-1)^(-n) {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("(-1)^n*(-1)^n {n in Z}"), "1 {n in Z}");
    assert_eq!(s("((-1)^n)^3 {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("1/(-1)^n {n in Z}"), "(-1)^n {n in Z}");
    assert_eq!(s("cos(pi*n)^2 {n in Z}"), "1 {n in Z}");
    assert_eq!(s("(-1)^n + (-1)^n {n in Z}"), "2*(-1)^n {n in Z}");
    // no guard: a power that isn't known to be whole stays as written, its domain kept
    assert_eq!(s("(-1)^(2*n)"), "(-1)^(2*n)");
    assert_eq!(s("(-1)^(n/2) {n in Z}"), "(-1)^(n/2) {n in Z}");
}

#[test]
fn whole_numbers_are_decided() {
    // a number is whole or not: the guard goes, or nothing is left
    assert_eq!(s("x {3 in Z}"), "x");
    assert_eq!(s("x {6/2 in Z}"), "x");
    assert_eq!(s("x {1/2 in Z}"), "x {0.5 in Z}");
    // π isn't decided (no guard is wrong to keep, only wordy)
    assert_eq!(s("x {pi in Z}"), "x {pi in Z}");
}

#[test]
fn simplifying_reads_back_as_itself() {
    for text in [
        "cos(pi*n) {n in Z}",
        "sin(x + pi*n) {n in Z}",
        "(-1)^(n + k) {n in Z}{k in Z}",
        "x*cos(pi*n)^3 + (-1)^(3*n) {n in Z}",
    ] {
        let once = simplify(&p(text)).to_expr();
        let twice = simplify(&p(&once.to_string())).to_expr();
        assert_eq!(once, twice, "{text}");
    }
}

#[test]
fn the_value_is_kept_at_whole_numbers() {
    // the simplified form agrees with the input at whole n, and both have no value elsewhere
    for text in ["cos(pi*n) {n in Z}", "sin(x + pi*n)*(-1)^(n + 1) {n in Z}", "tan(x + 3*pi*n) {n in Z}"] {
        let (before, after) = (p(text), simplify(&p(text)).to_expr());
        let (f, g) = (compile(&before, &["n", "x"]).unwrap(), compile(&after, &["n", "x"]).unwrap());
        for n in -3..=3 {
            let point = [f64::from(n), 0.7];
            assert!((f.eval(&point) - g.eval(&point)).abs() < 1e-9, "{text} at n = {n}");
        }
        assert!(f.eval(&[0.5, 0.7]).is_nan() && g.eval(&[0.5, 0.7]).is_nan(), "{text}");
    }
}
