//! Linear systems (C4e, docs/design/cas/c4-solving.md): `solve(x + y = 3, x - y = 1, x, y)`,
//! exact, with "no solutions" and free unknowns. Random systems with a planted solution
//! are in properties.rs.

mod common;

use common::p;
use mathcore::{
    Definitions, Expr, Solved, SystemSolutions, Verdict, expand, simplify, solve_with, substitute,
};

fn solve(args: &str) -> mathcore::Result<Verdict<Solved>> {
    common::refusing(solve_with(&format!("solve({args})"), &Definitions::default()))
}

/// `solve(args)` for a system, printed. Also checks that the values make every equation
/// hold exactly, whatever the free unknowns are.
fn solved(args: &str) -> String {
    let answer = solve(args);
    if let Err(e) = &answer {
        panic!("solve({args}): {e}");
    }
    let Some(found) = common::system_of(&answer) else { panic!("solve({args}) isn't a system") };
    if let Some(SystemSolutions::Solved { values, .. }) = found.found() {
        for equation in args.split(',').filter(|a| a.contains('=')) {
            let (lhs, rhs) = equation.split_once('=').expect("an equation");
            let mut at = p(&format!("({lhs}) - ({rhs})"));
            for (x, value) in values {
                at = substitute(&at, x, value).unwrap();
            }
            assert_eq!(simplify(&expand(&at).unwrap()).expr, Expr::int(0), "solve({args}): {equation} fails");
        }
    }
    found.to_string()
}

/// Like `solved` for a system with parameters: Canon can't prove a/(a + 1) + 1/(a + 1) = 1,
/// so the equations are checked at whole values of the parameters and the free unknowns
/// (`points`), where the guards hold, exactly: then each equation is a number, 0.
fn solved_at(args: &str, points: &[(&str, i64)]) -> String {
    let answer = solve(args);
    if let Err(e) = &answer {
        panic!("solve({args}): {e}");
    }
    let Some(found) = common::system_of(&answer) else { panic!("solve({args}) isn't a system") };
    if let Some(SystemSolutions::Solved { values, conditions, .. }) = found.found() {
        let put = |mut e: Expr| {
            for (v, k) in points {
                e = substitute(&e, v, &Expr::int(*k)).unwrap();
            }
            simplify(&e).expr
        };
        for c in conditions {
            if let mathcore::Condition::NonZero(e) = c {
                assert_ne!(put(e.clone()), Expr::int(0), "solve({args}): the guard {c} fails at {points:?}");
            }
        }
        for equation in args.split(',').filter(|a| a.contains('=')) {
            let (lhs, rhs) = equation.split_once('=').expect("an equation");
            let mut at = p(&format!("({lhs}) - ({rhs})"));
            for (x, value) in values {
                at = substitute(&at, x, value).unwrap();
            }
            assert_eq!(put(at), Expr::int(0), "solve({args}): {equation} fails at {points:?}");
        }
    }
    found.to_string()
}

fn refused(args: &str) -> String {
    solve(args).expect_err(args).to_string()
}

#[test]
fn one_solution() {
    assert_eq!(solved("x + y = 3, x - y = 1, x, y"), "x = 2, y = 1");
    assert_eq!(solved("2x + 3y = 1, x - y = 3, x, y"), "x = 2, y = -1");
    // fractions print as every number does
    assert_eq!(solved("2x = 1, x + y = 1, x, y"), "x = 0.5, y = 0.5");
    assert_eq!(solved("x + y + z = 6, x - y = 0, 2z = 6, x, y, z"), "x = 1.5, y = 1.5, z = 3");
    // the unknowns' order is the answer's order
    assert_eq!(solved("x + y = 3, x - y = 1, y, x"), "y = 1, x = 2");
    // more equations than unknowns, consistent
    assert_eq!(solved("x + y = 3, x - y = 1, 2x = 4, x, y"), "x = 2, y = 1");
    // multiplied out and collected first
    assert_eq!(solved("2*(x + y) - x = 5, (x - y)/2 = 1, x, y"), "x = 3, y = 1");
}

#[test]
fn free_unknowns() {
    assert_eq!(solved("x + y = 1, 2x + 2y = 2, x, y"), "x = 1 - y; y free");
    assert_eq!(solved("x + y = 1, x, y"), "x = 1 - y; y free");
    // the later unknowns, in the order named, go free
    assert_eq!(solved("x + y = 1, y, x"), "y = 1 - x; x free");
    assert_eq!(solved("x + y - z = 0, x, y, z"), "x = -y + z; y, z free");
    assert_eq!(solved("x - 2y = 0, x, y"), "x = 2*y; y free");
    assert_eq!(solved("2x + y = 3, x, y"), "x = 1.5 - 0.5*y; y free");
    // an unknown in no equation is free
    assert_eq!(solved("x = 1, x, y"), "x = 1; y free");
    assert_eq!(solved("x - x = 0, y - y = 0, x, y"), "x, y free");
    assert_eq!(solved("x + z = 1, y + z = 2, x, y, z"), "x = 1 - z, y = 2 - z; z free");
}

