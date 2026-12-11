//! Scene objects: WHAT is on screen, as plain data. Nothing here knows how to draw.
//!
//! A `Plot`'s fields are private and every constructor checks that the equation fits the
//! kind of plot, so an invalid plot (a surface with one input) can't exist. The same
//! equation can be shown several ways at once (a surface and a contour).

use mathcore::{
    ConstrainedSurface, DUAL_COST, Definitions, Equation, Hessdet, MathError, Parametric, PlaneField,
    Restriction, Result, Solution, Tag, Tangent, VIEW_STEPS, is_parametric, parse_equation_with,
    parse_hessdet_with, parse_ode_with, parse_parametric_with, parse_solution_with, parse_tangent_with,
    plane_field, vector_field,
};

pub use crate::color::{Color, color_from_hex, color_to_hex, rgb};
use crate::format::format_g;
use crate::matrix_plot::{MatrixDraw, MatrixView};
mod systems;

use crate::particle_options::Particles;
use crate::shaped_plot::ShapedDraw;
use crate::vector_arrows::VectorArrows;

// How finely each kind of plot is sampled. The renderer draws with these; plots are
// checked against them, so a plot that would take too long to draw is refused up front.

/// Points per curve (each segment is also checked at its midpoint, so 2n − 1 evaluations).
pub const CURVE_SAMPLES: usize = 500;
/// Grid points along each side of a surface.
pub const SURFACE_SAMPLES: usize = 100;
/// Grid points along each side of the grid that contours are traced on.
pub const CONTOUR_SAMPLES: usize = 120;
/// Grid points along each side of a tangent plane's patch (flat, so few are needed; enough
/// that the box cuts it cleanly).
pub const TANGENT_SAMPLES: usize = 10;
/// Arrows along each side of a gradient field's grid.
pub const GRADIENT_SAMPLES: usize = 15;
/// Arrows or slopes along each side of an ODE's field (Step 5c): denser than a gradient's,
/// as slope fields in courses are.
pub const FIELD_SAMPLES: usize = 20;
/// The most evaluations drawing one plot may take: about a tenth of a second, and a 2D
/// view redraws while you pan.
pub const MAX_PLOT_COST: f64 = 20_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlotKind {
    /// `y = x^2`, `x = y^2`, `z = sin(x)`, `y = 3`
    Curve,
    /// `z = f(x, y)` as a shaded surface (3D only), in its colour, or coloured by height
    /// (blue at the bottom of the box to yellow at the top) when `colormap`.
    Surface { colormap: bool },
    /// Level curves f(x, y) = c, at every multiple of `interval` (`None` = automatic).
    /// In 3D each curve floats at its height c.
    Contour { interval: Option<f64> },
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
    /// `hessdet z = x^3 - 3x*y^2`: the second derivative test's D = f_xx·f_yy − f_xy², as
    /// level curves at every multiple of `interval` (`None` = automatic), D = 0 bold. In
    /// the 2D view of the inputs, and on the 3D box's floor (D isn't a height on f's graph).
    Hessdet { interval: Option<f64> },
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
    /// Every kind's name, as commands and the UI write it.
    pub const NAMES: [&str; 18] = [
        "curve",
        "surface",
        "contour",
        "parametric",
        "tangent",
        "point",
        "gradient",
        "hessdet",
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
            PlotKind::Hessdet { .. } => "hessdet",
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
            PlotKind::Contour { .. } | PlotKind::Hessdet { .. } => CONTOUR_SAMPLES * CONTOUR_SAMPLES,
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
    fn allowed_inputs(&self) -> &'static [usize] {
        match self {
            PlotKind::Curve => &[0, 1],
            PlotKind::Surface { .. }
            | PlotKind::Contour { .. }
            | PlotKind::Gradient { .. }
            | PlotKind::Critical => &[2],
            PlotKind::Parametric
            | PlotKind::Point
            | PlotKind::Tangent
            | PlotKind::Hessdet { .. }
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

/// What a plot draws: an equation (curves, surfaces, contours), a parametric curve, or a
/// tangent plane. `Plot`'s constructors pair `Parametric` and `Tangent` with their own
/// kinds and `Equation` with every other kind.
#[derive(Debug, Clone, PartialEq)]
enum Source {
    Equation(Equation),
    Parametric(Parametric),
    /// Boxed: two equations make it much bigger than the others, and every Plot is this size.
    Tangent(Box<Tangent>),
    /// Boxed, like a tangent: the surface and its D.
    Hessdet(Box<Hessdet>),
    /// Boxed: the surface, its constraint curve and their compiled partials.
    Extrema(Box<ConstrainedSurface>),
    /// Boxed: the system and where its solution starts.
    Solution(Box<Solution>),
    /// Boxed: the system, whose field lies in the plane.
    Field(Box<PlaneField>),
    /// Boxed: the flow and its options.
    Particles(Box<Particles>),
    /// Boxed: a vector field's arrows (Step 9a).
    Vector(Box<VectorArrows>),
    /// Boxed: a named point or vector drawn as a dot or an arrow (Step 9c).
    Shaped(Box<ShapedDraw>),
    /// Boxed: a matrix drawn as a moved grid, a morph or its eigenvector lines (Steps 9e, 9f).
    Matrix(Box<MatrixDraw>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    source: Source,
    color: Color,
    kind: PlotKind,
    /// Where it's drawn (`{0 <= x <= 1}{y > 0}`); empty: everywhere.
    restriction: Restriction,
}

impl Plot {
    /// A plot of `kind`, if the equation fits it.
    pub fn new(equation: Equation, color: Color, kind: PlotKind) -> Result<Plot> {
        let n = equation.inputs.len();
        let allowed = kind.allowed_inputs();
        if kind == PlotKind::Parametric {
            return Err(MathError::new(format!(
                "A parametric curve is a list like (cos(t), sin(t)), not the equation '{}'",
                equation.text
            )));
        }
        if kind == PlotKind::Tangent {
            return Err(MathError::new(format!(
                "A tangent plane needs a point: tangent {} at (1, 2)",
                equation.text
            )));
        }
        if kind == PlotKind::Extrema {
            return Err(MathError::new(format!(
                "Extrema need a constraint: extrema on x^2 + y^2 = 1, under {}",
                equation.text
            )));
        }
        if let PlotKind::Hessdet { .. } = kind {
            return Err(MathError::new(format!(
                "A hessdet is made from its surface: hessdet {}",
                equation.text
            )));
        }
        if !allowed.contains(&n) {
            let allowed: Vec<String> = allowed.iter().map(|i| i.to_string()).collect();
            return Err(MathError::new(format!(
                "A {} needs {} input variable(s); '{}' has {n}",
                kind.name(),
                allowed.join(" or "),
                equation.text
            )));
        }
        if let PlotKind::Contour { interval } = kind {
            check_interval(interval)?;
        }
        check_cost(&equation.text, kind, equation.cost_per_point())?;
        if kind == PlotKind::Critical {
            crate::critical_points::check_search(&equation)?;
        }
        Ok(Plot { source: Source::Equation(equation), color, kind, restriction: Restriction::default() })
    }

    /// A parametric curve, if it isn't too slow to draw.
    /// A point: a list with no t in it.
    pub fn point(list: Parametric, color: Color) -> Result<Plot> {
        if list.fixed_point().is_none() {
            return Err(MathError::new(format!("'{}' depends on t: it's a curve, not a point", list.text)));
        }
        Ok(Plot {
            source: Source::Parametric(list),
            color,
            kind: PlotKind::Point,
            restriction: Restriction::default(),
        })
    }

    /// Where a point is, for `PlotKind::Point` (z = 0 for a point typed as (x, y)).
    #[must_use]
    pub fn position(&self) -> Option<[f64; 3]> {
        match (&self.source, self.kind) {
            (Source::Parametric(list), PlotKind::Point) => list.fixed_point(),
            // a named point's dot can be dragged (R2); a vector's can't
            (Source::Shaped(draw), PlotKind::Point) if draw.tag() == Tag::Point && draw.named => {
                Some(draw.dot_at())
            }
            _ => None,
        }
    }

    /// Where a dot is drawn, for `PlotKind::Point`: `position`, and a named vector's tip too
    /// (which can't be dragged).
    #[must_use]
    pub fn dot_position(&self) -> Option<[f64; 3]> {
        match (&self.source, self.kind) {
            (Source::Shaped(draw), PlotKind::Point) => Some(draw.dot_at()),
            _ => self.position(),
        }
    }

    /// A named point or vector's drawing, for a `dot` or `arrow` line (Step 9c).
    #[must_use]
    pub fn shaped_of(&self) -> Option<&ShapedDraw> {
        match &self.source {
            Source::Shaped(draw) => Some(draw),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Matrix(_)
            | Source::Particles(_) => None,
        }
    }

    /// A matrix's drawing, for a `plot`, `morph s` or `eigen` line under it (Steps 9e, 9f).
    #[must_use]
    pub fn matrix_of(&self) -> Option<&MatrixDraw> {
        match &self.source {
            Source::Matrix(draw) => Some(draw),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Particles(_) => None,
        }
    }

    /// A matrix's plot, built by `Plot::matrix`.
    pub(crate) fn of_matrix(draw: MatrixDraw, kind: PlotKind, color: Color) -> Plot {
        Plot { source: Source::Matrix(Box::new(draw)), color, kind, restriction: Restriction::default() }
    }

    /// A named point or vector's plot: `draw` as a dot or an arrow (`kind`), built by
    /// `Plot::shaped`.
    pub(crate) fn of_shaped(draw: ShapedDraw, kind: PlotKind, color: Color) -> Plot {
        Plot { source: Source::Shaped(Box::new(draw)), color, kind, restriction: Restriction::default() }
    }

    pub fn parametric(curve: Parametric, color: Color) -> Result<Plot> {
        let kind = PlotKind::Parametric;
        check_cost(&curve.text, kind, curve.cost_per_point())?;
        Ok(Plot { source: Source::Parametric(curve), color, kind, restriction: Restriction::default() })
    }

    /// A tangent plane.
    pub fn tangent(tangent: Tangent, color: Color) -> Result<Plot> {
        let kind = PlotKind::Tangent;
        check_cost(&tangent.text, kind, tangent.plane.cost_per_point())?;
        Ok(Plot {
            source: Source::Tangent(Box::new(tangent)),
            color,
            kind,
            restriction: Restriction::default(),
        })
    }

    /// A surface's Hessian determinant, as contours every `interval` (`None`: automatic).
    pub fn hessdet(hessdet: Hessdet, color: Color, interval: Option<f64>) -> Result<Plot> {
        let kind = PlotKind::Hessdet { interval };
        check_interval(interval)?;
        check_cost(&hessdet.text, kind, hessdet.d.cost_per_point())?;
        Ok(Plot {
            source: Source::Hessdet(Box::new(hessdet)),
            color,
            kind,
            restriction: Restriction::default(),
        })
    }

    /// A surface's extrema on a constraint curve (`x^2 + y^2 = 1`), refused when the search
    /// is too slow to run on every change of the view.
    pub fn extrema(surface: &Equation, constraint: &str, defs: &Definitions, color: Color) -> Result<Plot> {
        let search = ConstrainedSurface::new(surface, constraint, defs)?;
        crate::constrained_extrema::check_cost(&search)?;
        Ok(Plot {
            source: Source::Extrema(Box::new(search)),
            color,
            kind: PlotKind::Extrema,
            restriction: Restriction::default(),
        })
    }

    /// The surface, its constraint and their search, for `PlotKind::Extrema`.
    #[must_use]
    pub fn extrema_of(&self) -> Option<&ConstrainedSurface> {
        match &self.source {
            Source::Extrema(search) => Some(search),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_) => None,
        }
    }

    /// The natural picture of an equation: a curve for 0–1 inputs, a surface for 2.
    /// (An equation always fits its graph; this fails only if it's too slow to draw.)
    pub fn graph(equation: Equation, color: Color) -> Result<Plot> {
        let kind =
            if equation.inputs.len() == 2 { PlotKind::Surface { colormap: false } } else { PlotKind::Curve };
        Plot::new(equation, color, kind)
    }

    /// What typing `text` plots, read against `defs`: a parametric curve for a list like
    /// `(cos(t), sin(t))`, a point for a list with no t (`(1, 2, 3)`), otherwise the graph
    /// of the equation.
    pub fn from_text(text: &str, defs: &Definitions, color: Color) -> Result<Plot> {
        if is_parametric(text) {
            let list = parse_parametric_with(text, defs)?;
            if list.fixed_point().is_some() {
                Plot::point(list, color)
            } else {
                Plot::parametric(list, color)
            }
        } else {
            Plot::graph(parse_equation_with(text, defs)?, color)
        }
    }

    /// The equation, for every kind but `Parametric` and `Tangent`.
    #[must_use]
    pub fn equation(&self) -> Option<&Equation> {
        match &self.source {
            Source::Equation(equation) => Some(equation),
            Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_) => None,
        }
    }

    /// Where it's drawn (empty: everywhere).
    #[must_use]
    pub fn restriction(&self) -> &Restriction {
        &self.restriction
    }

    /// The variables a restriction of this plot may use, in the order its points are given
    /// to `CompiledRestriction::m`: the inputs, then the output (`{z >= 0}` keeps the part of
    /// a surface above the floor). `None` for kinds that can't be restricted.
    #[must_use]
    pub fn restriction_vars(&self) -> Option<Vec<&'static str>> {
        let graph = match &self.source {
            Source::Equation(equation) => equation,
            Source::Hessdet(hessdet) => &hessdet.surface,
            Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_) => {
                return None;
            }
        };
        let mut vars: Vec<&'static str> = graph.inputs.iter().map(|a| a.name()).collect();
        vars.push(graph.output.name());
        Some(vars)
    }

    /// This plot drawn only over `restriction` (Desmos-style `{…}`). A tangent (which has
    /// its point), a parametric curve (its t range) and a point can't be restricted, and a
    /// restriction may use only the plot's own variables.
    pub fn with_restriction(&self, restriction: Restriction) -> Result<Plot> {
        let Some(vars) = self.restriction_vars() else {
            let why = match self.kind {
                PlotKind::Tangent => "a tangent has its point",
                PlotKind::Parametric => "a parametric curve has its t range (for t from a to b)",
                PlotKind::Solution => "a solution has its range (for t from a to b)",
                PlotKind::Arrows { .. } | PlotKind::Slopes => "a field fills the view",
                PlotKind::Particles => "particles fill the box",
                PlotKind::Extrema => "extrema are found in the view",
                PlotKind::Grid | PlotKind::Morph | PlotKind::Eigen => "a matrix moves the whole plane",
                _ => "a point is one point",
            };
            return Err(MathError::new(format!("{why}; it can't be restricted")));
        };
        restriction.compile(&vars)?;
        Ok(Plot { restriction, ..self.clone() })
    }

    /// The surface and its Hessian determinant, for `PlotKind::Hessdet`.
    #[must_use]
    pub fn hessdet_of(&self) -> Option<&Hessdet> {
        match &self.source {
            Source::Hessdet(hessdet) => Some(hessdet),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_) => None,
        }
    }

    /// The tangent plane, for `PlotKind::Tangent`.
    #[must_use]
    pub fn tangent_plane(&self) -> Option<&Tangent> {
        match &self.source {
            Source::Tangent(tangent) => Some(tangent),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_) => None,
        }
    }

    /// The curve, for `PlotKind::Parametric`.
    #[must_use]
    pub fn parametric_curve(&self) -> Option<&Parametric> {
        match &self.source {
            Source::Equation(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Extrema(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Vector(_)
            | Source::Shaped(_)
            | Source::Matrix(_)
            | Source::Particles(_) => None,
            Source::Parametric(curve) => Some(curve),
        }
    }

    /// What the user typed.
    #[must_use]
    pub fn text(&self) -> &str {
        match &self.source {
            Source::Equation(equation) => &equation.text,
            Source::Parametric(curve) => &curve.text,
            Source::Tangent(tangent) => &tangent.text,
            Source::Hessdet(hessdet) => &hessdet.text,
            Source::Extrema(search) => &search.surface.text,
            // its system's: the formula row it draws
            Source::Solution(solution) => &solution.system().text,
            Source::Field(field) => &field.system().text,
            Source::Vector(arrows) => arrows.field.name(),
            Source::Shaped(draw) => &draw.name,
            Source::Matrix(draw) => &draw.name,
            Source::Particles(particles) => &particles.flow.system().text,
        }
    }

    #[must_use]
    pub fn color(&self) -> Color {
        self.color
    }

    #[must_use]
    pub fn kind(&self) -> PlotKind {
        self.kind
    }

    /// The same plot with a different kind (e.g. a new contour interval), if it fits.
    pub fn with_kind(&self, kind: PlotKind) -> Result<Plot> {
        let plot = match &self.source {
            Source::Equation(equation) => Plot::new(equation.clone(), self.color, kind)?,
            Source::Parametric(curve) if kind == PlotKind::Parametric => {
                Plot::parametric(curve.clone(), self.color)?
            }
            Source::Parametric(list) if kind == PlotKind::Point => Plot::point(list.clone(), self.color)?,
            Source::Parametric(curve) => {
                return Err(MathError::new(format!(
                    "'{}' is a parametric curve; it can't be drawn as a {}",
                    curve.text,
                    kind.name()
                )));
            }
            Source::Tangent(tangent) if kind == PlotKind::Tangent => {
                Plot::tangent(Tangent::clone(tangent), self.color)?
            }
            Source::Tangent(tangent) => {
                return Err(MathError::new(format!(
                    "'{}' is a tangent plane; it can't be drawn as a {}",
                    tangent.text,
                    kind.name()
                )));
            }
            Source::Hessdet(hessdet) => match kind {
                PlotKind::Hessdet { interval } => {
                    Plot::hessdet(Hessdet::clone(hessdet), self.color, interval)?
                }
                _ => {
                    return Err(MathError::new(format!(
                        "'{}' is a hessdet; it can't be drawn as a {}",
                        hessdet.text,
                        kind.name()
                    )));
                }
            },
            Source::Extrema(_) if kind == PlotKind::Extrema => self.clone(),
            Source::Extrema(search) => {
                return Err(MathError::new(format!(
                    "'{}' on {} is a constrained extremum; it can't be drawn as a {}",
                    search.surface.text,
                    search.constraint,
                    kind.name()
                )));
            }
            Source::Solution(solution) if kind == PlotKind::Solution => {
                Plot::solution(Solution::clone(solution), self.color)?
            }
            Source::Solution(solution) => {
                return Err(MathError::new(format!(
                    "'{}' is a differential equation; it can't be drawn as a {}",
                    solution.system().text,
                    kind.name()
                )));
            }
            // `Plot::field` refuses kinds other than arrows and slopes
            Source::Field(field) => Plot::field(PlaneField::clone(field), self.color, kind)?,
            Source::Vector(arrows) => match kind {
                PlotKind::Arrows { normed } => {
                    Plot::vector_arrows(arrows.field.clone(), normed, arrows.density, self.color)?
                }
                PlotKind::Curve
                | PlotKind::Surface { .. }
                | PlotKind::Contour { .. }
                | PlotKind::Parametric
                | PlotKind::Point
                | PlotKind::Tangent
                | PlotKind::Gradient { .. }
                | PlotKind::Hessdet { .. }
                | PlotKind::Critical
                | PlotKind::Extrema
                | PlotKind::Solution
                | PlotKind::Slopes
                | PlotKind::Particles
                | PlotKind::Arrow
                | PlotKind::Grid
                | PlotKind::Morph
                | PlotKind::Eigen => {
                    return Err(MathError::new(format!(
                        "{} is a vector field; it can only be drawn as arrows",
                        arrows.field.name()
                    )));
                }
            },
            Source::Shaped(draw) => Plot::of_shaped(draw.drawn_as(kind)?, kind, self.color),
            Source::Matrix(_) if kind == self.kind => self.clone(),
            Source::Matrix(draw) => {
                return Err(MathError::new(format!(
                    "{} is a matrix; it can't be drawn as a {}",
                    draw.name,
                    kind.name()
                )));
            }
            Source::Particles(_) if kind == PlotKind::Particles => self.clone(),
            Source::Particles(particles) => {
                return Err(MathError::new(format!(
                    "'{}' is a differential equation's particles; they can't be drawn as a {}",
                    particles.flow.system().text,
                    kind.name()
                )));
            }
        };
        Ok(plot)
    }

    /// This plot with the text `text`, read against `defs`, keeping its color.
    /// Curves, surfaces and parametric curves turn into each other (each is just what
    /// typing the text plots); a contour stays a contour, so it fails if the equation
    /// stops having 2 inputs, and a tangent plane stays one (`<surface> at (a, b)`).
    pub fn with_text(&self, text: &str, defs: &Definitions) -> Result<Plot> {
        if let Some(draw) = self.shaped_of() {
            // another named point or vector, drawn the same way
            let from = draw.from.as_ref().map(|(text, _)| text.as_str());
            return Plot::shaped(text.trim(), self.kind, from, defs, self.color);
        }
        if let Some(draw) = self.matrix_of() {
            // another matrix, drawn the same way
            let slider = match &draw.view {
                MatrixView::Morph { slider, .. } => Some(slider.as_str()),
                MatrixView::Grid | MatrixView::Eigen { .. } => None,
            };
            return Plot::matrix(text.trim(), self.kind, slider, defs, self.color);
        }
        let plot = match self.kind {
            PlotKind::Curve | PlotKind::Surface { .. } | PlotKind::Parametric | PlotKind::Point => {
                Plot::from_text(text, defs, self.color)?
            }
            PlotKind::Contour { .. } | PlotKind::Gradient { .. } | PlotKind::Critical => {
                Plot::new(parse_equation_with(text, defs)?, self.color, self.kind)?
            }
            PlotKind::Tangent => Plot::tangent(parse_tangent_with(text, defs)?, self.color)?,
            PlotKind::Hessdet { interval } => {
                Plot::hessdet(parse_hessdet_with(text, defs)?, self.color, interval)?
            }
            // a new surface, the same constraint
            PlotKind::Extrema => {
                let constraint =
                    &self.extrema_of().expect("a Plot with PlotKind::Extrema has a search").constraint;
                Plot::extrema(&parse_equation_with(text, defs)?, constraint, defs, self.color)?
            }
            // a new system, from the same point
            PlotKind::Solution => {
                let from = &self.solution_of().expect("a Plot with PlotKind::Solution has one").text;
                let system = parse_ode_with(text, defs)?;
                Plot::solution(parse_solution_with(&system, from, defs)?, self.color)?
            }
            PlotKind::Arrows { normed } if let Some(arrows) = self.vector_of() => {
                let field = crate::vector_arrows::arrows_field(text, defs)
                    .unwrap_or_else(|| vector_field(text.trim(), defs))?;
                Plot::vector_arrows(field, normed, arrows.density, self.color)?
            }
            PlotKind::Arrows { .. } | PlotKind::Slopes => {
                let phase =
                    self.field_of().expect("a Plot with PlotKind::Arrows or Slopes has a field").is_phase();
                Plot::field(plane_field(&parse_ode_with(text, defs)?, phase)?, self.color, self.kind)?
            }
            // an arrow is always a named point's or vector's, taken care of above
            PlotKind::Arrow => {
                return Err(MathError::new("an arrow draws a point or vector: arrow under P = (2, 1)"));
            }
            PlotKind::Grid | PlotKind::Morph | PlotKind::Eigen => {
                return Err(MathError::new("a matrix's drawing is a line under it: plot, morph s or eigen"));
            }
            // a new system, the same particles
            PlotKind::Particles => {
                let options = self.particles_of().expect("a Plot with PlotKind::Particles has them").options;
                Plot::particles(&parse_ode_with(text, defs)?, options, self.color)?
            }
        };
        Ok(plot)
    }

    /// How commands and messages name this plot: `y = x^2`, or `contour z = x*y` for a
    /// contour (whose text could also be a surface).
    #[must_use]
    pub fn label(&self) -> String {
        match self.kind {
            PlotKind::Curve | PlotKind::Surface { .. } | PlotKind::Parametric | PlotKind::Point => {
                self.text().to_string()
            }
            PlotKind::Contour { .. } => format!("contour {}", self.text()),
            PlotKind::Gradient { .. } => format!("gradient {}", self.text()),
            PlotKind::Tangent => format!("tangent {}", self.text()),
            PlotKind::Hessdet { .. } => format!("hessdet {}", self.text()),
            PlotKind::Critical => format!("critical {}", self.text()),
            PlotKind::Extrema => {
                let search = self.extrema_of().expect("a Plot with PlotKind::Extrema has a search");
                format!("extrema {}", search.constraint)
            }
            PlotKind::Solution => {
                let from = &self.solution_of().expect("a Plot with PlotKind::Solution has one").text;
                format!("{} from {from}", self.text())
            }
            // as the system's block writes them: the row, then the indented line
            PlotKind::Arrows { normed } => {
                let normed = if normed { " normed" } else { "" };
                format!("{} arrows{normed}{}", self.text(), self.field_words())
            }
            PlotKind::Slopes => format!("{} slopes{}", self.text(), self.phase_word()),
            PlotKind::Particles => {
                let options = self.particles_of().expect("a Plot with PlotKind::Particles has them").options;
                format!("{} particles{}", self.text(), options.words())
            }
            PlotKind::Arrow => {
                format!("arrow {}", self.text())
            }
            PlotKind::Grid | PlotKind::Morph | PlotKind::Eigen => {
                format!("{} {}", self.kind.name(), self.text())
            }
        }
    }
}

/// Refuses a contour interval that isn't positive (`None`, automatic, is fine).
fn check_interval(interval: Option<f64>) -> Result<()> {
    match interval {
        Some(interval) if interval.is_nan() || interval <= 0.0 => Err(MathError::new(format!(
            "The contour interval must be positive, not {}",
            format_g(interval, 6)
        ))),
        _ => Ok(()),
    }
}

/// Refuses a plot that would take more than `MAX_PLOT_COST` evaluations to draw.
fn check_cost(text: &str, kind: PlotKind, cost_per_point: f64) -> Result<()> {
    let cost = cost_per_point * kind.points() as f64;
    if cost > MAX_PLOT_COST {
        return Err(MathError::new(format!(
            "'{text}' is too slow to draw as a {}: about {:.0} million evaluations (the limit is {:.0} million; each nested integral costs 64×). Use show for a single value.",
            kind.name(),
            cost / 1e6,
            MAX_PLOT_COST / 1e6
        )));
    }
    Ok(())
}
