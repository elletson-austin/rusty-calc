//! Guards the "+" menu writes on a line, so what the drawing depends on is on the line
//! (decision 3). A tangent plane's (R3d3, decision 4): a tangent is the whole plane, and the
//! line that makes one writes guards around its point, `{-3 <= x <= 5}{-2 <= y <= 6}`, so it
//! looks like a patch and the guards can be edited or deleted. Dragging the point moves
//! the guards written around it. A search's (R3d5, the user's answer (D) to the audit):
//! `critical points` and `extrema on …` get the box's ranges of their inputs,
//! `{-10 <= x <= 10}{-10 <= y <= 10}`, and search there, not in the view. Moved out of
//! actions.rs, which is near its length cap.

use mathcore::{Axis, Tangent, split_restrictions, split_tangent_text};

use crate::document::{Document, ObjectId};
use crate::format::tidy;
use crate::reading::{Item, region_of};

/// How far a tangent plane's guards reach from its point, along each input: 4, a fifth of
/// the default box's side of 20 each way (the patch drawn before R3d3).
pub const TANGENT_GUARD: f64 = 4.0;

/// The guards the line that makes a tangent plane writes, one group per input of its
/// surface (y and z for x = f(y, z)), around the point written as `coords`: a coordinate
/// that's a number n gives `{n - H <= v <= n + H}` worked out; one written otherwise (`a`)
/// `{a - H <= v <= a + H}`, so a slider carries the patch. `None` for a tangent line: it's
/// drawn across the view, as it always was.
#[must_use]
pub(crate) fn guards(tangent: &Tangent, coords: &[&str]) -> Option<String> {
    let inputs = &tangent.surface.inputs;
    if inputs.len() != 2 || coords.len() != 2 {
        return None;
    }
    let h = tidy(TANGENT_GUARD);
    let group = |axis: &Axis, coord: &str| match coord.trim().parse::<f64>() {
        Ok(n) => format!("{{{} <= {axis} <= {}}}", tidy(n - TANGENT_GUARD), tidy(n + TANGENT_GUARD)),
        Err(_) => format!("{{{coord} - {h} <= {axis} <= {coord} + {h}}}"),
    };
    Some(inputs.iter().zip(coords).map(|(axis, coord)| group(axis, coord)).collect())
}

/// `doc` with the guards of the tangent plane line `id` draws written at its end (what the
/// "+" menu's `tangent` line gets); as it was for a tangent line. `None` if the guarded line
/// doesn't draw.
#[must_use]
pub(crate) fn with_guards(doc: Document, id: ObjectId) -> Option<Document> {
    let plot = doc.plot(id)?;
    let (Some(tangent), Some((_, coords))) = (plot.tangent_plane(), split_tangent_text(plot.text())) else {
        return Some(doc);
    };
    let Some(guards) = guards(tangent, &coords) else { return Some(doc) };
    let guarded = doc.with_line_text(id, &format!("{} {guards}", doc.line(id)?.text.trim()))?;
    matches!(guarded.reading_of(id)?.item, Item::Plot(_)).then_some(guarded)
}

/// `doc` with the guards of the search line `id` (`critical points`, `extrema on …`)
/// written at its end: the range `shown` has of each input of its surface (the view showing
/// when "+" was clicked: the 2D view's, or the 3D box's; the user, 2026-12-12),
/// `{-10 <= x <= 10}{-10 <= y <= 10}` in the default box (R3d5). `None` if the guarded
/// line doesn't draw.
#[must_use]
pub(crate) fn with_search_guards(doc: Document, id: ObjectId, shown: [(f64, f64); 3]) -> Option<Document> {
    let plot = doc.plot(id)?;
    // extrema: the surface they're found on; critical points: the surface itself
    let inputs = match plot.extrema_of() {
        Some(search) => search.inputs.to_vec(),
        None => plot.equation()?.inputs.clone(),
    };
    let guards: String = inputs
        .iter()
        .map(|axis| {
            let (lo, hi) = rounded_out(shown[axis.index()]);
            format!("{{{} <= {axis} <= {}}}", tidy(lo), tidy(hi))
        })
        .collect();
    let guarded = doc.with_line_text(id, &format!("{} {guards}", doc.line(id)?.text.trim()))?;
    matches!(guarded.reading_of(id)?.item, Item::Plot(_)).then_some(guarded)
}

/// A range widened to the next multiple, on each side, of a step a tenth of its width's
/// order of magnitude (a panned 2D view's (-13.27…, 12.84…) is (-14, 13)), so guards
/// written from it read short and cover at least what was shown. A range already on
/// such steps (the box's (-10, 10)) is kept.
fn rounded_out((lo, hi): (f64, f64)) -> (f64, f64) {
    let width = hi - lo;
    if !(width.is_finite() && width > 0.0) {
        return (lo, hi);
    }
    let step = 10f64.powf(width.log10().floor() - 1.0);
    // a hair of tolerance, so (-10, 10) isn't widened by a rounding error
    let snap = |x: f64, round: fn(f64) -> f64| {
        let steps = x / step;
        if (steps - steps.round()).abs() < 1e-9 { steps.round() * step } else { round(steps) * step }
    };
    (snap(lo, f64::floor), snap(hi, f64::ceil))
}

