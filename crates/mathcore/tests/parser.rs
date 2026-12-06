mod common;

use common::{bin, num, p, var};
use mathcore::BinOp::{Add, Mul, Pow, Sub};
use mathcore::{Expr, Func, Func2, Var, parse};

#[test]
fn precedence() {
    assert_eq!(p("1 + 2*3"), bin(Add, num(1.0), bin(Mul, num(2.0), num(3.0))));
}

#[test]
fn left_associative_subtraction() {
    assert_eq!(p("1 - 2 - 3"), bin(Sub, bin(Sub, num(1.0), num(2.0)), num(3.0)));
}

#[test]
fn power_is_right_associative() {
    assert_eq!(p("2^3^2"), bin(Pow, num(2.0), bin(Pow, num(3.0), num(2.0))));
}

#[test]
fn double_star_is_power() {
    assert_eq!(p("x**2"), p("x^2"));
}

#[test]
fn unary_minus_binds_looser_than_power() {
    // -x^2 is -(x^2), like on paper
    assert_eq!(p("-x^2"), Expr::negate(bin(Pow, var("x"), num(2.0))));
}

#[test]
fn negative_exponent() {
    assert_eq!(p("2^-x"), bin(Pow, num(2.0), Expr::negate(var("x"))));
}

#[test]
fn negative_literal_folds() {
    assert_eq!(p("-3"), num(-3.0));
}

#[test]
fn implicit_multiplication() {
    for (text, expected) in [
        ("2x", "2*x"),
        ("xy", "x*y"),
        ("2(x+1)", "2*(x + 1)"),
        ("(x)(y)", "x*y"),
        ("x sin(y)", "x*sin(y)"),
        ("xsin(y)", "x*sin(y)"),
        ("2pi", "2*pi"),
        ("2|x|", "2*abs(x)"),
        ("|x||y|", "abs(x)*abs(y)"),
    ] {
        assert_eq!(p(text), p(expected), "{text}");
    }
}

#[test]
fn absolute_value_bars() {
    assert_eq!(p("|x - 1|"), Expr::call(Func::Abs, bin(Sub, var("x"), num(1.0))));
}

#[test]
fn numbers() {
    assert_eq!(p("3e2"), num(300.0));
    assert_eq!(p("1.5e-1"), num(0.15));
    assert_eq!(p(".5"), num(0.5));
    assert_eq!(p("3."), num(3.0));
}

#[test]
fn e_without_exponent_digits_is_eulers_number() {
    assert_eq!(p("3e"), bin(Mul, num(3.0), Expr::Const(mathcore::Constant::E)));
}

#[test]
fn longest_function_name_wins() {
    assert_eq!(p("asinh(x)"), Expr::call(Func::Asinh, var("x")));
    assert_eq!(p("exp(x)"), Expr::call(Func::Exp, var("x")));
}

#[test]
fn function_with_two_args() {
    assert_eq!(p("max(x, 1)"), Expr::call2(Func2::Max, var("x"), num(1.0)));
}

#[test]
fn calculus_calls_have_their_own_nodes() {
    assert_eq!(p("diff(x^2)"), Expr::Diff(Box::new(p("x^2")), None));
    assert_eq!(p("diff(x*y, y)"), Expr::Diff(Box::new(p("x*y")), Some(Var::literal("y"))));
    assert_eq!(
        p("integrate(sqrt(t), t, 0, x)"), // √t: not defined everywhere, so not worked out (C3)
        Expr::Integrate {
            f: Box::new(p("sqrt(t)")),
            var: Var::literal("t"),
            lo: Box::new(num(0.0)),
            hi: Box::new(var("x")),
        }
    );
}

#[test]
fn errors() {
    for bad in ["", "   ", "1 +", "(x", "x)", "sin x", "2 $ 3", "|x", "sin(x, 2)", "max(x)", "diff(x, 2)"] {
        assert!(parse(bad).is_err(), "{bad:?} should not parse");
    }
}

#[test]
fn errors_say_where() {
    let err = parse("2 $ 3").unwrap_err();
    assert_eq!(err.pos, Some(2));
    assert_eq!(err.to_string(), "Unexpected character '$' (at position 2)");
    assert_eq!(parse("(x").unwrap_err().message, "Expected ')', found end of input");
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    let deep = format!("{}x{}", "(".repeat(1_000), ")".repeat(1_000));
    assert!(parse(&deep).unwrap_err().message.contains("nested too deeply"));
    assert!(parse(&"-".repeat(1_000)).is_err());
}

#[test]
fn to_string_round_trips() {
    for text in [
        "x + y*z",
        "(x + y)*z",
        "x - (y - z)",
        "-x^2",
        "(-x)^2",
        "2^3^2",
        "(2^3)^2",
        "sin(x)/cos(y)",
        "x/(y*z)",
        "integrate(t^2, t, 0, x)",
        "-3*x",
        "diff(x*y, y)",
        "diff(x^3)",
        "min(x, -1)",
        "x^-2",
        "0.1 + 1e-20*x",
    ] {
        let once = p(text);
        assert_eq!(p(&once.to_string()), once, "{text} printed as {once}");
    }
}

