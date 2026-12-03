//! A rectangular table of values, and evenly spaced samples.

/// Values on a grid of rows × columns, stored row by row.
///
/// For a function of two inputs (u, v): `get(row, col)` is the value at
/// (u[col], v[row]). Rows follow v and columns follow u, like numpy's meshgrid.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid<T> {
    rows: usize,
    cols: usize,
    data: Vec<T>,
}

impl<T> Grid<T> {
    /// A grid with `f(row, col)` in each cell.
    pub fn from_fn(rows: usize, cols: usize, mut f: impl FnMut(usize, usize) -> T) -> Self {
        let data = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).map(|(r, c)| f(r, c)).collect();
        Grid { rows, cols, data }
    }

    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    #[must_use]
    pub fn cols(&self) -> usize {
        self.cols
    }

    #[must_use]
    pub fn get(&self, row: usize, col: usize) -> &T {
        assert!(row < self.rows && col < self.cols, "({row}, {col}) is outside the grid");
        &self.data[row * self.cols + col]
    }

    /// Every value, row by row.
    #[must_use]
    pub fn values(&self) -> &[T] {
        &self.data
    }
}

/// `n` evenly spaced numbers from `lo` to `hi`, both included (like numpy's linspace).
#[must_use]
pub fn linspace(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    match n {
        0 => vec![],
        1 => vec![lo],
        _ => {
            let step = (hi - lo) / (n - 1) as f64;
            let mut values: Vec<f64> = (0..n).map(|i| lo + step * i as f64).collect();
            values[n - 1] = hi; // exact, whatever the rounding on the way
            values
        }
    }
}
