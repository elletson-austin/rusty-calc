//! Two ways to every derivative operation, and the one table that says which to use (D2,
//! docs/design/derivatives.md, decision 6: "a jack of all trades … adapt when it is used to
//! how performant it is").
//!
//! ```text
//! Path::Direct    the operation's own partials: div takes the n diagonal ones, curl the
//!                 off-diagonal ones, a gradient arrow the compiled derivative formulas
//! Path::Jacobian  the whole Jacobian first (a matrix of `diff`s for a formula, forward dual
//!                 numbers for a value at a point), then the operation read off it
//! ```
//!
//! Both are kept and tested to agree (`tests/derivative_paths.rs`, `properties.rs`); only
//! `path` chooses, by a fixed rule on the operation, formula or point, and the sizes, never by
//! a clock (mathcore is deterministic). Each row of `path` says what measured it:
//! `cargo test --release -p rusty-calc --test perf -- --ignored --nocapture derivative_paths`.
//!
//! Formula paths give the same simplified result (the same `diff`s, the same `settled`);
//! where a path would print a different (equal) form, that row stays `Direct`.

use crate::cas::calculus::{diff, hessian_det};
use crate::derivatives::jacobian;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, size};
use crate::numeric::compile::{Compiled, compile};
use crate::settled::{settled, sum_of};

/// The operations that are derivatives of a function or field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Operation {
    /// ∇f: f: ℝⁿ → ℝ, J(f)ᵀ.
    Gradient,
    /// D_u f = J·u.
    Directional,
    /// div F = trace J.
    Divergence,
    /// curl F: J₂₁ − J₁₂ in the plane, from J − Jᵀ in space.
    Curl,
    /// The Hessian of f, J(∇f).
    Hessian,
    /// det J(∇f) in two variables (`hessdet`).
    HessianDeterminant,
    /// f(p) and the slopes at p, for a tangent line or plane: f(p) + J(p)(x − p).
    Tangent,
}

impl Operation {
    /// Every operation, in the order of the table.
    pub const ALL: [Operation; 7] = [
        Operation::Gradient,
        Operation::Directional,
        Operation::Divergence,
        Operation::Curl,
        Operation::Hessian,
        Operation::HessianDeterminant,
        Operation::Tangent,
    ];

    /// What it is called in the benchmark's table.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Operation::Gradient => "gradient",
            Operation::Directional => "directional",
            Operation::Divergence => "divergence",
            Operation::Curl => "curl",
            Operation::Hessian => "hessian",
            Operation::HessianDeterminant => "hessdet",
            Operation::Tangent => "tangent",
        }
    }
}

/// Whether the operation gives a formula or numbers at one point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Where {
    /// An expression, in the variables.
    Formula,
    /// Numbers, at a point (or at many: an arrow grid).
    Point,
}

/// Which of the two ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Path {
    Direct,
    Jacobian,
}

/// What the choice depends on, besides the operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Workload {
    /// How many variables (n).
    pub variables: usize,
    /// The nodes of the formulas worked on, added up.
    pub size: usize,
    /// How many points a value is wanted at (an arrow grid), for `Where::Point`: 1 otherwise.
    pub points: usize,
}

/// Up to this many points duals are faster than compiling the derivative formulas once
/// (measured, 2026-12-05: equal near 700-900, the table in `path`; 512 stays on the safe side).
pub const POINT_CROSSOVER: usize = 512;

/// The same for div and curl: their built-once partials (the n diagonal ones, or the off-diagonal
/// ones) cost more to build per point saved than a gradient's, since duals do a whole row of J
/// per output; break-even measured at 100 to 450 points (2026-12-11, the table in `path`), 256
/// between.
pub const FIELD_POINT_CROSSOVER: usize = 256;

impl Workload {
    /// The same workload, for values at `points` points.
    #[must_use]
    pub fn at_points(self, points: usize) -> Workload {
        Workload { points, ..self }
    }

