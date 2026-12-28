//! An adaptive quadrature that knows its error: the 15-point Gauss–Kronrod rule with its
//! embedded 7-point Gauss rule, on pieces that are halved where the error is (analysis.md,
//! "Numeric integrals that know their error").
//!
//! The error of a piece is an estimate, not a proof. It is the largest of what these say:
//!
//! - |K15 − G7|, times a safety factor.
//! - Smoothness: the 15 samples are written in polynomials orthogonal over them. Where the
//!   highest degrees don't die out (a jump, a kink, a singularity, an oscillation that isn't
//!   resolved), K15 − G7 can be small by accident, so the piece's whole variation is taken.
//! - The ends: the rule samples no end, so f there is compared with the polynomial's value,
//!   which catches a jump in the gap between an end and the nearest node.
//! - Rounding: each sample's own error bound, and 50 ulps of ∫|f|.
//!
//! What no sampling rule can see: a feature narrower than the gaps between samples, on top of
//! a smooth background. The first pieces are therefore many, and finer near 0 at every scale
//! (`breakpoints`).

use std::sync::LazyLock;

use crate::numeric::complex::Complex;

/// The most pieces one integral is cut into: 15 samples (and 2 ends) each.
pub(crate) const MAX_PANELS: usize = 4000;

/// The relative error aimed at: two digits past the ten `show` prints.
const TARGET: f64 = 1e-12;

/// An integral has settled when its error is this small beside its value, or beside ∫|f| by
/// `CANCELLED` (a value that cancels to about 0). Past both, no digit of it is offered.
const SETTLED: f64 = 1e-4;
const CANCELLED: f64 = 1e-10;

/// Positive nodes of the 15-point Kronrod rule, outermost first, then 0 (QUADPACK's table).
const NODES: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];
const KRONROD: [f64; 8] = [
    0.022_935_322_010_529_22,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_18,
    0.140_653_259_715_525_92,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_83,
];
/// The 7-point Gauss rule's weights, at the nodes of odd index.
const GAUSS: [f64; 4] =
    [0.129_484_966_168_869_7, 0.279_705_391_489_276_64, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

const POINTS: usize = 15;
/// The degrees from here up are the "highest" of the smoothness test.
const HIGH: usize = 11;

/// The rule on [−1, 1], and the polynomials orthonormal over its points.
struct Table {
    x: [f64; POINTS],
    kronrod: [f64; POINTS],
    gauss: [f64; POINTS],
    /// `basis[k][i]`: the k-th polynomial at node i.
    basis: [[f64; POINTS]; POINTS],
    /// The k-th polynomial at 1 (at −1 it is (−1)ᵏ times this).
    end: [f64; POINTS],
}

/// Worked out once on first use: a constant table, not state.
static TABLE: LazyLock<Table> = LazyLock::new(table);

fn table() -> Table {
    let (mut x, mut kronrod, mut gauss) = ([0.0; POINTS], [0.0; POINTS], [0.0; POINTS]);
    for i in 0..POINTS {
        let (j, sign) = if i < 8 { (i, -1.0) } else { (14 - i, 1.0) };
        x[i] = sign * NODES[j];
        kronrod[i] = KRONROD[j];
        gauss[i] = if j % 2 == 1 { GAUSS[j / 2] } else { 0.0 };
    }
    // Stieltjes' recurrence, the value at 1 carried along as a 16th point of no weight
    let dot = |a: &[f64], b: &[f64]| (0..POINTS).map(|i| kronrod[i] * a[i] * b[i]).sum::<f64>();
    let (mut basis, mut end) = ([[0.0; POINTS]; POINTS], [0.0; POINTS]);
    let mut previous = [0.0; POINTS + 1];
    let mut current = [1.0; POINTS + 1];
    let mut previous_norm = 1.0;
    for k in 0..POINTS {
        let norm = dot(&current, &current);
        for i in 0..POINTS {
            basis[k][i] = current[i] / norm.sqrt();
        }
        end[k] = current[POINTS] / norm.sqrt();
        let shifted: [f64; POINTS] = std::array::from_fn(|i| x[i] * current[i]);
        let alpha = dot(&shifted, &current) / norm;
        let beta = if k == 0 { 0.0 } else { norm / previous_norm };
        let next: [f64; POINTS + 1] = std::array::from_fn(|i| {
            let at = if i < POINTS { x[i] } else { 1.0 };
            (at - alpha) * current[i] - beta * previous[i]
        });
        (previous, current, previous_norm) = (current, next, norm);
    }
    Table { x, kronrod, gauss, basis, end }
}

/// One value of the integrand, and a bound on its own error. A value or an error that isn't
/// finite says the integrand isn't known there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    pub value: Complex,
    pub error: f64,
}

