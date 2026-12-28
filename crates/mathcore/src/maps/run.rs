//! A map's run, the line under its row (docs/design/maps.md):
//!
//! ```text
//! from <start> steps <n>              dots: (k, x_k) for real numbers, x_k in the plane for complex
//! from <start> steps <n> skip <m>     the same from step m on: the first m steps are left out
//! from <start> steps <n> colormap     a grid in ℂ in the row or as the start: the picture
//! ```
//!
//! A grid in ℝ in the row or as the start has a run at each of its points: `diagram.rs`.

use std::collections::BTreeMap;

use crate::definitions::grid::PointGrid;
use crate::definitions::set::{Constants, Definitions, Resolved, constant};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Condition, Expr, free_vars};
use crate::maps::diagram::Diagram;
use crate::maps::map::{
    Code, ComplexRule, Map, RealRule, WHICH_POINTS, check_order, compile_real, compile_rule, has_i, names_in,
    read_parts, split_map,
};
use crate::numeric::complex::Complex;
use crate::numeric::iterate::{Ending, iterate};
use crate::numeric::wgsl::complex::wgsl_map;
use crate::plot::parametric::number_in;
use crate::work_out::parse_with;

/// The most steps one run takes.
pub const MAX_MAP_STEPS: usize = 10_000;

const USAGE: &str = "a map's run is written from x0 steps n: where it starts, and how many times at most";

/// One run of a map: where it starts and how many steps it may take.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The line's text after `from`.
    text: String,
    map: Map,
    steps: usize,
    /// The first step that has a dot.
    skip: usize,
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Real { start: f64, rule: RealRule },
    Complex { start: Complex, rule: ComplexRule },
    Picture(Box<MapPicture>),
    Diagram(Box<Diagram>),
}

/// The GPU's text for a picture, and the constants it reads, as (re, im).
#[derive(Debug, Clone, PartialEq)]
pub struct MapShader {
    pub wgsl: String,
    pub constants: Vec<[f64; 2]>,
}

/// A run at every point of a grid.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPicture {
    /// The grid's name, which its points are written with.
    name: String,
    grid: PointGrid,
    /// `None`: each point's run starts at the point.
    start: Option<Complex>,
    steps: usize,
    /// Its inputs are the variable and the grid's point.
    rule: ComplexRule,
    shader: Result<MapShader>,
}

impl MapPicture {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn grid(&self) -> &PointGrid {
        &self.grid
    }

    /// Where every run starts, or `None` for each point's at the point itself.
    #[must_use]
    pub fn start(&self) -> Option<Complex> {
        self.start
    }

    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// What the GPU runs, or why it can't (a function it doesn't have).
    pub fn shader(&self) -> std::result::Result<&MapShader, &MathError> {
        self.shader.as_ref()
    }

    /// How the run for the point (re, im) ends, worked out here on the CPU.
    #[must_use]
    pub fn ending_at(&self, point: [f64; 2]) -> Ending {
        let point = Complex { re: point[0], im: point[1] };
        iterate(
            self.start.unwrap_or(point),
            self.steps,
            |z| self.rule.holds(&[z, point]),
            |z| self.rule.next(&[z, point]),
            |_| {},
        )
    }
}

