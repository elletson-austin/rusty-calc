//! A matrix of constants as numbers (Step 9e), for drawing it: the entries evaluated.

use crate::lang::error::{MathError, Result};
use crate::matrix::value::Matrix;
use crate::numeric::compile::compile;

impl Matrix {
    /// The entries as numbers, row by row. An error naming the entry when one isn't a finite
    /// real number (it has a letter or `i` in it, or a guard that fails).
    pub fn numbers(&self) -> Result<Vec<Vec<f64>>> {
        let mut rows = Vec::with_capacity(self.row_count());
        for (r, row) in self.rows().iter().enumerate() {
            let mut numbers = Vec::with_capacity(row.len());
            for (c, entry) in row.iter().enumerate() {
                let value = compile(entry, &[])
                    .map_err(|e| MathError::new(format!("entry [{}, {}] isn't a number: {e}", r + 1, c + 1)))?
                    .eval(&[]);
                if !value.is_finite() {
                    return Err(MathError::new(format!(
                        "entry [{}, {}], {entry}, isn't a finite number",
                        r + 1,
                        c + 1
                    )));
                }
                numbers.push(value);
            }
            rows.push(numbers);
        }
        Ok(rows)
    }
}