/// Why the rule has no answer. The point is in the rule's own variable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Failure {
    /// The integrand has no finite value there.
    Undefined(f64),
    /// The error stays large there however the pieces are halved.
    NotSettling(f64),
    /// `MAX_PANELS` pieces weren't enough.
    TooManyPieces,
    /// The integrand was 0 at every point sampled, which doesn't show it is 0 everywhere.
    AllZero,
    /// The sampler said to stop (its own work limit, or an integral inside failed).
    Stopped,
}

/// The integral and the estimate of its error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Integral {
    pub value: Complex,
    pub error: f64,
}

#[derive(Debug, Clone, Copy)]
struct Panel {
    a: f64,
    b: f64,
    value: Complex,
    /// The error of the rule itself, which halving should reduce.
    error: f64,
    /// The error of rounding, which it doesn't.
    noise: f64,
    /// ∫|f| over the piece.
    size: f64,
    /// Where a sample had no value.
    hole: Option<f64>,
}

impl Panel {
    /// So narrow that its points are hardly apart: where a sample with no value may be the
    /// singularity itself.
    fn narrow(&self) -> bool {
        self.b - self.a <= (1e-12 * self.a.abs().max(self.b.abs())).max(1e-100)
    }

    /// Whether halving it still moves its points apart.
    fn splits(&self) -> bool {
        let mid = 0.5 * (self.a + self.b);
        let scale = self.a.abs().max(self.b.abs());
        mid > self.a && mid < self.b && self.b - self.a > (64.0 * f64::EPSILON * scale).max(1e-300)
    }
}

/// ∫ of the sampled function over the pieces between `points` (ascending, at least two).
pub(crate) fn integrate(
    points: &[f64],
    sample: &mut dyn FnMut(f64) -> Option<Sample>,
) -> Result<Integral, Failure> {
    let mut panels = Vec::with_capacity(2 * points.len());
    for pair in points.windows(2) {
        panels.push(panel(pair[0], pair[1], sample)?);
    }
    loop {
        let total = totals(&panels);
        let target = (TARGET * total.value.abs()).max(total.noise);
        if total.hole.is_none() && total.error <= target {
            break;
        }
        if !refine(&mut panels, target, sample)? {
            break;
        }
    }
    finish(&panels)
}

/// Halve every piece with more than its share of the error. False when none can be, or the
/// limit of pieces is reached.
fn refine(
    panels: &mut Vec<Panel>,
    target: f64,
    sample: &mut dyn FnMut(f64) -> Option<Sample>,
) -> Result<bool, Failure> {
    let count = panels.len();
    let share = target / count as f64;
    let mut any = false;
    for i in 0..count {
        let old = panels[i];
        if (old.hole.is_none() && old.error <= share) || !old.splits() || panels.len() >= MAX_PANELS {
            continue;
        }
        let mid = 0.5 * (old.a + old.b);
        panels[i] = panel(old.a, mid, sample)?;
        panels.push(panel(mid, old.b, sample)?);
        any = true;
    }
    Ok(any)
}

/// The pieces added up: a hole is the first of theirs.
fn totals(panels: &[Panel]) -> Panel {
    let zero = Panel {
        a: 0.0,
        b: 0.0,
        value: Complex::new(0.0, 0.0),
        error: 0.0,
        noise: 0.0,
        size: 0.0,
        hole: None,
    };
    panels.iter().fold(zero, |mut total, p| {
        total.value = total.value + p.value;
        total.error += p.error;
        total.noise += p.noise;
        total.size += p.size;
        total.hole = total.hole.or(p.hole);
        total
    })
}

fn finish(panels: &[Panel]) -> Result<Integral, Failure> {
    let total = totals(panels);
    if let Some(at) = total.hole {
        return Err(Failure::Undefined(at));
    }
    if total.size == 0.0 {
        return Err(Failure::AllZero);
    }
    let settled = (SETTLED * total.value.abs()).max(CANCELLED * total.size);
    if total.error > settled {
        let worst = panels.iter().max_by(|a, b| a.error.total_cmp(&b.error)).expect("there is a piece");
        // pieces enough, and none cut fine anywhere: the work ran out, not at one place
        let width = panels.iter().fold(0.0_f64, |width, p| width.max(p.b.abs()).max(p.a.abs()));
        let finest = panels.iter().map(|p| p.b - p.a).fold(f64::INFINITY, f64::min);
        if panels.len() >= MAX_PANELS && finest > 1e-9 * width {
            return Err(Failure::TooManyPieces);
        }
        return Err(Failure::NotSettling(0.5 * (worst.a + worst.b)));
    }
    let error = total.error + total.noise;
    if !(error.is_finite() && total.value.re.is_finite() && total.value.im.is_finite()) {
        return Err(Failure::NotSettling(0.5 * (panels[0].a + panels[0].b)));
    }
    Ok(Integral { value: total.value, error })
}

