//! What kind of drawing a plot is (its style, R3d), the kinds' names and their costs.
//! Moved out of plot.rs to keep it under the length cap.

use mathcore::MAX_STEPS;

use super::{CONTOUR_SAMPLES, CURVE_SAMPLES, FIELD_SAMPLES, SURFACE_SAMPLES};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlotKind {
    /// `y = x^2`, `x = y^2`, `z = sin(x)`, `y = 3`. A tangent line is one (R3d3: an
    /// operation, not a kind).
    Curve,
    /// `z = f(x, y)` as a shaded surface (3D only), in its colour, or coloured by height
    /// (blue at the bottom of the box to yellow at the top) when `colormap`. A tangent plane
    /// is one, the whole plane unless its line guards it (R3d3).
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
    /// `from 1 steps 30` under a map `x -> cos(x)` (docs/design/maps.md): a dot at (k, x_k)
    /// for each value of the run. In the xy view, and at z = 0 in 3D.
    Orbit,
    /// `plot colormap` under `w = c^2 + 1`, c a grid in ℂ: each point's cell colored by w
    /// (maps.md).
    Domain,
    /// `arrows` under `x' = y, y' = -x`: the system's field F(x, y) as arrows on a grid
    /// (Step 5c), scaled to |F| (the longest one grid space long), or all the same length
    /// when `normed`. In the xy view, and at z = 0 in 3D, where its solutions lie. Also a
    /// vector field's (Step 9a), and a `gradient` line's: ∇f's, over its graph's inputs, on
    /// the 3D box's floor below its output (R3d2).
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
    /// `equilibria` under a system of two or three variables: a dot at each equilibrium, labelled by
    /// its type (docs/design/equilibria.md). Exact over the plane where F = 0 can be solved,
    /// else searched over the region drawn. Built by `Plot::equilibria`.
    Equilibria,
    /// `eigenvectors` under an `equilibria` line: the eigenvector lines through each
    /// equilibrium with real eigenvalues, unstable solid orange, stable dashed blue.
    Eigenvectors,
    /// `separatrices` under an `equilibria` line: the curves into and out of each saddle,
    /// unstable solid orange, stable dashed blue.
    Separatrices,
    /// `dots` under a `solve(…)` row: a dot at each root (docs/design/display.md). In the xy
    /// view. Built by `Plot::roots`.
    Roots,
}

impl PlotKind {
    /// Every kind's name, as commands and the UI write it (`Plot::NAMES` adds the
    /// operations' names, which since R3d are no kinds').
    pub const NAMES: [&str; 19] = [
        "curve",
        "surface",
        "contour",
        "parametric",
        "point",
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
        "equilibria",
        "eigenvectors",
        "separatrices",
        "dots",
    ];

    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            PlotKind::Curve => "curve",
            PlotKind::Surface { .. } => "surface",
            PlotKind::Contour { .. } => "contour",
            PlotKind::Parametric => "parametric",
            PlotKind::Point => "point",
            PlotKind::Critical => "critical",
            PlotKind::Extrema => "extrema",
            PlotKind::Solution => "solution",
            // a map's run is its recurrence's solution, and says so: no new reserved word
            PlotKind::Orbit => "solution",
            PlotKind::Domain => "coloring",
            PlotKind::Arrows { .. } => "arrows",
            PlotKind::Slopes => "slopes",
            PlotKind::Particles => "particles",
            PlotKind::Arrow => "arrow",
            PlotKind::Grid => "grid",
            PlotKind::Morph => "morph",
            PlotKind::Eigen => "eigen",
            PlotKind::Equilibria => "equilibria",
            PlotKind::Eigenvectors => "eigenvectors",
            PlotKind::Separatrices => "separatrices",
            PlotKind::Roots => "dots",
        }
    }

    /// dual-number passes counted at `DUAL_COST` each.
    #[must_use]
    pub fn points(&self) -> usize {
        match self {
            PlotKind::Curve | PlotKind::Parametric => 2 * CURVE_SAMPLES - 1,
            // a matrix's lines are a few hundred segments, built from numbers
            PlotKind::Point | PlotKind::Arrow | PlotKind::Grid | PlotKind::Morph | PlotKind::Eigen => 1,
            PlotKind::Surface { .. } => SURFACE_SAMPLES * SURFACE_SAMPLES,
            PlotKind::Contour { .. } => CONTOUR_SAMPLES * CONTOUR_SAMPLES,
            // the most a solution steps each way; `Plot::solution` checks each solution's
            // own steps times its method's stages
            PlotKind::Solution => 2 * MAX_STEPS,
            PlotKind::Arrows { .. } | PlotKind::Slopes => FIELD_SAMPLES * FIELD_SAMPLES,
            // stepped on the GPU, never sampled on the CPU
            // Critical, Extrema: `Plot::new` and `Plot::extrema` check the search
            // Roots: the call's own limits
            PlotKind::Particles
            | PlotKind::Roots
            | PlotKind::Critical
            | PlotKind::Extrema
            // `Plot::orbit` checks each run's own steps
            | PlotKind::Orbit
            | PlotKind::Domain
            | PlotKind::Equilibria
            | PlotKind::Eigenvectors
            | PlotKind::Separatrices => 0,
        }
    }

    /// The numbers of input variables this kind of plot can show (none for a parametric
    /// curve or a point: none is made by `Plot::new`).
    pub(super) fn allowed_inputs(&self) -> &'static [usize] {
        match self {
            PlotKind::Curve => &[0, 1],
            PlotKind::Surface { .. } | PlotKind::Contour { .. } | PlotKind::Critical => &[2],
            PlotKind::Parametric
            | PlotKind::Point
            | PlotKind::Extrema
            | PlotKind::Solution
            | PlotKind::Orbit
            | PlotKind::Domain
            | PlotKind::Arrows { .. }
            | PlotKind::Slopes
            | PlotKind::Particles
            | PlotKind::Arrow
            | PlotKind::Grid
            | PlotKind::Morph
            | PlotKind::Eigen
            | PlotKind::Equilibria
            | PlotKind::Eigenvectors
            | PlotKind::Separatrices
            | PlotKind::Roots => &[],
        }
    }
}
