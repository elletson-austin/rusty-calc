//! 7c: `solve` falls back on numeric roots in a range when its exact methods give up
//! (docs/design/analysis.md, decision 4).

use mathcore::{Definitions, Solved, parse_definition, solve_in, solve_with};

fn shown(text: &str, view: Option<(f64, f64)>) -> Result<String, String> {
    solve_in(text, &Definitions::default(), view).map(|a| a.to_string()).map_err(|e| e.message)
}

#[test]
fn a_range_in_the_call() {
    assert_eq!(
        shown("solve(cos(x) = x, x, -5, 5)", None).unwrap(),
        "roots found in -5 ≤ x ≤ 5, approximate: x ≈ 0.7390851332"
    );
    assert_eq!(
        shown("solve(sin(x) = x/3, x, -10, 10)", None).unwrap(),
        "roots found in -10 ≤ x ≤ 10, approximate: x ≈ -2.27886266 or x ≈ 0 or x ≈ 2.27886266"
    );
}

#[test]
fn the_view_is_the_default_range() {
    assert_eq!(
        shown("solve(cos(x) = x, x)", Some((-10.0, 10.0))).unwrap(),
        "roots found in -10 ≤ x ≤ 10, approximate: x ≈ 0.7390851332"
    );
    // a range in the call wins
    assert!(
        shown("solve(cos(x) = x, x, 1, 2)", Some((-10.0, 10.0)))
            .unwrap()
            .starts_with("no roots found in 1 ≤ x ≤ 2")
    );
}

#[test]
fn without_any_range_the_exact_refusal_stands() {
    let said = shown("solve(cos(x) = x, x)", None).unwrap();
    assert!(said.contains("can't") && said.contains("exactly yet"), "{said}");
}

#[test]
fn exact_answers_come_first() {
    assert_eq!(shown("solve(x^2 = 2, x, -5, 5)", None).unwrap(), "x = -sqrt(2) or x = sqrt(2)");
    assert_eq!(shown("solve(x^2 = 2, x)", Some((-1.0, 1.0))).unwrap(), "x = -sqrt(2) or x = sqrt(2)");
}

#[test]
fn a_polynomial_with_no_exact_factor_is_searched() {
    // x^5 - x - 1: its factor of degree 5 has no formula; the one real root
    let text = shown("solve(x^5 - x - 1 = 0, x, -5, 5)", None).unwrap();
    assert_eq!(text, "roots found in -5 ≤ x ≤ 5, approximate: x ≈ 1.167303978");
    // with no range, the exact answer says what it couldn't do
    assert!(shown("solve(x^5 - x - 1 = 0, x)", None).unwrap().contains("not solved exactly"));
}

#[test]
fn approximate_numbers_are_searched_too() {
    assert_eq!(
        shown("solve(x^2 = approx(2), x, 0, 5)", None).unwrap(),
        "roots found in 0 ≤ x ≤ 5, approximate: x ≈ 1.414213562"
    );
}

#[test]
fn touching_roots_and_none() {
    assert_eq!(
        shown("solve(e^x = x, x, -10, 10)", None).unwrap(),
        "no roots found in -10 ≤ x ≤ 10, approximate"
    );
    // e^x = 1 + x touches at 0 (a double root): the search finds it
    let text = shown("solve(e^x = 1 + x, x, -2, 2)", None).unwrap();
    assert!(
        text.starts_with("roots found in -2 ≤ x ≤ 2, approximate: x ≈ ") && !text.contains(" or "),
        "{text}"
    );
    assert_eq!(shown("solve(cos(x) = 1, x, -1, 1)", None).unwrap(), "x = 2*pi*n {n in Z}", "exact first");
}

#[test]
fn the_range_is_checked() {
    assert!(shown("solve(cos(x) = x, x, 5, -5)", None).unwrap_err().contains("run up"));
    assert!(shown("solve(cos(x) = x, x, 1, 1)", None).unwrap_err().contains("run up"));
    // names are not numbers: three unknowns are still a system
    let system = shown("solve(cos(x) = x, x, y, z)", None).unwrap();
    assert!(system.contains("can't"), "{system}");
}

#[test]
fn bounds_may_be_constants() {
    let defs = Definitions::new(&[parse_definition("a = 2").unwrap()]).unwrap();
    let answer = solve_with("solve(cos(x) = x, x, -a*pi, a*pi)", &defs).unwrap();
    let Some(Solved::Numeric(found)) = answer.into_found() else { panic!("numeric roots") };
    assert_eq!(found.roots.len(), 1);
    assert!((found.roots[0] - 0.739_085_133_215_160_6).abs() < 1e-13);
}

#[test]
fn every_root_found_is_a_root_in_range() {
    for (equation, lo, hi) in [
        ("sin(x) = x/4", -20.0, 20.0),
        ("x*sin(x) = 1", -15.0, 15.0),
        ("tan(x) = x", -6.0, 6.0),
        ("e^x = 5*x", -2.0, 5.0),
    ] {
        let text = format!("solve({equation}, x, {lo}, {hi})");
        let Some(Solved::Numeric(found)) = solve_with(&text, &Definitions::default()).unwrap().into_found()
        else {
            panic!("{text}: not numeric");
        };
        let (l, r) = equation.split_once('=').unwrap();
        let f = mathcore::compile(&mathcore::parse(&format!("({l}) - ({r})")).unwrap(), &["x"]).unwrap();
        assert!(!found.roots.is_empty(), "{text}");
        for root in &found.roots {
            assert!((lo..=hi).contains(root), "{text}: {root}");
            assert!(f.eval(&[*root]).abs() < 1e-6, "{text}: f({root}) = {}", f.eval(&[*root]));
        }
    }
}