/// The 15 samples of one piece and what they say.
#[inline(never)]
fn panel(a: f64, b: f64, sample: &mut dyn FnMut(f64) -> Option<Sample>) -> Result<Panel, Failure> {
    let table = &*TABLE;
    let (mid, half) = (0.5 * (a + b), 0.5 * (b - a));
    let zero = Complex::new(0.0, 0.0);
    let mut values = [zero; POINTS];
    let (mut noise, mut size, mut holes, mut hole) = (0.0, 0.0, 0, None);
    for i in 0..POINTS {
        let x = mid + half * table.x[i];
        let s = sample(x).ok_or(Failure::Stopped)?;
        if known(s) {
            values[i] = s.value;
            noise += table.kronrod[i] * s.error;
            size += table.kronrod[i] * s.value.abs();
        } else {
            holes += 1;
            hole = hole.or(Some(x));
        }
    }
    let rounding = 50.0 * f64::EPSILON * size;
    let noise = noise + rounding;
    let mut panel = Panel { a, b, value: zero, error: 0.0, noise: noise * half, size: size * half, hole };
    if let Some(at) = hole {
        // At a piece this narrow, a point or two with no value are the singularity: their
        // share is bounded by the values beside them. In a wide one, one point (a removable
        // one, 0/0) is stepped around by halving, and more are where the integrand has none.
        if panel.narrow() && holes < 4 {
            let most = values.iter().fold(0.0_f64, |most, v| most.max(v.abs()));
            panel.error = 100.0 * most * (b - a);
            panel.hole = None;
        } else if holes > 1 || !panel.splits() {
            return Err(Failure::Undefined(at));
        } else {
            panel.error = f64::INFINITY;
            return Ok(panel);
        }
    }
    let weighted =
        |weights: &[f64; POINTS]| (0..POINTS).fold(zero, |sum, i| sum + scaled(values[i], weights[i]));
    let kronrod = weighted(&table.kronrod);
    let gauss = weighted(&table.gauss);
    panel.value = scaled(kronrod, half);
    let mut head = 0.0_f64;
    let mut tail = 0.0_f64;
    let mut ends = [zero; 2];
    for k in 0..POINTS {
        let c =
            (0..POINTS).fold(zero, |sum, i| sum + scaled(values[i], table.kronrod[i] * table.basis[k][i]));
        let at_one = scaled(c, table.end[k]);
        ends[1] = ends[1] + at_one;
        ends[0] = if k % 2 == 0 { ends[0] + at_one } else { ends[0] - at_one };
        if k > 0 {
            head = head.max(c.abs());
        }
        if k >= HIGH {
            tail = tail.max(c.abs());
        }
    }
    let difference = (kronrod - gauss).abs();
    if difference > noise {
        panel.error = 50.0 * difference * half;
    }
    if tail > 10.0 * rounding && tail > 1e-5 * head {
        // (in a narrow piece it is the singularity that the errors are as large as)
        if tail > 10.0 * noise || panel.narrow() {
            let mean = scaled(kronrod, 0.5);
            let variation: f64 = (0..POINTS).map(|i| table.kronrod[i] * (values[i] - mean).abs()).sum();
            panel.error = panel.error.max(100.0 * variation * half);
        } else {
            // the samples' own errors could explain it, and halving may not help
            panel.noise += 30.0 * tail * half;
        }
    }
    let gap = (1.0 - NODES[0]) * half;
    for (end, extrapolated) in [a, b].into_iter().zip(ends) {
        let s = sample(end).ok_or(Failure::Stopped)?;
        // an end with no value (1/√t at 0) has nothing to compare
        if known(s) {
            let off = (s.value - extrapolated).abs();
            if off > 10.0 * (noise + s.error) {
                panel.error += gap * off;
            }
        }
    }
    Ok(panel)
}

fn known(s: Sample) -> bool {
    s.value.re.is_finite() && s.value.im.is_finite() && s.error.is_finite()
}

fn scaled(z: Complex, by: f64) -> Complex {
    Complex::new(z.re * by, z.im * by)
}

/// How finely the first pieces cut a range: many where the integral is all there is to
/// work out, fewer where each sample is itself an integral, or the integral is inside one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fineness {
    Fine,
    Medium,
    Coarse,
}

