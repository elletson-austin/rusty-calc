//! Antiderivatives (C3, docs/design/cas/c3-integration.md): a Calc II table, exact definite
//! integrals, and what isn't found. Random integrands are in properties.rs.

mod common;

use common::{assert_close, p};
use mathcore::{Expr, Proof, Step, Verdict, antiderivative, compile, diff, free_vars};

/// ∫ f dx, printed. Also checks that its derivative is f at a few points (the oracle).
fn integral(text: &str) -> String {
    let f = p(text);
    let found = antiderivative(&f, "x").unwrap_or_else(|e| panic!("∫ {text}: {e}"));
    let derivative = diff(&found.result, "x").unwrap();
    let names: Vec<String> = free_vars(&f).union(&free_vars(&derivative)).cloned().collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (f_at, d_at) = (compile(&f, &names).unwrap(), compile(&derivative, &names).unwrap());
    let mut compared = 0;
    for x in [0.37, 0.61, 1.7] {
        let point: Vec<f64> = names.iter().map(|n| if *n == "x" { x } else { 1.3 }).collect();
        let expected = f_at.eval(&point);
        if expected.is_finite() {
            assert_close(d_at.eval(&point), expected, 1e-12, 1e-12);
            compared += 1;
        }
    }
    assert!(compared > 0, "∫ {text}: never compared");
    found.result.to_string()
}

#[test]
fn powers_and_the_table() {
    assert_eq!(integral("x^2"), "x^3/3");
    assert_eq!(integral("3x^2 + 2x + 1"), "x^3 + x^2 + x");
    assert_eq!(integral("x^-2"), "-1/x");
    assert_eq!(integral("sqrt(x)"), "2*x^(3/2)/3");
    assert_eq!(integral("(2x + 1)^3"), "(2*x + 1)^4/8");
    assert_eq!(integral("e^(2x + 1)"), "e^(2*x + 1)/2");
    assert_eq!(integral("2^x"), "2^x/ln(2)");
    assert_eq!(integral("cos(2x)"), "sin(2*x)/2");
    assert_eq!(integral("sec(x)^2"), "tan(x)");
    assert_eq!(integral("sinh(x)"), "cosh(x)");
    // other variables are constants
    assert_eq!(integral("a*x^2"), "a*x^3/3");
}

#[test]
fn over_the_reals_without_a_constant() {
    // decision 2: ln|x|, valid on both sides of 0, and no + C
    assert_eq!(integral("1/x"), "ln(abs(x))");
    assert_eq!(integral("tan(x)"), "-ln(abs(cos(x)))");
    assert_eq!(integral("2x"), "x^2");
}

#[test]
fn u_substitution() {
    assert_eq!(integral("2x*cos(x^2)"), "sin(x^2)");
    assert_eq!(integral("x*e^(x^2)"), "e^x^2/2");
    assert_eq!(integral("sin(x)^2*cos(x)"), "sin(x)^3/3");
    assert_eq!(integral("ln(x)/x"), "ln(x)^2/2");
    assert_eq!(integral("e^x/(1 + e^x)"), "ln(abs(e^x + 1))");
    // u = e^x, where 1/u is written e^(-x)
    assert_eq!(integral("sqrt(e^x)"), "2*e^(x/2)");
    assert_eq!(integral("x*sqrt(e^(x^2))"), "e^(x^2/2)");
    assert_eq!(integral("(2^x)^(1/2)"), "2^(x/2 + 1)/ln(2)");
    assert_eq!(integral("sqrt(2^(2*x))"), "2^x/ln(2)"); // sqrt(2^(2x)) is 2^x
    assert_eq!(integral("sqrt(3*e^(-x))"), "-2*sqrt(3*e^(-x))");
    // u isn't written as it is in what's left: 2·x + √2, x² + 1/3, and u over a constant
    assert_eq!(integral("1/(x + 2^(-1/2))"), "ln(abs(x + sqrt(2)/2))");
    assert_eq!(integral("2^(4/3)*2^(x^2)*x"), "2^(x^2 + 1/3)/ln(2)");
    assert_eq!(integral("sqrt(e^(2/3)*x)/x"), "2*sqrt(x*e^(2/3))");
    // u = 2^x, once (2^x)^2 is 2^(2x)
    integral("1/((2^x)^2 + 1)");
    integral("1/((2^x)^3 + 1)");
    integral("x*sin(pi*x)^2"); // u = pi*x, x = u/pi
    assert_eq!(integral("1/(x*ln(x))"), "ln(abs(ln(x)))");
    assert_eq!(integral("sin(a*x)"), "-cos(a*x)/a");
}

#[test]
fn by_parts() {
    assert_eq!(integral("x*e^x"), "x*e^x - e^x");
    assert_eq!(integral("x^2*e^x"), "x^2*e^x - 2*x*e^x + 2*e^x");
    assert_eq!(integral("x*sin(x)"), "-x*cos(x) + sin(x)");
    assert_eq!(integral("ln(x)"), "x*ln(x) - x");
    assert_eq!(integral("atan(x)"), "x*atan(x) - ln(abs(x^2 + 1))/2");
    assert_eq!(integral("asin(x)"), "x*asin(x) + sqrt(-x^2 + 1)");
}

#[test]
fn rational_functions() {
    assert_eq!(integral("1/(x^2 + 1)"), "atan(x)");
    assert_eq!(integral("1/(x^2 + 2x + 5)"), "atan((x + 1)/2)/2");
    assert_eq!(integral("x/(x^2 + 1)"), "ln(abs(x^2 + 1))/2");
    assert_eq!(integral("1/(x^2 - 1)"), "ln(abs((x - 1)/(x + 1)))/2");
    assert_eq!(integral("1/(x*(x + 1)^2)"), "ln(abs(x)) - ln(abs(x + 1)) + 1/(x + 1)");
    assert_eq!(integral("(x + 3)/(x^3 + x)"), "atan(x) - 3*ln(abs(x^2 + 1))/2 + 3*ln(abs(x))");
    // a quadratic that doesn't factor over the fractions but has real roots
    let _ = integral("1/(x^2 - 2)");
    assert_eq!(integral("1/sqrt(1 - x^2)"), "asin(x)");
}

#[test]
fn quadratic_to_a_power_by_reduction() {
    // Stewart's reduction formula; each answer is differentiated back by `integral`
    assert_eq!(integral("1/(1 + x^2)^2"), "(atan(x) + x/(x^2 + 1))/2");
    for text in
        ["1/(x^2 + 1)^3", "1/(x^2 + 1)^5", "1/(x^2 + 2x + 5)^2", "3/(2x^2 + x + 1)^4", "1/(x^2 + 1)^16"]
    {
        let _ = integral(text);
        let steps = antiderivative(&p(text), "x").unwrap().steps;
        assert!(steps.contains(&Step::Reduction("1/Qⁿ")), "∫ {text}: {steps:?}");
    }
    // past the cap it falls through, and the Risch algorithm's own bounds say not found
    assert!(antiderivative(&p("1/(x^2 + 1)^17"), "x").is_err());
    // real roots are partial fractions' business, not the reduction's
    let steps = antiderivative(&p("1/(x^2 - 1)^2"), "x").unwrap().steps;
    assert!(!steps.contains(&Step::Reduction("1/Qⁿ")), "{steps:?}");
}

#[test]
fn guards_are_kept() {
    // C2c′: what cancelled in the integrand is still a hole in its antiderivative
    assert_eq!(antiderivative(&p("x/x"), "x").unwrap().result.to_string(), "x {x ≠ 0}");
}

#[test]
fn steps_are_recorded() {
    // decision 4: each method says what it did (shown later)
    let steps = antiderivative(&p("x*e^x"), "x").unwrap().steps;
    assert!(matches!(&steps[0], Step::Parts { u, .. } if u.to_string() == "x"), "{steps:?}");
    let steps = antiderivative(&p("2x*cos(x^2)"), "x").unwrap().steps;
    assert!(
        steps.iter().any(|s| matches!(s, Step::Substitution { u } if u.to_string() == "x^2")),
        "{steps:?}"
    );
}

#[test]
fn every_step_reads_as_a_line() {
    let u = p("x^2");
    let dv = p("e^x");
    for (step, line) in [
        (Step::Linearity, "split the sum, constants out front (linearity)"),
        (Step::Table("sin"), "table: the integral of sin"),
        (Step::Quadratic, "a quadratic denominator: complete the square"),
        (Step::Polynomial, "a polynomial: term by term"),
        (Step::PartialFractions, "partial fractions, then each fraction"),
        (Step::Expanded, "multiply out, then term by term"),
        (Step::Substitution { u: u.clone() }, "u-substitution with u = x^2"),
        (Step::Parts { u, dv }, "by parts with u = x^2, dv = e^x dx"),
        (Step::Reduction("1/Qⁿ"), "reduction formula for 1/Qⁿ"),
        (Step::ProductToSum, "product of two angles as a sum"),
        (Step::TrigRational { t: p("tan(x)") }, "a rational function of sin and cos: t = tan(x)"),
        (Step::Undetermined, "undetermined coefficients: e^(ax)·(Q sin bx + R cos bx)"),
        (Step::Risch, "the Risch algorithm (Hermite reduction, then the log part)"),
    ] {
        assert_eq!(step.to_string(), line);
    }
}

/// The table's reciprocal and hyperbolic entries, and ∫1/√(c + ax²) (Stewart, inside the
/// back cover): the oracle in `integral` checks each derivative.
#[test]
fn table_entries_for_the_other_trig_functions() {
    assert_eq!(integral("cot(x)"), "ln(abs(sin(x)))");
    assert_eq!(integral("sec(x)"), "ln(abs(tan(x) + sec(x)))");
    assert_eq!(integral("csc(x)"), "-ln(abs(csc(x) + cot(x)))");
    assert_eq!(integral("csc(x)^2"), "-cot(x)");
    assert_eq!(integral("sech(x)^2"), "tanh(x)");
    assert_eq!(integral("sec(x)*tan(x)"), "sec(x)");
    assert_eq!(integral("csc(x)*cot(x)"), "-csc(x)");
    assert_eq!(integral("sech(x)*tanh(x)"), "-sech(x)");
    assert_eq!(integral("sec(x)^3"), "(tan(x)*sec(x) + ln(abs(tan(x) + sec(x))))/2");
}

#[test]
fn inverse_square_root_of_a_quadratic() {
    assert_eq!(integral("1/sqrt(4 - x^2)"), "asin(x/2)");
    assert_eq!(integral("1/sqrt(9 - 4x^2)"), "asin(2*x/3)/2");
    assert_eq!(integral("1/sqrt(1 + x^2)"), "asinh(x)");
    assert_eq!(integral("1/sqrt(2 + 3x^2)"), "asinh(x*sqrt(6)/2)*sqrt(3)/3");
}

#[test]
fn polynomials_times_trig_powers_by_parts() {
    // each answer is differentiated back by `integral`
    assert_eq!(integral("x*sec(x)^2"), "x*tan(x) + ln(abs(cos(x)))");
    assert_eq!(integral("x*tan(x)^2"), "-x^2/2 + x*tan(x) + ln(abs(cos(x)))");
    assert_eq!(integral("x*csc(x)^2"), "-x*cot(x) + ln(abs(sin(x)))");
    assert_eq!(integral("x*sec(x)*tan(x)"), "x*sec(x) - ln(abs(tan(x) + sec(x)))");
    for f in ["(3x+1)*sec(2x+1)^2", "x*sec(x)^4", "x*tan(x)^4", "x*cot(x)^2", "x*tan(x)^3*sec(x)^2"] {
        let _ = integral(f); // only the check matters
    }
    // these aren't elementary (∫ x·tan x is left over)
    for f in ["x^2*sec(x)^2", "x*sec(x)^3", "x*tan(x)"] {
        assert!(antiderivative(&p(f), "x").is_err(), "{f}");
    }
}

