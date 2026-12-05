//! `i`, the imaginary unit (C4b, docs/design/cas/c4-solving.md; values.md decision 4): a
//! constant like `pi`, never a variable; Canon's i² = −1 and exact a + b·i; the real
//! compiler refuses it until Step 8. Solving's complex roots are in solve.rs, the rules for
//! every a + b·i in properties.rs.

mod common;

use common::p;
use mathcore::{Constant, Definitions, Expr, compile, expand, parse, parse_definition, simplify};

/// The simplified text with its guards, as `show` prints it.
fn s(text: &str) -> String {
    simplify(&p(text)).to_string()
}

fn expanded(text: &str) -> String {
    expand(&p(text)).unwrap_or_else(|e| panic!("expand({text}) failed: {e}")).to_string()
}

#[test]
fn i_is_a_constant_not_a_variable() {
    assert_eq!(parse("i"), Ok(Expr::Const(Constant::I)));
    assert_eq!(parse("2i").unwrap().to_string(), "2*i");
    // a run of letters splits into names as before: x times i
    assert_eq!(parse("xi").unwrap().to_string(), "x*i");
    assert!(mathcore::free_vars(&parse("i*x").unwrap()).iter().eq(["x"]));
    // built-in names with an i in them are untouched
    assert_eq!(parse("sin(pi)").unwrap().to_string(), "sin(pi)");
    // i can't be defined, nor be an integral's variable or a function's parameter
    let defined = parse_definition("i = 3").and_then(|d| Definitions::new(&[d]));
    assert!(defined.is_err_and(|e| e.message.contains("built-in")));
    assert!(parse("integrate(i^2, i, 0, 1)").is_err());
    assert!(parse_definition("f(i) = i^2").and_then(|d| Definitions::new(&[d])).is_err());
}

#[test]
fn i_squared_is_minus_one() {
    assert_eq!(s("i^2"), "-1");
    assert_eq!(s("i*i"), "-1");
    assert_eq!(s("i^3"), "-i");
    assert_eq!(s("i^4"), "1");
    assert_eq!(s("i^5"), "i");
    assert_eq!(s("i^102"), "-1");
    assert_eq!(s("1/i"), "-i");
    assert_eq!(s("i^(-2)"), "-1");
    assert_eq!(s("i^(-3)"), "i");
    assert_eq!(s("i*x*i"), "-x");
    assert_eq!(s("2*i*pi*i"), "-2*pi");
    // a power that isn't whole stays as written
    assert_eq!(s("i^(1/2)"), "i^(1/2)");
}

#[test]
fn exact_complex_numbers_are_a_plus_b_i() {
    assert_eq!(s("(1 + i)^2"), "2*i");
    assert_eq!(s("(1 + i)*(1 - i)"), "2");
    assert_eq!(s("(1 + 2i)*(3 - i)"), "5 + 5*i");
    assert_eq!(s("1/(1 + i)"), "0.5 - i/2");
    assert_eq!(s("(2 + 3i)/(1 - i)"), "-0.5 + 5*i/2");
    assert_eq!(s("(1 + i)^8"), "16");
    assert_eq!(s("(1 + i)^(-2)"), "-i/2");
    assert_eq!(s("3 - 4i + 2i"), "3 - 2*i");
    assert_eq!(s("-1 - i"), "-1 - i");
    // read back, each is the same canonical form
    for text in ["5 + 5*i", "0.5 - i/2", "-0.5 + 5*i/2", "3 - 2*i", "-1 - i"] {
        assert_eq!(s(text), text);
    }
    // with a variable, the number stays one factor
    assert_eq!(s("x*(1 + i)*(1 - i)"), "2*x");
    assert_eq!(s("x*(1 + i)^2"), "2*i*x");
    assert_eq!(s("x*(2 + 2i)"), s("2*x*(1 + i)"));
    // a power too big to work out stays as written (the numbers' size bounds the work)
    assert_eq!(s("(1 + i)^1000000000"), "(1 + i)^1000000000");
    assert_eq!(s("(1 + i)^100"), "-1125899906842624");
}

#[test]
fn expanding_works_out_i_and_radicals() {
    assert_eq!(expanded("(x + i)*(x - i)"), "x^2 + 1");
    assert_eq!(expanded("(x + i)^2"), "2*i*x + x^2 - 1");
    // the same for √m: what solve's roots are checked with
    assert_eq!(expanded("(1 + sqrt(2))^2"), "2*sqrt(2) + 3");
    let root = "((-1 + sqrt(3)*i)/2)";
    assert_eq!(expanded(&format!("{root}^2 + {root} + 1")), "0");
}

#[test]
fn guards_with_i_are_decided() {
    // i ≠ 0, so nothing is lost here
    assert_eq!(s("i/i"), "1");
    assert_eq!(s("(1 + i)/(1 + i)"), "1");
    // a comparison of a number that isn't real fails, and stays to say so
    assert_eq!(s("1 {i > 0}"), "1 {i > 0}");
}

#[test]
fn the_real_compiler_refuses_i() {
    let refused = |text: &str, inputs: &[&str]| compile(&p(text), inputs).expect_err(text).message;
    assert!(refused("i*x", &["x"]).contains("imaginary unit"), "{}", refused("i*x", &["x"]));
    assert!(refused("i", &[]).contains("imaginary unit"));
    // the plot line says why
    let e = mathcore::parse_equation("y = i*x").expect_err("i in a plot");
    assert!(e.message.contains("imaginary unit"), "{e}");
}

#[test]
fn approx_keeps_i() {
    assert_eq!(parse("approx(2i)").unwrap().to_string(), "approx(2)*i");
    assert_eq!(parse("approx(pi*i)").unwrap().to_string(), format!("{}*i", parse("approx(pi)").unwrap()));
}

#[test]
fn diff_treats_i_as_a_constant() {
    let d = |text: &str| simplify(&mathcore::diff(&p(text), "x").unwrap()).to_string();
    assert_eq!(d("i*x^2"), "2*i*x");
    assert_eq!(d("e^(i*x)"), s("i*e^(i*x)"));
    assert_eq!(d("(x + i)^2"), s("2*(x + i)"));
}