impl Run {
    /// The line's text after `from`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn map(&self) -> &Map {
        &self.map
    }

    /// The most steps it takes.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// The first step that has a dot (`skip n`; 0 without).
    #[must_use]
    pub fn skip(&self) -> usize {
        self.skip
    }

    /// x₀; `None` for a picture or a diagram, whose runs may each start elsewhere.
    #[must_use]
    pub fn start(&self) -> Option<Complex> {
        match &self.kind {
            Kind::Real { start, .. } => Some(Complex { re: *start, im: 0.0 }),
            Kind::Complex { start, .. } => Some(*start),
            Kind::Picture(_) | Kind::Diagram(_) => None,
        }
    }

    /// The picture, for a run over a grid in ℂ.
    #[must_use]
    pub fn picture(&self) -> Option<&MapPicture> {
        match &self.kind {
            Kind::Picture(picture) => Some(picture),
            Kind::Real { .. } | Kind::Complex { .. } | Kind::Diagram(_) => None,
        }
    }

    /// The runs over a grid in ℝ.
    #[must_use]
    pub fn diagram(&self) -> Option<&Diagram> {
        match &self.kind {
            Kind::Diagram(diagram) => Some(diagram),
            Kind::Real { .. } | Kind::Complex { .. } | Kind::Picture(_) => None,
        }
    }

    /// Whether its dots are complex numbers (and so drawn in the plane).
    #[must_use]
    pub fn is_complex(&self) -> bool {
        match &self.kind {
            Kind::Real { .. } | Kind::Diagram(_) => false,
            Kind::Complex { .. } | Kind::Picture(_) => true,
        }
    }

    /// The values x₀, x₁, … of a real run: the start, then one for each step taken.
    #[must_use]
    pub fn orbit(&self) -> Vec<f64> {
        let mut values = Vec::new();
        if let Kind::Real { .. } = self.kind {
            let _ = self.walk(|z| values.push(z.re)); // the ending is asked apart
        }
        values
    }

    /// Where its dots are, from step `skip` on: (k, x_k) for a real run, (Re z_k, Im z_k) for
    /// a complex one. A picture has none, and a diagram's are its `walk`.
    #[must_use]
    pub fn dots(&self) -> Vec<[f64; 2]> {
        let mut dots: Vec<[f64; 2]> = Vec::new();
        let complex = self.is_complex();
        let mut k = 0;
        let _ = self.walk(|z| {
            if k >= self.skip {
                dots.push(if complex { [z.re, z.im] } else { [k as f64, z.re] });
            }
            k += 1;
        });
        dots
    }

    /// The index of a run's last value and the value, skipped or not.
    #[must_use]
    pub fn last(&self) -> Option<(usize, Complex)> {
        let mut last = None;
        let mut k = 0;
        let _ = self.walk(|z| {
            last = Some((k, z));
            k += 1;
        });
        last
    }

    /// How a run of dots ended. A picture's points each end their own way: `ending_at`.
    #[must_use]
    pub fn ending(&self) -> Ending {
        self.walk(|_| {})
    }

    /// The steps taken while the braces held: `ending`'s count.
    #[must_use]
    pub fn count(&self) -> usize {
        self.ending().count()
    }

    fn walk(&self, mut each: impl FnMut(Complex)) -> Ending {
        match &self.kind {
            Kind::Real { start, rule } => iterate(
                *start,
                self.steps,
                |x| rule.holds(&[x]),
                |x| rule.next(&[x]),
                |x| each(Complex { re: x, im: 0.0 }),
            ),
            Kind::Complex { start, rule } => {
                iterate(*start, self.steps, |z| rule.holds(&[z]), |z| rule.next(&[z]), each)
            }
            Kind::Picture(_) | Kind::Diagram(_) => Ending::GoesOn(0),
        }
    }
}