#[test]
fn no_solutions() {
    assert_eq!(solved("x + y = 1, x + y = 2, x, y"), "no solutions");
    assert_eq!(solved("x + y = 1, x - y = 1, 2x = 3, x, y"), "no solutions");
    assert_eq!(solved("x - x = 1, x, y"), "no solutions");
}

#[test]
fn the_domain_holds() {
    // x/x needs x ≠ 0: kept where x is free, failing where x = 0
    assert_eq!(solved("x/x + y = 2, x, y"), "y = 1; x free {x ≠ 0}");
    assert_eq!(solved("x/x + y = 2, x = 0, x, y"), "no solutions");
    assert_eq!(solved("x/x + y = 2, x = 3, x, y"), "x = 3, y = 1");
}

#[test]
fn what_it_refuses() {
    for args in [
        "x*y = 1, x + y = 2, x, y",
        "1/x + y = 1, x = y, x, y",
        "x^2 + y = 1, y = 1, x, y",
        "pi*x + y = 1, x = y, x, y",
        "i*x = 1, y = 0, x, y",
    ] {
        assert!(refused(args).contains("isn't linear"), "{args}: {}", refused(args));
    }
    assert!(refused("x + y = approx(1), x - y = 0, x, y").contains("exact"));
    assert!(refused("x + y = 3, x, x").contains("twice"));
    assert!(refused("x + y = 3, x - y = 1, x, 2").contains("variable name"));
    // each equation needs its `=`, then the unknowns
    assert!(refused("x + y, x - y = 1, x, y").contains("each with its '='"));
    assert!(refused("x + y = 3, x, y = 1, y").contains("each with its '='"));
    // a single equation keeps its path: another variable is a parameter (C4f)
    let one = solve_with("solve(x + y = 1, x)", &Definitions::default()).unwrap();
    assert_eq!(one.to_string(), "x = 1 - y");
}

/// C4g: parameters in the coefficients. The answer is the generic one; its guards say where
/// it holds (the pivots' determinant, one `≠ 0` for each of its factors). `solved_at` checks
/// that every equation holds exactly at whole values of a, b, c, d, y, z.
#[test]
fn parameters_in_systems() {
    const P: &[(&str, i64)] = &[("a", 2), ("b", 3), ("c", 5), ("d", -7), ("y", 4), ("z", 6)];
    assert_eq!(
        solved_at("a*x + y = 1, x - y = b, x, y", P),
        "x = (b + 1)/(a + 1), y = (-a*b + 1)/(a + 1) {a + 1 ≠ 0}; for a = -1: (no solutions; for b = -1: x = -1 + y; y free)"
    );
    // a number pivot is preferred: no guard when the numbers decide
    assert_eq!(solved_at("x + y = a, x - y = 1, x, y", P), "x = (a + 1)/2, y = (a - 1)/2");
    assert_eq!(solved_at("x + y = a, x - y = b, x, y", P), "x = (a + b)/2, y = (a - b)/2");
    // the determinant guards: Cramer's rule
    assert_eq!(
        solved_at("a*x + b*y = 1, c*x + d*y = 2, x, y", P),
        "x = (-2*b + d)/(a*d - b*c), y = (2*a - c)/(a*d - b*c) {a*d - b*c ≠ 0}"
    );
    // free unknowns carry the parameters too
    assert_eq!(solved_at("x + y = a, 2x + 2y = 2a, x, y", P), "x = a - y; y free");
    assert_eq!(
        solved_at("a*x + y + z = 1, x - y = b, x, y, z", P),
        "x = (b - z + 1)/(a + 1), y = (-a*b - z + 1)/(a + 1); z free {a + 1 ≠ 0}; for a = -1: x = b + y, z = b + 1; y free"
    );
    assert_eq!(solved_at("a*x = 1, x, y", P), "x = 1/a; y free {a ≠ 0}; for a = 0: no solutions");
    // a row 0 = c with c a number is "no solutions", whatever the parameters
    assert_eq!(solved_at("x + a*y = 1, x + a*y = 2, x, y", P), "no solutions");
    // a parameter in a row 0 = c is an equation among the parameters: C4i makes its value a case
    assert_eq!(solved_at("x + y = a, x + y = 1, x, y", P), "no solutions; for a = 1: x = 1 - y; y free");
    // ... and with two parameters it is solved for the first (C4k: `for a = b`)
    assert_eq!(solved("x + y = a, x + y = b, x, y"), "no solutions; for a = b: x = b - y; y free");
    // the leftover has a case at b = 2, the pivot a one at a = 0, and each has its own (C4k)
    assert_eq!(
        solved("a*x + y = 1, 2*a*x + 2*y = b, x, y"),
        "no solutions; for a = 0: (no solutions; for b = 2: y = 1; x free); \
         for b = 2: (x = (-y + 1)/a; y free {a ≠ 0}; for a = 0: y = 1; x free)"
    );
    // the domain of the equations as written still counts
    assert_eq!(solved_at("a*x/x + y = 2, x = 1, x, y", P), "x = 1, y = -a + 2");
    // a parameter in a denominator is cleared (C4k): `{a ≠ 0}` is the domain's, and a = 0 is
    // a case (defined nowhere)
    assert_eq!(
        solved_at("x/a + y = 1, x - y = 2, x, y", P),
        "x = 3*a/(a + 1), y = (a - 2)/(a + 1) {a + 1 ≠ 0}{a ≠ 0}; for a = -1: no solutions; for a = 0: no solutions"
    );
    // a denominator with the unknown in it is still refused
    assert!(refused("x/y + y = 1, x - y = 0, x, y").contains("isn't linear"));
    // refused: i, approximate numbers, other nonlinear terms
    assert!(refused("i*a*x = 1, x + y = 0, x, y").contains("i"));
    assert!(refused("a*x*y = 1, x + y = 0, x, y").contains("isn't linear"));
    assert!(refused("a*x^2 + y = 1, x + y = 0, x, y").contains("isn't linear"));
    assert!(refused("a*x + y = approx(1), x - y = 0, x, y").contains("exact"));
}

