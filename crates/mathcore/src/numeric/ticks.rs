//! Round-number steps, for grid lines and contour levels.

/// A step of 1, 2 or 5 × 10^k that divides `span` into about `target_count` pieces.
#[must_use]
pub fn nice_spacing(span: f64, target_count: usize) -> f64 {
    let raw = span / target_count as f64;
    let power = 10f64.powf(raw.log10().floor());
    for (step, below) in [(1.0, 1.5), (2.0, 3.5), (5.0, 7.5)] {
        if raw / power < below {
            return step * power;
        }
    }
    10.0 * power
}