/// Reads a line's text after `from`, for `map`, inlining `defs`.
pub fn parse_run_with(map: &Map, text: &str, defs: &Definitions) -> Result<Run> {
    let text = text.trim();
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let has = |name: &str| words.iter().any(|w| w.eq_ignore_ascii_case(name));
    if has("step") {
        return Err(MathError::new("a map's step has no size: steps n"));
    }
    if has("for") || has("method") || has("phase") {
        return Err(MathError::new("a map has no time: from x0 steps n"));
    }
    let colormap = words.last().is_some_and(|w| w.eq_ignore_ascii_case("colormap"));
    if colormap {
        words.pop();
    }
    let at =
        words.iter().position(|w| w.eq_ignore_ascii_case("steps")).ok_or_else(|| MathError::new(USAGE))?;
    let after = &words[at + 1..];
    let skip_at = after.iter().position(|w| w.eq_ignore_ascii_case("skip"));
    let skip = skip_at.map(|i| after[i + 1..].join(" "));
    let (start, steps) = (words[..at].join(" "), after[..skip_at.unwrap_or(after.len())].join(" "));
    if start.is_empty() || steps.is_empty() || skip.as_ref().is_some_and(String::is_empty) {
        return Err(MathError::new(USAGE));
    }
    let start_points = defs.grid(&start).map(|_| start.as_str());
    let points = match (map.points(), start_points) {
        (Some(a), Some(b)) if a != b => return Err(MathError::new(WHICH_POINTS)),
        (a, b) => a.or(b),
    };
    let number = match start_points {
        Some(_) => None,
        None => Some(start_in(&start, defs)?),
    };
    let steps = number_in(&steps, defs, "the number of steps")?;
    if steps.fract() != 0.0 || !(1.0..=MAX_MAP_STEPS as f64).contains(&steps) {
        return Err(MathError::new(format!(
            "steps is a whole number from 1 to {MAX_MAP_STEPS}, not {steps}"
        )));
    }
    let steps = steps as usize;
    let skip = match &skip {
        Some(text) => skip_in(text, steps, defs)?,
        None => 0,
    };
    let kind = match points {
        Some(name) => {
            let grid = defs.grid(name).expect("a row's points are a grid").clone();
            if grid.is_complex() {
                let kind = picture(map, name, grid, number.map(|(z, _)| z), steps, colormap, defs)?;
                if skip_at.is_some() {
                    return Err(MathError::new("a picture counts every step: no skip"));
                }
                kind
            } else {
                diagram(map, name, grid, number, (steps, skip), colormap)?
            }
        }
        None => {
            if colormap {
                return Err(MathError::new("one start has no picture to color"));
            }
            let (z, complex) = number.expect("a start that's no grid is a number");
            match map.code() {
                Code::Real(rule) if !complex => Kind::Real { start: z.re, rule: rule.clone() },
                Code::Real(_) => {
                    check_order(map.conditions(), &[map.var()])?;
                    let conditions = map.has_condition().then(|| map.conditions());
                    let rule = compile_rule(map.body(), conditions, &[map.var()])?;
                    Kind::Complex { start: z, rule }
                }
                Code::Complex(rule) => Kind::Complex { start: z, rule: rule.clone() },
            }
        }
    };
    Ok(Run { text: text.to_string(), map: map.clone(), steps, skip, kind })
}

/// `skip n`: a whole number below the run's steps.
fn skip_in(text: &str, steps: usize, defs: &Definitions) -> Result<usize> {
    let skip = number_in(text, defs, "the steps to skip")?;
    if skip.fract() != 0.0 || skip < 0.0 {
        return Err(MathError::new(format!("skip is a whole number, 0 or more, not {skip}")));
    }
    if skip >= steps as f64 {
        return Err(MathError::new(format!(
            "skip {skip} leaves out the first {skip} steps, and the run takes {steps} at most: skip less than steps"
        )));
    }
    Ok(skip as usize)
}

/// A run at each point of a grid in ℝ: the dots (point, x_k).
fn diagram(
    map: &Map,
    name: &str,
    grid: PointGrid,
    start: Option<(Complex, bool)>,
    (steps, skip): (usize, usize),
    colormap: bool,
) -> Result<Kind> {
    let var = map.var();
    if colormap {
        return Err(MathError::new(format!(
            "colormap colors a picture, over points in ℂ; over {name}'s real points a run draws dots ({name}, {var}): leave colormap out"
        )));
    }
    if var == name {
        return Err(MathError::new(format!(
            "{name} is the map's own variable and the points' name: name one otherwise"
        )));
    }
    if map.is_complex() || start.is_some_and(|(_, complex)| complex) {
        return Err(MathError::new(format!(
            "over {name}'s real points a run draws real values: no i in the map or its start"
        )));
    }
    let conditions = map.has_condition().then(|| map.conditions());
    let rule = compile_real(map.body(), conditions, &[var, name])?;
    let start = start.map(|(z, _)| z.re);
    Ok(Kind::Diagram(Box::new(Diagram::new(grid, start, steps, skip, rule)?)))
}

