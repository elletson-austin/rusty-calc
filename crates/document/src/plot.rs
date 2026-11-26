//! Scene objects: WHAT is on screen, as plain data. Nothing here knows how to draw.
//!
//! A `Plot`'s fields are private and every constructor checks that the equation fits the
//! kind of plot, so an invalid plot (a surface with one input) can't exist. The same
//! equation can be shown several ways at once (a surface and a contour).

use mathcore::{
    DUAL_COST, Definitions, Equation, Hessdet, MAX_PARTICLES, MathError, Method, Parametric, ParticleFlow,
    PlaneField, Restriction, Result, Solution, Tangent, VIEW_STEPS, is_parametric, parse_equation_with,
    parse_hessdet_with, parse_ode_with, parse_parametric_with, parse_solution_with, parse_tangent_with,
    particle_flow, plane_field,
};

use crate::format::format_g;

/// Red, green, blue, each 0..1.
///
/// Files store colors as `#rrggbb` (8 bits per channel), so the palette and every color
/// typed with `color #rrggbb` are exact multiples of 1/255: they survive a save and open.
pub type Color = [f32; 3];

/// A color from 0–255 channels: `rgb(0x5c, 0x9e, 0xfa)`.
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// `#rrggbb`, each channel rounded to the nearest of 0–255.
pub fn color_to_hex(color: Color) -> String {
    let [r, g, b] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `#rrggbb` (either case) → a color; `None` for anything else.
pub fn color_from_hex(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(rgb(channel(0)?, channel(2)?, channel(4)?))
}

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
}

/// The longest trail, in positions.
pub const MAX_TRAIL: u32 = 64;

/// The most trail positions a line keeps, particles × trail: 64 MB of GPU memory.
pub const MAX_TRAIL_POSITIONS: u64 = 4_000_000;

/// How a `particles` line's particles move and look (Step 5e3, decisions 7 and 8):
/// `particles [n] [speed] [trails [k]] [method m] [step h] [seed s] [phase]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleOptions {
    pub count: u32,
    /// Colored by speed.
    pub speed: bool,
    /// Positions in each trail; 0: no trails.
    pub trails: u32,
    pub method: Method,
    /// The time each frame moves (one step of this size).
    pub step: f64,
    pub seed: u64,
    /// In a second-order equation's phase plane.
    pub phase: bool,
}

impl Default for ParticleOptions {
    fn default() -> Self {
        ParticleOptions {
            count: 10_000,
            speed: false,
            trails: 0,
            method: Method::Rk4,
            step: 0.01,
            seed: 0,
            phase: false,
        }
    }
}

/// The trail length `trails` alone means.
pub const DEFAULT_TRAIL: u32 = 16;

impl ParticleOptions {
    /// The words after `particles`, in any order and case, each once; `Err` says what's
    /// wrong (a usage line, or the bound a number broke).
    pub fn read(rest: &str) -> std::result::Result<ParticleOptions, String> {
        let usage = || {
            "Usage: particles [n] [speed] [trails [k]] [method euler|rk2|rk4] [step h] [seed s] [phase]"
                .to_string()
        };
        let mut options = ParticleOptions::default();
        let mut seen: Vec<String> = Vec::new();
        let words: Vec<&str> = rest.split_whitespace().collect();
        let mut i = 0;
        let mut once = |name: &str| {
            if seen.iter().any(|s| s == name) {
                return Err(usage());
            }
            seen.push(name.to_string());
            Ok(())
        };
        let whole = |text: &str, max: f64, what: &str| -> std::result::Result<f64, String> {
            match text.parse::<f64>() {
                Ok(v) if v.fract() == 0.0 && (0.0..=max).contains(&v) => Ok(v),
                _ => Err(format!("{what} is a whole number from 0 to {}, not {text}", format_g(max, 16))),
            }
        };
        while i < words.len() {
            let word = words[i].to_lowercase();
            let next = words.get(i + 1).copied();
            match word.as_str() {
                "speed" => {
                    once("speed")?;
                    options.speed = true;
                }
                "phase" => {
                    once("phase")?;
                    options.phase = true;
                }
                "trails" => {
                    once("trails")?;
                    options.trails = DEFAULT_TRAIL;
                    if let Some(k) = next.filter(|k| k.parse::<f64>().is_ok()) {
                        let k = k.parse::<f64>().expect("checked above");
                        if k.fract() != 0.0 || !(2.0..=f64::from(MAX_TRAIL)).contains(&k) {
                            return Err(format!(
                                "a trail is 2 to {MAX_TRAIL} positions long, not {}",
                                format_g(k, 6)
                            ));
                        }
                        options.trails = k as u32;
                        i += 1;
                    }
                }
                "method" => {
                    once("method")?;
                    let name = next.ok_or_else(usage)?;
                    options.method = Method::from_name(name)
                        .ok_or_else(|| format!("'{name}' isn't a method: euler, rk2 or rk4"))?;
                    i += 1;
                }
                "step" => {
                    once("step")?;
                    let h = next.ok_or_else(usage)?;
                    match h.parse::<f64>() {
                        Ok(h) if h.is_finite() && h != 0.0 => options.step = h,
                        _ => return Err(format!("a step is a number other than 0, not {h}")),
                    }
                    i += 1;
                }
                "seed" => {
                    once("seed")?;
                    options.seed = whole(next.ok_or_else(usage)?, 2f64.powi(53), "a seed")? as u64;
                    i += 1;
                }
                number if number.parse::<f64>().is_ok() => {
                    once("count")?;
                    options.count = whole(number, MAX_PARTICLES as f64, "the number of particles")? as u32;
                }
                _ => return Err(usage()),
            }
            i += 1;
        }
        if u64::from(options.count) * u64::from(options.trails) > MAX_TRAIL_POSITIONS {
            return Err(format!(
                "{} particles with trails of {} is {} trail positions; the most is {MAX_TRAIL_POSITIONS}",
                options.count,
                options.trails,
                u64::from(options.count) * u64::from(options.trails)
            ));
        }
        Ok(options)
    }

