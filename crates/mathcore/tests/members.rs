//! The members of a family of roots in a range (`members_in`, what `dots` draws).

use std::f64::consts::PI;

use mathcore::{Definitions, MAX_WINDOW_POINTS, Solved, Verdict, members_in, solve_in};
use proptest::prelude::*;

/// The families `solve` gives for `equation`.
fn families(equation: &str) -> Vec<mathcore::Expr> {
    let call = format!("solve({equation}, x)");
    let answer = solve_in(&call, &Definitions::default(), Some((-10.0, 10.0))).unwrap();
    let Verdict::Found(found) = answer else { panic!("{equation}: not found") };
    let Solved::Equation(solutions) = found.value else { panic!("{equation}: not exact") };
    assert!(!solutions.families.is_empty(), "{equation}: no family");
    solutions.families
}

fn close(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len(), "{a:?} {b:?}");
    assert!(a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-9), "{a:?} {b:?}");
}

#[test]
fn a_familys_members_run_from_the_left_with_either_step() {
    let up = families("sin(x) = 0");
    let (found, more) = members_in(&up[0], (-4.0, 7.0)).unwrap();
    close(&found, &[-PI, 0.0, PI, 2.0 * PI]);
    assert!(!more);
    let down = mathcore::parse("pi - 2*pi*n").unwrap();
    let (found, more) = members_in(&down, (-4.0, 10.0)).unwrap();
    close(&found, &[-PI, PI, 3.0 * PI]);
    assert!(!more);
}

#[test]
fn past_the_most_only_the_leftmost_are_given() {
    for text in ["pi*n", "-pi*n"] {
        let family = mathcore::parse(text).unwrap();
        let (found, more) = members_in(&family, (-1000.0, 1e9)).unwrap();
        assert!(more, "{text}");
        assert_eq!(found.len(), MAX_WINDOW_POINTS, "{text}");
        let first = -318.0 * PI;
        assert!(found.iter().enumerate().all(|(i, x)| (x - first - i as f64 * PI).abs() < 1e-6), "{text}");
    }
}

#[test]
fn members_where_the_conditions_fail_are_left_out() {
    // pi*n {pi*n >= 0}: none on the left of 0, however far the range runs that way
    let family = families("sqrt(x)*sin(x) = 0");
    let (found, more) = members_in(&family[0], (-100.0, 7.0)).unwrap();
    close(&found, &[0.0, PI, 2.0 * PI]);
    assert!(!more);
    let family = families("sin(x)/x = 0");
    let (found, _) = members_in(&family[0], (-4.0, 4.0)).unwrap();
    close(&found, &[-PI, PI]);
}

#[test]
fn a_family_that_is_not_linear_is_not_listed() {
    for equation in ["sin(x^2) = 0", "sin(ln(x)) = 0", "sin(1/x) = 0"] {
        for family in families(equation) {
            assert!(members_in(&family, (-10.0, 10.0)).is_err(), "{equation}: {family}");
        }
    }
}

#[test]
fn too_many_indices_to_try_is_not_listed() {
    // every member on the left of 0 is refused, and there are more than can be tried
    let family = families("sqrt(x)*sin(x) = 0");
    assert!(members_in(&family[0], (-1e9, 10.0)).is_err());
}

proptest! {
    #[test]
    fn members_are_the_familys_points_in_the_range(
        a in -20i64..20,
        b in (-9i64..9).prop_filter("a step", |b| *b != 0),
        lo in -100i64..100,
        width in 0i64..2000,
    ) {
        let family = mathcore::parse(&format!("{a}/3 + {b}*n")).unwrap();
        let (lo, hi) = (lo as f64, (lo + width) as f64);
        let (found, more) = members_in(&family, (lo, hi)).unwrap();
        let mut all: Vec<f64> = (-3000..3000i64)
            .map(|n| a as f64 / 3.0 + (b * n) as f64)
            .filter(|x| lo <= *x && *x <= hi)
            .collect();
        all.sort_by(f64::total_cmp);
        prop_assert_eq!(more, all.len() > MAX_WINDOW_POINTS);
        all.truncate(MAX_WINDOW_POINTS);
        prop_assert_eq!(found.len(), all.len());
        prop_assert!(found.iter().zip(&all).all(|(p, q)| (p - q).abs() < 1e-9));
    }
}