/// A start that is a number, real or complex, and which of the two it is.
fn start_in(text: &str, defs: &Definitions) -> Result<(Complex, bool)> {
    let expr = parse_with(text, defs).map_err(|e| MathError::new(format!("In a map's start: {e}")))?;
    if !has_i(&expr) || !free_vars(&expr).is_empty() {
        let x = number_in(text, defs, "a map's start")?;
        return Ok((Complex { re: x, im: 0.0 }, false));
    }
    match constant(&expr, text)? {
        Resolved::Constant(x) => Ok((Complex { re: x.to_f64(), im: 0.0 }, false)),
        Resolved::ComplexConstant { re, im } => Ok((Complex { re: re.to_f64(), im: im.to_f64() }, true)),
        Resolved::Function { .. }
        | Resolved::Vector { .. }
        | Resolved::Shaped(_)
        | Resolved::Matrix { .. }
        | Resolved::MatrixFunction { .. }
        | Resolved::OfMatrices { .. }
        | Resolved::Grid(_)
        | Resolved::OnGrid { .. } => unreachable!("a constant is a number"),
    }
}

fn picture(
    map: &Map,
    name: &str,
    grid: PointGrid,
    start: Option<Complex>,
    steps: usize,
    colormap: bool,
    defs: &Definitions,
) -> Result<Kind> {
    if !colormap {
        return Err(MathError::new(format!(
            "{name} is {}: add colormap to draw them, from {} steps {steps} colormap",
            grid.caption(),
            match start {
                Some(z) if z.im == 0.0 => format!("{}", z.re),
                Some(_) => "z0".to_string(),
                None => name.to_string(),
            }
        )));
    }
    if !map.has_condition() {
        return Err(MathError::new(format!(
            "colormap colors each point by how long it goes on: give the map a condition, {{|{}| <= 2}}",
            map.var()
        )));
    }
    let var = map.var();
    if var == name {
        return Err(MathError::new(format!(
            "{name} is the map's own variable and the points' name: name one otherwise"
        )));
    }
    let inputs = [var, name];
    check_order(map.conditions(), &inputs)?;
    let rule = compile_rule(map.body(), Some(map.conditions()), &inputs)?;
    let shader = shader(map, name, defs);
    Ok(Kind::Picture(Box::new(MapPicture { name: name.to_string(), grid, start, steps, rule, shader })))
}

/// The GPU's text of a map's picture. Constants stay names in it, so a slider's new value is
/// a write to a buffer, not a new shader (gpu-compute.md, G4).
fn shader(map: &Map, point: &str, defs: &Definitions) -> Result<MapShader> {
    let var = map.var();
    let params = [var.to_string(), point.to_string()];
    let (_, rule, braces) = split_map(map.text())?;
    // as the values read where the names don't (an `expand` of symbols can grow too large)
    let (body, conditions) = read_parts(rule, braces, defs, &params, Constants::Names)
        .unwrap_or_else(|_| (map.body().clone(), Some(map.conditions().to_vec())));
    gpu_text(&body, &conditions.unwrap_or_default(), var, point, defs)
}

/// mathcore's WGSL for `body` and `conditions` in the variable and the grid's point, with the
/// values of the constants it names.
pub(crate) fn gpu_text(
    body: &Expr,
    conditions: &[Condition],
    var: &str,
    point: &str,
    defs: &Definitions,
) -> Result<MapShader> {
    let mut values = BTreeMap::new();
    for name in names_in(body, conditions) {
        if name == var || name == point {
            continue;
        }
        let value = match (defs.complex_value(&name), defs.value(&name)) {
            (Some([re, im]), _) => [re.to_f64(), im.to_f64()],
            (None, Some(re)) => [re.to_f64(), 0.0],
            (None, None) => return Err(MathError::new(format!("unknown variable {name}"))),
        };
        values.insert(name, value);
    }
    let names: Vec<&str> = values.keys().map(String::as_str).collect();
    let wgsl = wgsl_map(body, conditions, var, point, &names)?;
    Ok(MapShader { wgsl, constants: values.into_values().collect() })
}
