//! A slow oscillating tail, ∫₀^∞ f(u) du with f like sin(u)/(u + √u): the integrals between
//! f's zeros, summed as an alternating series (analysis.md, "Numeric integrals that know
//! their error", slow tails). For a tail the adaptive rule can't settle.
//!
//! With the lobes' sizes aₙ = |∫ from zₙ to zₙ₊₁|, the sum Σ(−1)ⁿaₙ is bracketed by two
//! neighbouring m-fold averages of its partial sums when the m-th and (m+1)-th differences of
//! aₙ keep their signs from there on (Euler's transformation; m = 0 is the alternating
//! series' own bound). What is seen, and what is **assumed**:
//!
//! - Seen: over the last lobes summed, the terms alternate, and their differences up to the
//!   order used keep the signs (−1)ʲ, each by more than the terms' errors.
//! - Assumed: that they go on doing so. No finite number of lobes proves it.
//! - Seen: the lobes don't get wider, and f's largest size near a point keeps falling, by a
//!   tenth at least, at five points out to a million times as far.
//! - Assumed: from that, that the terms go to 0. A function that stops falling still farther
//!   out has no value here, and would be given one.

use crate::numeric::adaptive::{self, Failure, Integral, Sample};

/// The lobes after which the sum is tried, and the most there are.
const TRIES: [usize; 4] = [32, 64, 128, 256];
/// The last lobes that are averaged and whose differences are looked at.
const WINDOW: usize = 20;
/// The highest order of differences.
const ORDER: usize = 12;
/// The most steps taken to find the next zero.
const STEPS: usize = 400;
/// Halvings of the step a zero is found in: the lobes' sum is the integral wherever they
/// are cut, so a zero only has to be near.
const HALVINGS: usize = 40;
/// Where f's size is looked at again, as multiples of the last zero.
const FAR: [f64; 5] = [16.0, 256.0, 4096.0, 65_536.0, 1_048_576.0];

/// The samples in one look at f's size.
const LOOK: usize = 64;

struct Lobes {
    /// Where the last one ends.
    end: f64,
    /// The sign of f after `end`: 1 or −1.
    sign: f64,
    terms: Vec<f64>,
    errors: Vec<f64>,
    widths: Vec<f64>,
}

type Sampler<'a> = dyn FnMut(f64) -> Option<Sample> + 'a;

/// f at u, when it is a finite real number.
fn real(sample: &mut Sampler, u: f64) -> Option<f64> {
    let y = sample(u)?.value;
    (y.im == 0.0 && y.re.is_finite()).then_some(y.re)
}

