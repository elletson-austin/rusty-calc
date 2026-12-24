//! C4l's factors of degree 3 and up (round 27, docs/design/cas/c4-solving.md): `mfactor`
//! itself is `pub(crate)` (its unit tests are in `src/cas/mfactor.rs`), so this file checks
//! it the only way anything outside mathcore can, through `solve`.

use mathcore::{Definitions, expand, parse, solve_with};

fn solved(raw: &str) -> String {
    let expanded = expand(&parse(raw).unwrap()).unwrap();
    let text = format!("solve({expanded} = 0, x)");
    solve_with(&text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}")).to_string()
}

#[test]
fn a_rational_root_and_two_cubic_roots_are_all_found() {
    // (x - b)*(x - (a^3 - 2))*(x - (2*a^3 - 7)), a cubic in x (a plain quadratic in x goes
    // through C4f's formula directly, never mfactor, so the cubic cofactor x - b is what
    // forces this through C4l): x - b alone was already found by Kronecker's method before
    // this round, but the quadratic cofactor left over, whose two roots are irreducible
    // cubics in the same parameter a with a difference (1 - a³) that isn't a perfect
    // square, needed its value at x = 0, (a³ - 2)(2a³ - 7), split into its two cubic
    // factors (`partial_factors`'s own use of degree 3 and up, not only Kronecker's search
    // over x) to give these two roots cleanly, rather than the discriminant formula with a
    // sqrt Canon can't tell is a perfect square.
    assert_eq!(solved("(x - b)*(x - (a^3 - 2))*(x - (2*a^3 - 7))"), "x = b or x = a^3 - 2 or x = 2*a^3 - 7");
}

#[test]
fn a_cubic_factor_in_x_divides_out_leaving_a_linear_cofactor() {
    // (x^3 - a)*(x - b): the cubic x³ − a has no root and no quadratic factor of its own
    // (C4l before this round left the whole quartic unsolved for want of a way to find a
    // degree-3 factor), so x − b is what Kronecker's search already found either way; the
    // point here is that degree 3 is now tried too (`MAX_FACTOR_DEGREE`), and finds nothing
    // false: x³ − a is correctly still "not solved exactly" (no formula past degree 2).
    assert_eq!(
        solved("(x^3 - a)*(x - b)"),
        "x = b; not solved exactly: a + -1*x^3 = 0 (numeric roots need values for the parameters)"
    );
}

#[test]
fn two_irreducible_cubics_in_different_parameters_leave_one_unsolved() {
    // (x^3 - a)*(x^3 - b): both cubics are found and divided apart internally (the unit
    // test `two_cubic_factors_in_x_leave_one_of_them_as_rest` in mfactor.rs checks this
    // directly), but since neither alone has a formula, the answer is the same honest
    // "not solved exactly" as if nothing had split — only found, not invented.
    assert_eq!(
        solved("(x^3 - a)*(x^3 - b)"),
        "not solved exactly: a*b + (-a - b)*x^3 + x^6 = 0 (numeric roots need values for the parameters)"
    );
}
