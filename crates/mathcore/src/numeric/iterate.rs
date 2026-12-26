//! A run: a rule applied again and again (docs/design/maps.md). The one home of it on the
//! CPU, for any kind of value: real numbers now, complex ones and a grid's points later (a
//! second input is what the closures hold on to).

/// Runs `next` from `start` at most `steps` times, giving `each` value to `each`, the start
/// first. `holds` is asked about a value before the step from it, the start included, and
/// the run ends where it says no. It also ends where `next` has no value. Returns the count:
/// the steps taken. `steps` bounds the loop.
pub(crate) fn iterate<V: Copy>(
    start: V,
    steps: usize,
    mut holds: impl FnMut(V) -> bool,
    mut next: impl FnMut(V) -> Option<V>,
    mut each: impl FnMut(V),
) -> usize {
    let mut value = start;
    each(value);
    for count in 0..steps {
        if !holds(value) {
            return count;
        }
        let Some(after) = next(value) else { return count };
        value = after;
        each(value);
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: i64, steps: usize, limit: i64) -> (usize, Vec<i64>) {
        let mut seen = Vec::new();
        let count = iterate(start, steps, |x| x < limit, |x| x.checked_mul(2), |x| seen.push(x));
        (count, seen)
    }

    #[test]
    fn the_count_is_the_steps_taken_while_the_condition_held() {
        assert_eq!(run(1, 30, 100), (7, vec![1, 2, 4, 8, 16, 32, 64, 128]));
        // it doesn't hold at the start: no step
        assert_eq!(run(100, 30, 100), (0, vec![100]));
        // the steps run out first
        assert_eq!(run(1, 3, 100), (3, vec![1, 2, 4, 8]));
        // no value: the run ends there
        assert_eq!(run(i64::MAX - 1, 5, i64::MAX), (0, vec![i64::MAX - 1]));
    }
}
