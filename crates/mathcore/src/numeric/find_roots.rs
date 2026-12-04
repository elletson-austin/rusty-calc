//! Numeric real roots of f(x) = 0 over a range (Step 7c, docs/design/analysis.md): what
//! `solve` falls back on when its exact methods give up.
//!
//! Sample f on a fixed grid, then:
//!
//! - each sign change between two samples is bisected, and polished by Newton's method
//!   (the slope from dual numbers, `Compiled::eval_jvp`) while it stays inside the bracket;
//!   a "root" whose value didn't shrink is a pole or a jump (1/x, floor), and is dropped;
//! - a sample that is a local minimum of |f| with no sign change beside it may be a touching
//!   root (even multiplicity: xÂ²): the minimum of f is found where fâ€² changes sign, and kept
//!   when |f| there is zero to rounding. If f dips below zero between the samples, there
//!   were two simple roots in the interval, and each is bisected.
//!
//! Bounded: `SAMPLES` evaluations, `BISECTIONS` and `NEWTON_STEPS` per root, and at most
//! `MAX_ROOTS` roots kept. Approximate by nature: a root needs a sample either side of it,
//! so two roots closer than a grid step with no dip to show it, or a touching root of
//! f = xÂ² + 1e-12, can be missed or kept (that is what "approximate" in the answer says).

use crate::numeric::compile::Compiled;
use crate::numeric::grid::linspace;

/// Points at which f is sampled.
pub const SAMPLES: usize = 4001;
/// Most roots reported.
pub const MAX_ROOTS: usize = 50;
/// Halvings of a bracket: 2â»â¶â° of the grid step is past f64's resolution.
const BISECTIONS: usize = 60;
const NEWTON_STEPS: usize = 8;

/// The roots found, smallest first, and whether more than `MAX_ROOTS` were found.
#[derive(Debug, Clone, PartialEq)]
pub struct RootScan {
    pub roots: Vec<f64>,
    pub truncated: bool,
}

/// The real roots of the one-input `f` in `lo..=hi`. `None` if the range isn't a finite
/// interval (`lo < hi`).
#[must_use]
pub fn find_roots(f: &Compiled, lo: f64, hi: f64) -> Option<RootScan> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return None;
    }
    let xs = linspace(lo, hi, SAMPLES);
    let ys: Vec<f64> = xs.iter().map(|&x| f.eval(&[x])).collect();
    let mut found: Vec<f64> = Vec::new();
    for i in 0..xs.len() {
        if ys[i] == 0.0 {
            found.push(xs[i]);
        }
        if i + 1 < xs.len() && ys[i].is_finite() && ys[i + 1].is_finite() && ys[i] * ys[i + 1] < 0.0 {
            found.extend(sign_change(f, xs[i], xs[i + 1], ys[i], ys[i + 1]));
        }
        if i > 0 && i + 1 < xs.len() {
            found.extend(touching(f, [xs[i - 1], xs[i], xs[i + 1]], [ys[i - 1], ys[i], ys[i + 1]]));
        }
    }
    found.sort_by(f64::total_cmp);
    // the same root seen from both sides, a touching root and its neighbours
    found.dedup_by(|a, b| (*a - *b).abs() <= 1e-9 * (1.0 + b.abs()));
    let truncated = found.len() > MAX_ROOTS;
    found.truncate(MAX_ROOTS);
    Some(RootScan { roots: found, truncated })
}

/// The root in `[a, b]` where f goes from `fa` to `fb` (opposite signs): bisected, then
/// Newton-polished. `None` for a pole or jump, where |f| doesn't shrink toward the end.
fn sign_change(f: &Compiled, mut a: f64, mut b: f64, mut fa: f64, mut fb: f64) -> Option<f64> {
    let scale = fa.abs().max(fb.abs());
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (a + b);
        if mid <= a || mid >= b {
            break;
        }
        let fm = f.eval(&[mid]);
        if !fm.is_finite() {
            return None;
        }
        if fm == 0.0 {
            return Some(mid);
        }
        if (fm < 0.0) == (fa < 0.0) {
            (a, fa) = (mid, fm);
        } else {
            (b, fb) = (mid, fm);
        }
    }
    let (mut x, mut fx) = if fa.abs() <= fb.abs() { (a, fa) } else { (b, fb) };
    // a pole or a jump: the value at the end of the bracket didn't come down
    if fx.abs() > 1e-6 * scale {
        return None;
    }
    let (lo, hi) = (a, b);
    for _ in 0..NEWTON_STEPS {
        let (value, slope) = f.eval_jvp(&[x], &[1.0]);
        if !(slope.is_finite() && slope != 0.0) {
            break;
        }
        let next = x - value / slope;
        if !(lo..=hi).contains(&next) {
            break;
        }
        let fnext = f.eval(&[next]);
        if fnext.is_nan() || fnext.abs() >= fx.abs() {
            break;
        }
        (x, fx) = (next, fnext);
    }
    Some(x)
}

/// The roots near a sample that is a strict local minimum of |f| with the same sign either
/// side: a touching root (one), or two simple roots in a dip the grid stepped over.
/// `xs`/`ys` are the sample and its two neighbours.
fn touching(f: &Compiled, xs: [f64; 3], ys: [f64; 3]) -> Vec<f64> {
    let same_sign = ys.iter().all(|y| y.is_finite() && *y != 0.0)
        && (ys[0] < 0.0) == (ys[1] < 0.0)
        && (ys[2] < 0.0) == (ys[1] < 0.0);
    if !same_sign || ys[1].abs() > ys[0].abs() || ys[1].abs() > ys[2].abs() {
        return Vec::new();
    }
    // the extremum of f in the interval: where fâ€² changes sign
    let slope = |x: f64| f.eval_jvp(&[x], &[1.0]).1;
    let (mut a, mut b) = (xs[0], xs[2]);
    let (sa, sb) = (slope(a), slope(b));
    if !(sa.is_finite() && sb.is_finite() && sa * sb < 0.0) {
        return Vec::new();
    }
    let mut sa = sa;
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (a + b);
        if mid <= a || mid >= b {
            break;
        }
        let sm = slope(mid);
        if !sm.is_finite() {
            return Vec::new();
        }
        if (sm < 0.0) == (sa < 0.0) {
            (a, sa) = (mid, sm);
        } else {
            b = mid;
        }
    }
    let m = 0.5 * (a + b);
    let fm = f.eval(&[m]);
    let biggest = ys.iter().fold(0.0f64, |acc, y| acc.max(y.abs()));
    if !fm.is_finite() {
        return Vec::new();
    }
    if (fm < 0.0) != (ys[1] < 0.0) {
        // dipped through zero between the samples: a simple root on each side of m
        let left = sign_change(f, xs[0], m, ys[0], fm);
        let right = sign_change(f, m, xs[2], fm, ys[2]);
        return left.into_iter().chain(right).collect();
    }
    if fm.abs() <= 1e-10 * biggest { vec![m] } else { Vec::new() }
}