    /// The workload of `parts` in `n` variables.
    #[must_use]
    pub fn of(parts: &[Expr], variables: usize) -> Workload {
        Workload { variables, size: parts.iter().map(size).sum(), points: 1 }
    }
}

/// The way to take `op` as a `at`, for a function of `shape` (its workload). The one table: each row says
/// what set it. Every pair is named, so a new operation can't be left out.
#[must_use]
pub fn path(op: Operation, at: Where, shape: Workload) -> Path {
    // only the point rows of a gradient, directional and tangent depend on the shape, on the
    // number of points; size and variables found no crossover (derivatives.md, "D2 as built")
    let few_points = shape.points <= POINT_CROSSOVER;
    match (op, at) {
        // ties go to Direct, which keeps today's forms. Formulas: both paths make the same
        // `diff`s, J only makes more of them (every entry, not the n it needs), so Direct
        // is never slower: div and curl save n² − n of them, the Hessian about half.
        (Operation::Gradient, Where::Formula) => Path::Direct,
        (Operation::Divergence, Where::Formula) => Path::Direct,
        (Operation::Curl, Where::Formula) => Path::Direct,
        (Operation::Hessian, Where::Formula) => Path::Direct,
        (Operation::HessianDeterminant, Where::Formula) => Path::Direct,
        // Points: duals (D1), nothing to build, against compiling each derivative formula,
        // built once: duals win up to ~700 points (0.2-0.3x the time at 100, 1.1-1.4x at 1000,
        // 2-3x at 10000: perf.rs `derivative_paths`, release, 2026-12-05). div and curl have a
        // built-once Direct too (`CompiledPartials::divergence`, `::curl`, D2b), which breaks even
        // earlier, at 100 to 450 points (J/D 0.02-0.06x at 1 point, 0.3-0.9x at 100, 1.9-9.9x
        // at 1000 to 10000: 2026-12-11).
        (Operation::Gradient | Operation::Directional | Operation::Tangent, Where::Point) => {
            if few_points {
                Path::Jacobian
            } else {
                Path::Direct
            }
        }
        (Operation::Divergence | Operation::Curl, Where::Point) => {
            if shape.points <= FIELD_POINT_CROSSOVER {
                Path::Jacobian
            } else {
                Path::Direct
            }
        }
        // one way only: a derivative as a formula has no J path that isn't the same code (a
        // directional derivative is J·u of numbers, and a tangent is numbers at a point), and
        // second derivatives at a point would need duals of duals (not built)
        (Operation::Directional, Where::Formula) => Path::Direct,
        (Operation::Tangent, Where::Formula) => Path::Direct,
        (Operation::Hessian, Where::Point) => Path::Direct,
        (Operation::HessianDeterminant, Where::Point) => Path::Direct,
    }
}

/// Partial derivatives ∂partsᵢ/∂varsⱼ of the formulas a path needs: the whole grid at once
/// for `Path::Jacobian`, each asked for on its own for `Path::Direct`.
struct Partials<'a> {
    parts: &'a [Expr],
    vars: &'a [String],
    grid: Option<Vec<Vec<Expr>>>,
}

impl<'a> Partials<'a> {
    fn new(parts: &'a [Expr], vars: &'a [String], path: Path) -> Result<Partials<'a>> {
        let grid = match path {
            Path::Direct => None,
            Path::Jacobian => Some(jacobian::partials(parts, vars)?),
        };
        Ok(Partials { parts, vars, grid })
    }

    /// ∂partsᵢ/∂varsⱼ.
    fn get(&self, i: usize, j: usize) -> Result<Expr> {
        match &self.grid {
            Some(grid) => Ok(grid[i][j].clone()),
            None => diff(&self.parts[i], &self.vars[j]),
        }
    }
}

fn subtract(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}