#[test]
fn roots_of_a_function_by_substitution() {
    assert_eq!(integral("sqrt(sin(x))*cos(x)"), "2*sqrt(sin(x))^3/3");
    assert_eq!(integral("cbrt(sin(x))*cos(x)"), "3*cbrt(sin(x))^4/4");
    assert_eq!(integral("x*sqrt(x^2 + 1)"), "sqrt(x^2 + 1)^3/3");
    assert_eq!(integral("x*cbrt(x^2 + 1)"), "3*cbrt(x^2 + 1)^4/8");
    assert_eq!(integral("cos(x)/sqrt(sin(x))"), "2*sqrt(sin(x))");
    assert_eq!(integral("(3x + 2)^(-1/2)"), "2*sqrt(3*x + 2)/3");
    assert_eq!(integral("(3x + 2)^(2/3)"), "(3*x + 2)^(5/3)/5");
}

#[test]
fn products_by_parts_and_expansion() {
    assert_eq!(integral("x*atan(x)"), "(x^2*atan(x) - x + atan(x))/2");
    assert_eq!(integral("atan(x)"), "x*atan(x) - ln(abs(x^2 + 1))/2");
    assert_eq!(integral("ln(x)^2"), "x*ln(x)^2 - 2*x*ln(x) + 2*x");
    assert_eq!(integral("(x + 1)*(x + 2)*cos(x)"), "x^2*sin(x) + 3*x*sin(x) + 2*x*cos(x) + 3*cos(x)");
    assert_eq!(integral("sin(x)*(cos(x) + 1)^2"), "sin(x)^2 - cos(x)^3/3 - cos(x)");
    assert_eq!(integral("1/(x*ln(x))"), "ln(abs(ln(x)))");
}

#[test]
fn not_found_says_so() {
    // decision 3: these methods can't tell "none exists" from "not found", and say which
    for text in ["sin(x)/x", "sec(x)*sec(2x)", "x*tan(x)"] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert!(message.contains("no antiderivative found"), "{text}: {message}");
        assert!(message.contains("it may have none in elementary functions"), "{text}: {message}");
    }
}

#[test]
fn not_found_says_why_when_outside_what_risch_decides() {
    // I3d decision 1: the reason, when the integrand is outside the Risch algorithm's scope
    let message = |text: &str| antiderivative(&p(text), "x").unwrap_err().message;
    for (text, why) in [
        ("sin(x)/x", "undecided because sin is a trig function, and those aren't decided yet"),
        ("sqrt(x)*e^x", "undecided because roots aren't decided"),
        ("asin(x)/x", "undecided because asin's derivative has a root, and roots aren't decided"),
        (
            "2^(x^2)",
            "undecided because the constant ln(2) isn't rational, and only rational constants are decided",
        ),
        (
            "e^(a*x^2)",
            "undecided because the letter a is a constant, and only rational constants are decided",
        ),
        ("gamma(x)", "undecided because gamma isn't one of ln, exp and atan"),
    ] {
        let message = message(text);
        assert!(message.contains("it may have none in elementary functions"), "{text}: {message}");
        assert!(message.contains(why), "{text}: {message}");
    }
}

/// ∫ f dx for f over a tower (its ln x, eˣ or atan x), printed, whose answer holds a
/// `rootsum` (I3h): the answer's body can't be evaluated (ln of a polynomial in z with ln x
/// in a coefficient), so D of it is compared with f where the tower's symbols are inputs:
/// L = ln x, E = eˣ, A = atan x. Both sides are rational in those, and in z, which the
/// evaluator sums over the roots.
fn rootsum_integral(text: &str) -> String {
    let f = p(text);
    let found = antiderivative(&f, "x").unwrap_or_else(|e| panic!("∫ {text}: {e}")).result;
    let swap = |s: String| {
        s.replace("e^(3*x)", "E^3")
            .replace("e^(2*x)", "E^2")
            .replace("e^x", "E")
            .replace("atan(x)", "A")
            .replace("ln(x)", "L")
    };
    let (back, f_text) = (swap(diff(&found, "x").unwrap().to_string()), swap(f.to_string()));
    let names = ["x", "L", "E", "A"];
    let (back, f_at) = (compile(&p(&back), &names).unwrap(), compile(&p(&f_text), &names).unwrap());
    for x in [0.37_f64, 0.61, 1.7] {
        let point = [x, x.ln(), x.exp(), x.atan()];
        assert_close(back.eval(&point), f_at.eval(&point), 1e-11, 1e-11);
    }
    found.to_string()
}

#[test]
fn residues_of_degree_three_over_a_tower_are_a_rootsum() {
    // I3h: a log part whose residues are the roots of an irreducible cubic, Σ c·ln G(c) with
    // G = gcd(d, a − c·Dd) over ℚ(x, ln x)(c); before, undecided
    // Σ c·ln(ln x − c·x) over c³ − c − 1 = 0, built by hand: its derivative's numerator
    // 2t + 3x − 2t² − 3xt over t³ − x²t − x³
    let found = rootsum_integral("(2*ln(x) + 3*x - 2*ln(x)^2 - 3*x*ln(x))/(ln(x)^3 - x^2*ln(x) - x^3)");
    assert_eq!(found, "rootsum(z^3 - z - 1, z, z*ln(-x*z + ln(x)))");
    // the same over eˣ and over atan x
    let found = rootsum_integral("(2*x*e^(2*x) + 3*x^2*e^x - 2*e^(2*x) - 3*x*e^x)/(e^(3*x) - x^2*e^x - x^3)");
    assert_eq!(found, "rootsum(z^3 - z - 1, z, z*ln(-x*z + e^x))");
    let found = rootsum_integral(
        "((2*x*atan(x) + 3*x^2)/(1 + x^2) - 2*atan(x)^2 - 3*x*atan(x))/(atan(x)^3 - x^2*atan(x) - x^3)",
    );
    assert_eq!(found, "rootsum(z^3 - z - 1, z, z*ln(-x*z + atan(x)))");
    // residues that aren't whole constants at the roots
    // u = ln x (x cancels out of du⁻¹ and the denominator), then the rational case in u
    let found = rootsum_integral("1/(x*ln(x)^3 + x*ln(x) + x)");
    assert_eq!(found, "rootsum(z^3 + z + 1, z, ln(-z + ln(x))*(6*z^2 - 9*z + 4)/31)");
    // over eˣ the log part's degrees add to the part left in K: −x beside the rootsum
    let found = rootsum_integral("1/(e^(3*x) - e^x - 1)");
    assert!(found.starts_with("-x + rootsum(z^3 - z^2 + 9*z/23 - 1/23, z,"), "{found}");
    rootsum_integral("e^x/(e^(3*x) - e^x - 1)");
    // a cubic with no rational root and no constant residues is still proved to have none
    let message = antiderivative(&p("1/(ln(x)^3 - x*ln(x) - 1)"), "x").unwrap_err().message;
    assert!(message.contains("no elementary antiderivative"), "{message}");
}

#[test]
fn risch_says_why_a_tower_isnt_read() {
    let message = |text: &str| antiderivative(&p(text), "x").unwrap_err().message;
    for (text, why) in [
        // e^(x + 1) beside e^x: e^1 isn't rational; ln(2x) beside ln x: ln 2 isn't.
        // (A bare product `e^x*e^(x + 1)` no longer reaches this: Canon now folds it to
        // e^(2x + 1) before the Risch algorithm runs, I's gap 1; the sum in the
        // denominator here still hides the relation from the tower.)
        ("e^x/(e^x + e^(x + 1))", "the constant e^1 isn't rational"),
        ("ln(x)*ln(2*x)", "the constant ln(2) isn't rational"),
        ("beta(x, 2)", "beta isn't one of ln, exp and atan"),
    ] {
        let message = message(text);
        assert!(message.contains("it may have none in elementary functions"), "{text}: {message}");
        assert!(message.contains(why), "{text}: {message}");
    }
}

/// Hyperbolic functions are read as exps (sinh, cosh and their reciprocals, atanh and acoth
/// as logs): Stewart §6.9's table, each answer differentiated back by `integral`.
#[test]
fn hyperbolic_integrands_through_exps() {
    for text in [
        "sech(x)",
        "csch(x)",
        "coth(x)",
        "tanh(x)^2",
        "sech(x)^3",
        "atanh(x)",
        "acoth(x)",
        "1/(1 - x^2)*atanh(x)",
        "1/(e^x + e^(-x))",
    ] {
        integral(text);
    }
    assert_eq!(integral("sech(x)"), "2*atan(e^x)");
    assert_eq!(integral("csch(x)"), "ln(abs(e^x - 1)) - ln(abs(e^x + 1))");
    assert_eq!(integral("coth(x)"), "-x + ln(abs(e^(2*x) - 1))"); // ln sinh x, up to a constant
    assert_eq!(integral("1/(1 - x^2)*atanh(x)"), "atanh(x)^2/2");
    // no elementary antiderivative: x tanh x is a dilogarithm
    assert_eq!(
        antiderivative(&p("x*tanh(x)"), "x").unwrap_err().message,
        "x*tanh(x) has no elementary antiderivative"
    );
}

#[test]
fn constants_and_relations_in_towers() {
    for text in [
        "ln(2*x)",
        "ln(x) + ln(2*x)",
        "ln(2*x)/x",
        "ln(x^2)/x",
        "ln(x)*ln(x^2)/x",
        "atan(-x)/(x^2 + 1)",
        "atan(1/x)/(x^2 + 1)",
        "atan(x)/(x^2 + 1)",
        "ln(1/x)/x",
        "ln(abs(x))/x",
        "e^x*e^(2*x)",
        "e^(e^x)*e^x",
        "e^(e^x + x)",
        "x^x*(ln(x) + 1)",
        "ln(ln(x))/x",
        "ln(x)/(x + 1)^2",
        "ln(x + 1)",
        "ln(x)/x^2",
        "ln(x)^3/x",
        "1/(x*ln(x)^2)",
        "e^x*(1/x - 1/x^2)",
        "atan(2)*e^x",
    ] {
        integral(text);
    }
    assert_eq!(integral("ln(x)/(x + 1)^2"), "ln(abs(x)) - ln(abs(x + 1)) - ln(x)/(x + 1)");
    assert_eq!(integral("e^x*(1/x - 1/x^2)"), "e^x/x");
    assert_eq!(integral("ln(ln(x))/x"), "ln(x)*ln(ln(x)) - ln(x)");
    // non-elementary, each decided: Ei (e^x ln x, e^(2x) ln x), the dilogarithm (ln x/(x² + 1)),
    // erf (e^(-x²/2))
    for text in
        ["ln(x)*e^x", "e^(2*x)*ln(x)", "atan(x)*e^x", "ln(x)/(x^2 + 1)", "e^(-x^2/2)", "1/(x^2*ln(x)^2)"]
    {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert!(message.ends_with("has no elementary antiderivative"), "{text}: {message}");
    }
}

