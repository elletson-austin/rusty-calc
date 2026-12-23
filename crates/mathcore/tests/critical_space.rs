//! Critical points of functions of three variables (docs/design/critical-points.md, "Three
//! variables"): exact where `solve_stationary3` can, else the numeric search; classified by
//! the signs of the Hessian's eigenvalues.

use mathcore::{CriticalVolume, Definitions, ExactCriticalSpace, Extremum, Verdict, parse};

fn volume(f: &str) -> CriticalVolume {
    CriticalVolume::new(&parse(f).unwrap(), ["x", "y", "z"]).unwrap()
}

fn found(f: &str) -> ExactCriticalSpace {
    match volume(f).exact().unwrap() {
        Verdict::Found(found) => found.value,
        other => panic!("{f}: {other:?}"),
    }
}

fn word(verdict: &Verdict<Extremum>) -> String {
    verdict.found().map_or("Fails".to_string(), |v| format!("{v:?}"))
}

/// Each point as `(x, y, z) value verdict`.
fn points(f: &str) -> Vec<String> {
    found(f)
        .points
        .iter()
        .map(|p| {
            let words: Vec<String> =
                p.outcomes.iter().map(|o| format!("{} {}", o.value, word(&o.verdict))).collect();
            format!("({}, {}, {}) {}", p.at[0], p.at[1], p.at[2], words.join("/"))
        })
        .collect()
}

#[test]
fn the_textbook_surfaces_are_classified() {
    assert_eq!(points("x^2 + y^2 + z^2"), ["(0, 0, 0) 0 Min"]);
    assert_eq!(points("-x^2 - 2y^2 - 3z^2 + 2x"), ["(1, 0, 0) 1 Max"]);
    assert_eq!(points("x^2 + y^2 - z^2"), ["(0, 0, 0) 0 Saddle"]);
    // the origin a minimum, the four others saddles
    assert_eq!(
        points("x^2 + y^2 + z^2 - 2x*y*z"),
        [
            "(-1, -1, 1) 1 Saddle",
            "(-1, 1, -1) 1 Saddle",
            "(0, 0, 0) 0 Min",
            "(1, -1, -1) 1 Saddle",
            "(1, 1, 1) 1 Saddle",
        ]
    );
}

#[test]
fn a_zero_eigenvalue_is_a_saddle_only_with_both_signs() {
    // Hessian diag(2, -2, 0) at the origin: f goes up one way and down another
    assert_eq!(points("x^2 - y^2 + z^4"), ["(0, 0, 0) 0 Saddle"]);
    // semidefinite: the test says nothing
    assert_eq!(points("x^2 + y^2 + z^4"), ["(0, 0, 0) 0 Fails"]);
    assert_eq!(points("x^4 + y^4 + z^4"), ["(0, 0, 0) 0 Fails"]);
    // no diagonal entries, eigenvalues 2, -1, -1
    assert_eq!(points("x*y + x*z + y*z"), ["(0, 0, 0) 0 Saddle"]);
}

#[test]
fn none_is_proven_and_a_surface_of_points_cannot_be_told() {
    assert!(matches!(volume("x + y^2 + z^2").exact().unwrap(), Verdict::None(_)));
    assert!(matches!(volume("(x + y + z)^2").exact().unwrap(), Verdict::CantTell(_)));
}

#[test]
fn the_numeric_search_finds_and_classifies() {
    // no exact method: z is both inside and outside a sine
    let search = volume("x^2 + y^2 + z^2 - 2z + sin(x*z)/10");
    assert!(matches!(search.exact().unwrap(), Verdict::CantTell(_)));
    let found = search.find([(-5.0, 5.0); 3]).unwrap();
    assert_eq!(found.points.len(), 1, "{found:?}");
    assert_eq!(found.points[0].verdict.found(), Some(&Extremum::Min));
    // the same five points as the exact answer
    let found = volume("x^2 + y^2 + z^2 - 2x*y*z").find([(-3.0, 3.0); 3]).unwrap();
    let words: Vec<String> = found.points.iter().map(|p| word(&p.verdict)).collect();
    assert_eq!(words, ["Saddle", "Saddle", "Min", "Saddle", "Saddle"]);
    assert_eq!(volume("x^4 + y^4 + z^4").find([(-3.0, 3.0); 3]).unwrap().points[0].verdict.found(), None);
}

#[test]
fn a_function_or_an_expression_in_three_variables_is_read() {
    let defs = Definitions::default();
    assert!(CriticalVolume::read("x*y*z", &defs).unwrap().is_some());
    for other in ["x*y", "x^2 + y^2", "z = x*y", "a*x*y*z", "f"] {
        assert!(CriticalVolume::read(other, &defs).unwrap().is_none(), "{other}");
    }
}
