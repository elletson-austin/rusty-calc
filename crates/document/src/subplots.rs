//! The ways a formula row can be drawn, as its "+" menu offers them (E4). Moved out of
//! actions.rs, which is over its length cap; `actions::subplot_choices` and `add_subplot`
//! decide which fit a row.

/// A way to draw a formula row, as its "+" menu offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subplot {
    Plot,
    Contour,
    Gradient,
    Tangent,
    Hessdet,
    /// Dots at the surface's critical points, labelled max, min or saddle
    /// (docs/design/critical-points.md).
    Critical,
    /// A differential equation's solution from a point (Step 5).
    From,
    Arrows,
    Slopes,
    /// Its particles, moving (Step 5e3).
    Particles,
    /// A point or vector as a labelled dot (Step 9c).
    Dot,
    /// A point or vector as an arrow from the origin (Step 9c): `arrow from Q` is written by hand.
    Arrow,
}

impl Subplot {
    pub const ALL: [Subplot; 12] = [
        Subplot::Plot,
        Subplot::Contour,
        Subplot::Gradient,
        Subplot::Tangent,
        Subplot::Hessdet,
        Subplot::Critical,
        Subplot::From,
        Subplot::Arrows,
        Subplot::Slopes,
        Subplot::Particles,
        Subplot::Dot,
        Subplot::Arrow,
    ];

    /// The menu's word for it, which is also how its line starts.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Subplot::Plot => "plot",
            Subplot::Contour => "contour",
            Subplot::Gradient => "gradient",
            Subplot::Tangent => "tangent",
            Subplot::Hessdet => "hessdet",
            Subplot::Critical => "critical points",
            Subplot::From => "from",
            Subplot::Arrows => "arrows",
            Subplot::Slopes => "slopes",
            Subplot::Particles => "particles",
            Subplot::Dot => "dot",
            Subplot::Arrow => "arrow",
        }
    }

    /// The lines that would draw a row this way, tried in order: a tangent starts at the
    /// origin, or at 1 where the origin doesn't work (`ln(x)`); a plane's point has two
    /// coordinates, a line's one.
    pub(crate) fn candidates(self) -> &'static [&'static str] {
        match self {
            Subplot::Plot => &["plot"],
            Subplot::Contour => &["contour"],
            Subplot::Gradient => &["gradient"],
            Subplot::Hessdet => &["hessdet"],
            Subplot::Critical => &["critical points"],
            // y(0) = 1 for one equation, (0, 1) for a system; y(0) = 1, y'(0) = 0 for
            // second order; a 3-variable system starts at (0, 1, 0) too
            Subplot::From => &["from (0, 1)", "from (0, 1, 0)"],
            // a second-order equation's field is in its phase plane (5d)
            Subplot::Arrows => &["arrows", "arrows phase"],
            Subplot::Slopes => &["slopes", "slopes phase"],
            Subplot::Particles => &["particles", "particles phase"],
            Subplot::Dot => &["dot"],
            Subplot::Arrow => &["arrow"],
            Subplot::Tangent => &["tangent at (0, 0)", "tangent at 0", "tangent at (1, 1)", "tangent at 1"],
        }
    }
}