/// The log part over a tower (I3e): residues that are real (two logs), complex with a
/// rational imaginary part (an atan), complex with an irrational one (√ in front of the atan).
#[test]
fn log_parts_over_ln_exp_and_atan_towers() {
    for text in [
        "1/(x*(ln(x)^2 + 3))",
        "1/(x*(ln(x)^2 + 4))",
        "e^x/(e^(2*x) + 3)",
        "e^x/(e^(2*x) + 2*e^x + 5)",
        "e^x/(e^(2*x) - 3)",
        "e^x/(e^(2*x) - 4)",
        "1/(x*(ln(x)^2 - 3))",
        "1/(x*(ln(x)^2 + ln(x) + 1))",
        "1/(x*(ln(x)^2 + 2*ln(x) + 3))",
        "1/(x*ln(x)*(ln(x) + 1))",
        "1/(1 + e^x + e^(2*x))",
        "e^x/(1 + e^(2*x))^2",
        "1/(e^x - 1)",
        "1/(e^(2*x) - 1)",
        "x*e^x/(e^x + 1)^2",
        "1/(e^x + 2)",
        "ln(x)/(x*(ln(x)^2 + 1)^2)",
        "atan(x)/(x^2 + 1)^2",
        "1/(atan(x)*(x^2 + 1))",
        "1/((x^2 + 1)*(atan(x)^2 + 1))",
        "1/((x^2 + 1)*(atan(x)^2 + 2))",
        "1/((x^2 + 1)*(atan(x)^2 - 1))",
        "e^(2*x)/(e^x + 1)",
        "e^x*x/(x + 1)^2",
        "(x^2 + 1)*e^x/(x + 1)^2",
    ] {
        integral(text);
    }
    // ∫ dt/(t² + 3) = atan(t/√3)/√3, t = ln x or eˣ (Stewart §7.4, ∫ dx/(x² + a²))
    assert_eq!(integral("1/(x*(ln(x)^2 + 3))"), "atan(ln(x)*sqrt(3)/3)*sqrt(3)/3");
    assert_eq!(integral("e^x/(e^(2*x) + 3)"), "atan(sqrt(3)*e^x/3)*sqrt(3)/3");
    assert_eq!(integral("1/(x*(ln(x)^2 + 4))"), "atan(ln(x)/2)/2");
    // ∫ dt/(t² - 4) = (ln|t - 2| - ln|t + 2|)/4
    assert_eq!(integral("e^x/(e^(2*x) - 4)"), "ln(abs(e^x - 2))/4 - ln(abs(e^x + 2))/4");
    assert_eq!(integral("1/(e^x - 1)"), "-x + ln(abs(e^x - 1))");
    assert_eq!(integral("1/(atan(x)*(x^2 + 1))"), "ln(abs(atan(x)))");
    assert_eq!(integral("1/((x^2 + 1)*(atan(x)^2 + 1))"), "atan(atan(x))");
    // no elementary antiderivative: the exponential integral and dilogarithm kinds
    for text in ["1/(x*(e^x + 1))", "1/(e^x*x + 1)", "x/(x^2 + 1)*atan(x)", "ln(x)*e^(x^2)"] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert!(message.ends_with("has no elementary antiderivative"), "{text}: {message}");
    }
}

/// Risch differential equations (I3f): polynomial and rational solutions y of y' + f y = g,
/// for exponentials of polynomials, 1/x and eˣ; each antiderivative differentiated back.
#[test]
fn risch_differential_equations_have_their_solutions() {
    for text in [
        "x^2*e^x",
        "x^3*e^(-x)",
        "x^3*e^(x^2)",
        "e^(x^2)*(1 + 2*x^2)",
        "x^2*e^(2*x)",
        "x*e^(x/2)",
        "(x^2 + 1)*e^(x^3/3 + x)",
        "e^(1/x)/x^2",
        "e^(x + 1/x)*(x^2 - 1)/x^2",
        "e^x*(x - 2)/(x - 1)^2",
        "(2*x^2 - 1)*e^(x^2)/x^2",
        "e^(2*x)/(e^x + 1)^2",
        "e^(3*x)/(e^x + 1)^2",
        "e^(3*x)/(e^x + 1)",
        "e^(x^2)*x^5",
        "x^4*e^(-x)",
        "e^(e^x)*e^(2*x)",
        "e^(x*e^x)*(e^x + x*e^x)",
        "ln(x)/x*e^(ln(x)^2)",
        "x^2*ln(x)^2",
        "x^3*ln(x)^2",
        "ln(x)/x^3",
        "(x^2 + ln(x))/x^3",
        "ln(x)^2/(x*(ln(x) + 1))",
        "1/(x*ln(x)^3)",
        "x*atan(x)^2",
        "x^2*atan(x)/(x^2 + 1)",
        "ln(x^2 + 1)/x^2",
        "atan(x)/x^2",
        "x^2/(x^2 + 1)^2",
    ] {
        integral(text);
    }
    assert_eq!(integral("x^2*e^x"), "x^2*e^x - 2*x*e^x + 2*e^x"); // by parts twice
    assert_eq!(integral("(2*x^2 - 1)*e^(x^2)/x^2"), "e^x^2/x");
    assert_eq!(integral("e^(x + 1/x)*(x^2 - 1)/x^2"), "e^(x + 1/x)");
    assert_eq!(integral("ln(x^2 + 1)/x^2"), "2*atan(x) - ln(x^2 + 1)/x");
    // no elementary antiderivative: Ei or erf or a dilogarithm each
    for text in [
        "e^(x)*(x + 1)/x^2",
        "x^2*ln(x)*e^x",
        "x*e^x*ln(x)",
        "e^x*ln(x)^2",
        "e^(e^x)",
        "atan(x)^2",
        "ln(x)^2/(x + 1)^2",
        "ln(x)/(x^2 - 1)",
        "e^x/(x + 1)^2 + e^x/(x + 1)",
    ] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert!(message.ends_with("has no elementary antiderivative"), "{text}: {message}");
    }
}

#[test]
fn rational_functions_over_the_rationals() {
    for text in
        ["x/(x^3 + 1)", "1/(x^3 - x)", "(x^4 + 1)/(x^6 + 1)", "e^x/(e^x + 1)^2", "ln(x)/(x*(ln(x)^2 + 1))"]
    {
        integral(text);
    }
    for text in [
        "1/(x^2 + 3)",
        "1/(x^2 + 2*x + 3)",
        "1/(x^2 - 3)",
        "(2*x + 1)/(x^2 + x + 1)^2",
        "1/(x^2 + 1)^2",
        "x^3/(x^2 + 1)^3",
        "1/((x - 1)^2*(x + 1))",
        "(x^2 + 1)/(x^4 + x^2 + 1)",
        "1/(x^4 - 1)",
        "1/(x^4 + 4)",
        "x/(x^4 + 1)",
        "1/(x^2 - 2)^2",
        "1/(x^2 + x + 1)^3",
        "(x^5 + 1)/(x^2 + x + 1)^2",
    ] {
        integral(text);
    }
    assert_eq!(integral("x/(x^4 + 1)"), "atan(x^2)/2");
    assert_eq!(integral("(2*x + 1)/(x^2 + x + 1)^2"), "-1/(x^2 + x + 1)");
    assert_eq!(integral("1/(x^2 + 1)^2"), "(atan(x) + x/(x^2 + 1))/2");
    // (x⁴ + 1)/(x⁶ + 1) = 1/(x² + 1) + x²/(x⁶ + 1): atan x + atan(x³)/3
    assert_eq!(integral("(x^4 + 1)/(x^6 + 1)"), "atan(x^3)/3 + atan(x)");
    assert_eq!(integral("1/(x^3 - x)"), "(ln(abs(x - 1)) - 2*ln(abs(x)) + ln(abs(x + 1)))/2");
}

#[test]
fn risch_proves_there_is_none() {
    // I3e1: one ln or atan over ℚ(x), decided. The residue at ln x = 0 isn't a constant
    // (1/ln x, the logarithmic integral; x/ln x); or the top coefficient isn't Db + c·Dt
    // (ln(x)/(x + 1), the dilogarithm; atan(x)/x, the inverse tangent integral)
    for (text, shown) in [
        ("1/ln(x)", "1/ln(x)"),
        ("x/ln(x)", "x/ln(x)"),
        ("ln(x)/(x + 1)", "ln(x)/(x + 1)"),
        ("atan(x)/x", "atan(x)/x"),
        ("ln(x)^2/(x^2 + 1)", "ln(x)^2/(x^2 + 1)"),
    ] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert_eq!(message, format!("{shown} has no elementary antiderivative"));
    }
    // I3e2: towers of ln and atan. ln(ln x) (its lead needs b = x, leaving ∫ −1/ln x);
    // ln x·atan x (the dilogarithm again); atan(ln x), ln(atan x), 1/ln(ln x), ln(1 + ln x)
    for text in ["ln(ln(x))", "ln(x)*atan(x)", "atan(ln(x))", "ln(atan(x))", "1/ln(ln(x))", "ln(1 + ln(x))"] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert_eq!(message, format!("{text} has no elementary antiderivative"));
    }
}

#[test]
fn risch_proves_there_is_none_with_one_exp() {
    // I3f1: one exp over ℚ(x), decided. e^(x²): y′ + 2x·y = 1 has no solution in ℚ(x) (the
    // error function); eˣ/x and eˣ/(x + 1): y′ + y = 1/x, 1/(x + 1) (the exponential
    // integral); e^(−x²)/x², x²·e^(1/x), sinh(x²) (an exp, decision 2); a sum whose parts
    // each have none
    for (text, shown) in [
        ("e^(x^2)", "e^x^2"),
        ("e^x/x", "e^x/x"),
        ("e^x/(x + 1)", "e^x/(x + 1)"),
        ("e^(-x^2)/x^2", "e^(-x^2)/x^2"),
        ("x^2*e^(1/x)", "x^2*e^(1/x)"),
        ("sinh(x^2)", "sinh(x^2)"),
        ("e^(x^2) + e^(2*x^2)", "e^x^2 + e^(2*x^2)"),
    ] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert_eq!(message, format!("{shown} has no elementary antiderivative"));
    }
}

#[test]
fn risch_finds_with_one_exp() {
    // I3f1, each differentiated back by `integral`
    for text in [
        // D(e^(−x)·(x² + 1)): a negative power of eˣ
        "(2*x - x^2 - 1)*e^(-x)",
        // D(x − ln(eˣ + 1)): a log part, its Σ α·deg(g)·Du taken off the t⁰ coefficient
        "1/(e^x + 1)",
        // D(e^(x²)/(x + 1)): the RDE with a denominator
        "2*x*e^(x^2)/(x + 1) - e^(x^2)/(x + 1)^2",
        // D(ln(e^(2x) + 1)/2 + x·e^(2x))
        "e^(2*x)/(e^(2*x) + 1) + e^(2*x) + 2*x*e^(2*x)",
        // complex residues: D(atan(eˣ)) = eˣ/(e^(2x) + 1), with a polynomial part
        "e^x/(e^(2*x) + 1) + x*e^x",
    ] {
        integral(text);
    }
    // found by the Risch algorithm alone: the RDE y′ + 2x·y = 2 − 1/x² has y = 1/x; Hermite
    // over ℚ(x, eˣ), D(eˣ/(eˣ + x)), found as −x/(x + eˣ), the same less 1. Answers in exps
    // (decision 2)
    for (text, expected) in
        [("2*e^(x^2) - e^(x^2)/x^2", "e^x^2/x"), ("e^x*(x - 1)/(e^x + x)^2", "-x/(x + e^x)")]
    {
        assert_eq!(integral(text), expected, "∫ {text}");
        let steps = antiderivative(&p(text), "x").unwrap().steps;
        assert_eq!(steps, [Step::Risch], "∫ {text}");
    }
}

#[test]
fn risch_proves_there_is_none_with_exps_in_towers() {
    // I3f2: an exp anywhere in a tower. e^(eˣ): y′ + eˣ·y = 1 has no solution in ℚ(x, eˣ);
    // eˣ·ln x: y′ + y = ln x none in ℚ(x, ln x); xˣ = e^(x·ln x); ln(eˣ + 1) and atan(eˣ) (a
    // dilogarithm each); an exp over a ln that the integrand also reaches
    for (text, shown) in [
        ("e^(e^x)", "e^e^x"),
        ("e^x*ln(x)", "e^x*ln(x)"),
        ("x^x", "x^x"),
        ("ln(e^x + 1)", "ln(e^x + 1)"),
        ("ln(e^(x^2) + 1)", "ln(e^x^2 + 1)"),
        ("atan(e^x)", "atan(e^x)"),
        ("e^x*ln(x)/x^2", "e^x*ln(x)/x^2"),
        ("e^(x^2)*ln(x)", "e^x^2*ln(x)"),
        ("sinh(e^x)", "sinh(e^x)"),
        ("e^(1/ln(x))", "e^(1/ln(x))"),
    ] {
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert_eq!(message, format!("{shown} has no elementary antiderivative"));
    }
}

