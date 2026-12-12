//! Definitions (Python roadmap Step 4a, 4b): defined names in the tokenizer and parser,
//! `parse_definition`, resolving, and inlining.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{assert_close, p};
use mathcore::{
    Definition, Definitions, Expr, MAX_DEFINITIONS, Number, Tok, compile, diff, is_definition,
    parse_definition, parse_equation, parse_equation_with, parse_with, simplify, substitute_all,
    tokenize_with,
};

fn def(text: &str) -> Definition {
    parse_definition(text).unwrap_or_else(|e| panic!("parse_definition({text:?}): {e}"))
}

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<Definition> = texts.iter().map(|t| def(t)).collect();
    Definitions::new(&list).unwrap_or_else(|e| panic!("Definitions::new({texts:?}): {e}"))
}

fn defs_error(texts: &[&str]) -> String {
    let list: Vec<Definition> = texts.iter().map(|t| def(t)).collect();
    Definitions::new(&list).expect_err("should fail").to_string()
}

/// `text` parsed with `defs`, then printed.
fn written_out(text: &str, defs: &Definitions) -> String {
    parse_with(text, defs).unwrap_or_else(|e| panic!("parse_with({text:?}): {e}")).to_string()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

fn token_kinds(text: &str, variables: &[&str], functions: &[&str]) -> Vec<Tok> {
    tokenize_with(text, &set(variables), &set(functions)).unwrap().into_iter().map(|t| t.tok).collect()
}

// ---- 4a: the tokenizer and parser take names ----

#[test]
fn a_name_is_its_letters_unless_defined() {
    let var = |n: &str| Tok::Variable(n.to_string());
    assert_eq!(token_kinds("rad", &[], &[]), [var("r"), Tok::Star, var("a"), Tok::Star, var("d"), Tok::Eof]);
    assert_eq!(token_kinds("rad", &["rad"], &[]), [var("rad"), Tok::Eof]);
    // longest match: radx is rad*x, and a shorter defined name loses to a longer one
    assert_eq!(token_kinds("radx", &["rad"], &[]), [var("rad"), Tok::Star, var("x"), Tok::Eof]);
    assert_eq!(token_kinds("radx", &["ra", "rad"], &[]), [var("rad"), Tok::Star, var("x"), Tok::Eof]);
    // a Greek name is one name even undefined (lang/greek.rs; this test held r·h·o before)
    assert_eq!(token_kinds("rho", &[], &[]), [var("rho"), Tok::Eof]);
    assert_eq!(token_kinds("rhox", &[], &[]), [var("rho"), Tok::Star, var("x"), Tok::Eof]);
    // a built-in still wins where it's longer: "asinh" isn't a*sinh
    assert_eq!(token_kinds("asinh", &["a"], &[])[0], Tok::Function("asinh"));
}

#[test]
fn user_functions_are_calls_only_when_defined_as_functions() {
    let d = defs(&["f(x) = x^2"]);
    assert_eq!(written_out("f(3)", &d), "3^2");
    // without the definition, f(3) is f*3
    assert_eq!(p("f(3)").to_string(), "f*3");
    // a constant followed by parentheses multiplies
    assert_eq!(written_out("a(x + 1)", &defs(&["a = 2"])), "2*(x + 1)");
    // a defined function needs its parentheses
    assert!(parse_with("f + 1", &d).is_err());
}

#[test]
fn reserved_and_builtin_names_cant_be_defined() {
    for text in ["x = 2", "t = 1", "sin = 3", "pi = 3", "e = 2", "diff(x) = x", "a1 = 2", "2a = 1", "(a) = 1"]
    {
        assert!(parse_definition(text).is_err(), "{text} should be refused");
    }
    // parameters may be axes or t, but not built-in names, and not twice
    assert!(parse_definition("f(x, t) = x*t").is_ok());
    assert!(parse_definition("f(sin) = 2").is_err());
    assert!(parse_definition("f(x, x) = x").is_err());
    assert!(parse_definition("f() = 2").is_err());
    assert!(parse_definition("f(x = 2").is_err());
    assert!(parse_definition("a = ").is_err());
    assert!(parse_definition("a = 1 = 2").is_err());
}

#[test]
fn which_lines_are_definitions() {
    for text in ["a = 2", "f(x) = x^2", "rho=1", "  k = 2*pi"] {
        assert!(is_definition(text), "{text}");
    }
    for text in ["y = x^2", "x^2", " z = x*y", "2 = x", "= 3", "sin(x)"] {
        assert!(!is_definition(text), "{text}");
    }
}

#[test]
fn definitions_print_as_typed() {
    assert_eq!(def("f( x ,y )=x*y").to_string(), "f(x, y) = x*y");
    assert_eq!(def("a=2").to_string(), "a = 2");
    assert_eq!(def(&def("g(s) = s + 1").to_string()), def("g(s) = s + 1"));
}

#[test]
fn existing_parses_are_unchanged_without_definitions() {
    for text in ["2xsin(y)", "pix", "xy", "integrate(t^2, t, 0, x)", "diff(x^3, x)", "|x||y|"] {
        assert_eq!(parse_with(text, &Definitions::default()), mathcore::parse(text), "{text}");
    }
}

// ---- 4b: resolving ----

#[test]
fn constants_become_their_value() {
    let d = defs(&["a = 2", "k = 2*pi"]);
    assert_eq!(d.value("a"), Some(Number::int(2)));
    // pi is a symbol, so 2*pi has no exact value: it's approximate
    assert_eq!(d.value("k"), Some(Number::Approx(2.0 * std::f64::consts::PI)));
    assert_eq!(written_out("a*x", &d), "2*x");
    let eq = parse_equation_with("y = a*x", &d).unwrap();
    assert_eq!((eq.text.as_str(), eq.eval(&[3.0])), ("y = a*x", 6.0));
}

#[test]
fn functions_nest_and_use_constants() {
    let d = defs(&["a = 3", "f(x) = x^2 + a", "g(x, y) = f(x)*y", "h(s) = g(s, s)"]);
    let eq = parse_equation_with("y = h(x)", &d).unwrap();
    assert_eq!(eq.eval(&[2.0]), (4.0 + 3.0) * 2.0);
}

#[test]
fn order_doesnt_matter() {
    let forward = defs(&["a = 3", "b = 2*a", "f(x) = b*x"]);
    let backward = defs(&["f(x) = b*x", "b = 2*a", "a = 3"]);
    assert_eq!(forward.value("b"), Some(Number::int(6)));
    assert_eq!(written_out("f(x)", &forward), written_out("f(x)", &backward));
    // each name comes after the names it uses
    assert_eq!(backward.order(), ["a", "b", "f"]);
}

#[test]
fn cycles_are_named() {
    assert_eq!(defs_error(&["a = b + 1", "b = 2*a"]), "Circular definition: a → b → a");
    assert_eq!(defs_error(&["f(x) = f(x) + 1"]), "Circular definition: f → f");
    assert_eq!(defs_error(&["c = 1", "a = b", "b = d", "d = a*c"]), "Circular definition: a → b → d → a");
}

#[test]
fn wrong_argument_counts() {
    let d = defs(&["g(x, y) = x*y"]);
    let message = parse_with("g(1)", &d).unwrap_err().message;
    assert_eq!(message, "g(…) needs a point of ℝ²; g is ℝ² → ℝ, the number is ℝ");
    let nested = defs_error(&["g(x, y) = x*y", "f(x) = g(x)"]);
    assert_eq!(nested, "In f: g(…) needs a point of ℝ²; g is ℝ² → ℝ, the number is ℝ (at position 0)");
}

#[test]
fn diff_through_a_user_function() {
    // Python roadmap Step 4's done-when check
    let d = defs(&["f(x, y) = x^2*y"]);
    let expr = parse_with("diff(f(x, y), x)", &d).unwrap();
    assert_eq!(simplify(&mathcore::expand_calculus(&expr).unwrap()).to_string(), "2*x*y");
}

#[test]
fn arguments_go_in_all_at_once() {
    let d = defs(&["f(x, y) = x - y"]);
    assert_eq!(written_out("f(y, x)", &d), "y - x"); // not x - x or y - y
    assert_eq!(written_out("f(2y, 1)", &d), "2*y - 1");
}

#[test]
fn an_integral_variable_isnt_captured() {
    // f(t) would otherwise become ∫ t·√|t| dt (no antiderivative is found for √|t|, so these stay
    // integrals when read)
    let d = defs(&["f(x) = integrate(x*sqrt(abs(t)), t, 0, 1)"]);
    let expr = parse_with("f(t)", &d).unwrap();
    let Expr::Integrate { var, .. } = &expr else { panic!("an integral: {expr}") };
    assert_ne!(var, "t");
    let value = compile(&expr, &["t"]).unwrap().eval(&[2.0]);
    assert_close(value, 2.0 * 2.0 / 3.0, 1e-5, 0.0); // ∫₀¹ 2√u du = 4/3 (numerically: √ is steep at 0)
    // the bound variable itself isn't substituted
    let values = BTreeMap::from([("t".to_string(), Expr::int(5))]);
    let kept = substitute_all(&p("integrate(sqrt(abs(t)), t, 0, t)"), &values).unwrap();
    assert_eq!(kept.to_string(), "integrate(sqrt(abs(t)), t, 0, 5)");
}

#[test]
fn bodies_are_checked() {
    assert!(defs_error(&["a = x + 1"]).starts_with("In a: a constant can't use variables (x)"));
    assert!(defs_error(&["f(x) = x + k"]).starts_with("In f: unknown variable(s) k"));
    assert!(defs_error(&["a = 1/0"]).contains("isn't a number"));
    assert!(defs_error(&["a = b + 1"]).contains("constant can't use variables (b)"));
    assert!(defs_error(&["a = sin("]).starts_with("In a: "));
    assert_eq!(defs_error(&["a = 1", "a = 2"]), "a is defined twice");
}

#[test]
fn a_parameter_cant_be_a_defined_name() {
    // decided 2026-11-18 in the Python roadmap: no shadowing, in either order
    let message = defs_error(&["a = 2", "f(a) = a^2"]);
    assert_eq!(message, "a can't be both a definition and a parameter of f");
    assert_eq!(defs_error(&["f(a) = a^2", "a = 2"]), message);
}

#[test]
fn multi_letter_parameters() {
    let d = defs(&["f(rho, phi) = rho*phi"]);
    assert_eq!(written_out("f(2, x)", &d), "2*x");
}

#[test]
fn references_name_what_a_body_uses() {
    let list: Vec<Definition> = ["a = 2", "rho = 3", "f(x) = a*x", "g(s) = f(s) + rho*s"].map(def).to_vec();
    assert_eq!(list[3].references(&list), set(&["f", "rho"]));
    assert_eq!(list[2].references(&list), set(&["a"]));
    assert!(list[0].references(&list).is_empty());
}

#[test]
fn plots_without_definitions_still_reject_unknown_variables() {
    let message = parse_equation("y = a*x").unwrap_err().message;
    assert_eq!(message, "Unknown variable(s) a: plots use x, y, z");
}

// ---- limits ----

#[test]
fn writing_out_a_call_too_large_is_refused_before_its_built() {
    let body = vec!["x"; 50].join(" + ");
    let d = defs(&[&format!("f(x) = {body}")]);
    // f(f(x)) is 2 500 x's; f(f(f(x))) would be 125 000
    assert!(parse_with("f(f(x))", &d).is_ok());
    let message = parse_with("f(f(f(x)))", &d).unwrap_err().message;
    assert!(message.contains("too large"), "{message}");
    // many calls that are each fine add up
    let many = vec!["f(f(x))"; 20].join(" + ");
    assert!(parse_with(&many, &d).unwrap_err().message.contains("add up"));
}

#[test]
fn writing_out_too_deep_is_refused() {
    let body = format!("{}x{}", "sin(".repeat(60), ")".repeat(60));
    let d = defs(&[&format!("f(x) = {body}")]);
    assert!(parse_with("f(x)", &d).is_ok());
    assert!(parse_with("f(f(x))", &d).unwrap_err().message.contains("nested too deeply"));
}

#[test]
fn too_many_definitions() {
    let names: Vec<String> = (0..=MAX_DEFINITIONS).map(letters).collect();
    let list: Vec<Definition> = names.iter().map(|n| def(&format!("{n} = 1"))).collect();
    assert!(Definitions::new(&list[..MAX_DEFINITIONS]).is_ok());
    assert!(Definitions::new(&list).is_err());
}

/// 0 → "qa", 1 → "qb", ...: distinct letters-only names.
fn letters(mut n: usize) -> String {
    let mut name = String::from("q");
    loop {
        name.push(char::from(b'a' + (n % 26) as u8));
        n /= 26;
        if n == 0 {
            return name;
        }
    }
}

#[test]
fn diff_of_a_constant_is_zero() {
    let d = defs(&["a = 5"]);
    assert_eq!(diff(&parse_with("a*x", &d).unwrap(), "x").unwrap().to_string(), "5");
}
