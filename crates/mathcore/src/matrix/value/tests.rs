//! `det`, `inverse`, `rref` and `rank` of exact fractions as `fraction_free` alone gave
//! them, before `FieldMatrix` (M1): the reference.
use super::*;
use proptest::prelude::*;

fn matrix_of(entries: &[Vec<Rational>]) -> Matrix {
    Matrix::new(numbers(entries.to_vec())).expect("a small matrix")
}

fn old_determinant(m: &Matrix) -> Expr {
    let reduced = m.reduced(m.column_count()).expect("small numbers");
    if reduced.pivots.len() < m.row_count() {
        return Expr::int(0);
    }
    let d = reduced.determinant.to_expr().expect("a number");
    settled(if odd(&reduced.order) { Expr::negate(d) } else { d }).expect("a number")
}

/// `None` for a singular matrix. Up to 6×6: [A | I] of more doesn't fit.
fn old_inverse(m: &Matrix) -> Option<Matrix> {
    let n = m.row_count();
    let mut augmented = m.canons().expect("numbers");
    for (i, row) in augmented.iter_mut().enumerate() {
        row.extend((0..n).map(|j| Canon::of(&Expr::int(i64::from(i == j))).expect("a number")));
    }
    let reduced = reduce(&augmented, n).expect("small numbers");
    if reduced.pivots.len() < n {
        return None;
    }
    let d = reduced.determinant.to_expr().expect("a number");
    let entry = |c: &Canon| Expr::bin(BinOp::Div, c.to_expr().expect("a number"), d.clone());
    let rows = reduced.rows.iter().map(|row| row[n..].iter().map(entry).collect()).collect();
    Some(Matrix::new(rows).expect("the same shape"))
}

fn old_rref(m: &Matrix) -> (Matrix, usize) {
    let reduced = m.reduced(m.column_count()).expect("small numbers");
    let d = reduced.determinant.to_expr().expect("a number");
    let rank = reduced.pivots.len();
    let rows = reduced.rows.iter().enumerate().map(|(i, row)| {
        let entries = row.iter().enumerate().map(|(j, c)| {
            if i < rank && reduced.pivots[i] == j {
                Expr::int(1)
            } else if is_zero(c) || i >= rank {
                Expr::int(0)
            } else {
                Expr::bin(BinOp::Div, c.to_expr().expect("a number"), d.clone())
            }
        });
        entries.collect()
    });
    (Matrix::new(rows.collect()).expect("the same shape"), rank)
}

/// Entries ±9 and fractions, 0 often; a row sometimes a copy, so that it is singular.
fn entries(rows: usize, columns: usize) -> impl Strategy<Value = Vec<Vec<Rational>>> {
    let entry = prop_oneof![
        2 => Just(Rational::ZERO),
        5 => (-9i128..=9).prop_map(Rational::integer),
        2 => (-9i128..=9, 2i128..=9).prop_map(|(a, b)| Rational::new(a, b).expect("positive")),
    ];
    (prop::collection::vec(prop::collection::vec(entry, columns), rows), any::<bool>()).prop_map(
        |(mut m, repeat)| {
            if repeat && m.len() > 1 {
                let first = m[0].clone();
                *m.last_mut().expect("two rows or more") = first;
            }
            m
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn det_and_inverse_of_fractions_are_as_before(e in (1usize..=6).prop_flat_map(|n| entries(n, n))) {
        let m = matrix_of(&e);
        prop_assert_eq!(m.determinant("A").expect("square"), old_determinant(&m));
        match old_inverse(&m) {
            Some(old) => prop_assert_eq!(m.inverse("A").expect("invertible"), old),
            None => prop_assert_eq!(
                m.inverse("A").expect_err("singular").message,
                "A has no inverse: its determinant is 0"
            ),
        }
    }

    #[test]
    fn rref_and_rank_of_fractions_are_as_before(
        e in (1usize..=6, 1usize..=8).prop_flat_map(|(r, c)| entries(r, c))
    ) {
        let m = matrix_of(&e);
        let (rref, rank) = old_rref(&m);
        prop_assert_eq!(m.rref().expect("numbers"), rref);
        prop_assert_eq!(m.rank().expect("numbers"), Expr::int(i64::try_from(rank).expect("small")));
    }
}

/// Past `MAX_BITS` both eliminations overflow: a small determinant is then written by
/// cofactors, and the rest say what `fraction_free` says.
#[test]
fn a_number_too_big_is_as_before() {
    let huge = Rational::integer(2).pow(20_000).expect("within MAX_BITS");
    let diagonal = |n: usize| -> Matrix {
        let entry = |i, j| if i == j { huge.clone() } else { Rational::ZERO };
        matrix_of(&(0..n).map(|i| (0..n).map(|j| entry(i, j)).collect()).collect::<Vec<_>>())
    };
    let two = diagonal(2);
    assert_eq!(two.determinant("A").expect("cofactors"), two.cofactor_determinant().expect("2×2"));
    let four = diagonal(4);
    let message = four.determinant("A").expect_err("too big").message;
    assert_eq!(message, "matrix: the entries got too big to eliminate exactly");
}