#[test]
fn risch_decides_log_parts_over_big_denominators() {
    // found by the code review (cas/i3-risch.md, "slow proofs of none"): log parts over a
    // denominator of degree 12 in eˣ, its coefficients in ℚ(x, ln x). The residue criterion's
    // resultants are worked out at points first; over the tower they took 10–20 s (release)
    // for a "none", and over a minute for the log parts that exist
    let tail = "e^x*(e^(11x) + 5)/(e^(12x) - 3*e^(7x) + 2)";
    for head in ["x", "ln(x)", "x*ln(x)", "x^2*ln(x)"] {
        let message = antiderivative(&p(&format!("{head}*{tail}")), "x").unwrap_err().message;
        assert!(message.ends_with("has no elementary antiderivative"), "{message}");
    }
    // a log part with constant residues (D ln|d|, then D atan(u): residues ±i/2) beside what
    // has none (x·ln x·eˣ: Ei)
    let ln_d = "(12e^(12x) - 3*(ln(x) + 1 + 7x*ln(x))*e^(7x))/(e^(12x) - 3x*ln(x)*e^(7x) + 2)";
    let atan_u = "(6e^(6x) + ln(x) + 1)/(1 + (e^(6x) + x*ln(x))^2)";
    for text in [ln_d, atan_u] {
        let message = antiderivative(&p(&format!("{text} + x*ln(x)*e^x")), "x").unwrap_err().message;
        assert!(message.ends_with("has no elementary antiderivative"), "{message}");
    }
    // and beside what the Risch algorithm finds, D(e^(eˣ)/x)
    let found = "e^(e^x)*(e^x/x - 1/x^2)";
    assert_eq!(
        integral(&format!("{ln_d} + {found}")),
        "7*x + ln(abs(x)) + ln(abs(ln(x) - e^(-7*x)*(e^(12*x)/x + 2/x)/3)) + e^e^x/x"
    );
    assert_eq!(integral(&format!("{atan_u} + {found}")), "atan(x*ln(x) + e^(6*x)) + e^e^x/x");
}

#[test]
fn risch_finds_with_exps_in_towers() {
    // I3f2, each differentiated back by `integral` and found by the Risch algorithm alone:
    // the RDE over ℚ(x, eˣ) (D(e^(eˣ)/x)); xˣ·(ln x + 1), the RDE over ℚ(x, ln x); e^(eˣ + x),
    // whose y = e^(−x) needs the special denominator (f(0) = 1 cancels η); eˣ·ln x + eˣ/x;
    // e^(x + ln x), whose y = 1 − 1/x needs weak normalization. Answers in exps (decision 2)
    for (text, expected) in [
        ("e^(e^x)*(e^x/x - 1/x^2)", "e^e^x/x"),
        ("x^x*(ln(x) + 1)", "e^(x*ln(x))"),
        // (Canon now folds e^(x + e^x)/e^x to e^e^x itself, I's gap 1: e^x's two powers
        // meet and cancel before `show` ever sees the division.)
        ("e^(e^x + x)", "e^e^x"),
        ("e^x*ln(x) + e^x/x", "ln(x)*e^x"),
        ("e^(x + ln(x))", "e^(x + ln(x))*(x - 1)/x"),
    ] {
        assert_eq!(integral(text), expected, "∫ {text}");
        let steps = antiderivative(&p(text), "x").unwrap().steps;
        assert_eq!(steps, [Step::Risch], "∫ {text}");
    }
}

#[test]
fn risch_finds_what_sin_misses() {
    // I3e: each differentiated back by `integral`, and found by the Risch algorithm alone
    // (SIN's substitutions and parts don't reach them)
    for (text, expected) in [
        // D(x/(ln x + 1)): Hermite's rational part
        ("ln(x)/(ln(x) + 1)^2", "x/(ln(x) + 1)"),
        // D(x·ln(x)/(ln(x) + x)), which is x − x²/(x + ln x)
        ("(ln(x)^2 + x)/(ln(x) + x)^2", "x - x^2/(x + ln(x))"),
        // D(atan(x)²·x)
        ("atan(x)^2 + 2*x*atan(x)/(x^2 + 1)", "x*atan(x)^2"),
        // I3e2, towers: D(x·ln(ln x)), whose parts ∫ ln(ln x) and ∫ 1/ln x have none
        ("ln(ln(x)) + 1/ln(x)", "x*ln(ln(x))"),
        // D(x·ln x·atan x) and D(x·atan(ln x))
        ("ln(x)*atan(x) + atan(x) + x*ln(x)/(x^2 + 1)", "x*atan(x)*ln(x)"),
        ("atan(ln(x)) + 1/(1 + ln(x)^2)", "x*atan(ln(x))"),
        // three levels: D(x·atan x·ln(ln x))
        ("ln(ln(x))*atan(x) + atan(x)/ln(x) + x*ln(ln(x))/(x^2 + 1)", "x*atan(x)*ln(ln(x))"),
        // residues ±i, one level down from the top: an atan
        ("ln(ln(x)) + 1/ln(x) + 1/(x*(ln(x)^2 + 1))", "x*ln(ln(x)) + atan(ln(x))"),
        // residues ±√2/4: logs with √2
        (
            "ln(ln(x)) + 1/ln(x) + 1/(x*(ln(x)^2 - 2))",
            "x*ln(ln(x)) + ln(abs(ln(x) - sqrt(2)))*sqrt(2)/4 - ln(abs(ln(x) + sqrt(2)))*sqrt(2)/4",
        ),
    ] {
        assert_eq!(integral(text), expected, "∫ {text}");
        let steps = antiderivative(&p(text), "x").unwrap().steps;
        assert_eq!(steps, [Step::Risch], "∫ {text}");
    }
}

#[test]
fn integrate_in_a_formula() {
    // decision 1: worked out when read, so it can be shown, plotted and defined
    assert_eq!(p("integrate(x*e^x, x)").to_string(), "x*e^x - e^x");
    assert_eq!(p("integrate(cos(t))").to_string(), "sin(t)");
    let err = mathcore::parse("integrate(e^(x^2), x)").unwrap_err();
    assert_eq!(err.message, "e^x^2 has no elementary antiderivative");
}

#[test]
fn definite_integrals_are_exact_where_f_is_defined_everywhere() {
    // decision 5
    assert_eq!(p("integrate(x^2, x, 0, 1)").to_string(), "1/3");
    assert_eq!(p("integrate(cos(t), t, 0, x)").to_string(), "sin(x)");
    assert_eq!(p("integrate(t*x, t, 0, 1)").to_string(), "x/2");
    // f undefined somewhere (1/t at 0) but not on [1, 2]: exact too, since the intervals of
    // `enclose` keep off the hole (C3 decision 5, "Intervals as built")
    assert_eq!(p("integrate(1/t, t, 1, 2)").to_string(), "ln(2)");
    assert_eq!(p("integrate(1/t, t, -2, -1)").to_string(), "-ln(2)");
    assert_eq!(p("integrate(1/t, t, 2, 1)").to_string(), "-ln(2)");
    assert_eq!(p("integrate(tan(t), t, 0, 1)").to_string(), "-ln(abs(cos(1)))");
    // the hole inside [a, b]: split there, and each of these diverges
    for line in ["integrate(1/t, t, -1, 1)", "integrate(1/(t - pi), t, 3, 4)", "integrate(tan(t), t, 0, 2)"] {
        assert_eq!(mathcore::parse(line).unwrap_err().message, "the integral diverges", "{line}");
    }
    // a bound with a variable: the hole can't be ruled out
    assert!(matches!(p("integrate(1/t, t, 1, x)"), Expr::Integrate { .. }));
    assert_eq!(p("integrate(1/(t - pi), t, 4, 5)").to_string(), "ln(abs(pi - 5)) - ln(abs(pi - 4))");
    // ∫₋₁¹ 1/x² diverges: F(1) − F(−1) = −2 would be wrong
    assert_eq!(mathcore::parse("integrate(1/x^2, x, -1, 1)").unwrap_err().message, "the integral diverges");
    // f is, but the answer isn't: (1 − cos x)/x has a hole at 0 the integral doesn't
    assert!(matches!(p("integrate(sin(x*t), t, 0, 1)"), Expr::Integrate { .. }));
    // no antiderivative: numeric, as always
    let gaussian = p("integrate(e^(-t^2), t, 0, 1)");
    assert!(matches!(gaussian, Expr::Integrate { .. }));
    assert_close(compile(&gaussian, &[]).unwrap().eval(&[]), 0.746_824_132_812_427, 1e-12, 0.0);
}

#[test]
fn trig_powers_by_reduction() {
    // I2 (i2-trig-powers.md): Stewart §7.2's integrals, each answer differentiated back by
    // `integral`. Odd powers reduce too (decision 2): ∫ sin³ = −sin²·cos/3 − 2cos/3.
    assert_eq!(integral("sin(x)^2"), "(x - sin(x)*cos(x))/2");
    assert_eq!(integral("cos(x)^2"), "(x + sin(x)*cos(x))/2");
    assert_eq!(integral("sin(x)^3"), "-(sin(x)^2*cos(x) + 2*cos(x))/3");
    assert_eq!(integral("cos(x)^4"), "(3*x + 2*sin(x)*cos(x)^3 + 3*sin(x)*cos(x))/8");
    assert_eq!(integral("sin(x)^2*cos(x)^2"), "(x - 2*sin(x)*cos(x)^3 + sin(x)*cos(x))/8");
    assert_eq!(integral("tan(x)^2"), "-x + tan(x)");
    assert_eq!(integral("tan(x)^3"), "tan(x)^2/2 + ln(abs(cos(x)))");
    assert_eq!(integral("sec(x)^3"), "(tan(x)*sec(x) + ln(abs(tan(x) + sec(x))))/2");
    assert_eq!(integral("sec(x)^4"), "(tan(x)*sec(x)^2 + 2*tan(x))/3");
    assert_eq!(integral("tan(x)^2*sec(x)"), "(tan(x)*sec(x) - ln(abs(tan(x) + sec(x))))/2");
    assert_eq!(integral("tan(x)^4*sec(x)^2"), "tan(x)^5/5");
    assert_eq!(integral("cot(x)^2"), "-x - cot(x)");
    assert_eq!(integral("csc(x)^3"), "-(csc(x)*cot(x) + ln(abs(csc(x) + cot(x))))/2");
    assert_eq!(integral("cot(x)^3*csc(x)"), "-(csc(x)*cot(x)^2 - 2*csc(x))/3");
    // 1/cos² is sec² (Canon keeps it as 1/cos², so the table missed it)
    assert_eq!(integral("1/cos(x)^2"), "tan(x)");
    // more sin than 1/cos: sin's rule first, then tan·sec
    assert_eq!(integral("sin(x)^3/cos(x)^2"), "2*sec(x) - sin(x)^2/cos(x)");
    assert_eq!(integral("cos(x)^3/sin(x)^2"), "-2*csc(x) + cos(x)^2/sin(x)");
    // a linear argument, with no stray constant from u = 3x + 1
    assert_eq!(integral("sin(3x + 1)^2"), "(3*x - sin(3*x + 1)*cos(3*x + 1))/6");
    // reached through u-substitution
    assert_eq!(integral("x^2*sin(x^3)^2"), "(x^3 - sin(x^3)*cos(x^3))/6");
    // what u-substitution found before I2, found the same way
    assert_eq!(integral("sin(x)^2*cos(x)"), "sin(x)^3/3");
    assert_eq!(integral("sin(x)*cos(x)"), "sin(x)^2/2");
    assert_eq!(integral("tan(x)*sec(x)"), "sec(x)");
}

