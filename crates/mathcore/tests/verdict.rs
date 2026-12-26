//! O9a: every answer is found, none or can't tell, with a reason (docs/design/verdict.md;
//! CLAUDE.md, "Every answer is one of three kinds"). Each producer's seams: what is "none"
//! (proven only), what is can't tell, and that a search that found nothing never says none.

use mathcore::{
    Coverage, Definitions, Exactness, Methods, OpenProblem, Proof, Reason, Rigour, Solved, Theorem, Verdict,
    antiderivative, antiderivative_verdict, definite, parse, solve_equation, solve_system, solve_with,
    solved_pieces,
};

fn p(text: &str) -> mathcore::Expr {
    parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn side(eq: &str) -> (mathcore::Expr, mathcore::Expr) {
    let (l, r) = eq.split_once('=').expect("an equation");
    (p(l), p(r))
}

#[test]
fn risch_proves_none_and_finds_the_rest() {
    let none = antiderivative_verdict(&p("e^(x^2)"), "x").unwrap();
    assert!(matches!(none, Verdict::None(Proof::Risch)), "{none:?}");
    // the message the user sees says the proof
    let message = antiderivative(&p("e^(x^2)"), "x").unwrap_err().message;
    assert!(message.contains("no elementary antiderivative"), "{message}");
    let found = antiderivative_verdict(&p("x*e^x"), "x").unwrap();
    let Verdict::Found(found) = found else { panic!("x*e^x: {found:?}") };
    assert_eq!((found.exactness, found.coverage), (Exactness::Exact, Coverage::All));
}

#[test]
fn a_definite_integral_is_never_none() {
    // no elementary F: can't tell (a numeric value is another question), never "none"
    let answer = definite(&p("e^(x^2)"), "x", &p("0"), &p("1"));
    let Verdict::CantTell(why) = &answer else { panic!("{answer:?}") };
    assert!(why.to_string().contains("no elementary antiderivative"), "{why}");
    assert!(definite(&p("x^2"), "x", &p("0"), &p("3")).into_found().is_some());
}

#[test]
fn a_contradiction_is_none() {
    let answer = solve_system(&[side("x + y = 1"), side("x + y = 2")], &["x".into(), "y".into()]).unwrap();
    assert!(matches!(answer, Verdict::None(Proof::Contradiction)), "{answer:?}");
    assert_eq!(answer.to_string(), "no solutions");
}

#[test]
fn a_system_outside_the_method_is_cant_tell_and_answers_with_why() {
    let answer = solve_system(&[side("x*y = 1"), side("x + y = 3")], &["x".into(), "y".into()]).unwrap();
    let Verdict::CantTell(why) = &answer else { panic!("{answer:?}") };
    assert_eq!(why.reason(), Reason::OutsideScope);
    // the solve row answers with the reason, not an error (stage 4)
    let said = solve_with("solve(x*y = 1, x + y = 3, x, y)", &Definitions::default()).unwrap();
    let Verdict::CantTell(said) = &said else { panic!("{said:?}") };
    assert!(said.to_string().contains("can't") && said.to_string().ends_with(&why.to_string()), "{said}");
}

#[test]
fn an_equation_with_no_real_roots_is_none_only_when_proven() {
    let complex = solve_equation(&p("x^2"), &p("-1 - x^2"), "x").unwrap();
    // x² = −1 − x² has its roots in ℂ, listed: found
    assert!(complex.found().is_some(), "{complex:?}");
    let contradiction = solve_equation(&p("x + 1"), &p("x"), "x").unwrap();
    assert!(matches!(contradiction, Verdict::None(_)), "{contradiction:?}");
    assert_eq!(contradiction.to_string(), "no solutions");
}

#[test]
fn numeric_roots_are_enclosed_and_all_when_every_box_is_decided() {
    let answer = solve_with("solve(cos(x) = x, x, -5, 5)", &Definitions::default()).unwrap();
    let Verdict::Found(found) = &answer else { panic!("{answer:?}") };
    assert_eq!(found.exactness, Exactness::Approximate(Rigour::Enclosed));
    assert_eq!(found.coverage, Coverage::All);
    assert!(matches!(found.value, Solved::Numeric(_)));
}

#[test]
fn numeric_roots_not_proven_are_estimated_and_only_some() {
    // e^x = 1 + x touches at 0: no box round a double root is ever decided
    let answer = solve_with("solve(e^x = 1 + x, x, -2, 2)", &Definitions::default()).unwrap();
    let Verdict::Found(found) = &answer else { panic!("{answer:?}") };
    assert_eq!(found.exactness, Exactness::Approximate(Rigour::Estimated));
    let Coverage::Some(why) = &found.coverage else { panic!("not proven: {answer:?}") };
    assert!(why.to_string().starts_with("not proven to be all the roots"), "{why}");
    assert!(matches!(found.value, Solved::Numeric(_)));
}

#[test]
fn a_range_proven_empty_is_none() {
    let answer = solve_with("solve(x^5 - x - 1 = 0, x, 2, 3)", &Definitions::default()).unwrap();
    assert!(matches!(&answer, Verdict::None(Proof::NoneInRange(_))), "{answer:?}");
    assert_eq!(answer.to_string(), "no roots in 2 ≤ x ≤ 3");
}

#[test]
fn a_search_that_found_nothing_is_not_none() {
    // a number with no interval: nothing can be proven of this one
    let answer = solve_with("solve(e^x = approx(0.5)*x - 3, x, -5, 5)", &Definitions::default()).unwrap();
    let Verdict::CantTell(why) = &answer else { panic!("none found is can't tell: {answer:?}") };
    assert_eq!(why.reason(), Reason::OutsideScope);
    assert!(answer.to_string().starts_with("no roots found in -5 ≤ x ≤ 5, approximate"), "{answer}");
}

#[test]
fn the_pieces_are_the_printed_answer() {
    for text in [
        "solve(x^2 = 2, x)",
        "solve(sin(x) = 1/2, x)",
        "solve(x^2 = -1, x)",
        "solve(x^5 - x - 1 = 0, x)",
        "solve(a*x = 1, x)",
        "solve(x + y = 3, x - y = 1, x, y)",
        "solve(x + y = a, 2x + 2y = 3, x, y)",
        "solve(x + y = 1, x)",
        "solve(x + 1 = x, x)",
        "solve(cos(x) = x, x, -5, 5)",
    ] {
        let answer = solve_with(text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"));
        let joined: String = solved_pieces(&answer).iter().map(ToString::to_string).collect();
        assert_eq!(joined, answer.to_string(), "{text}");
    }
}

#[test]
fn methods_name_what_was_used() {
    assert_eq!(Methods { isolation: true, resultants: true }.words(), "isolation and resultants");
    assert_eq!(Methods { isolation: false, resultants: true }.after_exact(), " (resultants)");
    assert_eq!(Methods::default().after_exact(), "");
    assert_eq!(Proof::Exhausted(Methods::default()).to_string(), "no solutions");
    assert_eq!(Proof::NotReal.to_string(), "no real solutions");
}

// --- Why a zero test can't be decided (verdict-structure.md §4.4) -------------------
//
// `CantTell::cannot_decide_zero` picks the reason from what the constant is built from.
// Before it, every one of these said `OutsideScope`, documented as "decidable, but not
// built here (yet)" — false for the first two groups, which no implementation can decide.

/// The reason `cannot_decide_zero` gives for the constant written in `text`.
fn why(text: &str) -> Reason {
    mathcore::CantTell::cannot_decide_zero(&p(text)).reason()
}

#[test]
fn trig_and_abs_zero_tests_are_undecidable_by_richardson() {
    for text in ["sin(1) - 1/2", "cos(pi/7) + 1", "|ln(2) - 1| - 1", "sin(e) + tan(pi/5)"] {
        assert_eq!(why(text), Reason::Undecidable(Theorem::Richardson), "{text}");
    }
}

#[test]
fn exp_and_log_zero_tests_wait_on_schanuel() {
    // exp or ln of anything, or π and e in the same expression: decidable only if
    // Schanuel's conjecture holds (Macintyre and Wilkie).
    for text in ["e^e - 15", "ln(2) + ln(3) - ln(6)", "pi - e", "sinh(1) - 1", "2^pi - 8"] {
        assert_eq!(why(text), Reason::Unknown(OpenProblem::Schanuel), "{text}");
    }
}

#[test]
fn algebraic_zero_tests_are_only_unbuilt() {
    // Real algebraic numbers are decidable (Sturm, and `cas/real_roots.rs` is already
    // here); π alone and e alone are too, since both are known transcendental. So
    // "not built here (yet)" is the true reason for these, and stays.
    // e^2 is in Q(e) and e is transcendental (Hermite); 2^sqrt(2) is transcendental by
    // Gelfond and Schneider. Both are decided, just not here.
    for text in ["2^(1/2) - 1", "pi^2 - 9", "e^2 - 7", "2^(2^(1/2)) - 3", "1/3 - 2/7"] {
        assert_eq!(why(text), Reason::OutsideScope, "{text}");
    }
}

#[test]
fn richardson_wins_over_the_weaker_reasons() {
    // A superset of an undecidable class is undecidable, so one sin settles it however
    // much else the expression holds.
    let mixed = why("sin(1) + gamma(1/3) + e^2 + 2^(1/2)");
    assert_eq!(mixed, Reason::Undecidable(Theorem::Richardson), "{mixed:?}");
}

#[test]
fn every_zero_test_reason_says_what_it_is_about() {
    // The words name the test, so a row never shows a bare reason.
    for text in ["sin(1) - 1/2", "pi - e", "2^(1/2) - 1"] {
        let detail = mathcore::CantTell::cannot_decide_zero(&p(text)).to_string();
        assert!(detail.contains("zero"), "{text}: {detail}");
    }
}

#[test]
fn exactness_and_takes_the_less_exact_then_the_less_rigorous() {
    // docs/design/verdict-structure.md §4.1: `Exactness::and` already took the less exact
    // of two; `Rigour` adds a second rank inside `Approximate`, and `and` takes the less
    // rigorous there too (an estimate anywhere taints an enclosure elsewhere). Exhaustive
    // over every combination: `Rigour` has exactly two variants, so this is the whole truth
    // table, not a sample of it.
    use Exactness::{Approximate, Exact};
    use Rigour::{Enclosed, Estimated};

    assert_eq!(Exact.and(Exact), Exact);
    assert_eq!(Exact.and(Approximate(Enclosed)), Approximate(Enclosed));
    assert_eq!(Approximate(Enclosed).and(Exact), Approximate(Enclosed));
    assert_eq!(Exact.and(Approximate(Estimated)), Approximate(Estimated));
    assert_eq!(Approximate(Estimated).and(Exact), Approximate(Estimated));
    assert_eq!(Approximate(Enclosed).and(Approximate(Enclosed)), Approximate(Enclosed));
    assert_eq!(Approximate(Enclosed).and(Approximate(Estimated)), Approximate(Estimated));
    assert_eq!(Approximate(Estimated).and(Approximate(Enclosed)), Approximate(Estimated));
    assert_eq!(Approximate(Estimated).and(Approximate(Estimated)), Approximate(Estimated));
}

#[test]
fn every_approximate_answer_today_is_estimated_not_enclosed() {
    // §4.1: claiming `Enclosed` where no bound is proven is the dishonesty this front
    // exists to remove. `Verdict::approximate` is the program's one shared constructor for
    // "found, in floating point", so pinning its `Rigour` pins every caller that uses it.
    let Verdict::Found(found) = Verdict::approximate(1) else { unreachable!() };
    assert_eq!(found.exactness, Exactness::Approximate(Rigour::Estimated));
}
