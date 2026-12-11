//! What kind of drawing a plot is (its style, R3d), the kinds' names and their costs.
//! Moved out of plot.rs to keep it under the length cap.

use mathcore::{DUAL_COST, VIEW_STEPS};

use super::{
    CONTOUR_SAMPLES, CURVE_SAMPLES, FIELD_SAMPLES, GRADIENT_SAMPLES, SURFACE_SAMPLES, TANGENT_SAMPLES,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlotKind {
    /// `y = x^2`, `x = y^2`, `z = sin(x)`, `y = 3`
    Curve,
    /// `z = f(x, y)` as a shaded surface (3D only), in its colour, or coloured by height
    /// (blue at the bottom of the box to yellow at the top) when `colormap`.
    Surface { colormap: bool },
    /// Level curves f(x, y) = c, at every multiple of `interval` (`None` = automatic), and
    /// the level `bold` drawn bold (`contour bold 0`; `None`: none). In 3D each curve
    /// floats at its height c. A hessdet is D's contours (R3d: an operation, not a kind).
    Contour { interval: Option<f64>, bold: Option<f64> },
    /// `(cos(t), sin(t), t/4) for t from 0 to 2*pi`: a point for each t. Drawn in 3D, and
    /// in a 2D plane when it lies flat in it.
    Parametric,
    /// `(1, 2, 3)` or `(a, b)` (z = 0): a list with no t in it is a point, drawn as a dot in
    /// 3D, and in a 2D view only if it lies in that plane. It can be dragged.
    Point,
    /// `tangent z = x^2 + y^2 at (1, 2)`: a patch of the tangent plane around the point, and
    /// a dot there (3D only).
    Tangent,
    /// `gradient z = x^2 + y^2`: arrows of ∇f = (∂f/∂x, ∂f/∂y) on a grid, in the 2D view
    /// of the inputs and on the 3D box's floor. Scaled to |∇f| (the longest one grid space
    /// long), or all the same length when `normed`.
    Gradient { normed: bool },
    /// `critical points` under `z = f(x, y)`: dots where ∇f = 0 in the view, each labelled
    /// max, min or saddle (docs/design/critical-points.md). The search runs when the mesh is
    /// built, over the region drawn.
    Critical,
    /// `extrema on x^2 + y^2 = 1` under `z = f(x, y)`: the constraint curve and a dot at each
    /// maximum or minimum of f on it (docs/design/constrained-extrema.md). Built by
    /// `Plot::extrema`, never `Plot::new`.
    Extrema,
    /// `from (1, 0)` under `x' = y, y' = -x`: the solution of an ODE from a point, stepped
    /// (Step 5b, docs/design/odes.md). In the xy view for one equation or two variables;
    /// in 3D always.
    Solution,
    /// `arrows` under `x' = y, y' = -x`: the system's field F(x, y) as arrows on a grid
    /// (Step 5c), scaled to |F| (the longest one grid space long), or all the same length
    /// when `normed`. In the xy view, and at z = 0 in 3D, where its solutions lie.
    Arrows { normed: bool },
    /// `slopes` under `y' = x - y`: the field's direction as short segments of one length
    /// on a grid (Step 5c): a course's slope field, or a system's direction field.
    Slopes,
    /// `particles` under a system: many particles moving with the system, stepped on the
    /// GPU each frame (Step 5e3). No mesh: the viewport runs it as a flow.
    Particles,
    /// `arrow` or `arrow from Q` under a point or vector (Step 9c): an arrow from the origin
    /// (or Q). A point's other drawing is `Point`: a dot.
    Arrow,
    /// `plot` under a 2×2 matrix (Step 9e): the grid moved by it over the grey one, and where
    /// î and ĵ land.
    Grid,
    /// `morph s` under a 2×2 matrix (Step 9e): the grid at (1 − s)I + sA.
    Morph,
    /// `eigen` under a 2×2 matrix (Step 9f): its real eigenvector lines, each with its λ.
    Eigen,
}

impl PlotKind {
    /// Every kind's name, as commands and the UI write it (`Plot::NAMES` adds the
    /// operations' names, which since R3d are no kinds').
    pub const NAMES: [&str; 17] = [
        "curve",
        "surface",
        "contour",
        "parametric",
        "tangent",
        "point",
        "gradient",
        "critical",
        "extrema",
        "solution",
        "arrows",
        "slopes",
        "particles",
        "arrow",
        "grid",
        "morph",
        "eigen",
    ];

    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            PlotKind::Curve => "curve",
            PlotKind::Surface { .. } => "surface",
            PlotKind::Contour { .. } => "contour",
            PlotKind::Parametric => "parametric",
            PlotKind::Point => "point",
            PlotKind::Tangent => "tangent",
            PlotKind::Gradient { .. } => "gradient",
            PlotKind::Critical => "critical",
            PlotKind::Extrema => "extrema",
            PlotKind::Solution => "solution",
            PlotKind::Arrows { .. } => "arrows",
            PlotKind::Slopes => "slopes",
            PlotKind::Particles => "particles",
            PlotKind::Arrow => "arrow",
            PlotKind::Grid => "grid",
            PlotKind::Morph => "morph",
            PlotKind::Eigen => "eigen",
        }
    }

    /// How many evaluations drawing this kind of plot takes: one per point, a gradient's
    /// dual-number passes counted at `DUAL_COST` each.
    #[must_use]
    pub fn points(&self) -> usize {
        match self {
            PlotKind::Curve | PlotKind::Parametric => 2 * CURVE_SAMPLES - 1,
            // a matrix's lines are a few hundred segments, built from numbers
            PlotKind::Point | PlotKind::Arrow | PlotKind::Grid | PlotKind::Morph | PlotKind::Eigen => 1,
            PlotKind::Surface { .. } => SURFACE_SAMPLES * SURFACE_SAMPLES,
            PlotKind::Contour { .. } => CONTOUR_SAMPLES * CONTOUR_SAMPLES,
            PlotKind::Tangent => TANGENT_SAMPLES * TANGENT_SAMPLES,
            // two dual-number passes per arrow (D1), each worth DUAL_COST evaluations
            PlotKind::Gradient { .. } => 2 * DUAL_COST as usize * GRADIENT_SAMPLES * GRADIENT_SAMPLES,
            // one equation across the view at most; `Plot::solution` checks each solution's
            // own steps times its method's stages
            PlotKind::Solution => 2 * VIEW_STEPS,
            PlotKind::Arrows { .. } | PlotKind::Slopes => FIELD_SAMPLES * FIELD_SAMPLES,
            // stepped on the GPU, never sampled on the CPU
            // Critical, Extrema: `Plot::new` and `Plot::extrema` check the search
            PlotKind::Particles | PlotKind::Critical | PlotKind::Extrema => 0,
        }
    }

    /// The numbers of input variables this kind of plot can show (none for a parametric
    /// curve, a tangent plane or a hessdet: none is made by `Plot::new`).
    pub(super) fn allowed_inputs(&self) -> &'static [usize] {
        match self {
            PlotKind::Curve => &[0, 1],
            PlotKind::Surface { .. }
            | PlotKind::Contour { .. }
            | PlotKind::Gradient { .. }
            | PlotKind::Critical => &[2],
            PlotKind::Parametric
            | PlotKind::Point
            | PlotKind::Tangent
            | PlotKind::Extrema
            | PlotKind::Solution
            | PlotKind::Arrows { .. }
            | PlotKind::Slopes
            | PlotKind::Particles
            | PlotKind::Arrow
            | PlotKind::Grid
            | PlotKind::Morph
            | PlotKind::Eigen => &[],
        }
    }
}