impl Fineness {
    /// How many equal parts, the lowest and highest power of two, and the pieces between two.
    fn shape(self) -> (i32, i32, i32, i32) {
        match self {
            Fineness::Fine => (64, -4, 40, 4),
            Fineness::Medium => (16, -4, 30, 1),
            Fineness::Coarse => (4, -2, 20, 1),
        }
    }

    /// Distances at every scale: each power of two, and the points between it and the next.
    pub(crate) fn scales(self) -> impl Iterator<Item = f64> {
        let (_, lowest, highest, per_octave) = self.shape();
        (lowest..=highest).flat_map(move |k| {
            (0..per_octave).map(move |part| 2f64.powi(k) * (1.0 + f64::from(part) / f64::from(per_octave)))
        })
    }
}

/// Where the first pieces of [lo, hi] end (both finite, lo < hi): equal parts, 0, and on each
/// side of 0 every scale, so that what happens at any scale near 0 is sampled however wide the
/// range is.
pub(crate) fn breakpoints(lo: f64, hi: f64, fineness: Fineness) -> Vec<f64> {
    let equal = fineness.shape().0;
    let mut points = vec![lo, hi, 0.0];
    for i in 1..equal {
        // not lo + (hi - lo)*i/n, which overflows for the widest ranges
        let part = f64::from(i) / f64::from(equal);
        points.push(lo * (1.0 - part) + hi * part);
    }
    for at in fineness.scales() {
        points.push(at);
        points.push(-at);
    }
    ordered(points, lo, hi)
}