#[test]
fn products_of_two_angles() {
    // Stewart §7.2's product-to-sum identities, the difference's slope kept positive
    assert_eq!(integral("sin(2x)*cos(3x)"), "(5*cos(x) - cos(5*x))/10");
    assert_eq!(integral("cos(3x)*sin(2x)"), "(5*cos(x) - cos(5*x))/10");
    // sin 2x = 2 sin x·cos x (C5) makes this a u-substitution: the same function
    assert_eq!(integral("sin(x)*sin(2x)"), "2*sin(x)^3/3");
    assert_eq!(integral("cos(x)*cos(3x + 1)"), "(2*sin(2*x + 1) + sin(4*x + 1))/8");
}

#[test]
fn trig_steps_are_recorded() {
    let steps = antiderivative(&p("tan(x)^3"), "x").unwrap().steps;
    assert_eq!(steps, [Step::Reduction("tanᵐsecⁿ")]);
    let steps = antiderivative(&p("sin(2x)*cos(3x)"), "x").unwrap().steps;
    assert_eq!(steps[0], Step::ProductToSum, "{steps:?}");
}

#[test]
fn trig_powers_have_exact_definite_integrals() {
    // sinⁿ is defined everywhere, so F(π) − F(0) is exact (C3's decision 5), and Canon
    // knows the trig functions at multiples of π/2
    assert_eq!(p("integrate(sin(x)^2, x, 0, pi)").to_string(), "pi/2");
    assert_eq!(p("integrate(cos(x)^3, x, 0, pi/2)").to_string(), "2/3");
    assert_eq!(p("integrate(sin(2x)*cos(3x), x, 0, pi)").to_string(), "-0.8"); // −4/5
    assert_eq!(p("integrate(sin(x)^4, x, 0, 2pi)").to_string(), "3*pi/4");
}

#[test]
fn polynomials_times_trig_powers() {
    // I2, beyond §7.2: the powers as a sum of single sines and cosines (power reduction,
    // product-to-sum), then each term by parts; `integral` differentiates each back
    assert_eq!(integral("x*sin(x)^2"), "(2*x^2 - 2*x*sin(2*x) - cos(2*x))/8");
    assert_eq!(integral("x*sin(x)*cos(x)"), "-(2*x*cos(2*x) - sin(2*x))/8");
    assert_eq!(integral("x^2*cos(x)^2"), "x^3/6 + x^2*sin(2*x)/4 + x*cos(2*x)/4 - sin(2*x)/8");
    assert_eq!(integral("x*sin(x + 1)^2"), "(2*x^2 - 2*x*sin(2*x + 2) - cos(2*x + 2))/8");
    // a polynomial written as a power stays one polynomial
    assert_eq!(
        integral("(x + 1)^2*sin(x)^2"),
        "(2*x^3 + 6*x^2 + 6*x - 3*sin(2*x)*(2*x^2 + 4*x + 1)/2 - 3*cos(2*x)*(x + 1))/12"
    );
    for text in ["x*cos(x)^3", "x^5*sin(x)^4", "x*sin(2x + 1)*cos(x/2)", "(x^2 - 3)*sin(x/3)^2*cos(2x)^3"] {
        integral(text);
    }
    // a sum times two sines or cosines, and constants in front
    integral("x*sin(x)^2 + sin(2x)^2*cos(3x)");
    integral("3*y*x*sin(x)^2");
}

#[test]
fn powers_at_different_frequencies() {
    assert_eq!(integral("sin(2x)^2*cos(3x)"), "-sin(x)/4 + sin(3*x)/6 - sin(7*x)/28");
    assert_eq!(integral("sin(x)*sin(2x)*sin(3x)"), "-cos(2*x)/8 - cos(4*x)/16 + cos(6*x)/24");
    assert_eq!(integral("cos(x)^2*cos(2x)"), "(4*x + 4*sin(2*x) + sin(4*x))/16");
    assert_eq!(integral("sin(x/2)^2*cos(x/3)"), "3*(8*sin(x/3) - 2*sin(2*x/3) - sin(4*x/3))/16");
    for text in ["sin(3x)^4*cos(5x)^3", "cos(x + 1)^2*sin(2x - 3)^3", "sin(x)^24*cos(2x)^2"] {
        integral(text);
    }
}

#[test]
fn sec_csc_by_reduction() {
    // ∫ sec·csc = ∫ (tan + cot) = ln|tan|; higher powers come down to it, or to sec or csc
    assert_eq!(integral("sec(x)*csc(x)"), "ln(abs(tan(x)))");
    assert_eq!(integral("1/(sin(x)*cos(x))"), "ln(abs(tan(x)))");
    assert_eq!(integral("sec(x)^3*csc(x)"), "sec(x)^2/2 + ln(abs(tan(x)))");
    assert_eq!(integral("sec(x)*csc(x)^3"), "-csc(x)^2/2 + ln(abs(tan(x)))");
    assert_eq!(integral("sec(x)^2*csc(x)^2"), "-2*cos(x)*csc(x) + sec(x)*csc(x)");
    // simplify works on 64 sums at most: csc² + cot² multiplied out has more, nearly all idle
    assert_eq!(
        integral("((csc(x)^2 + cot(x)^2))^6"),
        "x - 64*cot(x)^11/11 - 128*cot(x)^9/9 - 16*cot(x)^7 - 48*cot(x)^5/5 - 4*cot(x)^3"
    );
    for text in ["sec(x)^4*csc(x)^3", "sec(3x + 1)*csc(3x + 1)^2", "1/(sin(x)^4*cos(x)^4)"] {
        integral(text);
    }
}

#[test]
fn trig_sum_steps_and_definite_integrals() {
    let steps = antiderivative(&p("x*sin(x)^2"), "x").unwrap().steps;
    assert_eq!(steps, [Step::TrigSum { by_parts: true }]);
    assert_eq!(
        steps[0].to_string(),
        "powers and products of sines and cosines as a sum, then each term by parts"
    );
    let steps = antiderivative(&p("sin(2x)^2*cos(3x)"), "x").unwrap().steps;
    assert_eq!(steps, [Step::TrigSum { by_parts: false }]);
    let steps = antiderivative(&p("sec(x)*csc(x)"), "x").unwrap().steps;
    assert_eq!(steps, [Step::Reduction("cscᵐsecⁿ")]);
    // defined everywhere, so exact (C3's decision 5)
    assert_eq!(p("integrate(x*sin(x)^2, x, 0, pi)").to_string(), "pi^2/4");
    assert_eq!(p("integrate(sin(x)^2*cos(2x), x, 0, pi)").to_string(), "-pi/4");
}

#[test]
fn what_the_trig_sum_leaves() {
    // no rule: a tangent times a polynomial, two angles under a reciprocal, and a polynomial
    // or a power past the bounds
    for text in ["x*tan(x)^2*sec(x)", "sec(x)^2*csc(2x)", "x^13*sin(x)^2", "x*sin(x)^25", "sec(x)^25*csc(x)"]
    {
        assert!(antiderivative(&p(text), "x").is_err(), "∫ {text} is outside the rules");
    }
}

#[test]
fn rational_functions_by_the_risch_algorithm() {
    // I3c: Hermite reduction for the rational part, Lazard–Rioboo–Trager and Rioboo's
    // atan for the log part; what SIN's partial fractions couldn't (a quadratic to a power)
    assert_eq!(integral("1/(1 + x^2)^2"), "(atan(x) + x/(x^2 + 1))/2");
    assert_eq!(integral("x^5/(x^4 + 1)^2"), "(atan(x^2) - x^2/(x^4 + 1))/4");
    assert_eq!(integral("1/(x^2 + 1)^3"), "(3*atan(x) + 3*x/(x^2 + 1) + 2*x/(x^2 + 1)^2)/8");
    // complex residues with an irrational imaginary part: atan over ℚ(√3)
    assert_eq!(
        integral("1/(x^2 + x + 1)^2"),
        "2*(2*atan(sqrt(3)*(2*x + 1)/3)*sqrt(3) + 3*(2*x + 1)/(2*(x^2 + x + 1)))/9"
    );
    // real irrational residues: logs over ℚ(√3)
    let found = integral("(3x^2 + 1)/(x^2 - 3)^2");
    assert!(found.contains("ln(abs(x - sqrt(3)))"), "{found}");
    let steps = antiderivative(&p("(3x^2 + 1)/(x^2 - 3)^2"), "x").unwrap().steps;
    assert_eq!(steps.last(), Some(&Step::Risch), "{steps:?}");
}

#[test]
fn root_sums_where_ln_and_atan_dont_reach() {
    // I3c2: the log part sums over the roots of a cubic or higher (decision 6)
    // written over the denominator's roots z with the residue at each, r(z)·ln(x − z)
    assert_eq!(integral("1/(x^3 + x + 1)"), "rootsum(z^3 + z + 1, z, ln(x - z)*(6*z^2 - 9*z + 4)/31)");
    assert_eq!(integral("1/(x^3 - 2)"), "rootsum(z^3 - 2, z, z*ln(x - z)/6)");
    // the quadratic factor of x⁶ + 1 still gives atan, the quartic a root sum
    assert_eq!(integral("1/(x^6 + 1)"), "atan(x)/3 + rootsum(z^4 - z^2 + 1, z, -z*ln(x - z)/6)");
    // with a rational part from Hermite
    let found = integral("1/(x^3 + x + 1)^2");
    assert!(found.contains("rootsum(z^3 + z + 1, z,") && found.contains("/(31*(x^3 + x + 1))"), "{found}");
    // continuous on ℝ: no jumps where S(α, x) crosses the negative reals (x⁴ + 1 has no
    // real root, so ∫ (x² + 3)/(x⁴ + 1) is smooth everywhere)
    let f = compile(&p("integrate((x^2 + 3)/(x^4 + 1), x)"), &["x"]).unwrap();
    for i in -400..400 {
        let x = f64::from(i) * 0.01;
        let step = (f.eval(&[x + 0.01]) - f.eval(&[x])).abs();
        assert!(step < 0.04, "a jump between {x} and {}: {step}", x + 0.01);
    }
}

#[test]
fn root_sums_are_accurate_where_roots_differ_in_size() {
    // its resultant's roots run from 0.01 to 1 224: written over them, S(α, x)'s
    // coefficients cancelled in 24 digits and the derivative was off by 3e-4 (I3c2); over
    // the denominator's roots it's within rounding, which `integral` checks to 1e-12
    let found = integral("(-7*x^6 - 4*x^5 + 8*x^4 - x^3 + 8*x^2 + 3)/(x^5/5 + 7*x^4 - 4*x^3 + 1)");
    assert!(found.contains("rootsum(z^5 + 35*z^4 - 20*z^3 + 5, z,"), "{found}");
}

#[test]
fn exact_answers_past_f64_still_evaluate() {
    // 16-digit ends to the 21st power: the answer's numerator and denominator each pass
    // f64's range (over 300 digits), though their quotient doesn't, so each alone was ∞ and
    // the value NaN (found by exact_definite_integrals_match_numeric)
    let (lo, hi) = (0.123_456_789_012_345_6_f64, 0.987_654_321_098_765_4_f64);
    let exact = p("integrate(y^20*x^20, x, 0.1234567890123456, 0.9876543210987654)");
    assert!(!matches!(exact, Expr::Integrate { .. }), "{exact}");
    let value = compile(&exact, &["y"]).unwrap().eval(&[1.2]);
    assert_close(value, 1.2f64.powi(20) * (hi.powi(21) - lo.powi(21)) / 21.0, 1e-12, 0.0);
}

