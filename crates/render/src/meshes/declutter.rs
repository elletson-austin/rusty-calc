//! Where the names beside dots go, so they don't print over each other. Pure, and decided by
//! where the anchors land on screen: the same view gives the same places at every frame.
//!
//! The first label keeps its place, above and left of its dot; each next one takes the first
//! of the four corners that is clear of those placed, and is left out when none is (the
//! display column still lists it). A label's size is estimated from its length.

use super::{Label, Place};
use mathcore::Point;

/// Which corner of its anchor a `Place::AboveLeft` label is written at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    AboveLeft,
    AboveRight,
    BelowLeft,
    BelowRight,
}

impl Corner {
    /// In the order they're tried.
    const ALL: [Corner; 4] = [Corner::AboveLeft, Corner::AboveRight, Corner::BelowLeft, Corner::BelowRight];

    /// Whether the text ends at the anchor (else it starts there).
    #[must_use]
    pub fn is_left(self) -> bool {
        matches!(self, Corner::AboveLeft | Corner::BelowLeft)
    }

    /// The text's middle, in points below the anchor.
    #[must_use]
    pub fn down(self) -> f64 {
        match self {
            Corner::AboveLeft | Corner::AboveRight => -RISE,
            Corner::BelowLeft | Corner::BelowRight => RISE,
        }
    }
}

/// From the anchor to the middle of the text, up or down, in points.
const RISE: f64 = 14.0;
/// A character's width and a line's height at the labels' size, in points (rounded up).
const CHARACTER: f64 = 7.0;
const HEIGHT: f64 = 15.0;

/// The box of a label at `corner` of `at`: left, top, right, bottom.
fn boxed(at: (f64, f64), characters: usize, corner: Corner) -> [f64; 4] {
    let width = CHARACTER * characters as f64;
    let left = if corner.is_left() { at.0 - width } else { at.0 };
    let top = at.1 + corner.down() - HEIGHT / 2.0;
    [left, top, left + width, top + HEIGHT]
}

fn overlap(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Each label's corner, in order: `None` for one to leave out. Only `Place::AboveLeft`
/// labels in view are placed; any other gets `AboveLeft`, which nothing reads. `screen` is
/// where an anchor lands, and `size` the view's.
#[must_use]
pub fn label_corners(
    labels: &[&Label],
    screen: impl Fn(Point) -> Option<(f64, f64)>,
    size: (f64, f64),
) -> Vec<Option<Corner>> {
    let mut placed: Vec<[f64; 4]> = Vec::new();
    labels
        .iter()
        .map(|label| {
            let at = (label.place == Place::AboveLeft).then(|| screen(label.anchor)).flatten();
            let in_view =
                |p: &(f64, f64)| (-0.5..=size.0 + 0.5).contains(&p.0) && (-0.5..=size.1 + 0.5).contains(&p.1);
            let Some(at) = at.filter(in_view) else { return Some(Corner::AboveLeft) };
            let characters = label.text.chars().count();
            let (corner, area) = Corner::ALL
                .into_iter()
                .map(|corner| (corner, boxed(at, characters, corner)))
                .find(|(_, area)| placed.iter().all(|other| !overlap(area, other)))?;
            placed.push(area);
            Some(corner)
        })
        .collect()
}