    /// The line's words after `particles`, defaults left out, in a fixed order:
    /// ` 20000 speed trails 32 method euler step 0.02 seed 3 phase`.
    pub fn words(&self) -> String {
        let default = ParticleOptions::default();
        let mut text = String::new();
        if self.count != default.count {
            text.push_str(&format!(" {}", self.count));
        }
        if self.speed {
            text.push_str(" speed");
        }
        match self.trails {
            0 => {}
            DEFAULT_TRAIL => text.push_str(" trails"),
            k => text.push_str(&format!(" trails {k}")),
        }
        if self.method != default.method {
            text.push_str(&format!(" method {}", self.method.name()));
        }
        if self.step != default.step {
            text.push_str(&format!(" step {}", crate::format::shortest(self.step)));
        }
        if self.seed != default.seed {
            text.push_str(&format!(" seed {}", self.seed));
        }
        if self.phase {
            text.push_str(" phase");
        }
        text
    }
}

/// A `particles` line: the flow (mathcore's, with its WGSL) and its options.
#[derive(Debug, Clone, PartialEq)]
pub struct Particles {
    pub flow: ParticleFlow,
    pub options: ParticleOptions,
}

impl PlotKind {
    /// Every kind's name, as commands and the UI write it.
    pub const NAMES: [&str; 12] = [
        "curve",
        "surface",
        "contour",
        "parametric",
        "tangent",
        "point",
        "gradient",
        "hessdet",
        "solution",
        "arrows",
        "slopes",
        "particles",
    ];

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
            PlotKind::Solution => "solution",
            PlotKind::Arrows { .. } => "arrows",
            PlotKind::Slopes => "slopes",
            PlotKind::Particles => "particles",
        }
    }

    /// How many evaluations drawing this kind of plot takes: one per point, a gradient's
    /// dual-number passes counted at `DUAL_COST` each.
    pub fn points(&self) -> usize {
        match self {
            PlotKind::Curve | PlotKind::Parametric => 2 * CURVE_SAMPLES - 1,
            PlotKind::Point => 1,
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
            PlotKind::Particles => 0,
        }
    }

    /// The numbers of input variables this kind of plot can show (none for a parametric
    /// curve, a tangent plane or a hessdet: none is made by `Plot::new`).
    fn allowed_inputs(&self) -> &'static [usize] {
        match self {
            PlotKind::Curve => &[0, 1],
            PlotKind::Surface { .. } | PlotKind::Contour { .. } | PlotKind::Gradient { .. } => &[2],
            PlotKind::Parametric
            | PlotKind::Point
            | PlotKind::Tangent
            | PlotKind::Hessdet { .. }
            | PlotKind::Solution
            | PlotKind::Arrows { .. }
            | PlotKind::Slopes
            | PlotKind::Particles => &[],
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
    /// Boxed: the system and where its solution starts.
    Solution(Box<Solution>),
    /// Boxed: the system, whose field lies in the plane.
    Field(Box<PlaneField>),
    /// Boxed: the flow and its options.
    Particles(Box<Particles>),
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
    pub fn position(&self) -> Option<[f64; 3]> {
        match (&self.source, self.kind) {
            (Source::Parametric(list), PlotKind::Point) => list.fixed_point(),
            _ => None,
        }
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

    /// An ODE's solution from a point (Step 5b), if it isn't too slow to draw: its most
    /// steps, times its method's stages, times one evaluation of the rates.
    pub fn solution(solution: Solution, color: Color) -> Result<Plot> {
        let kind = PlotKind::Solution;
        let evaluations = solution.max_steps() as f64 * solution.method().stages() as f64;
        let cost = evaluations * solution.system().cost();
        if cost > MAX_PLOT_COST {
            return Err(MathError::new(format!(
                "this solution is too slow to draw: about {:.0} million evaluations (the limit is {:.0} million). Try a larger step or a shorter range.",
                cost / 1e6,
                MAX_PLOT_COST / 1e6
            )));
        }
        Ok(Plot {
            source: Source::Solution(Box::new(solution)),
            color,
            kind,
            restriction: Restriction::default(),
        })
    }

    /// The solution, for `PlotKind::Solution`.
    pub fn solution_of(&self) -> Option<&Solution> {
        match &self.source {
            Source::Solution(solution) => Some(solution),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Field(_)
            | Source::Particles(_) => None,
        }
    }

    /// An ODE's field in the plane drawn as `kind`, `Arrows` or `Slopes` (Step 5c), if it
    /// isn't too slow to draw.
    pub fn field(field: PlaneField, color: Color, kind: PlotKind) -> Result<Plot> {
        if !matches!(kind, PlotKind::Arrows { .. } | PlotKind::Slopes) {
            return Err(MathError::new(format!(
                "'{}' is a differential equation's field; it can't be drawn as a {}",
                field.system().text,
                kind.name()
            )));
        }
        check_cost(&field.system().text, kind, field.cost())?;
        Ok(Plot { source: Source::Field(Box::new(field)), color, kind, restriction: Restriction::default() })
    }

    /// A `particles` line's flow (Step 5e3): `system`'s particles moving as `options` say.
    /// Refused as `particle_flow` refuses (second order without `phase`, a function the GPU
    /// doesn't have, …). Nothing here is stepped: the viewport runs it on the GPU.
    pub fn particles(system: &mathcore::OdeSystem, options: ParticleOptions, color: Color) -> Result<Plot> {
        let flow = particle_flow(system, options.phase)?;
        Ok(Plot {
            source: Source::Particles(Box::new(Particles { flow, options })),
            color,
            kind: PlotKind::Particles,
            restriction: Restriction::default(),
        })
    }

    /// The flow and its options, for `PlotKind::Particles`.
    pub fn particles_of(&self) -> Option<&Particles> {
        match &self.source {
            Source::Particles(particles) => Some(particles),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Solution(_)
            | Source::Field(_) => None,
        }
    }

    /// " phase" for a field in a phase plane (5d), as its line ends; "" otherwise.
    fn phase_word(&self) -> &'static str {
        if self.field_of().is_some_and(PlaneField::is_phase) { " phase" } else { "" }
    }

    /// The field, for `PlotKind::Arrows` and `PlotKind::Slopes`.
    pub fn field_of(&self) -> Option<&PlaneField> {
        match &self.source {
            Source::Field(field) => Some(field),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Solution(_)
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
    pub fn equation(&self) -> Option<&Equation> {
        match &self.source {
            Source::Equation(equation) => Some(equation),
            Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Particles(_) => None,
        }
    }

    /// Where it's drawn (empty: everywhere).
    pub fn restriction(&self) -> &Restriction {
        &self.restriction
    }

    /// The variables a restriction of this plot may use, in the order its points are given
    /// to `CompiledRestriction::m`: the inputs, then the output (`{z >= 0}` keeps the part of
    /// a surface above the floor). `None` for kinds that can't be restricted.
    pub fn restriction_vars(&self) -> Option<Vec<&'static str>> {
        let graph = match &self.source {
            Source::Equation(equation) => equation,
            Source::Hessdet(hessdet) => &hessdet.surface,
            Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Solution(_)
            | Source::Field(_)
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
                _ => "a point is one point",
            };
            return Err(MathError::new(format!("{why}; it can't be restricted")));
        };
        restriction.compile(&vars)?;
        Ok(Plot { restriction, ..self.clone() })
    }

    /// The surface and its Hessian determinant, for `PlotKind::Hessdet`.
    pub fn hessdet_of(&self) -> Option<&Hessdet> {
        match &self.source {
            Source::Hessdet(hessdet) => Some(hessdet),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Tangent(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Particles(_) => None,
        }
    }

    /// The tangent plane, for `PlotKind::Tangent`.
    pub fn tangent_plane(&self) -> Option<&Tangent> {
        match &self.source {
            Source::Tangent(tangent) => Some(tangent),
            Source::Equation(_)
            | Source::Parametric(_)
            | Source::Hessdet(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Particles(_) => None,
        }
    }

    /// The curve, for `PlotKind::Parametric`.
    pub fn parametric_curve(&self) -> Option<&Parametric> {
        match &self.source {
            Source::Equation(_)
            | Source::Tangent(_)
            | Source::Hessdet(_)
            | Source::Solution(_)
            | Source::Field(_)
            | Source::Particles(_) => None,
            Source::Parametric(curve) => Some(curve),
        }
    }

    /// What the user typed.
    pub fn text(&self) -> &str {
        match &self.source {
            Source::Equation(equation) => &equation.text,
            Source::Parametric(curve) => &curve.text,
            Source::Tangent(tangent) => &tangent.text,
            Source::Hessdet(hessdet) => &hessdet.text,
            // its system's: the formula row it draws
            Source::Solution(solution) => &solution.system().text,
            Source::Field(field) => &field.system().text,
            Source::Particles(particles) => &particles.flow.system().text,
        }
    }

    pub fn color(&self) -> Color {
        self.color
    }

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
        let plot = match self.kind {
            PlotKind::Curve | PlotKind::Surface { .. } | PlotKind::Parametric | PlotKind::Point => {
                Plot::from_text(text, defs, self.color)?
            }
            PlotKind::Contour { .. } | PlotKind::Gradient { .. } => {
                Plot::new(parse_equation_with(text, defs)?, self.color, self.kind)?
            }
            PlotKind::Tangent => Plot::tangent(parse_tangent_with(text, defs)?, self.color)?,
            PlotKind::Hessdet { interval } => {
                Plot::hessdet(parse_hessdet_with(text, defs)?, self.color, interval)?
            }
            // a new system, from the same point
            PlotKind::Solution => {
                let from = &self.solution_of().expect("a Plot with PlotKind::Solution has one").text;
                let system = parse_ode_with(text, defs)?;
                Plot::solution(parse_solution_with(&system, from, defs)?, self.color)?
            }
            PlotKind::Arrows { .. } | PlotKind::Slopes => {
                let phase =
                    self.field_of().expect("a Plot with PlotKind::Arrows or Slopes has a field").is_phase();
                Plot::field(plane_field(&parse_ode_with(text, defs)?, phase)?, self.color, self.kind)?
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
    pub fn label(&self) -> String {
        match self.kind {
            PlotKind::Curve | PlotKind::Surface { .. } | PlotKind::Parametric | PlotKind::Point => {
                self.text().to_string()
            }
            PlotKind::Contour { .. } => format!("contour {}", self.text()),
            PlotKind::Gradient { .. } => format!("gradient {}", self.text()),
            PlotKind::Tangent => format!("tangent {}", self.text()),
            PlotKind::Hessdet { .. } => format!("hessdet {}", self.text()),
            PlotKind::Solution => {
                let from = &self.solution_of().expect("a Plot with PlotKind::Solution has one").text;
                format!("{} from {from}", self.text())
            }
            // as the system's block writes them: the row, then the indented line
            PlotKind::Arrows { normed } => {
                let normed = if normed { " normed" } else { "" };
                format!("{} arrows{normed}{}", self.text(), self.phase_word())
            }
            PlotKind::Slopes => format!("{} slopes{}", self.text(), self.phase_word()),
            PlotKind::Particles => {
                let options = self.particles_of().expect("a Plot with PlotKind::Particles has them").options;
                format!("{} particles{}", self.text(), options.words())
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

// ---- simulations ------------------------------------------------------------------

/// The kinds of simulation, as commands name them (`add lorenz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Simulation {
    Lorenz,
}

impl Simulation {
    pub const ALL: [Simulation; 1] = [Simulation::Lorenz];

    pub fn name(self) -> &'static str {
        match self {
            Simulation::Lorenz => "lorenz",
        }
    }

    /// How messages refer to it.
    pub fn label(self) -> &'static str {
        match self {
            Simulation::Lorenz => "Lorenz attractor",
        }
    }

    pub fn from_name(name: &str) -> Option<Simulation> {
        Simulation::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// The most steps a flow takes per frame. Provisional: front G's G3 sets the real budget
/// from measurements (docs/design/gpu-compute.md).
pub const MAX_FLOW_STEPS: u32 = 1000;

/// The Lorenz system dx/dt = σ(y − x), dy/dt = x(ρ − z) − y, dz/dt = xy − βz,
/// run for many starting points at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LorenzAttractor {
    pub sigma: f64,
    pub rho: f64,
    pub beta: f64,
    pub dt: f64,
    /// Integration steps per frame.
    pub steps: u32,
    pub num_points: u32,
    /// Starting points are random, but reproducible.
    pub seed: u64,
}

impl Default for LorenzAttractor {
    fn default() -> Self {
        LorenzAttractor {
            sigma: 10.0,
            rho: 28.0,
            beta: 8.0 / 3.0,
            dt: 0.001,
            steps: 5,
            num_points: 100_000,
            seed: 0,
        }
    }
}

impl LorenzAttractor {
    pub const PARAMS: [&str; 7] = ["sigma", "rho", "beta", "dt", "steps", "num_points", "seed"];

    /// Every parameter with its value, in `PARAMS` order.
    pub fn params(&self) -> [(&'static str, f64); 7] {
        let values = [
            self.sigma,
            self.rho,
            self.beta,
            self.dt,
            self.steps.into(),
            self.num_points.into(),
            self.seed as f64, // seeds are kept below 2^53, so this is exact
        ];
        std::array::from_fn(|i| (LorenzAttractor::PARAMS[i], values[i]))
    }

    /// The system in prime notation, its parameters as numbers: stepped by the same code
    /// as every typed system (Step 5e, decision 4), read by `mathcore::parse_ode_with`.
    pub fn system_text(&self) -> String {
        let number = |x: f64| if x < 0.0 { format!("({x})") } else { format!("{x}") };
        format!(
            "x' = {sigma}*(y - x), y' = x*({rho} - z) - y, z' = x*y - {beta}*z",
            sigma = number(self.sigma),
            rho = number(self.rho),
            beta = number(self.beta),
        )
    }

    /// A copy with one parameter changed. `None` if `name` isn't a parameter, or the
    /// value doesn't fit it (`steps` is a whole number from 0 to `MAX_FLOW_STEPS`,
    /// `num_points` from 0 to `MAX_PARTICLES`, `seed` below 2^53).
    pub fn with_param(&self, name: &str, value: f64) -> Option<LorenzAttractor> {
        let whole = || {
            let max = LorenzAttractor::largest(name).expect("only whole-number parameters ask");
            (value.fract() == 0.0 && (0.0..=max).contains(&value)).then_some(value)
        };
        let mut new = *self;
        match name {
            "sigma" => new.sigma = value,
            "rho" => new.rho = value,
            "beta" => new.beta = value,
            "dt" => new.dt = value,
            "steps" => new.steps = whole()? as u32,
            "num_points" => new.num_points = whole()? as u32,
            "seed" => new.seed = whole()? as u64,
            _ => return None,
        }
        Some(new)
    }

    /// About where the attractor reaches: x and y within ±w, z from 0 to h, rounded up to
    /// tens (w = |ρ| + 2, h = 2|ρ| + 4: ±30 and 0..60 at ρ = 28): what the note under the
    /// 3D view suggests (render's `lorenz_note`). Checked against solutions in render's
    /// tests/flow.rs.
    pub fn reach(&self) -> [(f64, f64); 3] {
        let tens = |x: f64| (x / 10.0).ceil() * 10.0;
        let (w, h) = (tens(self.rho.abs() + 2.0), tens(2.0 * self.rho.abs() + 4.0));
        [(-w, w), (-w, w), (0.0, h)]
    }

    /// The largest value of a whole-number parameter (they start at 0); `None` for the
    /// others, which take any number.
    pub fn largest(name: &str) -> Option<f64> {
        match name {
            "steps" => Some(MAX_FLOW_STEPS.into()),
            "num_points" => Some(MAX_PARTICLES as f64),
            "seed" => Some(2f64.powi(53)), // seeds stay exact as f64
            _ => None,
        }
    }
}