/// ∇f in `vars`: one partial each, simplified.
pub fn gradient_formula(f: &Expr, vars: &[String], path: Path) -> Result<Vec<Expr>> {
    let parts = std::slice::from_ref(f);
    let partials = Partials::new(parts, vars, path)?;
    (0..vars.len()).map(|j| settled(partials.get(0, j)?)).collect()
}

/// div F = Σ ∂Fᵢ/∂xᵢ, simplified.
pub fn divergence_formula(parts: &[Expr], vars: &[String], path: Path) -> Result<Expr> {
    let partials = Partials::new(parts, vars, path)?;
    let terms = (0..parts.len().min(vars.len())).map(|i| partials.get(i, i)).collect::<Result<Vec<_>>>()?;
    settled(sum_of(terms))
}

/// curl F: in ℝ³ its three components, in ℝ² the one Q_x − P_y.
pub fn curl_formula(parts: &[Expr], vars: &[String], path: Path) -> Result<Vec<Expr>> {
    let n = parts.len();
    if n != vars.len() || !(2..=3).contains(&n) {
        return Err(MathError::new(format!(
            "curl() needs a vector field of 2 or 3 components, not {n}: curl(F) with F(x, y) or F(x, y, z)"
        )));
    }
    let partials = Partials::new(parts, vars, path)?;
    let d = |i: usize, j: usize| partials.get(i, j);
    let components = if n == 3 {
        vec![subtract(d(2, 1)?, d(1, 2)?), subtract(d(0, 2)?, d(2, 0)?), subtract(d(1, 0)?, d(0, 1)?)]
    } else {
        vec![subtract(d(1, 0)?, d(0, 1)?)]
    };
    components.into_iter().map(settled).collect()
}

/// The Hessian of f in `vars`, row by row, each entry simplified. `Direct` takes each mixed
/// partial once (f_xy for both f_xy and f_yx); `Jacobian` is the Jacobian of ∇f.
pub fn hessian_formula(f: &Expr, vars: &[String], path: Path) -> Result<Vec<Vec<Expr>>> {
    let gradient = vars.iter().map(|v| diff(f, v)).collect::<Result<Vec<_>>>()?;
    let n = vars.len();
    let mut rows = vec![vec![Expr::int(0); n]; n];
    match path {
        Path::Direct => {
            for i in 0..n {
                for j in i..n {
                    let entry = settled(diff(&gradient[i], &vars[j])?)?;
                    rows[j][i] = entry.clone();
                    rows[i][j] = entry;
                }
            }
        }
        Path::Jacobian => {
            for (i, row) in jacobian::partials(&gradient, vars)?.into_iter().enumerate() {
                for (j, entry) in row.into_iter().enumerate() {
                    rows[i][j] = settled(entry)?;
                }
            }
        }
    }
    Ok(rows)
}

/// The Hessian determinant f_aa·f_bb − f_ab² of f in `a` and `b`: `Direct` is
/// `calculus::hessian_det`, `Jacobian` is det J(∇f) with the symmetric f_ba taken as f_ab.
pub fn hessian_det_formula(f: &Expr, a: &str, b: &str, path: Path) -> Result<Expr> {
    match path {
        Path::Direct => hessian_det(f, a, b),
        Path::Jacobian => {
            if a == b {
                return Err(MathError::new(format!("hessdet needs two different variables, not {a} twice")));
            }
            let vars = [a.to_string(), b.to_string()];
            let gradient = [diff(f, a)?, diff(f, b)?];
            // det J(∇f) = f_aa·f_bb − f_ab·f_ba, each entry as `diff` gave it (keeping its guards)
            let grid = jacobian::partials(&gradient, &vars)?; // 2 × 2 by construction
            let product = |l: &Expr, r: &Expr| Expr::bin(BinOp::Mul, l.clone(), r.clone());
            // f_ba is not taken: it equals f_ab, but differentiated in the other order it is
            // written differently (sin(atan(x)·(−y))), and Canon can't see that f_ab·f_ba is
            // a square, so the answer printed in another form than the direct path's.
            // The square of f_ab is what `hessian_det` writes (derivatives.md, "D2 as built").
            let square = Expr::bin(BinOp::Pow, grid[0][1].clone(), Expr::int(2));
            settled(subtract(product(&grid[0][0], &grid[1][1]), square))
        }
    }
}

