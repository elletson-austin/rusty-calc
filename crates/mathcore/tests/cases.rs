//! The special cases of a solve with parameters (C4i, docs/design/cas/c4-solving.md): the
//! main answer, then each special value of the parameters on the same answer:
//! `x = 1/a {a ≠ 0}; for a = 0: no solutions`. Random systems are in properties.rs.

mod common;

use mathcore::{Answer, Definitions, solve_with};

fn solve(args: &str) -> mathcore::Result<Answer> {
    solve_with(&format!("solve({args})"), &Definitions::default())
}

/// `solve(args)`, printed.
fn solved(args: &str) -> String {
    solve(args).unwrap_or_else(|e| panic!("solve({args}): {e}")).to_string()
}

/// C4i, the bug: `a*x + y = 1, 2*a*x + 2*y = 3` has no solutions for any a (row 2 - 2·row 1
/// is 0 = 1), but eliminating on the pivot a leaves the row `0 = a`, which said "solutions
/// only where a = 0"; at a = 0 the system is y = 1, 2y = 3: none either.
#[test]
fn a_leftover_row_that_is_a_pivot_multiple_means_no_solutions() {
    assert_eq!(solved("a*x + y = 1, 2*a*x + 2*y = 3, x, y"), "no solutions");
}

/// The leftover 3 - 2a isn't the pivot's: solutions exist at a = 3/2 only, an equality the
/// answer states as the case it is.
#[test]
fn a_leftover_row_that_is_a_parameter_equation_gives_its_case() {
    assert_eq!(solved("x + y = a, 2x + 2y = 3, x, y"), "no solutions; for a = 1.5: x = 1.5 - y; y free");
}
