//! A run: a rule applied again and again (docs/design/maps.md). The one home of it on the
//! CPU, for any kind of value: real numbers now, complex ones and a grid's points later (a
//! second input is what the closures hold on to).

/// How a run ended, with the count: how many of the values x₀, x₁, … held before the first
/// that didn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The condition held at x₀ … x_(k−1) and not at x_k: it failed there, or there's no
    /// such value (a division by 0, a number too big).
    Left(usize),
    /// It held at every value, the last included, after all the steps.
    GoesOn(usize),
}

impl Ending {
    /// The count k.
    #[must_use]
    pub fn count(self) -> usize {
        match self {
            Ending::Left(k) | Ending::GoesOn(k) => k,
        }
    }
}

/// Runs `next` from `start` at most `steps` times, giving each value to `each`, the start
/// first. `holds` is asked about every value, the start and the last included, and the run
/// ends where it says no. A value `next` doesn't have doesn't hold. `steps` bounds the loop.
pub(crate) fn iterate<V: Copy>(
    start: V,
    steps: usize,
    mut holds: impl FnMut(V) -> bool,
    mut next: impl FnMut(V) -> Option<V>,
    mut each: impl FnMut(V),
) -> Ending {
    let mut value = start;
    each(value);
    for count in 0..steps {
        if !holds(value) {
            return Ending::Left(count);
        }
        let Some(after) = next(value) else { return Ending::Left(count + 1) };
        value = after;
        each(value);
    }
    if holds(value) { Ending::GoesOn(steps) } else { Ending::Left(steps) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: i64, steps: usize, limit: i64) -> (Ending, Vec<i64>) {
        let mut seen = Vec::new();
        let count = iterate(start, steps, |x| x < limit, |x| x.checked_mul(2), |x| seen.push(x));
        (count, seen)
    }

    #[test]
    fn the_count_is_the_steps_taken_while_the_condition_held() {
        assert_eq!(run(1, 30, 100), (Ending::Left(7), vec![1, 2, 4, 8, 16, 32, 64, 128]));
        // it doesn't hold at the start: no step
        assert_eq!(run(100, 30, 100), (Ending::Left(0), vec![100]));
        // the steps run out first, and the last value holds or not
        assert_eq!(run(1, 3, 100), (Ending::GoesOn(3), vec![1, 2, 4, 8]));
        assert_eq!(run(1, 7, 100), (Ending::Left(7), vec![1, 2, 4, 8, 16, 32, 64, 128]));
        // no next value: it's x₁ that doesn't hold
        assert_eq!(run(i64::MAX - 1, 5, i64::MAX), (Ending::Left(1), vec![i64::MAX - 1]));
    }
}