/// `region` (a line's `{…}` groups) after its tangent's point moved from `from` to `to`
/// along `axes`: each group `{lo <= v <= hi}` of numbers, v one of the axes, centered on
/// v's old coordinate, moves with it, keeping its width; every other group stays as it
/// was written. `None` if no group moved.
#[must_use]
pub(crate) fn recentered(region: &str, axes: &[Axis], from: &[f64], to: &[f64]) -> Option<String> {
    let mut moved = false;
    let mut groups = Vec::new();
    let mut rest = region.trim();
    while let Some(inner) = rest.strip_prefix('{') {
        let (group, after) = inner.split_once('}')?;
        let shifted = axes.iter().zip(from.iter().zip(to)).find_map(|(axis, (&old, &new))| {
            let (lo, hi) = numeric_range(group, *axis)?;
            let centered = ((lo + hi) / 2.0 - old).abs() <= 1e-9 * (1.0 + old.abs());
            centered.then(|| format!("{{{} <= {axis} <= {}}}", tidy(lo + new - old), tidy(hi + new - old)))
        });
        moved |= shifted.is_some();
        groups.push(shifted.unwrap_or_else(|| format!("{{{group}}}")));
        rest = after.trim_start();
    }
    (moved && rest.is_empty()).then(|| groups.join(""))
}

/// `doc` with line `id`'s guards `recentered`; as it was if none moved. `None` if the line
/// is gone.
#[must_use]
pub(crate) fn recenter_line(
    doc: &Document,
    id: ObjectId,
    axes: &[Axis],
    from: &[f64],
    to: &[f64],
) -> Option<Document> {
    let line = doc.line(id)?;
    let Some(region) = region_of(line).and_then(|region| recentered(region, axes, from, to)) else {
        return Some(doc.clone());
    };
    let bare = split_restrictions(line.text.trim()).0;
    doc.with_line_text(id, &format!("{bare} {region}"))
}

/// `lo <= v <= hi` (or with `≤`), both ends numbers and v `axis`: (lo, hi).
fn numeric_range(group: &str, axis: Axis) -> Option<(f64, f64)> {
    let group = group.replace('≤', "<=");
    let mut sides = group.split("<=").map(str::trim);
    let (lo, v, hi) = (sides.next()?, sides.next()?, sides.next()?);
    if sides.next().is_some() || v != axis.name() {
        return None;
    }
    Some((lo.parse().ok()?, hi.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_centered_on_the_old_point_moves_with_it() {
        let x = [Axis::X];
        assert_eq!(recentered("{0 <= x <= 2}", &x, &[1.0], &[5.0]).as_deref(), Some("{4 <= x <= 6}"));
        assert_eq!(recentered("{0 ≤ x ≤ 2} ", &x, &[1.0], &[5.0]).as_deref(), Some("{4 <= x <= 6}"));
        // not centered there, or around another axis, or not numbers: nothing moved
        assert_eq!(recentered("{0 <= x <= 2}", &x, &[1.5], &[5.0]), None);
        assert_eq!(recentered("{0 <= y <= 2}", &x, &[1.0], &[5.0]), None);
        assert_eq!(recentered("{a <= x <= 2}", &x, &[1.0], &[5.0]), None);
        assert_eq!(recentered("{0 <= x <= 1 <= 2}", &x, &[0.5], &[5.0]), None);
        // a group that doesn't move is kept as written beside one that does
        let xy = [Axis::X, Axis::Y];
        assert_eq!(
            recentered("{0 <= x <= 2}{y > 0}", &xy, &[1.0, 0.0], &[2.0, 0.0]).as_deref(),
            Some("{1 <= x <= 3}{y > 0}")
        );
        // something after the groups that isn't one: refused
        assert_eq!(recentered("{0 <= x <= 2} junk", &x, &[1.0], &[5.0]), None);
    }

    /// "Centered" allows rounding: 1e-9 of (1 + |the point|), no more.
    #[test]
    fn centered_allows_only_rounding() {
        let x = [Axis::X];
        let moved = |region: &str, old: f64| recentered(region, &x, &[old], &[old + 1.0]).is_some();
        assert!(moved("{999999 <= x <= 1000001.0001}", 1e6), "1e-4 off at 1e6 is rounding");
        assert!(!moved("{999999 <= x <= 1000001.01}", 1e6));
        assert!(moved("{-1 <= x <= 1.0000000002}", 0.0), "1e-10 off at 0 is rounding");
        assert!(!moved("{-1 <= x <= 1.00000001}", 0.0));
    }
}
