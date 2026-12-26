//! A float search's points against the proof of every zero in its ranges (`cas/certify/
//! plane.rs`, docs/design/confidence.md, "V2 as built"): what the critical points and the
//! equilibria in the plane both do with their searches.

use crate::cas::certify::plane::zeros_in;
use crate::exact::{Interval, Rational};
use crate::lang::cause::Cause;
use crate::lang::expr::{Expr, rounded_to_six};
use crate::lang::verdict::{CantTell, Coverage};
use crate::numeric::find_critical::MERGE;

/// What the proof says of a search's points: the zeros it missed, and whether the two
/// together are all there are.
pub(crate) struct Proven {
    pub missed: Vec<[f64; 2]>,
    pub coverage: Coverage,
}

/// Proves where `f` = 0 in `x` × `y` (where `domain`, if given, has a value) and holds
/// `found`, a search's points, against it. `All` only when every listed point is a proven
/// zero, one each; a zero the search missed is given in `missed`.
#[must_use]
pub(crate) fn prove(
    f: [&Expr; 2],
    names: [&str; 2],
    domain: Option<&Expr>,
    x: (f64, f64),
    y: (f64, f64),
    found: &[[f64; 2]],
) -> Proven {
    match boxes(f, names, domain, [x, y], found) {
        Ok(boxes) => held(&boxes, found, (x.1 - x.0).max(y.1 - y.0)),
        Err(why) => Proven { missed: Vec::new(), coverage: Coverage::Some(why) },
    }
}

/// The proven zeros' boxes, their ends as floats.
fn boxes(
    f: [&Expr; 2],
    names: [&str; 2],
    domain: Option<&Expr>,
    ranges: [(f64, f64); 2],
    found: &[[f64; 2]],
) -> Result<Vec<[(f64, f64); 2]>, CantTell> {
    let interval = |lo: f64, hi: f64| {
        Rational::from_f64(lo)
            .zip(Rational::from_f64(hi))
            .and_then(|(lo, hi)| Interval::new(lo, hi))
            .ok_or_else(|| CantTell::from(Cause::RangeEndsNotProvable))
    };
    let [x, y] = ranges;
    let inner = [interval(x.0, x.1)?, interval(y.0, y.1)?];
    let shown = |r: (f64, f64)| interval(rounded_to_six(r.0), rounded_to_six(r.1));
    let outer = [shown(x)?, shown(y)?];
    let seeds: Vec<[Rational; 2]> =
        found.iter().filter_map(|p| Some([Rational::from_f64(p[0])?, Rational::from_f64(p[1])?])).collect();
    let boxes = zeros_in(f, names, domain, &inner, &outer, &seeds)?;
    Ok(boxes.iter().map(|b| [0, 1].map(|i| (b[i].lo().to_f64(), b[i].hi().to_f64()))).collect())
}

/// Pairs the search's points with the boxes: a point is a box's when it is within `side`'s
/// merging distance of it.
fn held(boxes: &[[(f64, f64); 2]], found: &[[f64; 2]], side: f64) -> Proven {
    let near = MERGE * side;
    let holds =
        |b: &[(f64, f64); 2], p: [f64; 2]| (0..2).all(|i| b[i].0 - near <= p[i] && p[i] <= b[i].1 + near);
    let mut taken = vec![false; boxes.len()];
    let mut all = true;
    for &p in found {
        match (0..boxes.len()).find(|&i| !taken[i] && holds(&boxes[i], p)) {
            Some(i) => taken[i] = true,
            None => all = false,
        }
    }
    let size = side.abs().max(1.0);
    let snap = |v: f64| if v.abs() < 1e-9 * size { 0.0 } else { v };
    let missed = boxes
        .iter()
        .zip(taken)
        .filter(|&(_, taken)| !taken)
        .map(|(b, _)| [0, 1].map(|i| snap(0.5 * (b[i].0 + b[i].1))))
        .collect();
    let coverage = if all { Coverage::All } else { Coverage::Some(Cause::UnprovenPointListed.into()) };
    Proven { missed, coverage }
}