#[test]
fn risch_reads_an_exp_of_an_atan_as_a_monomial() {
    // I3g: e^(atan x) is a new exp over ℚ(x, atan x), not a relation (atan x is (1/2i)·ln z
    // over ℂ, so r·atan x is never a rational combination of logs). Each find is checked by
    // differentiating (`integral`); each none has a hand proof through y′ + y/(1 + x²) = g
    for (text, answer) in [
        ("e^atan(x)/(1 + x^2)", "e^atan(x)"),
        ("e^(2*atan(x))/(1 + x^2)", "e^(2*atan(x))/2"),
        ("atan(x)*e^atan(x)/(1 + x^2) + e^atan(x)/(1 + x^2)", "atan(x)*e^atan(x)"),
        ("(1 - x)*e^atan(x)/(1 + x^2)^2", "e^atan(x)*(x^2 + x + 4)/(5*(x^2 + 1))"),
        ("e^(atan(x) + x)*(1 + 1/(1 + x^2))", "e^(x + atan(x))"),
    ] {
        assert_eq!(integral(text), answer, "{text}");
    }
    // the same exp met twice, and e^(atan x + ln x) = x·e^(atan x), are one symbol
    integral("e^atan(x)*e^atan(x)/(1 + x^2)");
    integral("e^atan(x)*(atan(x) + x/(1 + x^2) + x*atan(x)/(1 + x^2))");
    integral("e^(atan(x) + ln(x))*(1 + x/(1 + x^2))/x");
    // sinh and cosh of an atan: answers in exps
    integral("cosh(atan(x))/(1 + x^2)");
    for text in [
        "e^atan(x)",
        "x*e^atan(x)/(1 + x^2)",
        "(1 - x)*e^atan(x)/(1 + x^2)",
        "e^(2*atan(x) + x)",
        "e^atan(x)*atan(x)",
        "e^(atan(x) + ln(x))",
    ] {
        let shown = p(text).to_string();
        let message = antiderivative(&p(text), "x").unwrap_err().message;
        assert_eq!(message, format!("{shown} has no elementary antiderivative"), "{text}");
    }
}

/// The exact ∫ₐᵇ f dx, printed, after checking it against quadrature (8 pieces of the
/// 64-node rule) of f.
fn definite_of(text: &str, lo: &str, hi: &str) -> String {
    let (f, a, b) = (p(text), p(lo), p(hi));
    let exact =
        mathcore::definite(&f, "x", &a, &b).into_found().unwrap_or_else(|| panic!("{text} on [{lo}, {hi}]"));
    let value = |e: &Expr| compile(e, &[]).unwrap().eval(&[]);
    let (a, b) = (value(&a), value(&b));
    let width = (b - a) / 8.0;
    let numeric: f64 = (0..8)
        .map(|k| {
            let piece = Expr::Integrate {
                f: Box::new(f.clone()),
                var: mathcore::Var::new("x").unwrap(),
                lo: Box::new(Expr::Num(mathcore::Number::from_f64(a + width * f64::from(k)))),
                hi: Box::new(Expr::Num(mathcore::Number::from_f64(a + width * f64::from(k + 1)))),
            };
            value(&piece)
        })
        .sum();
    assert_close(value(&exact), numeric, 1e-10, 1e-12);
    exact.to_string()
}

#[test]
fn definite_integrals_of_rational_functions() {
    assert_eq!(definite_of("1/(1 + x^2)^2", "0", "1"), "(pi + 2)/8");
    assert_eq!(p("integrate(1/(1 + x^2)^2, x, 0, 1)").to_string(), "(pi + 2)/8");
    assert_eq!(definite_of("1/(1 + x^2)", "0", "1"), "pi/4");
    assert_eq!(definite_of("1/(x^2 + 1)", "-sqrt(3)", "sqrt(3)"), "2*pi/3");
    assert_eq!(definite_of("(x^4 + 1)/(x^2 + 1)", "-1", "1"), "pi - 4/3");
    assert_eq!(definite_of("1/(x^2 - 1)", "2", "3"), "ln(3/2)/2");
    // x² − x + 1 is [0, 3] to the intervals over [−1, 1]: Sturm's theorem says no root
    assert_eq!(definite_of("1/(x^2 - x + 1)", "-1", "1"), "pi*sqrt(3)/3");
    assert_eq!(definite_of("1/(x^2 - x + 1)", "1", "-1"), "-pi*sqrt(3)/3");
    definite_of("(2x + 1)/(x^4 - x + 1)", "-2", "2");
    definite_of("1/(x^2 - 2)", "0", "1");
    definite_of("x^3/(x^6 + 1)", "0", "2");
    // close to a pole, but outside [a, b]
    definite_of("1/(x^2 - 2)", "0", "7/5");
}

#[test]
fn definite_integrals_with_root_sums_that_cant_jump() {
    // roots z of the denominator, x only in ln(x − z): continuous where the real roots are
    // outside [a, b], to either side
    let found = definite_of("1/(x^3 + x + 1)", "0", "1");
    assert!(found.contains("rootsum"), "{found}");
    definite_of("1/(x^3 + x + 1)", "-3", "-2"); // the real root −0.68 above
    definite_of("1/(x^3 - x - 5)", "0", "1"); // and 1.90
    definite_of("1/(x^4 + 1)", "-4", "4");
    definite_of("1/(x^6 + 1)", "0", "1");
    definite_of("(x^2 + 3)/(x^4 + 1)", "-5", "5");
}

#[test]
fn definite_integrals_over_a_pole_stay_numeric() {
    for (f, lo, hi) in [
        ("1/x", "-1", "1"),
        ("1/(x^2 - 2)", "1", "2"),
        ("1/(x^2 - 2)", "0", "sqrt(2)"),
        ("1/(x - 1)^2", "0", "1"),
        ("1/(x^3 + x + 1)", "-1", "0"),
        ("1/(x^2 - x - 1)", "-1", "1"),
        ("1/(x^2 - x + 1 - 1)", "-1", "2"),
    ] {
        assert_eq!(mathcore::definite(&p(f), "x", &p(lo), &p(hi)).into_found(), None, "{f} on [{lo}, {hi}]");
    }
    // the hole at 1 that cancels: integrable, split there
    assert_eq!(p("integrate((x - 1)/(x^2 - 1), x, 0, 2)").to_string(), "ln(3)");
}

#[test]
fn integrals_improper_at_an_end() {
    let cases = [
        ("1/sqrt(1 - t^2)", "0", "1", "pi/2"),
        ("1/sqrt(1 - t^2)", "-1", "1", "pi"),
        ("1/sqrt(1 - t^2)", "1", "0", "-pi/2"),
        ("1/sqrt(4 - t^2)", "0", "2", "pi/2"),
        ("1/sqrt(t)", "0", "1", "2"),
        ("t^(-1/3)", "0", "1", "1.5"),
        ("ln(t)", "0", "1", "-1"),
        ("t*ln(t)", "0", "1", "-0.25"),
        ("ln(t)^2", "0", "1", "2"),
        ("t^2*ln(t)", "0", "1", "-1/9"),
        // logarithms that cancel at the end
        ("ln(1 - t)", "0", "1", "-1"),
        ("t*ln(1 - t)", "0", "1", "-0.75"),
        ("ln(1 - t^2)", "0", "1", "2*ln(2) - 2"),
        ("ln(t*(1 - t))", "0", "1", "-2"),
        ("ln(sin(t))*cos(t)", "0", "pi", "0"),
        ("1/sqrt(t*(1 - t))", "0", "1", "pi"),
        ("1/sqrt(pi - t)", "0", "pi", "2*sqrt(pi)"),
        ("cos(t)/sqrt(sin(t))", "0", "pi/2", "2"),
        ("1/(t*ln(t)^2)", "0", "1/2", "1/ln(2)"),
        ("1/(t*sqrt(t^2 - 1))", "1", "2", "pi/3"),
        // a letter in a factor that doesn't decide anything
        ("x/sqrt(t)", "0", "1", "2*x"),
    ];
    for (f, lo, hi, value) in cases {
        let line = format!("integrate({f}, t, {lo}, {hi})");
        assert_eq!(p(&line).to_string(), value, "{line}");
    }
}

#[test]
fn integrals_that_diverge() {
    let cases = [
        ("1/t", "0", "1"),
        ("1/t", "1", "0"),
        ("1/t^2", "0", "1"),
        ("1/t^2", "-1", "0"),
        ("1/(1 - t)", "0", "1"),
        ("tan(t)", "0", "pi/2"),
        ("sec(t)", "0", "pi/2"),
        ("cot(t)", "0", "1"),
        ("1/sin(t)", "0", "pi"),
        ("1/(t*ln(t))", "1", "2"),
        ("1/(t*ln(t))", "0", "1/2"),
        ("t/(1 - t^2)", "0", "1"),
        ("1/(1 - t^2)", "-1", "1"),
        ("1/(e^t - 1)", "0", "1"),
        ("cos(t)/sin(t)^2", "0", "1"),
        ("atan(1/t)/t^2", "0", "1"),
    ];
    for (f, lo, hi) in cases {
        let found = mathcore::definite(&p(f), "t", &p(lo), &p(hi));
        assert_eq!(found, Verdict::None(Proof::Diverges), "{f} from {lo} to {hi}");
        let line = format!("integrate({f}, t, {lo}, {hi})");
        assert_eq!(mathcore::parse(&line).unwrap_err().message, "the integral diverges", "{line}");
    }
}

#[test]
fn an_interval_loose_over_the_whole_range_is_read_in_halves() {
    // sin over [1, 3] in one reading may be 0; on its halves it isn't
    assert_eq!(p("integrate(1/sin(t)^2, t, 1, 2)").to_string(), "cot(1) - cot(2)");
    assert_eq!(p("integrate(tan(t), t, -1, 1)").to_string(), "0");
}

#[test]
fn what_is_not_known_at_an_end_is_not_called_divergent() {
    let cases = [
        // a bound with a letter, or a coefficient that may be 0
        ("1/t", "0", "x"),
        ("x/t", "0", "1"),
        // no antiderivative found
        ("ln(t)/sqrt(t)", "0", "1"),
        ("1/sqrt(sin(t))", "0", "pi"),
    ];
    for (f, lo, hi) in cases {
        let found = mathcore::definite(&p(f), "t", &p(lo), &p(hi));
        assert!(matches!(found, Verdict::CantTell(_)), "{f} from {lo} to {hi}: {found:?}");
    }
}

#[test]
fn an_integrand_that_divides_by_zero_is_bad_input() {
    for line in [
        "integrate(x/0, x)",
        "integrate(e^x/0, x)",
        "integrate(x/(ln(3) + ln(1/3)), x)",
        "integrate(x*(x - x)^(-2), x)",
        "integrate(1/0, t, 0, 1)",
        "integrate(0/(x - x), x, 0, 1)",
    ] {
        assert_eq!(mathcore::parse(line).unwrap_err().message, "the integrand divides by zero", "{line}");
    }
}

#[test]
fn powers_of_sinh_and_cosh() {
    // one power odd: a polynomial in sinh or cosh
    assert_eq!(integral("(1 + sinh(x)^2)*cosh(x)"), "sinh(x)^3/3 + sinh(x)");
    assert_eq!(integral("sinh(x)^3"), "cosh(x)^3/3 - cosh(x)");
    assert_eq!(integral("sinh(x)^4*cosh(x)^3"), "sinh(x)^7/7 + sinh(x)^5/5");
    assert_eq!(integral("sinh(2x + 1)^5"), "cosh(2*x + 1)^5/10 - cosh(2*x + 1)^3/3 + cosh(2*x + 1)/2");
    // both even: the reductions
    assert_eq!(integral("sinh(x)^2"), "-(x - sinh(x)*cosh(x))/2");
    assert_eq!(integral("cosh(x)^2"), "(x + sinh(x)*cosh(x))/2");
    integral("sinh(x)^2*cosh(x)^2");
    integral("cosh(x/2)^6");
}

