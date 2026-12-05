//! Evaluating `rootsum(p, z, f)` (I3c2, docs/design/cas/i3-risch.md, decision 6): Σ f(α)
//! over the complex roots α of p, found once when compiling (`roots`). The body is lowered
//! to a small complex tree, evaluated once per root with `Complex<S>` (so with dual numbers
//! too), and the real parts added up.
//!
//! What a body may hold: numbers, the root z, inputs, + − × ÷, whole powers, and ln of a
//! polynomial in z and at most one input x: what the Risch algorithm writes (α·ln S(α, x))
//! and its derivatives. Anything else is an error when compiling, saying so.
//!
//! **The log is continuous on ℝ.** ln S(α, x) with the principal log would jump wherever
//! S(α, x) crosses the negative reals, and so would the plot. Instead S(α, ·)'s roots rₖ
//! are found when compiling (they don't depend on x), and
//!
//! ```text
//! ln S(α, x) = ln(lead) + Σₖ ln(x − rₖ),   ln(x − r) = ln|x − r| + i·arg(x − r)
//! arg(x − r) = atan((x − a)/b) − sign(b)·π/2   for r = a + ib, b ≠ 0
//! ```
//!
//! which is continuous in x (a branch of arg, differing from the principal one by a
//! constant), with derivative 1/(x − r). A real root (b = 0) adds ln|x − r| and a constant
//! arg (0): where it's not constant, x = r, the sum has a log singularity anyway.

use std::f64::consts::FRAC_PI_2;

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::poly::Poly;
use crate::cas::simplify::simplify;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr, Func, Var, free_vars};
use crate::numeric::complex::Complex;
use crate::numeric::roots::{MAX_ROOTS_DEGREE, roots};
use crate::numeric::scalar::Scalar;

/// A root sum, compiled: the roots, and the body to evaluate at each.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RootSumNode {
    roots: Vec<Complex<f64>>,
    body: CNode,
}

