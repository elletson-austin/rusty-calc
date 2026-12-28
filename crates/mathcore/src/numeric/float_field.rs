//! Floats as a `Field` (M1), so that `FieldMatrix` can eliminate over them: a result that
//! isn't finite is `None`, and so is a division by one that isn't (x/∞ = 0 would hide it).
//! Here and not in `exact/`, which holds no floats.
//!
//! Rounded arithmetic isn't a field: whether something is 0 is only ever whether it came
//! out 0.0, and the pivot to take is the largest (`largest`).

use crate::cas::field_matrix::{Column, Pivot};
use crate::exact::Field;

fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

impl Field for f64 {
    fn zero(&self) -> f64 {
        0.0
    }

    fn one(&self) -> f64 {
        1.0
    }

    fn is_zero(&self) -> bool {
        *self == 0.0
    }

    fn checked_add(&self, other: &f64) -> Option<f64> {
        finite(self + other)
    }

    fn checked_sub(&self, other: &f64) -> Option<f64> {
        finite(self - other)
    }

    fn checked_mul(&self, other: &f64) -> Option<f64> {
        finite(self * other)
    }

    fn checked_div(&self, other: &f64) -> Option<f64> {
        if *other == 0.0 || !other.is_finite() {
            return None;
        }
        finite(self / other)
    }

    fn negate(&self) -> f64 {
        -self
    }

    fn times(&self, k: i64) -> Option<f64> {
        finite(self * k as f64)
    }

    fn size(&self) -> usize {
        1
    }
}

/// The largest candidate in size, the last of those that tie (a NaN counts as the largest,
/// so that dividing by it stops the elimination): partial pivoting.
pub(crate) fn largest(column: &Column<'_, f64>) -> Pivot<f64> {
    let found = column.candidates().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    Pivot { row: found.expect("a column to pivot in has candidates").0, inverse: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::field_matrix::FieldMatrix;
    use proptest::prelude::*;

    /// `numeric/measured.rs`'s inverse as it was written before `FieldMatrix` (M1).
    fn old_inverse(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
        let n = a.len();
        let mut m: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                (0..2 * n).map(|j| if j < n { a[i][j] } else { f64::from(u8::from(j - n == i)) }).collect()
            })
            .collect();
        for column in 0..n {
            let pivot = (column..n).max_by(|&i, &j| m[i][column].abs().total_cmp(&m[j][column].abs()))?;
            m.swap(column, pivot);
            let lead = m[column][column];
            if !(lead.is_finite() && lead != 0.0) {
                return None;
            }
            for x in &mut m[column] {
                *x /= lead;
            }
            let row = m[column].clone();
            for (i, other) in m.iter_mut().enumerate() {
                if i != column {
                    let factor = other[column];
                    for (x, r) in other.iter_mut().zip(&row) {
                        *x -= factor * r;
                    }
                }
            }
        }
        let found: Vec<Vec<f64>> = m.into_iter().map(|row| row[n..].to_vec()).collect();
        found.iter().flatten().all(|x| x.is_finite()).then_some(found)
    }

    fn new_inverse(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
        FieldMatrix::new(a.to_vec(), a.len(), 1.0).inverse(largest).ok().flatten()
    }

    /// Floats of every size, 0 often, and now and then one that isn't finite.
    fn entry() -> impl Strategy<Value = f64> {
        prop_oneof![
            6 => Just(0.0),
            12 => -9.0f64..9.0,
            6 => (-3i32..=3).prop_map(f64::from),
            2 => (-9.0f64..9.0, -320i32..=308).prop_map(|(x, e)| x * 10f64.powi(e)),
            1 => prop_oneof![Just(f64::INFINITY), Just(f64::NEG_INFINITY), Just(f64::NAN), Just(f64::MAX)],
        ]
    }

    /// Up to 6 × 6, the last row sometimes a multiple of the first.
    fn square() -> impl Strategy<Value = Vec<Vec<f64>>> {
        (0usize..=6).prop_flat_map(|n| {
            (prop::collection::vec(prop::collection::vec(entry(), n), n), prop::option::of(-3i32..=3))
                .prop_map(|(mut m, times)| {
                    if let Some(k) = times
                        && m.len() > 1
                    {
                        let row = m[0].iter().map(|x| x * f64::from(k)).collect();
                        *m.last_mut().expect("two rows or more") = row;
                    }
                    m
                })
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        #[test]
        fn the_inverse_is_as_before(a in square()) {
            prop_assert_eq!(new_inverse(&a), old_inverse(&a));
        }
    }

    #[test]
    fn the_largest_pivot_is_taken() {
        // pivoting on the 1e-20 would lose the whole second row
        let a = vec![vec![1e-20, 1.0], vec![1.0, 1.0]];
        let found = new_inverse(&a);
        assert_eq!(found, old_inverse(&a));
        assert_eq!(found, Some(vec![vec![-1.0, 1.0], vec![1.0, -1e-20]]));
    }

    #[test]
    fn overflow_and_singular_matrices_give_none() {
        for a in [
            vec![vec![1.0, 2.0], vec![2.0, 4.0]],
            vec![vec![1e-320]],
            vec![vec![f64::INFINITY]],
            vec![vec![1.0, f64::MAX], vec![-1.0, f64::MAX]],
        ] {
            assert_eq!(old_inverse(&a), None, "{a:?}");
            assert_eq!(new_inverse(&a), None, "{a:?}");
        }
    }
}