/// The next point after `from` where f leaves the sign `sign`, looked for in steps that
/// start at `step` and grow by `growth`.
fn next_zero(sample: &mut Sampler, from: f64, sign: f64, step: f64, growth: f64) -> Option<f64> {
    let (mut before, mut step) = (from, step);
    for _ in 0..STEPS {
        let at = before + step;
        if real(sample, at)? * sign < 0.0 {
            let (mut low, mut high) = (before, at);
            for _ in 0..HALVINGS {
                let mid = 0.5 * (low + high);
                if mid <= low || mid >= high {
                    break;
                }
                if real(sample, mid)? * sign < 0.0 {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            return Some(high);
        }
        before = at;
        step *= growth;
    }
    None
}

/// The first zero, and the sign after it.
fn first_zero(sample: &mut Sampler) -> Option<(f64, f64)> {
    // a little past 0, where f may have no value or be 0
    let start = 1e-3;
    let y = real(sample, start)?;
    let sign = if y < 0.0 { -1.0 } else { 1.0 };
    let zero = next_zero(sample, start, sign, 0.05, 1.05)?;
    Some((zero, -sign))
}

impl Lobes {
    fn add(&mut self, sample: &mut Sampler) -> Option<()> {
        let (step, growth) = match self.widths.last() {
            Some(width) => (width / 8.0, 1.01),
            None => (0.05, 1.05),
        };
        // from just past the zero, where the sign is the lobe's
        let inside = self.end + step / 16.0;
        let next = next_zero(sample, inside, self.sign, step, growth)?;
        let found = adaptive::integrate(&[self.end, next], sample).ok()?;
        if found.value.im != 0.0 {
            return None;
        }
        self.terms.push(found.value.re);
        self.errors.push(found.error);
        self.widths.push(next - self.end);
        self.end = next;
        self.sign = -self.sign;
        Some(())
    }

    /// The sum of all the lobes and those to come, when the last `WINDOW` of them bear out
    /// what the bound assumes.
    fn sum(&self) -> Option<Integral> {
        let first = self.terms.len().checked_sub(WINDOW)?;
        let terms = &self.terms[first..];
        if !terms.windows(2).all(|t| t[0] * t[1] < 0.0) {
            return None;
        }
        let widths = &self.widths[first..];
        if widths[WINDOW - 1] > widths[0] * 1.01 {
            return None;
        }
        let noise = self.errors[first..].iter().fold(0.0_f64, |most, e| most.max(*e));
        // the highest order j whose differences have the sign (−1)ʲ, all of them
        let mut difference: Vec<f64> = terms.iter().map(|t| t.abs()).collect();
        let mut seen = 0;
        for order in 1..=ORDER + 1 {
            difference = difference.windows(2).map(|d| d[1] - d[0]).collect();
            let sign = if order % 2 == 0 { 1.0 } else { -1.0 };
            let least = 2.0 * noise * f64::from(1u32 << order);
            if !difference.iter().all(|d| d * sign > least) {
                break;
            }
            seen = order;
        }
        // the m-th averages' bound needs the m-th and (m+1)-th: at least falling terms
        let order = seen.checked_sub(1)?;
        let mut partial = vec![0.0];
        for term in terms {
            partial.push(partial[partial.len() - 1] + term);
        }
        for _ in 0..order {
            partial = partial.windows(2).map(|s| 0.5 * (s[0] + s[1])).collect();
        }
        let [a, b] = [partial[partial.len() - 2], partial[partial.len() - 1]];
        let before: f64 = self.terms[..first].iter().sum();
        let value = before + 0.5 * (a + b);
        let error = (a - b).abs()
            + self.errors.iter().sum::<f64>()
            + 4.0 * f64::EPSILON * self.terms.iter().map(|t| t.abs()).sum::<f64>();
        Some(Integral { value: crate::numeric::complex::Complex::new(value, 0.0), error })
    }

    /// Whether f's size keeps falling far past the lobes summed.
    fn falls_far_out(&self, sample: &mut Sampler) -> Option<bool> {
        let width = *self.widths.last()?;
        let size = |sample: &mut Sampler, from: f64| -> Option<f64> {
            let mut most = 0.0_f64;
            for k in 0..LOOK {
                let u = from + 2.0 * width * k as f64 / LOOK as f64;
                most = most.max(real(sample, u)?.abs());
            }
            Some(most)
        };
        let mut before = size(sample, self.end - width)?;
        for far in FAR {
            let here = size(sample, self.end.max(1.0) * far)?;
            if here > 0.9 * before {
                return Some(false);
            }
            before = here;
        }
        Some(true)
    }
}

/// ∫₀^∞ of the sampled f, when it is seen to be an alternating series of falling lobes.
/// `None` when it isn't, or the sampler said to stop: the caller keeps the rule's own
/// failure. `before` integrates the sampler over the stretch up to the first zero.
pub(crate) fn tail(
    sample: &mut Sampler,
    before: impl FnOnce(&mut Sampler, f64) -> Result<Integral, Failure>,
) -> Option<Integral> {
    let (zero, sign) = first_zero(sample)?;
    let mut lobes = Lobes { end: zero, sign, terms: Vec::new(), errors: Vec::new(), widths: Vec::new() };
    let mut best: Option<Integral> = None;
    for count in TRIES {
        while lobes.terms.len() < count {
            if lobes.add(sample).is_none() {
                break;
            }
        }
        if let Some(found) = lobes.sum()
            && best.is_none_or(|best| found.error < best.error)
        {
            best = Some(found);
        }
        let done = best.is_some_and(|best| best.error <= 1e-12 * best.value.abs());
        if done || lobes.terms.len() < count {
            break;
        }
    }
    let found = best?;
    if !lobes.falls_far_out(sample)? {
        return None;
    }
    let start = before(sample, zero).ok()?;
    let value = start.value + found.value;
    let error = start.error + found.error;
    // past this no digit is offered, as for the rule's own
    (error <= 1e-4 * value.abs()).then_some(Integral { value, error })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numeric::adaptive::{Fineness, breakpoints, integrate};
    use crate::numeric::complex::Complex;

    fn run(f: impl Fn(f64) -> f64) -> Option<Integral> {
        let mut left = 2_000_000;
        let mut sample = |u: f64| {
            left -= 1;
            let y = f(u);
            (left > 0).then(|| Sample { value: Complex::new(y, 0.0), error: f64::EPSILON * y.abs() })
        };
        tail(&mut sample, |sample, zero| integrate(&breakpoints(0.0, zero, Fineness::Medium), sample))
    }

    fn close(f: impl Fn(f64) -> f64, exact: f64, digits: i32) {
        let found = run(f).unwrap_or_else(|| panic!("no value for {exact}"));
        let off = (found.value.re - exact).abs();
        assert!(off <= found.error, "{} is {off} from {exact}, error {}", found.value.re, found.error);
        assert!(found.error <= 10f64.powi(-digits) * exact.abs(), "error {} for {exact}", found.error);
    }

    #[test]
    fn slow_tails_of_known_value() {
        let pi = std::f64::consts::PI;
        close(|u| u.sin() / u, pi / 2.0, 9);
        close(|u| u.cos() / u.sqrt(), (pi / 2.0).sqrt(), 7);
        close(|u| u.sin() / u.sqrt(), (pi / 2.0).sqrt(), 9);
        // π/(2e)
        close(|u| u * u.sin() / (1.0 + u * u), pi / (2.0 * std::f64::consts::E), 9);
    }

    #[test]
    fn what_does_not_fall_to_nothing_has_no_value() {
        assert_eq!(run(f64::sin), None);
        assert_eq!(run(|u| u.sin() * (1.0 + 1.0 / (1.0 + u))), None);
        assert_eq!(run(|u| u.sin() * (0.001 + 1.0 / (1.0 + u))), None);
        assert_eq!(run(|u| u.sin().abs() / (1.0 + u)), None);
        // falls, but the lobes widen: the terms go to a constant
        assert_eq!(run(|u| (std::f64::consts::PI * (1.0 + u).ln()).sin() / (1.0 + u)), None);
    }
}
