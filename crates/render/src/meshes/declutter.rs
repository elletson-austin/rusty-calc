//! Where the names beside dots go, so they don't print over each other, over a dot or over
//! the grid's numbers. Pure, and decided by where the anchors land on screen: the same view
//! gives the same places at every frame.
//!
//! The names are placed in order, each at the first corner of its dot that is clear: of the
//! names placed, the dots and the axis numbers, at the dot's own corners first and then a
//! line further out; else over a number (it has a halo), else over a dot, and is left out
//! only when all four of the near corners have a name (the display column still lists it).
//! Two names keep `GAP` points apart along the line, so they don't read as one.
//! The hovered curve's marks (`Place::Mark`) are placed after all the names, so hovering
//! never moves a name; a mark stays inside the view where it can.
//! A name's width is the caller's (the view measures the text); an axis number's is
//! estimated from its length.

use super::grid::CHAR_POINTS;
use super::{Label, Place};
use mathcore::Point;

/// Which corner of its anchor a `Place::AboveLeft` label is written at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    AboveLeft,
    AboveRight,
    BelowLeft,
    BelowRight,
    /// The same four, a line further from the dot.
    HigherLeft,
    HigherRight,
    LowerLeft,
    LowerRight,
}

impl Corner {
    /// The dot's own corners, in the order they're tried for a name.
    const NEAR: [Corner; 4] = [Corner::AboveLeft, Corner::AboveRight, Corner::BelowLeft, Corner::BelowRight];
    /// A line further out, tried when none of those is clear of everything.
    const FAR: [Corner; 4] = [Corner::HigherLeft, Corner::HigherRight, Corner::LowerLeft, Corner::LowerRight];
    /// The same for a mark, which is written to the right where it can be.
    const MARK_NEAR: [Corner; 4] =
        [Corner::AboveRight, Corner::AboveLeft, Corner::BelowRight, Corner::BelowLeft];
    const MARK_FAR: [Corner; 4] =
        [Corner::HigherRight, Corner::HigherLeft, Corner::LowerRight, Corner::LowerLeft];

    /// Whether the text ends at the anchor (else it starts there).
    #[must_use]
    pub fn is_left(self) -> bool {
        matches!(self, Corner::AboveLeft | Corner::BelowLeft | Corner::HigherLeft | Corner::LowerLeft)
    }

    /// The text's middle, in points below the anchor.
    #[must_use]
    pub fn down(self) -> f64 {
        match self {
            Corner::AboveLeft | Corner::AboveRight => -RISE,
            Corner::BelowLeft | Corner::BelowRight => RISE,
            Corner::HigherLeft | Corner::HigherRight => -FAR_RISE,
            Corner::LowerLeft | Corner::LowerRight => FAR_RISE,
        }
    }
}

/// From the anchor to the middle of the text, up or down, in points.
const RISE: f64 = 14.0;
/// The same for a far corner: a line's height further.
const FAR_RISE: f64 = RISE + HEIGHT + 1.0;
/// A line's height at the names' size, in points (rounded up).
const HEIGHT: f64 = 15.0;
/// The least room between two names side by side, in points.
const GAP: f64 = 4.0;
/// A dot's radius as it's drawn, its rim included, in points.
const DOT: f64 = 5.75;
/// The most dots the names keep off (an orbit may have thousands).
const MAX_DOTS_AVOIDED: usize = 500;

/// Where the text of an axis number goes, as (left, top): `Place::AxisH` below the axis at
/// its anchor, or above it when that runs off the bottom; `Place::AxisV` left of the axis, or
/// right of it when that runs off the left; on the view's edge when the axis is off the view.
/// `at` is where the anchor lands, `text` the text's size and `view` the view's. `None` for a
/// label that is no axis number, or whose anchor is out of view along its axis.
#[must_use]
pub fn number_position(
    place: Place,
    at: (f64, f64),
    text: (f64, f64),
    view: (f64, f64),
) -> Option<(f64, f64)> {
    let kept = |v: f64, size: f64, extent: f64| v.clamp(2.0, (extent - 2.0 - size).max(2.0));
    match place {
        Place::AxisH => (0.0..=view.0).contains(&at.0).then(|| {
            let below = at.1 + 3.0;
            let top = if below + text.1 > view.1 - 2.0 { at.1 - 3.0 - text.1 } else { below };
            (at.0 - text.0 / 2.0, kept(top, text.1, view.1))
        }),
        Place::AxisV => (0.0..=view.1).contains(&at.1).then(|| {
            let left = at.0 - 4.0 - text.0;
            let left = if left < 2.0 { at.0 + 4.0 } else { left };
            (kept(left, text.0, view.0), at.1 - text.1 / 2.0)
        }),
        Place::AboveLeft | Place::Mark | Place::Dot | Place::OnLine | Place::Center | Place::Name => None,
    }
}