/// The points of `points` inside [lo, hi], ascending, each once.
pub(crate) fn ordered(mut points: Vec<f64>, lo: f64, hi: f64) -> Vec<f64> {
    points.retain(|p| *p >= lo && *p <= hi);
    points.sort_by(f64::total_cmp);
    points.dedup();
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> Result<Integral, Failure> {
        let points = breakpoints(lo, hi, Fineness::Fine);
        let mut left = 1_000_000;
        integrate(&points, &mut |x| {
            left -= 1;
            (left > 0).then(|| Sample { value: Complex::new(f(x), 0.0), error: f64::EPSILON * f(x).abs() })
        })
    }

    /// The value is within its error of the truth, and the error leaves `digits` of it.
    fn close(lo: f64, hi: f64, f: impl Fn(f64) -> f64, exact: f64, digits: i32) {
        let found = run(lo, hi, f).unwrap_or_else(|e| panic!("{e:?} for {exact}"));
        let off = (found.value.re - exact).abs();
        let ulps = 4.0 * f64::EPSILON * exact.abs();
        assert!(off <= found.error + ulps, "{} is {off} from {exact}, error {}", found.value.re, found.error);
        assert!(
            found.error <= 10f64.powi(-digits) * exact.abs().max(1.0),
            "error {} for {exact}",
            found.error
        );
    }

    #[test]
    fn the_rules_are_exact_to_their_degrees() {
        let table = table();
        for degree in 0..=22 {
            let exact = if degree % 2 == 0 { 2.0 / f64::from(degree + 1) } else { 0.0 };
            let with = |w: &[f64; POINTS]| (0..POINTS).map(|i| w[i] * table.x[i].powi(degree)).sum::<f64>();
            assert!((with(&table.kronrod) - exact).abs() < 1e-14, "Kronrod, x^{degree}");
            if degree <= 13 {
                assert!((with(&table.gauss) - exact).abs() < 1e-14, "Gauss, x^{degree}");
            }
        }
    }

    #[test]
    fn the_polynomials_are_orthonormal_and_reach_the_end() {
        let table = table();
        for j in 0..POINTS {
            for k in 0..POINTS {
                let dot: f64 =
                    (0..POINTS).map(|i| table.kronrod[i] * table.basis[j][i] * table.basis[k][i]).sum();
                assert!((dot - f64::from(u8::from(j == k))).abs() < 1e-10, "{j}, {k}: {dot}");
            }
        }
        // x^3 at the ends, from its coefficients
        for (end, sign) in [(1.0, false), (-1.0, true)] {
            let value: f64 = (0..POINTS)
                .map(|k| {
                    let c: f64 =
                        (0..POINTS).map(|i| table.kronrod[i] * table.basis[k][i] * table.x[i].powi(3)).sum();
                    c * table.end[k] * if sign && k % 2 == 1 { -1.0 } else { 1.0 }
                })
                .sum();
            assert!((value - end).abs() < 1e-10, "{value}");
        }
    }

    #[test]
    fn smooth_integrals_have_all_their_digits() {
        close(0.0, 3.0, |t| t * t, 9.0, 12);
        close(0.0, 1.0, f64::exp, std::f64::consts::E - 1.0, 12);
        close(0.0, 50.0, |t| t.cos(), 50f64.sin(), 11);
        close(-1.0, 1.0, |t| 1.0 / (t * t + 1e-4), 200.0 * 100f64.atan(), 11);
    }

    #[test]
    fn a_narrow_peak_in_a_wide_range_is_found() {
        let half = 0.5 * std::f64::consts::PI.sqrt();
        for hi in [10.0, 1000.0, 1e6, 1e12] {
            close(0.0, hi, |t| (-t * t).exp(), half, 11);
        }
        close(0.0, 1000.0, |t| (-(t - 700.0) * (t - 700.0)).exp(), 2.0 * half, 11);
    }

    #[test]
    fn kinks_and_jumps_wherever_they_are() {
        // 97 places, some of them in the gap between a piece's end and its first point
        for i in 1..98 {
            let c = f64::from(i) / 98.0 + 1e-5;
            let jump = |t: f64| if t < c { 0.0 } else { 1.0 };
            close(0.0, 1.0, jump, 1.0 - c, 9);
            close(0.0, 1.0, |t| (t - c).abs(), 0.5 * (c * c + (1.0 - c) * (1.0 - c)), 9);
        }
        for c in [0.5 + 1e-9, 0.500_01, 1.0 / 64.0 + 1e-12] {
            close(-1.0, 2.0, |t| if t < c { -1.0 } else { 1.0 }, 1.0 - 2.0 * c, 9);
        }
    }

    #[test]
    fn integrable_singularities_keep_the_digits_they_can() {
        close(0.0, 1.0, |t| t.sqrt().recip(), 2.0, 9);
        close(0.0, 1.0, f64::ln, -1.0, 9);
        close(0.0, 1.0, |t| t.powf(-0.9), 10.0, 6);
        let exact = 2.0 * (0.3f64.sqrt() + 0.7f64.sqrt());
        close(0.0, 1.0, |t| (t - 0.3).abs().sqrt().recip(), exact, 3);
    }

    #[test]
    fn what_diverges_does_not_settle() {
        for (lo, hi) in [(-1.0, 1.0), (-1.0, 2.0), (0.0, 1.0)] {
            let found = run(lo, hi, |t| 1.0 / t);
            assert!(matches!(found, Err(Failure::NotSettling(_) | Failure::Undefined(_))), "{found:?}");
        }
        assert!(run(-1.0, 1.0, |t| 1.0 / (t * t)).is_err());
        assert!(run(0.0, 1.0, |t| t.powf(-0.999)).is_err());
        assert!(run(0.0, 0.5, |t| 1.0 / (t * t.ln())).is_err());
    }

    #[test]
    fn where_there_is_no_value_it_says_so() {
        assert!(matches!(run(-1.0, 1.0, f64::sqrt), Err(Failure::Undefined(_))));
        // one removable point is stepped around
        close(-1.0, 1.0, |t| t.sin() / t, 1.892_166_140_734_366, 11);
    }

    #[test]
    fn nothing_but_zeros_shows_nothing() {
        assert_eq!(run(0.0, 1.0, |_| 0.0), Err(Failure::AllZero));
        // a spike the first pieces miss altogether
        assert_eq!(
            run(0.0, 1e6, |t| (-1e4 * (t - 12_345.678) * (t - 12_345.678)).exp()),
            Err(Failure::AllZero)
        );
    }

    #[test]
    fn an_odd_function_over_a_symmetric_range_cancels_to_nothing() {
        let found = run(-1.0, 1.0, f64::sin).expect("settles");
        assert!(found.value.re.abs() <= found.error && found.error < 1e-12, "{found:?}");
    }

    #[test]
    fn what_is_too_fast_to_follow_is_refused() {
        assert!(run(0.0, 1.0, |t| (1e9 * t).sin()).is_err());
    }

    #[test]
    fn the_first_pieces_are_ordered_and_reach_every_scale() {
        for fineness in [Fineness::Fine, Fineness::Medium, Fineness::Coarse] {
            let points = breakpoints(-3.0, 1e6, fineness);
            assert_eq!((points[0], points[points.len() - 1]), (-3.0, 1e6));
            assert!(points.windows(2).all(|w| w[0] < w[1]));
            assert!([0.0, 1.0, -1.0, 1024.0].iter().all(|p| points.contains(p)));
        }
        // the widest range doesn't overflow
        assert!(breakpoints(-1e308, 1e308, Fineness::Fine).iter().all(|p| p.is_finite()));
    }
}