#[test]
fn polynomials_times_roots_of_a_linear_argument() {
    // u = ax + b
    assert_eq!(integral("x*sqrt(2x + 1)"), "-(2*x + 1)^(3/2)/6 + (2*x + 1)^(5/2)/10");
    assert_eq!(integral("1/(2x + 1)^(1/2)"), "sqrt(2*x + 1)");
    assert_eq!(integral("x*sqrt((2x + 1)^3)"), "-(2*x + 1)^(5/2)/10 + (2*x + 1)^(7/2)/14");
    integral("x/sqrt(2x + 1)");
    integral("sqrt((2x + 1)^5)*x^2");
    integral("(x^2 + 1)*sqrt(3 - x)");
    integral("x^2/(2 - x/5)^(3/2)");
    integral("x/(2x + 1)^(2/3)");
    // past the degree taken, and symbolic: not this method's
    for f in ["x^30*sqrt(x + 1)", "x^2*sqrt(x + a)"] {
        assert!(antiderivative(&p(f), "x").is_err(), "{f}");
    }
}

// ---- trig substitution (cas/integrate/trig_substitution.rs) -------------------

/// ∫ f dx, printed, with its derivative checked over the whole of f's domain: points on
/// both sides of 0, and of a gap in the middle (where sec θ changes sign). Letters are 1.3.
fn everywhere(text: &str) -> String {
    let f = p(text);
    let found = antiderivative(&f, "x").unwrap_or_else(|e| panic!("∫ {text}: {e}"));
    let derivative = diff(&found.result, "x").unwrap();
    let names: Vec<String> = free_vars(&f).union(&free_vars(&derivative)).cloned().collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (f_at, d_at) = (compile(&f, &names).unwrap(), compile(&derivative, &names).unwrap());
    let value = compile(&found.result, &names).unwrap();
    let (mut below, mut above) = (0, 0);
    for i in -80..80 {
        let x = f64::from(i) * 0.0837 + 0.0113;
        let point: Vec<f64> = names.iter().map(|n| if *n == "x" { x } else { 1.3 }).collect();
        let expected = f_at.eval(&point);
        if expected.is_finite() {
            assert!(value.eval(&point).is_finite(), "∫ {text}: no value at {x}");
            assert_close(d_at.eval(&point), expected, 1e-9, 1e-9);
            *(if x < 0.5 { &mut below } else { &mut above }) += 1;
        }
    }
    assert!(below + above > 5, "∫ {text}: hardly compared");
    found.result.to_string()
}

#[test]
fn trig_substitution_sine() {
    assert_eq!(everywhere("sqrt(1-x^2)"), "(x*sqrt(-x^2 + 1) + asin(x))/2");
    assert_eq!(everywhere("x^2*sqrt(1-x^2)"), "(asin(x) + sqrt(-x^2 + 1)*(2*x^3 - x))/8");
    assert_eq!(everywhere("x^2/sqrt(1-x^2)"), "-(x*sqrt(-x^2 + 1) - asin(x))/2");
    assert_eq!(everywhere("x^3*sqrt(1-x^2)"), "sqrt(-x^2 + 1)*(3*x^4 - x^2 - 2)/15");
    assert_eq!(everywhere("sqrt(4-x^2)"), "(x*sqrt(-x^2 + 4) + 4*asin(x/2))/2");
    assert_eq!(everywhere("1/(1-x^2)^(3/2)"), "x/sqrt(-x^2 + 1)");
    assert_eq!(everywhere("sqrt(2*x-x^2)"), "(asin(x - 1) + sqrt(-x^2 + 2*x)*(x - 1))/2");
    assert_eq!(everywhere("sqrt(1-x^2)/x^2"), "-asin(x) - sqrt(-x^2 + 1)/x");
    everywhere("sqrt(3-2*x^2)");
    everywhere("1/(x*sqrt(1-x^2))");
    everywhere("1/((x-2)^2*sqrt(1-x^2))");
    everywhere("1/sqrt(2-x-x^2)");
}

#[test]
fn trig_substitution_tangent() {
    assert_eq!(everywhere("1/(1+x^2)^(3/2)"), "x/sqrt(x^2 + 1)");
    assert_eq!(everywhere("sqrt(1+x^2)"), "(x*sqrt(x^2 + 1) + asinh(x))/2");
    assert_eq!(everywhere("1/(x^2*sqrt(x^2+4))"), "-sqrt(x^2 + 4)/(4*x)");
    assert_eq!(everywhere("1/sqrt(x^2+2*x+5)"), "asinh((x + 1)/2)");
    assert_eq!(everywhere("x^5/sqrt(x^2+1)"), "sqrt(x^2 + 1)*(3*x^4 - 4*x^2 + 8)/15");
    everywhere("sqrt(x^2+2*x+5)");
    everywhere("1/(x^2+1)^(5/2)");
    everywhere("1/((x-1)*sqrt(x^2+1))");
    everywhere("sqrt(x^2+x+1)/x");
}

#[test]
fn trig_substitution_secant_on_both_sides() {
    assert_eq!(everywhere("sqrt(x^2-1)"), "(x*sqrt(x^2 - 1) - ln(abs(x + sqrt(x^2 - 1))))/2");
    assert_eq!(everywhere("1/sqrt(x^2-1)"), "ln(abs(x + sqrt(x^2 - 1)))");
    // the classic trap: asec x is right only for x > 1
    assert_eq!(everywhere("1/(x*sqrt(x^2-1))"), "atan(sqrt(x^2 - 1))");
    assert_eq!(everywhere("sqrt(x^2-1)/x"), "-atan(sqrt(x^2 - 1)) + sqrt(x^2 - 1)");
    everywhere("1/((x-2)*sqrt(x^2-1))");
    everywhere("1/(x-1/2)/sqrt(x^2-1)");
    everywhere("x^2/(x^2-2)^(3/2)");
    everywhere("sqrt(4*x^2-9)");
    everywhere("sqrt(x^2-1)/(x-1)");
    everywhere("1/(x^2-1)^(3/2)");
}

#[test]
fn trig_substitution_with_a_letter() {
    assert_eq!(everywhere("1/sqrt(a^2-x^2)"), "asin(x/abs(a)) {a ≠ 0}");
    for text in [
        "sqrt(a^2-x^2)",
        "1/(a^2+x^2)^(3/2)",
        "x^2*sqrt(a^2+x^2)",
        "sqrt(x^2-a^2)",
        "sqrt(x^2-a^2)/x",
        "1/(x^2*sqrt(a^2-x^2))",
    ] {
        // (Canon may write the condition as abs(a) ≠ 0)
        assert!(everywhere(text).contains("≠ 0}"), "{text}");
    }
}

#[test]
fn inverse_functions_by_parts() {
    assert_eq!(everywhere("asinh(x)"), "x*asinh(x) - sqrt(x^2 + 1)");
    assert_eq!(everywhere("acosh(x)"), "x*acosh(x) - sqrt(x^2 - 1)");
    everywhere("x*asin(x)");
    everywhere("x*asinh(x)");
}

#[test]
fn trig_substitution_leaves_earlier_answers() {
    assert_eq!(everywhere("1/sqrt(1-x^2)"), "asin(x)");
    assert_eq!(everywhere("1/sqrt(1+x^2)"), "asinh(x)");
    assert_eq!(everywhere("x*sqrt(1-x^2)"), "-sqrt(-x^2 + 1)^3/3");
}

#[test]
fn trig_substitution_is_the_step() {
    for (text, step) in [
        ("sqrt(4-x^2)", "trig substitution x = 2*sin(theta)"),
        ("1/(1+x^2)^(3/2)", "trig substitution x = tan(theta)"),
        ("sqrt(x^2-1)", "trig substitution x = sec(theta)"),
        ("sqrt(x^2+2*x+5)", "trig substitution x = 2*tan(theta) - 1"),
        ("sqrt(a^2-x^2)", "trig substitution x = sin(theta)*abs(a)"),
    ] {
        assert_eq!(antiderivative(&p(text), "x").unwrap().steps[0].to_string(), step);
    }
}

#[test]
fn trig_substitution_refuses_what_it_cannot() {
    // a quadratic below that's neither linear nor the root's, a quartic under the root, a
    // letter beside another factor, and past the degree
    for text in [
        "1/((x^2+x+1)*sqrt(x^2+4))",
        "sqrt(1-x^4)",
        "sqrt(a^2-x^2)/(x-1)",
        "sqrt(x^2-a)",
        "x^40*sqrt(1-x^2)",
        "sqrt(1-x^2)^25",
    ] {
        assert!(antiderivative(&p(text), "x").is_err(), "{text}");
    }
}

#[test]
fn definite_integrals_of_roots_of_quadratics() {
    for (f, lo, hi, value) in [
        ("sqrt(1-t^2)", "0", "1", "pi/4"),
        ("sqrt(1-t^2)", "-1", "1", "pi/2"),
        ("sqrt(1-t^2)", "-1", "0", "pi/4"),
        ("sqrt(4-t^2)", "-2", "2", "2*pi"),
        ("sqrt(2*t-t^2)", "0", "2", "pi/2"),
        ("sqrt(3-2*t-t^2)", "-3", "1", "2*pi"),
        ("asin(t)", "0", "1", "pi/2 - 1"),
        ("1/(1+t^2)^(3/2)", "0", "1", "sqrt(2)/2"),
        // improper at an end
        ("1/sqrt(1-t^2)", "0", "1", "pi/2"),
    ] {
        let line = format!("integrate({f}, t, {lo}, {hi})");
        assert_eq!(p(&line).to_string(), value, "{line}");
    }
    // past where the root has a value: still numeric
    let past = "integrate(sqrt(1-t^2), t, 0, 2)";
    assert!(matches!(p(past), Expr::Integrate { .. }), "{past}");
}

// ---- rational functions of sin and cos (cas/integrate/trig_rational.rs) ----

/// ∫ f dx, printed, checked as `integral` does but at points on both sides of 0, past the
/// first turn: an antiderivative through tan(x/2) is right on each interval between its
/// jumps.
fn integral_on_both_sides(text: &str) -> String {
    let f = p(text);
    let found = antiderivative(&f, "x").unwrap_or_else(|e| panic!("∫ {text}: {e}"));
    let derivative = diff(&found.result, "x").unwrap();
    let names = ["x", "a", "b"];
    let (f_at, d_at) = (compile(&f, &names).unwrap(), compile(&derivative, &names).unwrap());
    let mut compared = 0;
    for x in [-7.9, -4.2, -2.6, -1.3, -0.4, -0.05, 0.05, 0.4, 0.9, 1.3, 2.6, 4.2, 7.9] {
        let point = [x, 1.3, -0.7];
        let (expected, got) = (f_at.eval(&point), d_at.eval(&point));
        if expected.is_finite() && expected.abs() < 1e4 {
            assert_close(got, expected, 1e-8, 1e-8);
            compared += 1;
        }
    }
    assert!(compared >= 4, "∫ {text}: compared {compared} times");
    found.result.to_string()
}

#[test]
fn rational_functions_of_sin_and_cos() {
    let found = integral_on_both_sides;
    assert_eq!(found("1/(2 + cos(x))"), "2*atan(tan(x/2)*sqrt(3)/3)*sqrt(3)/3");
    assert_eq!(found("1/(1 + sin(x)^2)"), "atan(tan(x)*sqrt(2))*sqrt(2)/2");
    assert_eq!(found("1/(1 + tan(x))"), "(2*x + 2*ln(abs(tan(x) + 1)) - ln(abs(sec(x)^2)))/4");
    assert_eq!(found("1/(3*sin(x) + 4*cos(x))"), "-ln(abs(2*(tan(x/2) - 2)/(2*tan(x/2) + 1)))/5");
    assert_eq!(found("sin(x)/(1 + sin(x))"), "x + 2/(tan(x/2) + 1)");
    assert_eq!(found("1/(1 + cos(x))"), "tan(x/2)");
    for f in [
        "1/(2 + sin(x))",
        "1/(5 + 3*cos(2x + 1))",
        "1/(1 + 2*sin(x) + 3*cos(x))",
        "1/(cos(x)^4 + sin(x)^4)",
        "sec(x)/(1 + tan(x))",
        "cos(x)^2/(1 + cos(x))",
        "csc(x)/(2 + cot(x))",
        "sin(x)^3/(1 + cos(x)^2)",
        "cos(x)^3/(2 + sin(x))",
        "1/(1 - sin(3 - x/2))",
        "1/(2 + cos(x))^2",
    ] {
        let _ = found(f); // only the check matters
    }
    // Bioche's t = cos and t = sin, where u-substitution didn't see it: in logs and atans
    // of sin and cos alone, continuous wherever f is
    for f in ["sin(x)^3/(1 + cos(x)^2)", "cos(x)^3/(2 + sin(x))"] {
        assert!(!integral_on_both_sides(f).contains("tan(x"), "{f}");
    }
}