#[test]
fn more_equations_than_unknowns_and_fractions() {
    // x = 1, y = 0 from the first two; the third, x + 2y = 5, fails
    assert_eq!(solved("x + y = 1, x - y = 1, x + 2y = 5, x, y"), "no solutions");
    // the third agrees: x + 2y = 1
    assert_eq!(solved("x + y = 1, x - y = 1, x + 2y = 1, x, y"), "x = 1, y = 0");
    // x/2 + y/3 = 1 with x = y: 5x/6 = 1
    assert_eq!(solved("x/2 + y/3 = 1, x - y = 0, x, y"), "x = 1.2, y = 1.2");
    // a parameter's coefficient on a free unknown
    assert_eq!(
        solved_at("a*x + y = 1, 2*a*x + 2*y = 2, x, y", &[("a", 2), ("y", 3)]),
        "x = (-y + 1)/a; y free {a ≠ 0}; for a = 0: y = 1; x free"
    );
    // x + y + z = a, x - y = b: z free
    assert_eq!(
        solved_at("x + y + z = a, x - y = b, x, y, z", &[("a", 5), ("b", 3), ("z", 2)]),
        "x = (a + b - z)/2, y = (a - b - z)/2; z free"
    );
}

#[test]
fn definitions_are_inlined() {
    let defs = Definitions::new(&[mathcore::parse_definition("a = 2").unwrap()]).unwrap();
    let found = solve_with("solve(a*x + y = 5, x - y = 1, x, y)", &defs).unwrap();
    assert_eq!(found.to_string(), "x = 2, y = 1");
    assert!(
        solve_with("solve(a + y = 5, x - y = 1, a, y)", &defs).unwrap_err().to_string().contains("defined")
    );
}

#[test]
fn too_many_is_an_error() {
    // past MAX_SYSTEM unknowns (names a keyboard has no key for, but every one is a name)
    let unknowns: Vec<String> = (0..=mathcore::MAX_SYSTEM)
        .map(|k| char::from_u32(0x4e00 + k as u32).expect("a CJK letter").to_string())
        .collect();
    let equations: Vec<(Expr, Expr)> = unknowns.iter().map(|x| (Expr::var(x), Expr::int(1))).collect();
    let e = mathcore::solve_system(&equations, &unknowns).unwrap_err();
    assert!(e.to_string().contains("at most"), "{e}");
    let found = mathcore::solve_system(&equations[..mathcore::MAX_SYSTEM], &unknowns[..mathcore::MAX_SYSTEM]);
    assert_eq!(found.unwrap().to_string().matches("= 1").count(), mathcore::MAX_SYSTEM);
}
