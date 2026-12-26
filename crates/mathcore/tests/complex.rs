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

// ---- the evaluator over the complex numbers (8a, 8b) ------------------------------------

use mathcore::{Complex, compile_complex};

fn z(re: f64, im: f64) -> Complex {
    Complex { re, im }
}

/// `text`, with no variables, over the complex numbers.
fn at(text: &str) -> Complex {
    compile_complex(&p(text), &[]).unwrap_or_else(|e| panic!("{text}: {e}")).eval(&[])
}

fn close(text: &str, re: f64, im: f64) {
    let v = at(text);
    assert!((v.re - re).abs() < 1e-12 && (v.im - im).abs() < 1e-12, "{text} = {v:?}, not {re} + {im}i");
}

#[test]
fn functions_take_their_principal_branches() {
    use std::f64::consts::{FRAC_PI_2, LN_2, PI};
    close("(1 + i)^2", 0.0, 2.0);
    close("i^2", -1.0, 0.0);
    close("e^(i*pi)", -1.0, 0.0);
    close("abs(3 + 4i)", 5.0, 0.0);
    close("sqrt(-4)", 0.0, 2.0);
    close("sqrt(2i)", 1.0, 1.0);
    close("sqrt(-2i)", 1.0, -1.0);
    // on the cut a real argument is taken from above, however its zero is signed
    close("sqrt(-(4))", 0.0, 2.0);
    close("ln(-1)", 0.0, PI);
    close("ln(-(1))", 0.0, PI);
    close("ln(i)", 0.0, FRAC_PI_2);
    close("i^i", (-FRAC_PI_2).exp(), 0.0);
    close("(-8)^(1/3)", 1.0, 3f64.sqrt());
    // the real cube root on the real line, the principal one off it
    close("cbrt(-8)", -2.0, 0.0);
    close("cbrt(8i)", 3f64.sqrt(), 1.0);
    close("asin(2)", FRAC_PI_2, -(2.0 + 3f64.sqrt()).ln());
    close("asin(-2)", -FRAC_PI_2, (2.0 + 3f64.sqrt()).ln());
    close("acos(2)", 0.0, (2.0 + 3f64.sqrt()).ln());
    close("atanh(2)", 0.5 * 3f64.ln(), -FRAC_PI_2);
    close("acosh(-2)", (2.0 + 3f64.sqrt()).ln(), PI);
    close("ln(2i)", LN_2, FRAC_PI_2);
    close("tan(100i)", 0.0, 1.0);
    close("integrate(i*t, t, 0, 1)", 0.0, 0.5);
    close("sum((i)^n, n, 0, 5)", 1.0, 1.0);
}

#[test]
fn what_is_only_for_real_numbers_is_undefined_elsewhere() {
    let undefined =
        |text: &str| assert!(at(text).re.is_nan() && at(text).im.is_nan(), "{text} = {:?}", at(text));
    for f in ["floor", "ceil", "sign", "gamma", "lgamma", "digamma", "factorial", "erf", "erfc"] {
        undefined(&format!("{f}(1 + i)"));
    }
    undefined("min(i, 1)");
    undefined("max(1, i)");
    undefined("besselJ(1, i)");
    // no order on the complex numbers: a comparison fails
    undefined("1 {i > 0}");
    undefined("1 {i <= 2}");
    // not equal to 0 is still a question that has an answer
    close("1/i {i != 0}", 0.0, -1.0);
    undefined("integrate(sin(sin(t)), t, 0, i)");
    undefined("sum(n, n, 1, 3i)");
    // of real numbers, their real values
    close("floor(2.5) + i*sign(-3)", 2.0, -1.0);
    close("min(2, 3)*i", 0.0, 2.0);
}

#[test]
fn a_variable_takes_complex_values() {
    let f = compile_complex(&p("x^2 + 1"), &["x"]).unwrap();
    assert_eq!(f.eval(&[z(0.0, 1.0)]), z(0.0, 0.0));
    assert_eq!(f.eval(&[z(1.0, 1.0)]), z(1.0, 2.0));
    assert_eq!(f.inputs(), ["x"]);
}

#[test]
fn the_real_compiler_takes_a_modulus_of_a_complex_number() {
    let f = compile(&p("abs(3 + 4i)*x"), &["x"]).unwrap();
    assert_eq!(f.eval(&[2.0]), 10.0);
    // of something with a variable it's still refused
    assert!(compile(&p("abs(x + i)"), &["x"]).is_err());
}