/// The box of a text `width` wide at `corner` of `at`: left, top, right, bottom.
fn boxed(at: (f64, f64), width: f64, corner: Corner) -> [f64; 4] {
    let left = if corner.is_left() { at.0 - width } else { at.0 };
    let top = at.1 + corner.down() - HEIGHT / 2.0;
    [left, top, left + width, top + HEIGHT]
}

fn overlap(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// What a text is kept off.
#[derive(Default)]
struct Taken {
    texts: Vec<[f64; 4]>,
    dots: Vec<[f64; 4]>,
    numbers: Vec<[f64; 4]>,
}

/// How much of `Taken` a corner must be clear of. The texts always count.
#[derive(Clone, Copy)]
enum Clear {
    All,
    Dots,
    Texts,
}

impl Taken {
    fn clear(&self, area: &[f64; 4], of: Clear) -> bool {
        let wide = [area[0] - GAP, area[1], area[2] + GAP, area[3]];
        let free = |list: &[[f64; 4]]| list.iter().all(|other| !overlap(area, other));
        self.texts.iter().all(|other| !overlap(&wide, other))
            && match of {
                Clear::All => free(&self.dots) && free(&self.numbers),
                Clear::Dots => free(&self.dots),
                Clear::Texts => true,
            }
    }

    /// The first of `tries` with a corner that `fits` and is clear enough, and takes it.
    fn place(
        &mut self,
        at: (f64, f64),
        width: f64,
        tries: &[([Corner; 4], Clear)],
        fits: impl Fn(&[f64; 4]) -> bool,
    ) -> Option<Corner> {
        let found = tries.iter().find_map(|&(corners, of)| {
            corners
                .into_iter()
                .map(|corner| (corner, boxed(at, width, corner)))
                .find(|(_, area)| fits(area) && self.clear(area, of))
        });
        let (corner, area) = found?;
        self.texts.push(area);
        Some(corner)
    }
}

/// Each label's corner, in order: `None` for one to leave out. Only `Place::AboveLeft`
/// and `Place::Mark` labels in view are placed; any other gets `AboveLeft`, which nothing
/// reads. `screen` is where an anchor lands, `width` how wide a placed label's text is in
/// points, and `size` the view's.
#[must_use]
pub fn label_corners(
    labels: &[&Label],
    screen: impl Fn(Point) -> Option<(f64, f64)>,
    width: impl Fn(&Label) -> f64,
    size: (f64, f64),
) -> Vec<Option<Corner>> {
    let in_view =
        |p: &(f64, f64)| (-0.5..=size.0 + 0.5).contains(&p.0) && (-0.5..=size.1 + 0.5).contains(&p.1);
    let dot = |at: (f64, f64)| [at.0 - DOT, at.1 - DOT, at.0 + DOT, at.1 + DOT];
    let mut taken = Taken::default();
    let mut mark_dots = Vec::new();
    for label in labels {
        let Some(at) = screen(label.anchor) else { continue };
        if label.place == Place::Dot && in_view(&at) && taken.dots.len() < MAX_DOTS_AVOIDED {
            taken.dots.push(dot(at));
        }
        if label.place == Place::Mark && in_view(&at) && mark_dots.len() < MAX_DOTS_AVOIDED {
            mark_dots.push(dot(at));
        }
        let text = (CHAR_POINTS * label.text.chars().count() as f64, HEIGHT);
        if let Some((left, top)) = number_position(label.place, at, text, size) {
            taken.numbers.push([left, top, left + text.0, top + text.1]);
        }
    }
    let mut corners = vec![Some(Corner::AboveLeft); labels.len()];
    let placed = |place: Place| {
        labels.iter().enumerate().filter(move |(_, label)| label.place == place).filter_map(|(i, label)| {
            let at = screen(label.anchor).filter(in_view)?;
            Some((i, at, width(label)))
        })
    };
    let names = [
        (Corner::NEAR, Clear::All),
        (Corner::FAR, Clear::All),
        (Corner::NEAR, Clear::Dots),
        (Corner::NEAR, Clear::Texts),
    ];
    for (i, at, width) in placed(Place::AboveLeft) {
        corners[i] = taken.place(at, width, &names, |_| true);
    }
    // the marks' own dots count only now, so they move no name
    taken.dots.append(&mut mark_dots);
    let marks = [
        (Corner::MARK_NEAR, Clear::All),
        (Corner::MARK_FAR, Clear::All),
        (Corner::MARK_NEAR, Clear::Dots),
        // further off and over a number before over a dot, which would hide the text
        (Corner::MARK_FAR, Clear::Dots),
        (Corner::MARK_NEAR, Clear::Texts),
    ];
    let inside = |a: &[f64; 4]| a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= size.0 && a[3] <= size.1;
    for (i, at, width) in placed(Place::Mark) {
        corners[i] = taken
            .place(at, width, &marks, inside)
            .or_else(|| taken.place(at, width, &[(Corner::MARK_NEAR, Clear::Texts)], |_| true));
    }
    corners
}