#[test]
fn what_is_not_a_rational_function_of_one_angle_is_left() {
    // two angles, x outside the angle, a letter, and past the degree bound
    for f in ["1/(2 + cos(x) + sin(2x))", "x/(2 + cos(x))", "1/(a + cos(x))", "1/(2 + cos(x)^13)"] {
        assert!(antiderivative(&p(f), "x").is_err(), "{f}");
    }
}

#[test]
fn a_definite_integral_across_a_jump_of_the_antiderivative_is_split_there() {
    // 1/(2 + cos x) is fine at π, where its antiderivative through tan(x/2) jumps: F(2π)
    // − F(0) would be 0, and the integral is 2π/√3
    let tau = 2.0 * std::f64::consts::PI;
    let cases = [
        ("1/(2 + cos(x))", "0", "2*pi", tau / 3.0_f64.sqrt()),
        ("1/(1 + sin(x)^2)", "0", "pi", std::f64::consts::PI / 2.0_f64.sqrt()),
        ("sin(x)/(2 + sin(x))", "0", "2*pi", tau - 2.0 * tau / 3.0_f64.sqrt()),
    ];
    for (f, lo, hi, expected) in cases {
        let whole = p(&format!("integrate({f}, x, {lo}, {hi})"));
        assert!(!matches!(whole, Expr::Integrate { .. }), "{whole}");
        assert_close(compile(&whole, &[]).unwrap().eval(&[]), expected, 1e-9, 1e-9);
    }
    // from one jump to the next it is improper at both ends, and F's limits give it
    assert_eq!(definite_of("1/(2 + cos(x))", "-pi", "pi"), "2*pi*sqrt(3)/3");
    // between the jumps it is exact
    let near = definite_of("1/(2 + cos(x))", "0", "1");
    // by the midpoint rule
    let midpoints = (0..10_000).map(|i| 1.0 / (2.0 + ((f64::from(i) + 0.5) / 1e4).cos()));
    assert_close(compile(&p(&near), &[]).unwrap().eval(&[]), midpoints.sum::<f64>() / 1e4, 1e-8, 1e-8);
}

// ---- closed forms (cas/integrate/closed_forms.rs) ----

#[test]
fn inverse_functions_to_a_power() {
    let found = integral_on_both_sides;
    assert_eq!(found("asin(x)^2"), "x*asin(x)^2 - 2*x + 2*asin(x)*sqrt(-x^2 + 1)");
    assert_eq!(found("acos(x)^2"), "x*acos(x)^2 - 2*x - 2*acos(x)*sqrt(-x^2 + 1)");
    for f in ["asinh(2x + 1)^2", "asin(x/3)^3", "asin(1 - x/5)^4", "asinh(x/2)^5", "acos(x/9)^12"] {
        let _ = found(f);
    }
    // acosh only from 1 up
    let _ = found("acosh(x)^3");
    for f in ["atan(x)^2", "asin(x^2)^2", "asin(x)^13"] {
        assert!(antiderivative(&p(f), "x").is_err(), "{f}");
    }
}

#[test]
fn waves_of_a_logarithm() {
    let found = integral_on_both_sides;
    assert_eq!(found("sin(ln(x))"), "x*(sin(ln(x)) - cos(ln(x)))/2");
    assert_eq!(found("cos(ln(x))"), "x*(sin(ln(x)) + cos(ln(x)))/2");
    for f in [
        "x^2*sin(3*ln(x) + 1)",
        "sin(ln(2x + 1))",
        "cos(ln(x))/x^2",
        "x^(1/2)*sin(ln(x))",
        "(2x + 1)*cos(2*ln(4x + 2))",
    ] {
        let _ = found(f);
    }
}

#[test]
fn polynomials_times_exponentials_and_waves() {
    let found = integral_on_both_sides;
    assert_eq!(found("e^x*sin(x)"), "e^x*(sin(x) - cos(x))/2");
    assert_eq!(found("x*sin(x)*e^x"), "e^x*(x*sin(x) - cos(x)*(x - 1))/2");
    assert_eq!(found("e^(2x + 3)*cos(x)"), "e^(2*x + 3)*(sin(x) + 2*cos(x))/5");
    for f in
        ["x^2*e^(2x)*cos(3x)", "x*e^(-x)*sin(2x + 1)", "x^3*e^x*sin(x)", "(x^2 - 1)*e^(x/2)*cos(x/3 - 1)"]
    {
        let _ = found(f);
    }
    // letters: a² + b² ≠ 0 stays, as a denominator
    assert_eq!(found("e^(a*x)*sin(b*x)"), "e^(a*x)*(a*sin(b*x)/(a^2 + b^2) - b*cos(b*x)/(a^2 + b^2))");
    for f in ["x*e^(a*x)*cos(b*x)", "sin(x)*e^(a*x)", "x^2*e^(x)*cos(b*x + a)"] {
        let _ = found(f);
    }
    // F is defined everywhere, so a definite integral is exact
    let exact = definite_of("e^x*sin(x)", "0", "pi");
    assert_close(
        compile(&p(&exact), &[]).unwrap().eval(&[]),
        (std::f64::consts::PI.exp() + 1.0) / 2.0,
        1e-12,
        1e-12,
    );
}

// ---- roots made rational (cas/integrate/radicals.rs) ----

#[test]
fn roots_of_a_quotient_of_lines() {
    let found = integral_on_both_sides;
    assert_eq!(found("sqrt((1 - x)/(1 + x))"), "asin(x) + sqrt(-x^2 + 1)");
    assert_eq!(found("sqrt((2 + 3x)/(2 - 3x))"), "2*asin(3*x/2)/3 - sqrt(-x^2 + 4/9)");
    assert_eq!(
        found("1/(x^(1/2) + x^(1/3))"),
        "-6*ln(abs(x^(1/6) + 1)) + 2*(x^(1/6))^3 - 3*(x^(1/6))^2 + 6*x^(1/6)"
    );
    assert_eq!(found("1/(1 + sqrt(x))"), "-2*(ln(abs(sqrt(x) + 1)) - sqrt(x))");
    assert_eq!(found("1/(x + cbrt(x))"), "3*ln(abs(cbrt(x)^2 + 1))/2");
    assert_eq!(
        found("sqrt(1 + e^x)"),
        "ln(abs(sqrt(e^x + 1) - 1)) - ln(abs(sqrt(e^x + 1) + 1)) + 2*sqrt(e^x + 1)"
    );
    for f in [
        "sqrt((x + 1)/(x - 1))",
        "sqrt((2x + 1)/(x + 3))",
        "cbrt((x + 1)/(x - 1))",
        "1/(sqrt(x) - x^(1/4))",
        "sqrt(x)/(1 + cbrt(x))",
        "1/sqrt(1 + e^x)",
        "sqrt(e^(2x) - 1)",
        "1/(1 + sqrt(1 + e^x))",
        "x/(1 + sqrt(x + 1))",
        "sqrt(x)/(x^2 + 1)",
        "1/(2 + sqrt(3 - 2x))",
    ] {
        let _ = found(f); // only the check matters
    }
    // (not against quadrature, which is slow to converge where the slope is infinite)
    let f = p("sqrt((1 - x)/(1 + x))");
    let exact = mathcore::definite(&f, "x", &p("0"), &p("1")).into_found().unwrap();
    assert_close(compile(&exact, &[]).unwrap().eval(&[]), std::f64::consts::FRAC_PI_2 - 1.0, 1e-12, 1e-12);
}

#[test]
fn an_even_function_over_the_root_of_a_quadratic() {
    let found = integral_on_both_sides;
    assert_eq!(found("1/((x^2 + 1)*sqrt(x^2 + 4))"), "atan(x*sqrt(3)/sqrt(x^2 + 4))*sqrt(3)/3");
    assert_eq!(found("1/((x^2 + 4)*sqrt(1 - x^2))"), "atan(x*sqrt(5)/(2*sqrt(-x^2 + 1)))*sqrt(5)/10");
    for f in [
        "1/((x^2 + 1)*sqrt(x^2 - 4))",
        "x^2/((x^2 + 1)*sqrt(2 - x^2))",
        "1/((x^2 + 1)^2*sqrt(x^2 + 4))",
        "sqrt(x^2 + 4)/(x^2 + 1)",
        "1/((2x^2 + 3)*sqrt(5 - 3x^2))",
    ] {
        let _ = found(f);
    }
}

/// The canonical form writes x^(1/2) as sqrt(x): waves of a logarithm read either.
#[test]
fn a_wave_of_a_logarithm_beside_a_square_root() {
    let found = integral("sqrt(x)*sin(ln(x))");
    assert_eq!(found, integral("x^(1/2)*sin(ln(x))"));
}

#[test]
fn an_exponential_times_powers_of_sines_and_cosines() {
    assert_eq!(integral("e^x*sin(x)*cos(x)"), "e^x*(sin(2*x) - 2*cos(2*x))/10");
    assert_eq!(integral("2^x*sin(x)"), "2^x*(sin(x)*ln(2)/(ln(2)^2 + 1) - cos(x)/(ln(2)^2 + 1))");
    for f in [
        "e^x*sin(x)^2",
        "x*e^x*sin(x)^2",
        "e^(2x)*cos(x)^3",
        "e^x*sin(x)*cos(2x)",
        "3^(2x)*cos(x)",
        "pi^x*x*sin(3x)",
        "(1/2)^x*sin(x)^2",
    ] {
        let _ = integral(f);
    }
    // the sign of a letter base isn't decided, and a negative base isn't a real power
    for f in ["a^x*sin(x)", "(-2)^x*sin(x)"] {
        assert!(antiderivative(&p(f), "x").is_err(), "{f}");
    }
}

#[test]
fn a_polynomial_times_a_power_of_an_inverse_function() {
    assert_eq!(integral("x*asin(x)^2"), "-(x^2 - 2*x*asin(x)*sqrt(-x^2 + 1) - asin(x)^2*(2*x^2 - 1))/4");
    for f in ["x^2*asin(x)^2", "x*acos(x)^2", "x^3*asinh(x)^2", "(x^2 + 1)*asin(x/2)^4"] {
        let _ = integral(f);
    }
    // acosh from 1, asin of a shifted argument: inside their domains
    for (f, points) in [("x*acosh(x)^2", [1.5, 2.5, 4.0]), ("x*asin(2x + 1)^3", [-0.7, -0.4, -0.1])] {
        let found = antiderivative(&p(f), "x").unwrap().result;
        let (d, g) = (compile(&diff(&found, "x").unwrap(), &["x"]).unwrap(), compile(&p(f), &["x"]).unwrap());
        for x in points {
            assert_close(d.eval(&[x]), g.eval(&[x]), 1e-11, 1e-11);
        }
    }
}

/// It was `1^x/0`: an exponential with ln 1 under it.
#[test]
fn an_integral_of_one_to_a_power() {
    assert_eq!(integral("1^x"), "x");
    assert_eq!(integral("x*1^(2*x)"), "x^2/2");
}