/// What a `CompiledPartials` gives at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reads {
    /// ∇f: every ∂f/∂varᵢ.
    Gradient,
    /// div F: the one sum of the n diagonal partials.
    Divergence,
    /// curl F: the components of `curl_at` (one in ℝ², three in ℝ³) from the off-diagonal ones.
    Curl,
}

/// The partials an operation needs, each compiled from `diff`: the way before duals (D1), and
/// the `Direct` path of every operation at a point. Built once for many points (an arrow
/// grid): a gradient's n partials, a divergence's n diagonal ones, a curl's off-diagonal ones
/// (2 in the plane, 6 in space: nothing else is differentiated).
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledPartials {
    reads: Reads,
    /// The (output i, variable j) of each compiled partial, in the order `at` uses them.
    partials: Vec<((usize, usize), Compiled)>,
}

/// The off-diagonal partials (i, j) of a curl in `n` components, in the order `curl_at` reads
/// them: 3D is (∂₂F₃ − ∂₃F₂, ∂₃F₁ − ∂₁F₃, ∂₁F₂ − ∂₂F₁) and 2D is ∂₁F₂ − ∂₂F₁.
fn curl_entries(n: usize) -> &'static [(usize, usize)] {
    if n == 3 { &[(2, 1), (1, 2), (0, 2), (2, 0), (1, 0), (0, 1)] } else { &[(1, 0), (0, 1)] }
}