#[test]
fn printing_matches_the_python_version() {
    assert_eq!(p("x+y*z").to_string(), "x + y*z");
    assert_eq!(p("-x^2").to_string(), "-x^2");
    assert_eq!(p("(-x)^2").to_string(), "(-x)^2");
    assert_eq!(p("2*(-3)").to_string(), "2*(-3)");
    assert_eq!(p("integrate(sqrt(t),t,0,x)").to_string(), "integrate(sqrt(t), t, 0, x)");
    // exact where f and the answer are defined everywhere (C3; Python printed the integral)
    assert_eq!(p("integrate(t^2,t,0,x)").to_string(), "x^3/3");
}

#[test]
fn a_mistake_in_writing_is_found_before_anything_is_worked_out() {
    // reading comes first (O2a): hessdet's wrong arguments aren't reached
    let error = parse("hessdet(x) +").unwrap_err();
    assert_eq!(error.message, "Unexpected end of input");
}

#[test]
fn primes_make_a_variable() {
    // Step 5: y' and y'' are an ODE's state variables
    assert_eq!(mathcore::parse("y'").unwrap(), mathcore::Expr::var("y'"));
    assert_eq!(mathcore::parse("y''").unwrap(), mathcore::Expr::var("y''"));
    assert_eq!(mathcore::parse("xy'").unwrap().to_string(), "x*y'");
    assert_eq!(mathcore::parse("-y - 0.5*y'").unwrap().to_string(), "-y - 0.5*y'");
    // only a variable takes primes
    assert!(mathcore::parse("pi'").is_err());
    assert!(mathcore::parse("sin'(x)").is_err());
    assert!(mathcore::parse("'").is_err());
}

/// A Greek name spelled out is one variable, defined or not (display.md, decision 3;
/// lang/greek.rs): `theta` is θ, never t·h·e·t·a with Euler's e in it.
#[test]
fn greek_names_are_one_variable_each() {
    assert_eq!(parse("theta").unwrap(), var("theta"));
    assert_eq!(parse("sin(theta)").unwrap(), Expr::call(Func::Sin, var("theta")));
    assert_eq!(parse("2theta").unwrap(), bin(Mul, num(2.0), var("theta")));
    // the longest name wins: `thetax` is θ·x, `Omega` and `omega` differ
    assert_eq!(parse("thetax").unwrap(), bin(Mul, var("theta"), var("x")));
    assert_eq!(parse("omega*Omega").unwrap(), bin(Mul, var("omega"), var("Omega")));
    for name in mathcore::GREEK_LETTERS.iter().map(|(name, _)| *name).filter(|n| !["pi", "xi"].contains(n)) {
        assert_eq!(parse(name).unwrap(), var(name), "{name}");
    }
}

/// A Greek letter typed as a character is its spelled name, everywhere a name is read.
#[test]
fn greek_characters_are_their_spelled_names() {
    assert_eq!(parse("θ").unwrap(), var("theta"));
    assert_eq!(parse("sin(θ)").unwrap(), parse("sin(theta)").unwrap());
    assert_eq!(parse("2θx").unwrap(), parse("2thetax").unwrap());
    assert_eq!(parse("π").unwrap(), Expr::Const(mathcore::Constant::Pi));
    assert_eq!(parse("γ(5)").unwrap(), Expr::call(Func::Gamma, num(5.0)));
    assert_eq!(parse("α + β").unwrap(), bin(Add, var("alpha"), var("beta")));
    // the letter ξ is one name, where the word `xi` stays x·i
    assert_eq!(parse("ξ").unwrap(), var("xi"));
    assert_eq!(parse("θ'").unwrap(), var("theta'"));
    for (name, letter) in mathcore::GREEK_LETTERS.iter().filter(|(name, _)| *name != "xi") {
        assert_eq!(parse(&letter.to_string()).unwrap(), parse(name).unwrap(), "{name}");
    }
}

/// A built-in that is also a Greek name keeps its meaning where it has one: `pi` the
/// constant, `gamma(…)` and `beta(…)` the functions; with no `(` after, the letter.
#[test]
fn greek_names_that_are_built_in() {
    assert_eq!(parse("pi").unwrap(), Expr::Const(mathcore::Constant::Pi));
    assert_eq!(parse("gamma(5)").unwrap(), Expr::call(Func::Gamma, num(5.0)));
    assert_eq!(parse("gamma (5)").unwrap(), Expr::call(Func::Gamma, num(5.0)));
    assert!(matches!(parse("beta(2, 3)").unwrap(), Expr::Call2(Func2::Beta, _, _)));
    assert_eq!(parse("alpha + beta").unwrap(), bin(Add, var("alpha"), var("beta")));
    assert_eq!(parse("gamma*x").unwrap(), bin(Mul, var("gamma"), var("x")));
    // `xi` stays x·i unless defined (lang/greek.rs, NOT_READ_UNLESS_DEFINED); `Xi` is Ξ
    assert_eq!(parse("xi").unwrap(), bin(Mul, var("x"), Expr::Const(mathcore::Constant::I)));
    assert_eq!(parse("Xi").unwrap(), var("Xi"));
}

/// Derivatives and integrals in a Greek variable are worked out.
#[test]
fn calculus_in_a_greek_variable() {
    let d = mathcore::expand_calculus(&parse("diff(sin(theta)^2, theta)").unwrap()).unwrap();
    assert!(!d.to_string().contains("diff"), "{d}");
    assert_eq!(parse("integrate(cos(theta), theta)").unwrap().to_string(), "sin(theta)");
}
