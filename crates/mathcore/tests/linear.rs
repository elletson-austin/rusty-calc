//! The exact linear solver (Track C, C2e): examples. Random systems with a planted
//! solution are in properties.rs.

use mathcore::{MAX_UNKNOWNS, Rational, nullspace, solve_linear};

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
    // an answer past i128, u = big², v = big: exact since I3a
    let big = i128::MAX / 2;
    let square = q(big, 1).checked_mul(&q(big, 1)).unwrap();
    assert_eq!(
        solve_linear(&ints(&[&[1, -big], &[0, 1]]), &[q(0, 1), q(big, 1)]),
        Some(vec![square, q(big, 1)])
    );
    // and one past MAX_BITS is none: u = huge², with huge of 20 000 bits
    let huge = Rational::integer(2).pow(20_000).unwrap();
    let rows = vec![vec![Rational::ONE, -huge.clone()], vec![Rational::ZERO, Rational::ONE]];
    assert_eq!(solve_linear(&rows, &[Rational::ZERO, huge]), None);
}

#[test]
fn huge_entries_with_a_small_answer_are_solved() {
    // O4c: eliminating over fractions overflowed here (1 − big² is past i128), but the
    // answer is small: solving modulo primes only ever holds numbers the answer's size
    let big = i128::MAX / 2;
    assert_eq!(
        solve_linear(&ints(&[&[1, big], &[big, 1]]), &[q(big, 1), q(1, 1)]),
        Some(vec![q(0, 1), q(1, 1)])
    );
}

#[test]
fn an_unlucky_prime_never_makes_a_solution_wrong() {
    // singular modulo the first prime used (2³¹ − 1), not over the rationals
    let first = 2_147_483_647;
    assert_eq!(
        solve_linear(&ints(&[&[first, 0], &[0, 1]]), &[q(1, 1), q(1, 1)]),
        Some(vec![q(1, first), q(1, 1)])
    );
    // equations with fractions in them: each is made whole first
    let rows = vec![vec![q(1, 2), q(1, 3)], vec![q(1, 4), q(-1, 5)]];
    assert_eq!(solve_linear(&rows, &[q(1, 1), q(0, 1)]), Some(vec![q(12, 11), q(15, 11)]));
}

/// The system `apart` sets up for 1/((x − 1)(x − 2)⋯(x − n)): column k holds the
/// coefficients of the product without (x − k), lowest power first; the right-hand side is
/// 1 = the numerator. Its solution is Aₖ = 1/∏_{j≠k}(k − j) (the cover-up rule).
fn distinct_roots_system(n: i128) -> (Vec<Vec<Rational>>, Vec<Rational>, Vec<Rational>) {
    let product_without = |k: i128| -> Vec<i128> {
        let mut c = vec![1i128];
        for j in (1..=n).filter(|&j| j != k) {
            // times (x − j)
            let mut next = vec![0i128; c.len() + 1];
            for (i, &a) in c.iter().enumerate() {
                next[i] -= a * j;
                next[i + 1] += a;
            }
            c = next;
        }
        c
    };
    let columns: Vec<Vec<i128>> = (1..=n).map(product_without).collect();
    let rows = (0..n as usize).map(|i| columns.iter().map(|c| q(c[i], 1)).collect()).collect();
    let mut rhs = vec![q(0, 1); n as usize];
    rhs[0] = q(1, 1);
    let answer = (1..=n).map(|k| q(1, (1..=n).filter(|&j| j != k).map(|j| k - j).product())).collect();
    (rows, rhs, answer)
}

#[test]
fn twenty_distinct_roots_partial_fraction_system() {
    // O4c's target: eliminating over fractions passed i128 near 15 roots (the entries
    // grow like 15!); the answer's denominators are at most 19!, and that's all it holds
    for n in [5, 12, 15, 20] {
        let (rows, rhs, answer) = distinct_roots_system(n);
        assert_eq!(solve_linear(&rows, &rhs), Some(answer), "{n} roots");
    }
}

#[test]
fn nullspaces() {
    // u + 2v − w = 0, w = 0: v is free, u = −2v
    assert_eq!(nullspace(&ints(&[&[1, 2, -1], &[0, 0, 1]]), 3), Some(vec![vec![q(-2, 1), q(1, 1), q(0, 1)]]));
    // independent columns: only 0
    assert_eq!(nullspace(&ints(&[&[1, 0], &[0, 1], &[1, 1]]), 2), Some(vec![]));
    // no rows: every unknown is free
    assert_eq!(nullspace(&[], 2), Some(vec![vec![q(1, 1), q(0, 1)], vec![q(0, 1), q(1, 1)]]));
    // 2u = 3v, written twice: one relation, with fractions
    assert_eq!(nullspace(&ints(&[&[2, -3], &[4, -6]]), 2), Some(vec![vec![q(3, 2), q(1, 1)]]));
    // a row of the wrong length
    assert_eq!(nullspace(&ints(&[&[1, 2, 3]]), 2), None);
}