/// The body, lowered: like `Node`, complex-valued.
#[derive(Debug, Clone, PartialEq)]
enum CNode {
    Const(Complex<f64>),
    /// The root being summed over.
    Root,
    /// An input (or an integration variable), real.
    Slot(usize),
    Neg(Box<CNode>),
    /// + − × ÷ (never `Pow`).
    Bin(BinOp, Box<CNode>, Box<CNode>),
    /// A whole power.
    Pow(Box<CNode>, i64),
    /// ln of a polynomial in one slot (or none: a number), per root: ln of its lead and its
    /// roots in that slot.
    Ln {
        slot: Option<usize>,
        at: Vec<LnAt>,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct LnAt {
    ln_lead: Complex<f64>,
    roots: Vec<Complex<f64>>,
}

/// Below this, a root's imaginary part counts as 0 (relative to its size).
const REAL_ENOUGH: f64 = 1e-13;

/// `rootsum(poly, z, body)` compiled, with `scope[i]` the variable in slot i. An error
/// saying why when p isn't a square-free polynomial with exact coefficients of degree at
/// most `MAX_ROOTS_DEGREE`, its roots aren't found, or the body holds something it can't
/// evaluate.
pub(crate) fn lower_root_sum(poly: &Expr, z: &Var, body: &Expr, scope: &[String]) -> Result<RootSumNode> {
    let refuse = |why: &str| MathError::new(format!("rootsum can't be evaluated: {why}"));
    let var = Canon::of(&Expr::Var(z.clone())).ok_or_else(|| refuse("its variable"))?;
    let p = crate::cas::canon::expand(poly)
        .ok()
        .and_then(|e| Canon::of(&e))
        .and_then(|c| Poly::of(&c, &var))
        .ok_or_else(|| {
            refuse("the first argument must be a polynomial in its variable, with exact coefficients")
        })?;
    let degree = p.degree().filter(|&d| d > 0).ok_or_else(|| refuse("its polynomial has no roots"))?;
    if degree > MAX_ROOTS_DEGREE {
        return Err(refuse(&format!("its polynomial is of degree above {MAX_ROOTS_DEGREE}")));
    }
    if p.gcd(&p.derivative().ok_or_else(|| refuse("too big"))?).and_then(|g| g.degree()) != Some(0) {
        return Err(refuse("its polynomial has a repeated root"));
    }
    let coefficients: Vec<Complex<f64>> = p.coeffs().iter().map(|c| Complex::new(c.to_f64(), 0.0)).collect();
    let found = roots(&coefficients).ok_or_else(|| refuse("its polynomial's roots weren't found"))?;
    let body = lower(body, z.as_str(), scope, &found)?;
    Ok(RootSumNode { roots: found, body })
}

fn lower(e: &Expr, z: &str, scope: &[String], at: &[Complex<f64>]) -> Result<CNode> {
    let go = |e: &Expr| lower(e, z, scope, at).map(Box::new);
    Ok(match e {
        Expr::Num(n) => CNode::Const(Complex::new(n.to_f64(), 0.0)),
        // a root sum's value is real; i in its body is refused like anywhere in a plot
        Expr::Const(c) => CNode::Const(Complex::new(c.real_value()?, 0.0)),
        Expr::Var(name) if name == z => CNode::Root,
        Expr::Var(name) => CNode::Slot(
            scope
                .iter()
                .rposition(|v| v.as_str() == name.as_str())
                .expect("compile() checked every free variable is an input"),
        ),
        Expr::Neg(a) => CNode::Neg(go(a)?),
        Expr::Bin(BinOp::Pow, a, k) => match whole(k) {
            Some(k) => CNode::Pow(go(a)?, k),
            None => return Err(cannot("a power that isn't a whole number")),
        },
        Expr::Bin(op, a, b) => CNode::Bin(*op, go(a)?, go(b)?),
        Expr::Call(Func::Ln | Func::Log, arg) => lower_ln(arg, z, scope, at)?,
        Expr::Call(f, _) => return Err(cannot(f.name())),
        Expr::Call2(f, ..) => return Err(cannot(f.name())),
        Expr::Diff(..) => unreachable!("compile() expanded every diff()"),
        Expr::Integrate { .. } => return Err(cannot("integrate")),
        Expr::RootSum { .. } => return Err(cannot("rootsum")),
        Expr::Sum { kind, .. } => return Err(cannot(kind.name())),
        Expr::Piecewise { .. } => return Err(cannot("a piecewise function")),
        Expr::Guarded(..) => return Err(cannot("conditions")),
    })
}

fn cannot(what: &str) -> MathError {
    MathError::new(format!(
        "rootsum can't be evaluated: its body may hold only + − × ÷, whole powers and ln of a polynomial, not {what}"
    ))
}

/// A whole number (at most 64 in size, as a power).
fn whole(k: &Expr) -> Option<i64> {
    let Expr::Num(n) = k else { return None };
    let k = n.exact_integer()?.to_i64()?;
    (k.abs() <= 64).then_some(k)
}

/// ln of `arg`: a polynomial in z and at most one variable x. Its coefficients in x, each an
/// expression in z, are its Taylor coefficients at x = 0 (exact: a polynomial's are), each
/// evaluated at every root α; then the roots in x of S(α, x).
#[inline(never)]
fn lower_ln(arg: &Expr, z: &str, scope: &[String], at: &[Complex<f64>]) -> Result<CNode> {
    let mut others = free_vars(arg);
    others.remove(z);
    if others.len() > 1 {
        return Err(cannot("ln of more than one variable"));
    }
    let x = others.pop_first();
    let coefficients: Vec<Expr> = match &x {
        None => vec![arg.clone()],
        Some(x) => taylor_coefficients(arg, x)?,
    };
    // each coefficient, a function of z alone, lowered and evaluated at every root
    let lowered: Vec<CNode> = coefficients.iter().map(|c| lower(c, z, scope, at)).collect::<Result<_>>()?;
    let mut per_root = Vec::with_capacity(at.len());
    for j in 0..at.len() {
        let mut values: Vec<Complex<f64>> = lowered.iter().map(|c| eval_c::<f64>(c, j, at, &[])).collect();
        let size = values.iter().map(|c| c.abs()).fold(0.0, f64::max);
        while values.last().is_some_and(|c| c.abs() <= 1e-14 * size) {
            values.pop();
        }
        let lead = *values.last().ok_or_else(|| cannot("ln of 0"))?;
        let roots = roots(&values).ok_or_else(|| cannot("an ln whose polynomial's roots weren't found"))?;
        per_root.push(LnAt { ln_lead: lead.ln(), roots });
    }
    let slot = x.map(|x| {
        scope.iter().rposition(|v| *v == x).expect("compile() checked every free variable is an input")
    });
    Ok(CNode::Ln { slot, at: per_root })
}

/// The coefficients c₀, c₁, … of `e` as a polynomial in x: cₖ = (∂ᵏe/∂xᵏ at 0)/k!, until a
/// derivative is 0. An error past degree `MAX_ROOTS_DEGREE` (then it isn't a polynomial in
/// x, or is too big).
fn taylor_coefficients(e: &Expr, x: &str) -> Result<Vec<Expr>> {
    let mut coefficients = Vec::new();
    let mut d = e.clone();
    let mut factorial = 1i64;
    for k in 0..=MAX_ROOTS_DEGREE + 1 {
        let simplified = simplify(&d).expr;
        if matches!(&simplified, Expr::Num(n) if n.is_int(0)) {
            return Ok(coefficients);
        }
        if k > MAX_ROOTS_DEGREE {
            break;
        }
        let at_zero = substitute(&simplified, x, &Expr::int(0))?;
        coefficients.push(Expr::bin(BinOp::Div, at_zero, Expr::int(factorial)));
        factorial = factorial.saturating_mul(i64::try_from(k).unwrap_or(i64::MAX) + 1);
        d = diff(&simplified, x)?;
    }
    Err(cannot("ln of something that isn't a polynomial in its variable"))
}

/// Σ Re f(α) over the roots.
pub(crate) fn eval_root_sum<S: Scalar>(node: &RootSumNode, slots: &[S]) -> S {
    let mut sum = S::constant(0.0);
    for j in 0..node.roots.len() {
        sum = sum + eval_c(&node.body, j, &node.roots, slots).re;
    }
    sum
}

/// The body at root j.
fn eval_c<S: Scalar>(node: &CNode, j: usize, roots: &[Complex<f64>], slots: &[S]) -> Complex<S> {
    let go = |n: &CNode| eval_c(n, j, roots, slots);
    match node {
        CNode::Const(c) => Complex::constant(*c),
        CNode::Root => Complex::constant(roots[j]),
        CNode::Slot(i) => Complex::real(slots[*i]),
        CNode::Neg(a) => -go(a),
        CNode::Bin(op, a, b) => {
            let (a, b) = (go(a), go(b));
            match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
                BinOp::Pow => unreachable!("lowered to CNode::Pow"),
            }
        }
        CNode::Pow(a, k) => go(a).powi(*k),
        CNode::Ln { slot, at } => continuous_ln(&at[j], slot.map(|s| slots[s])),
    }
}

/// ln S(α, x) on the continuous branch (see the module's doc).
fn continuous_ln<S: Scalar>(at: &LnAt, x: Option<S>) -> Complex<S> {
    let mut value = Complex::constant(at.ln_lead);
    let Some(x) = x else { return value };
    for r in &at.roots {
        let dx = x - S::constant(r.re);
        let b = r.im;
        let modulus = S::apply(Func::Ln, dx * dx + S::constant(b * b)) / S::constant(2.0);
        let arg = if b.abs() <= REAL_ENOUGH * (1.0 + r.re.abs()) {
            S::constant(0.0)
        } else {
            S::apply(Func::Atan, dx / S::constant(b)) - S::constant(b.signum() * FRAC_PI_2)
        };
        value = value + Complex::new(modulus, arg);
    }
    value
}

/// Nodes visited per evaluation: the body once per root, each ln once per root in x.
pub(crate) fn root_sum_cost(node: &RootSumNode) -> f64 {
    node.roots.len() as f64 * c_cost(&node.body)
}

fn c_cost(node: &CNode) -> f64 {
    match node {
        CNode::Const(_) | CNode::Root | CNode::Slot(_) => 1.0,
        CNode::Neg(a) | CNode::Pow(a, _) => 1.0 + c_cost(a),
        CNode::Bin(_, a, b) => 1.0 + c_cost(a) + c_cost(b),
        CNode::Ln { at, .. } => 1.0 + at.iter().map(|a| a.roots.len()).max().unwrap_or(0) as f64 * 4.0,
    }
}
