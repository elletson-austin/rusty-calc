//! Expanding (Track C, C2a): the examples. The rules for every input (it keeps the value,
//! it's idempotent) are in properties.rs; huge inputs in stress.rs.

mod common;

use common::p;
use mathcore::{Canon, expand, parse};

/// `expand` of the text, printed.
fn expanded(text: &str) -> String {
    expand(&p(text)).unwrap_or_else(|e| panic!("expand({text}) failed: {e}")).to_string()
}

fn refused(text: &str) -> String {
    match expand(&p(text)) {
        Ok(e) => panic!("expand({text}) should fail, gave {e}"),
        Err(e) => e.message,
    }
}

#[test]
fn powers_and_products_multiply_out() {
    assert_eq!(expanded("(x + 1)^3"), "x^3 + 3*x^2 + 3*x + 1");
    assert_eq!(expanded("(x - 2)^4"), "x^4 - 8*x^3 + 24*x^2 - 32*x + 16");
    assert_eq!(expanded("(x + y)^2"), "x^2 + 2*x*y + y^2");
    assert_eq!(expanded("x*(x + 1)"), "x^2 + x");
    assert_eq!(expanded("(x + 1)*(x - 1)"), "x^2 - 1");
    assert_eq!(expanded("2*(x + 1)"), "2*x + 2");
    assert_eq!(expanded("(2*x - 1)*(3*x + 1)"), "6*x^2 - x - 1");
    assert_eq!(expanded("(x + 1)^2 - (x - 1)^2"), "4*x");
    // nothing to multiply out: as the canonical form has it
    assert_eq!(expanded("x^2 + 2*x"), "x^2 + 2*x");
    assert_eq!(expanded("sin(x)"), "sin(x)");
    assert_eq!(expanded("7"), "7");
}

#[test]
fn groups_inside_groups() {
    assert_eq!(expanded("((x + 1)^2 + 1)^2"), "x^4 + 4*x^3 + 8*x^2 + 8*x + 4");
    assert_eq!(expanded("(x*(x + 1) + 1)*(x - 1)"), "x^3 - 1");
}

#[test]
fn it_reaches_inside_calls_and_powers() {
    assert_eq!(expanded("sin((x + 1)^2)"), "sin(x^2 + 2*x + 1)");
    assert_eq!(expanded("((x + 1)^2)^(1/2)"), "(x^2 + 2*x + 1)^(1/2)");
    assert_eq!(expanded("2^((x + 1)^2 - x^2)"), "2^(2*x + 1)");
}

#[test]
fn denominators_stay_as_written() {
    assert_eq!(expanded("1/(x + 1)^2"), "1/(x + 1)^2");
    assert_eq!(expanded("1/((x + 1)^2 + 1)"), "1/((x + 1)^2 + 1)");
    // a fraction splits into terms, the denominator a factor like any other
    assert_eq!(expanded("(x + 1)^2/x"), "x + 1/x + 2");
    assert_eq!(expanded("(x + 1)/(x + 2)"), "x/(x + 2) + 1/(x + 2)");
    // what cancelled stays a hole (C2c′)
    assert_eq!(expanded("(x + 1)^2/(x + 1)"), "x + 1 {x + 1 ≠ 0}");
}

#[test]
fn coefficients_stay_exact() {
    assert_eq!(expanded("(x + 1/2)^2"), "x^2 + x + 0.25");
    assert_eq!(expanded("(x + 1/3)^2"), "x^2 + 2*x/3 + 1/9");
    assert_eq!(expanded("(x/3 - 1)*(x/3 + 1)"), "x^2/9 - 1");
    assert_eq!(expanded("(0.1*x + 0.2)^2"), "x^2/100 + x/25 + 0.04");
    assert_eq!(expanded("(pi + x)^2"), "pi^2 + 2*pi*x + x^2");
}

#[test]
fn approximate_coefficients_multiply_like_any_number() {
    assert_eq!(expanded("(x + approx(0.5))^2"), "x^2 + approx(1)*x + approx(0.25)");
}

#[test]
fn a_coefficient_past_i128_is_exact_and_past_the_bound_is_refused() {
    // 10^40 didn't fit an i128 (about 1.7·10^38), so it was approx(1e40); since I3a it's
    // exact, up to MAX_BITS
    let printed = expanded("(x + 10^20)^2");
    assert_eq!(printed, "x^2 + 2e20*x + 1e40");
    // and it reads back as the same form
    let again = parse(&printed).unwrap();
    assert_eq!(Canon::of(&again), Canon::of(&expand(&p("(x + 10^20)^2")).unwrap()));
    assert_eq!(expand(&again).unwrap().to_string(), printed);
    // 10^12000 is past MAX_BITS, and so past any f64: no number holds it, so it's refused
    assert!(refused("(x + 10^6000)^2").contains("too big"), "{}", refused("(x + 10^6000)^2"));
}

#[test]
fn too_big_is_refused() {
    // the limits on terms and on work, checked before each multiplication: refused at once
    assert!(refused("(x + 1)^10000").contains("more than 5000 terms"));
    assert!(refused("(x + y + z)^100").contains("more than 20000 multiplications"));
    // fine to work out, but more terms than a formula can be written with
    assert!(refused("(x + 1)^120").contains("too many terms to write out"));
}

#[test]
fn expand_works_while_parsing() {
    // like approx and hessdet: written out as the formula is read, so it works anywhere
    assert_eq!(p("expand((x + 1)^2)"), p("x^2 + 2*x + 1"));
    assert_eq!(p("expand((x + 1)^2) - x^2").to_string(), "x^2 + 2*x + 1 - x^2");
    assert!(parse("expand(x, y)").unwrap_err().message.contains("expand() can't take 2"));
    assert!(parse("expand((x + y + z)^100)").is_err());
}
