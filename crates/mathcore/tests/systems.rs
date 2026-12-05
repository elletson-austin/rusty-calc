//! Linear systems (C4e, docs/design/cas/c4-solving.md): `solve(x + y = 3, x - y = 1, x, y)`,
//! exact, with "no solutions" and free unknowns. Random systems with a planted solution
//! are in properties.rs.

mod common;

use common::p;
use mathcore::{Answer, Definitions, Expr, SystemSolutions, expand, simplify, solve_with, substitute};

fn solve(args: &str) -> mathcore::Result<Answer> {
    solve_with(&format!("solve({args})"), &Definitions::default())
}

/// `solve(args)` for a system, printed. Also checks that the values make every equation
/// hold exactly, whatever the free unknowns are.
fn solved(args: &str) -> String {
    let Answer::System(found) = solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}")) else {
        panic!("solve({args}) isn't a system")
    };
    if let SystemSolutions::Solved { values, .. } = &found {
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
    assert!(refused("x + a = 1, x - y = 0, x, y").contains("a would be a parameter"));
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
    // past MAX_SYSTEM unknowns (names that can't be typed: the solver takes any)
    let unknowns: Vec<String> = (0..=mathcore::MAX_SYSTEM).map(|k| format!("x{k}")).collect();
    let equations: Vec<(Expr, Expr)> = unknowns.iter().map(|x| (Expr::var(x), Expr::int(1))).collect();
    let e = mathcore::solve_system(&equations, &unknowns).unwrap_err();
    assert!(e.to_string().contains("at most"), "{e}");
    let found = mathcore::solve_system(&equations[..mathcore::MAX_SYSTEM], &unknowns[..mathcore::MAX_SYSTEM]);
    assert_eq!(found.unwrap().to_string().matches("= 1").count(), mathcore::MAX_SYSTEM);
}
