//! The exact linear solver (Track C, C2e): examples. Random systems with a planted
//! solution are in properties.rs.

use mathcore::{MAX_UNKNOWNS, Rational, solve_linear};

fn q(n: i128, d: i128) -> Rational {
    Rational::new(n, d).unwrap()
}

fn ints(rows: &[&[i128]]) -> Vec<Vec<Rational>> {
    rows.iter().map(|row| row.iter().map(|&n| q(n, 1)).collect()).collect()
}

#[test]
fn small_systems() {
    // 2u + v = 5, u − v = 1
    assert_eq!(solve_linear(&ints(&[&[2, 1], &[1, -1]]), &[q(5, 1), q(1, 1)]), Some(vec![q(2, 1), q(1, 1)]));
    // a zero on the diagonal needs a row swap
    assert_eq!(solve_linear(&ints(&[&[0, 1], &[1, 0]]), &[q(3, 1), q(4, 1)]), Some(vec![q(4, 1), q(3, 1)]));
    // fractions come out exact
    assert_eq!(solve_linear(&ints(&[&[3]]), &[q(1, 1)]), Some(vec![q(1, 3)]));
    // no unknowns: the empty solution
    assert_eq!(solve_linear(&[], &[]), Some(vec![]));
}

#[test]
fn no_single_solution_is_none() {
    assert_eq!(solve_linear(&ints(&[&[1, 2], &[2, 4]]), &[q(1, 1), q(2, 1)]), None);
    assert_eq!(solve_linear(&ints(&[&[0]]), &[q(1, 1)]), None);
    // not square, or the right-hand side the wrong length
    assert_eq!(solve_linear(&ints(&[&[1, 2]]), &[q(1, 1)]), None);
    assert_eq!(solve_linear(&ints(&[&[1]]), &[q(1, 1), q(2, 1)]), None);
}

#[test]
fn too_many_unknowns_or_too_big_is_none() {
    let n = MAX_UNKNOWNS + 1;
    let identity: Vec<Vec<Rational>> =
        (0..n).map(|i| (0..n).map(|j| q(i128::from(i == j), 1)).collect()).collect();
    assert_eq!(solve_linear(&identity, &vec![q(1, 1); n]), None);
    let big = i128::MAX / 2;
    assert_eq!(solve_linear(&ints(&[&[1, big], &[big, 1]]), &[q(big, 1), q(1, 1)]), None);
}