impl CompiledPartials {
    fn build(
        reads: Reads,
        parts: &[Expr],
        vars: &[&str],
        entries: &[(usize, usize)],
    ) -> Result<CompiledPartials> {
        let partials = entries
            .iter()
            .map(|&(i, j)| Ok(((i, j), compile(&diff(&parts[i], vars[j])?, vars)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(CompiledPartials { reads, partials })
    }

    /// The compiled ∂f/∂varᵢ, in `vars`' order. An error where `diff` refuses (`min`, `max`).
    pub fn new(f: &Expr, vars: &[&str]) -> Result<CompiledPartials> {
        let entries: Vec<(usize, usize)> = (0..vars.len()).map(|j| (0, j)).collect();
        CompiledPartials::build(Reads::Gradient, std::slice::from_ref(f), vars, &entries)
    }

    /// The compiled ∂Fᵢ/∂varᵢ of a field, for `at` to give div F. An error where `diff`
    /// refuses, or when F doesn't have one component per variable.
    pub fn divergence(parts: &[Expr], vars: &[&str]) -> Result<CompiledPartials> {
        if parts.len() != vars.len() {
            return Err(MathError::new("div needs a vector field with one component per variable"));
        }
        let entries: Vec<(usize, usize)> = (0..vars.len()).map(|i| (i, i)).collect();
        CompiledPartials::build(Reads::Divergence, parts, vars, &entries)
    }

    /// The compiled off-diagonal ∂Fᵢ/∂varⱼ of a field in 2 or 3 variables, for `at` to give
    /// curl F.
    pub fn curl(parts: &[Expr], vars: &[&str]) -> Result<CompiledPartials> {
        let n = parts.len();
        if n != vars.len() || !(2..=3).contains(&n) {
            return Err(MathError::new("curl needs a vector field of 2 or 3 components"));
        }
        CompiledPartials::build(Reads::Curl, parts, vars, curl_entries(n))
    }

    /// What it was built for, at `point`: the gradient's n partials, `[div F]`, or curl F's
    /// components (as `gradient_at`, `divergence_at` and `curl_at` give them).
    #[must_use]
    pub fn at(&self, point: &[f64]) -> Vec<f64> {
        let values: Vec<f64> = self.partials.iter().map(|(_, p)| p.eval(point)).collect();
        match self.reads {
            Reads::Gradient => values,
            Reads::Divergence => vec![values.iter().sum()],
            // the entries come in pairs (plus, minus): ∂ᵢFⱼ − ∂ⱼFᵢ in `curl_entries`' order
            Reads::Curl => values.chunks(2).map(|pair| pair[0] - pair[1]).collect(),
        }
    }
}

/// ∇f(p), one partial per variable. NaN where there is none (a kink).
pub fn gradient_at(f: &Expr, vars: &[&str], point: &[f64], path: Path) -> Result<Vec<f64>> {
    match path {
        Path::Jacobian => Ok(compile(f, vars)?.gradient_at(point)),
        Path::Direct => Ok(CompiledPartials::new(f, vars)?.at(point)),
    }
}

/// f(p) and the slopes at p (a tangent's numbers).
pub fn tangent_at(f: &Expr, vars: &[&str], point: &[f64], path: Path) -> Result<(f64, Vec<f64>)> {
    let value = compile(f, vars)?.eval(point);
    Ok((value, gradient_at(f, vars, point, path)?))
}

/// The derivative of f at p along `direction`: J·u. One dual pass for `Jacobian`, the
/// gradient's dot product for `Direct`.
pub fn directional_at(f: &Expr, vars: &[&str], point: &[f64], direction: &[f64], path: Path) -> Result<f64> {
    if direction.len() != point.len() {
        return Err(MathError::new("a direction has one component per variable"));
    }
    match path {
        Path::Jacobian => Ok(compile(f, vars)?.eval_jvp(point, direction).1),
        Path::Direct => {
            let slopes = CompiledPartials::new(f, vars)?.at(point);
            Ok(slopes.iter().zip(direction).filter(|(_, u)| **u != 0.0).map(|(s, u)| s * u).sum())
        }
    }
}

/// The point must have one coordinate per variable.
fn check_point(vars: &[&str], point: &[f64]) -> Result<()> {
    if point.len() == vars.len() {
        Ok(())
    } else {
        Err(MathError::new("a point has one coordinate per variable"))
    }
}

/// div F at p: the trace of J(p) (`Direct` takes only the diagonal). For many points build
/// `CompiledPartials::divergence` once instead.
pub fn divergence_at(parts: &[Expr], vars: &[&str], point: &[f64], path: Path) -> Result<f64> {
    check_point(vars, point)?;
    match path {
        Path::Jacobian => {
            let grid = jacobian::at(parts, vars, point)?;
            Ok((0..parts.len().min(vars.len())).map(|i| grid[i][i]).sum())
        }
        Path::Direct => Ok(CompiledPartials::divergence(parts, vars)?.at(point)[0]),
    }
}

/// curl F at p: one number in ℝ², three in ℝ³, from the entries of J(p) (`Direct` takes
/// only the off-diagonal ones). For many points build `CompiledPartials::curl` once instead.
pub fn curl_at(parts: &[Expr], vars: &[&str], point: &[f64], path: Path) -> Result<Vec<f64>> {
    let n = parts.len();
    if n != vars.len() || !(2..=3).contains(&n) {
        return Err(MathError::new("curl needs a vector field of 2 or 3 components"));
    }
    check_point(vars, point)?;
    match path {
        Path::Jacobian => {
            let d = jacobian::at(parts, vars, point)?;
            Ok(if n == 3 {
                vec![d[2][1] - d[1][2], d[0][2] - d[2][0], d[1][0] - d[0][1]]
            } else {
                vec![d[1][0] - d[0][1]]
            })
        }
        Path::Direct => Ok(CompiledPartials::curl(parts, vars)?.at(point)),
    }
}