// ---- complex constants (8c, 8f) ---------------------------------------------------------

fn defs(lines: &[&str]) -> Definitions {
    let parsed: Vec<_> = lines.iter().map(|l| parse_definition(l).unwrap()).collect();
    Definitions::new(&parsed).unwrap_or_else(|e| panic!("{lines:?}: {e}"))
}

/// `text` read against `defs` and simplified.
fn read(text: &str, defs: &Definitions) -> String {
    simplify(&mathcore::parse_with(text, defs).unwrap()).to_string()
}

fn type_of(name: &str, defs: &Definitions) -> String {
    defs.type_of(name).unwrap().to_string()
}

#[test]
fn a_constant_may_be_complex() {
    let d = defs(&["c = -0.8 + 0.156i", "d = c^2", "r = |c|", "k = i*i", "u = e^(i*pi)", "v = i^i"]);
    assert_eq!(type_of("c", &d), "ℂ");
    assert_eq!(type_of("d", &d), "ℂ");
    // used by another constant, exactly
    assert_eq!(read("d", &d), "0.615664 - 156*i/625");
    assert!(d.value("c").is_none());
    assert_eq!(d.complex_value("c").unwrap().map(|n| n.to_string()), ["-0.8", "0.156"]);
    // these are real numbers
    for name in ["r", "k", "u", "v"] {
        assert_eq!(type_of(name, &d), "ℝ", "{name}");
    }
    assert_eq!(read("k", &d), "-1");
    assert_eq!(d.value("u").unwrap().to_f64(), -1.0);
    assert!((d.value("r").unwrap().to_f64() - 0.815_068_095_3).abs() < 1e-9);
    // approximate, where the arithmetic isn't exact
    let s = defs(&["c = sqrt(2)*i", "s = sqrt(-1 + 0i)"]);
    assert_eq!(s.complex_value("c").unwrap()[1].to_f64(), 2f64.sqrt());
    assert_eq!(s.complex_value("s").unwrap()[1].to_f64(), 1.0);
}

#[test]
fn a_function_may_use_a_complex_constant() {
    let d = defs(&["c = -0.8 + 0.156i", "f(x) = x^2 + c"]);
    assert_eq!(type_of("f", &d), "ℝ → ℂ");
    let f = compile_complex(&mathcore::parse_with("f(x)", &d).unwrap(), &["x"]).unwrap();
    assert_eq!(f.eval(&[z(0.0, 1.0)]), z(-1.8, 0.156));
    // where a real number is needed, only that line says so
    let e = mathcore::parse_equation_with("y = c*x", &d).expect_err("complex in a graph");
    assert!(e.message.contains("needs a real number"), "{e}");
    let modulus = mathcore::parse_equation_with("y = |c|*x", &d).unwrap();
    assert!((modulus.eval(&[1.0]) - 0.815_068_095_3).abs() < 1e-9);
    assert_eq!(mathcore::formula_type("y = |c|*x", &d).unwrap().to_string(), "ℝ → ℝ");
}

#[test]
fn a_complex_number_written_out_is_the_one_with_two_sliders() {
    let parts =
        |line: &str| parse_definition(line).unwrap().complex_number().map(|p| p.map(|n| n.to_string()));
    let both = |a: &str, b: &str| Some([a.to_string(), b.to_string()]);
    assert_eq!(parts("c = -0.8 + 0.156i"), both("-0.8", "0.156"));
    assert_eq!(parts("c = -0.8 - 0.156i"), both("-0.8", "-0.156"));
    assert_eq!(parts("c = 0 + 1i"), both("0", "1"));
    assert_eq!(parts("c = 1 + 0i"), both("1", "0"));
    assert_eq!(parts("c = 2i"), both("0", "2"));
    assert_eq!(parts("c = -i"), both("0", "-1"));
    assert_eq!(parts("c = i"), both("0", "1"));
    assert_eq!(parts("c = 1e-20 + 2e3i"), both("1e-20", "2000"));
    for other in ["c = 2", "c = e^(i*pi)", "c = 2*pi*i", "c = 1/3 + i", "c = (1 + i)^2", "c(x) = x*i"] {
        assert_eq!(parts(other), None, "{other}");
    }
}
