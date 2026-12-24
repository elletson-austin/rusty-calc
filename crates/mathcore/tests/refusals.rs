//! Front V, step 1 (docs/design/verdict-structure.md, §7): refusals as specified test data,
//! the net before §4's audit touches 79 `detail` sites. `refusals/cases.txt` lists an input
//! that reaches each reachable `CantTell` (or, where noted, a `Verdict::None` or a
//! `MathError` a `CantTell` was converted into); `refusals/expected.txt` holds one answer per
//! case, in the regression files' style (`tests/regression.rs`): a refactor that silently
//! changes a reason or a detail string is a diff here, and a line moving to `regression/`
//! because the case is now solved is itself the metric §7 describes ("more solved" is a
//! diff; "a sharper reason" is too).
//!
//! Text must match exactly: this file checks *wording*, not approximate agreement (unlike
//! `regression.rs`'s numeric cases), since a reason's words are the thing being held.

use mathcore::{
    CriticalSurface, Definitions, Equilibria, antiderivative_verdict, definite, eigen, parse, parse_equation,
    parse_matrix, parse_ode_with, solve_equation, solve_stationary3, solve_system, solve_with,
};

/// "found, all"; "found, some: {reason:?}: {detail}" (a partial answer carries its own
/// reason the rest isn't known, O9a's `Coverage::Some`); "none: {proof}"; or
/// "{reason:?}: {detail}" for a `CantTell` with nothing found at all. Every `Verdict`
/// collapsed to one line, the same way regardless of the value found (it never matters to
/// this file, only whether, and why the rest isn't known).
fn verdict_line<T>(v: &mathcore::Verdict<T>) -> String {
    match v {
        mathcore::Verdict::Found(found) => match &found.coverage {
            mathcore::Coverage::All => "found, all".to_string(),
            mathcore::Coverage::Some(why) => format!("found, some: {:?}: {}", why.reason, why.detail),
        },
        mathcore::Verdict::None(proof) => format!("none: {proof}"),
        mathcore::Verdict::CantTell(why) => format!("{:?}: {}", why.reason, why.detail),
    }
}

/// `verdict_line`, or "error: {message}" when the method refused before it had a verdict.
fn result_line<T>(r: mathcore::Result<mathcore::Verdict<T>>) -> String {
    match r {
        Ok(v) => verdict_line(&v),
        Err(e) => format!("error: {}", e.message),
    }
}

fn p(text: &str) -> mathcore::Expr {
    parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// A system's two equations, the way `tests/verdict.rs` writes them: "lhs = rhs".
fn side(eq: &str) -> (mathcore::Expr, mathcore::Expr) {
    let (l, r) = eq.split_once('=').expect("an equation");
    (p(l.trim()), p(r.trim()))
}

/// A 32-unknown linear system with every coefficient `1e300`: past `MAX_SYSTEM_WORK`
/// (`cas/system.rs`), the only way `solve_system` reaches `TooCostly` rather than a scope
/// gap. Unknowns are single letters, skipping `e` and `i` (reserved constants).
fn system_big_answer() -> String {
    let letters: Vec<String> =
        ('a'..='z').chain('A'..='Z').filter(|c| *c != 'e' && *c != 'i').take(32).map(String::from).collect();
    let big = "1000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";
    let mut equations = Vec::with_capacity(32);
    for i in 0..32 {
        let lhs: Vec<String> = letters.iter().map(|v| format!("{big}*{v}")).collect();
        let rhs = format!("{}", i + 1);
        equations.push((p(&lhs.join(" + ")), p(&rhs)));
    }
    result_line(solve_system(&equations, &letters))
}

/// `refusals/cases.txt`'s answer for one case, collapsed to one line (`verdict_line`'s
/// shape, or "error: …" for a method with no `Verdict` to give).
fn refusal_answer(fields: &[&str]) -> String {
    match fields {
        ["solve_with", command] => result_line(solve_with(command, &Definitions::default())),
        ["solve_eq", lhs, rhs, var] => result_line(solve_equation(&p(lhs), &p(rhs), var)),
        ["system", eq1, eq2, unknowns] => {
            let names: Vec<String> = unknowns.split(',').map(str::trim).map(String::from).collect();
            result_line(solve_system(&[side(eq1), side(eq2)], &names))
        }
        ["system_big"] => system_big_answer(),
        ["definite", expr, var, lo, hi] => verdict_line(&definite(&p(expr), var, &p(lo), &p(hi))),
        ["integrate", expr] => result_line(antiderivative_verdict(&p(expr), "x")),
        ["equilibria", ode] => {
            let system =
                parse_ode_with(ode, &Definitions::default()).unwrap_or_else(|e| panic!("{ode}: {e}"));
            let equilibria = Equilibria::new(&system).unwrap_or_else(|e| panic!("{ode}: {e}"));
            result_line(equilibria.exact())
        }
        ["stationary3", equations, names] => {
            let eqs: Vec<mathcore::Expr> = equations.split(',').map(p).collect();
            let names: Vec<&str> = names.split(',').collect();
            let names: [&str; 3] = names.try_into().expect("three names");
            // `Stop` isn't exported from the crate root (verdict-structure.md's fence: a
            // `pub use` just to tidy this file isn't worth widening the API), so this is
            // matched by its Debug text, not `verdict_line`'s reason/detail shape.
            format!("{:?}", solve_stationary3(&eqs, names))
        }
        ["hessdet", surface, x_range, y_range] => {
            let eq = parse_equation(surface).unwrap_or_else(|e| panic!("{surface}: {e}"));
            let (xlo, xhi) = x_range.split_once(',').expect("a range");
            let (ylo, yhi) = y_range.split_once(',').expect("a range");
            let range = |lo: &str, hi: &str| (lo.trim().parse().unwrap(), hi.trim().parse().unwrap());
            let found = CriticalSurface::new(&eq)
                .unwrap_or_else(|e| panic!("{surface}: {e}"))
                .find(range(xlo, xhi), range(ylo, yhi))
                .unwrap_or_else(|e| panic!("{surface}: {e}"));
            let stuck = found
                .points
                .iter()
                .find(|pt| pt.verdict.found().is_none())
                .expect("a point the test fails at");
            verdict_line(&stuck.verdict)
        }
        ["eigen", matrix] => {
            let m = parse_matrix(matrix, &Definitions::default())
                .unwrap_or_else(|e| panic!("{matrix}: {e}"))
                .unwrap_or_else(|| panic!("{matrix} isn't a matrix"));
            match eigen(&m, "A") {
                Ok(_) => "found".to_string(),
                Err(e) => format!("error: {}", e.message),
            }
        }
        other => panic!("unknown case: {other:?}"),
    }
}

#[test]
fn refusals_stay_worded_the_same() {
    let cases: Vec<&str> = include_str!("refusals/cases.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    let expected_all: Vec<&str> = include_str!("refusals/expected.txt").lines().collect();
    assert_eq!(cases.len(), expected_all.len(), "one line of expected.txt per case");

    let mut mismatches = Vec::new();
    for (case, expected) in cases.iter().zip(&expected_all) {
        let fields: Vec<&str> = case.split(';').map(str::trim).collect();
        let actual = refusal_answer(&fields);
        if actual != *expected {
            mismatches.push(format!("{case}\n    now:      {actual}\n    expected: {expected}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} of {} cases differ:\n{}",
        mismatches.len(),
        cases.len(),
        mismatches.join("\n")
    );
}
