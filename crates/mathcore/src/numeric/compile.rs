//! Expression tree → fast evaluator.
//!
//! ```
//! use mathcore::{compile, parse};
//! let f = compile(&parse("x^2 + y").unwrap(), &["x", "y"]).unwrap();
//! assert_eq!(f.eval(&[3.0, 1.0]), 10.0);
//! ```
//!
//! Compiling does the slow work once: it works out every `diff()`, checks every variable
//! is an input, and replaces variable names with slot numbers. Evaluating is then a walk
//! over a small tree of plain numbers, with no string lookups.
//!
//! Evaluation is pure, and undefined points (log(-1), 1/0, ...) come out as NaN or ±∞
//! instead of errors, like numpy did.

use crate::cas::calculus::expand_calculus;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Expr, Func, Func2, Rel, SumKind, free_vars};
use crate::lang::number::Number;
use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::numeric::dual::Dual;
use crate::numeric::quadrature::{GAUSS_LEGENDRE_64, NODE_COUNT};
use crate::numeric::root_sum::{RootSumNode, eval_root_sum, lower_root_sum, root_sum_cost};
use crate::numeric::special;

/// The most node evaluations one point may take. Each nested `integrate()` multiplies its
/// integrand's cost by 64, so 4 nested integrals of anything reach this; 3 are fine.
pub const MAX_COST: f64 = 50_000_000.0;

/// The most terms one `sum` or `product` may have at a point (7a): past it the value is
/// undefined. Measured 2026-12-04 in a debug build: 100 000 terms of `sin(n)/n` take ~4 ms,
/// and of `gamma(n)*sin(n)*exp(-n/1e5)` ~11 ms, so a point stays far under a frame (a plot
/// of many points is what the cost limit guards), and `node_cost` counts a sum with
/// moving bounds as this many terms.
pub const MAX_SUM_TERMS: usize = 100_000;

/// What one `polygamma` counts as, in nodes: its worst case (order 50 at negative x) takes
/// about as long as 300 ordinary nodes. Measured; see the cost test in tests/special.rs.
const POLYGAMMA_COST: f64 = 300.0;

/// What one `besselJ` counts as, in nodes: its worst case (order 1000 with x below it, ~1 400
/// steps of backward recurrence) takes 53× as long as `sin` in a debug build, measured
/// 2026-11-24 (polygamma's worst case, 300×). Order 3 is 2–3×.
const BESSEL_COST: f64 = 60.0;

/// What one `eval_jvp` costs, in `eval`s: measured 2026-11-25 in a debug build, 2× for
/// arithmetic, 3–4× with functions (each one also evaluates its compiled derivative), 6.3×
/// for an integral; rounded up.
pub const DUAL_COST: f64 = 8.0;

/// A compiled expression: call `eval` with one value per input, in input order.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    inputs: Vec<String>,
    root: Node,
    /// Inputs plus one slot per level of nested `integrate()`.
    slot_count: usize,
}

/// Like `Expr`, but variables are slot numbers and there's no `diff` left. Read by the
/// evaluators here and by `wgsl.rs`, which writes it out for the GPU.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Const(f64),
    Slot(usize),
    Neg(Box<Node>),
    Bin(BinOp, Box<Node>, Box<Node>),
    Call(Func, Box<Node>),
    Call2(Func2, Box<Node>, Box<Node>),
    /// ∫ from lo to hi of f, with the variable of integration in `slot`.
    Integrate {
        f: Box<Node>,
        slot: usize,
        lo: Box<Node>,
        hi: Box<Node>,
    },
    /// Σ over the roots of a polynomial (I3c2, `root_sum.rs`).
    RootSum(Box<RootSumNode>),
    /// The terms of f for the whole numbers from ⌊lo⌋ to ⌊hi⌋, added or multiplied, the
    /// variable in `slot` (7a). `terms` is how many there are when both bounds are constants.
    Sum {
        kind: SumKind,
        f: Box<Node>,
        slot: usize,
        lo: Box<Node>,
        hi: Box<Node>,
        terms: Option<f64>,
    },
    /// The value of the first piece whose check passes, else the otherwise, else NaN (7d).
    Piecewise {
        pieces: Vec<(Check, Node)>,
        otherwise: Option<Box<Node>>,
    },
    /// The value where every check passes, NaN elsewhere (C2c′).
    Guarded(Box<Node>, Vec<Check>),
}

/// A `Condition`, compiled.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Check {
    NonZero(Node),
    Defined(Node),
    Compare(Vec<Node>, Vec<Rel>),
    /// A whole number (C4c).
    Integer(Node),
}

/// Compile `expr` into a function of `inputs`, in that order.
pub fn compile(expr: &Expr, inputs: &[&str]) -> Result<Compiled> {
    let expr = expand_calculus(expr)?;
    let unknown: Vec<String> =
        free_vars(&expr).into_iter().filter(|name| !inputs.contains(&name.as_str())).collect();
    if !unknown.is_empty() {
        return Err(MathError::new(format!("Unknown variable(s): {}", unknown.join(", "))));
    }

    let mut scope: Vec<String> = inputs.iter().map(|s| s.to_string()).collect();
    let mut slot_count = scope.len();
    let root = lower(&expr, &mut scope, &mut slot_count)?;
    let compiled = Compiled { inputs: scope, root, slot_count };
    if compiled.cost() > MAX_COST {
        return Err(MathError::new(format!(
            "This needs about {:.0} million evaluations per point (each nested integral costs 64× its inside); the limit is {:.0} million",
            compiled.cost() / 1e6,
            MAX_COST / 1e6
        )));
    }
    Ok(compiled)
}

/// `scope[i]` is the variable in slot i. Integrals push their variable while lowering
/// their integrand, so an inner `t` shadows an outer one. An error only from a `rootsum`
/// it can't evaluate (`root_sum.rs`).
fn lower(expr: &Expr, scope: &mut Vec<String>, slot_count: &mut usize) -> Result<Node> {
    let mut go = |e: &Expr, scope: &mut Vec<String>| lower(e, scope, slot_count).map(Box::new);
    Ok(match expr {
        Expr::Num(value) => Node::Const(value.to_f64()),
        // i is refused (C4b): the real evaluator has no value for it, until Step 8
        Expr::Const(c) => Node::Const(c.real_value()?),
        Expr::Var(name) => {
            let slot = scope.iter().rposition(|v| v == name);
            Node::Slot(slot.expect("compile() checked every free variable is an input"))
        }
        Expr::Neg(f) => Node::Neg(go(f, scope)?),
        Expr::Bin(op, a, b) => match coefficient_over(*op, a, b) {
            Some((a, b)) => Node::Bin(*op, go(&a, scope)?, go(&b, scope)?),
            None => Node::Bin(*op, go(a, scope)?, go(b, scope)?),
        },
        Expr::Call(func, a) => Node::Call(*func, go(a, scope)?),
        Expr::Call2(func, a, b) => Node::Call2(*func, go(a, scope)?, go(b, scope)?),
        Expr::Diff(_, _) => unreachable!("expand_calculus() replaced every diff()"),
        Expr::Integrate { f, var, lo, hi } => {
            let (lo, hi) = (go(lo, scope)?, go(hi, scope)?);
            let slot = scope.len();
            scope.push(var.clone());
            let f = go(f, scope);
            scope.pop();
            *slot_count = (*slot_count).max(slot + 1);
            Node::Integrate { f: f?, slot, lo, hi }
        }
        Expr::RootSum { poly, var, body } => Node::RootSum(Box::new(lower_root_sum(poly, var, body, scope)?)),
        Expr::Sum { kind, f, var, lo, hi } => lower_sum(*kind, [f, lo, hi], var, scope, slot_count)?,
        Expr::Piecewise { pieces, otherwise } => {
            lower_piecewise(pieces, otherwise.as_deref(), scope, slot_count)?
        }
        Expr::Guarded(value, conditions) => {
            let value = go(value, scope)?;
            Node::Guarded(value, lower_checks(conditions, scope, slot_count)?)
        }
    })
}

/// A sum or product, lowered: its variable gets a slot while its body is. A constant bound
/// that makes more terms than `MAX_SUM_TERMS` is refused here, with the reason. Out of
/// `lower`'s frame, which every level of a tree takes.
#[inline(never)]
fn lower_sum(
    kind: SumKind,
    [f, lo, hi]: [&Expr; 3],
    var: &str,
    scope: &mut Vec<String>,
    slot_count: &mut usize,
) -> Result<Node> {
    let lo_node = lower(lo, scope, slot_count)?;
    let hi_node = lower(hi, scope, slot_count)?;
    let (slot, body) = lower_body(f, var, scope, slot_count);
    finish_sum(kind, [lo, hi], [lo_node, hi_node], (slot, body?), slot_count)
}

/// A sum's body, with its variable in a new slot (returned).
#[inline(never)]
fn lower_body(f: &Expr, var: &str, scope: &mut Vec<String>, slot_count: &mut usize) -> (usize, Result<Node>) {
    let slot = scope.len();
    scope.push(var.to_string());
    let body = lower(f, scope, slot_count);
    scope.pop();
    *slot_count = (*slot_count).max(slot + 1);
    (slot, body)
}

/// The sum node, once its parts are lowered: with its term count when both bounds are
/// constants, and refused when that's past `MAX_SUM_TERMS`.
#[inline(never)]
fn finish_sum(
    kind: SumKind,
    [lo, hi]: [&Expr; 2],
    [lo_node, hi_node]: [Node; 2],
    (slot, body): (usize, Node),
    slot_count: &usize,
) -> Result<Node> {
    let mut terms = None;
    if free_vars(lo).is_empty() && free_vars(hi).is_empty() {
        let mut slots = vec![0.0; *slot_count];
        let (a, b) = (eval_node(&lo_node, &mut slots), eval_node(&hi_node, &mut slots));
        let count = term_count(a, b);
        if count.is_none_or(|n| n > MAX_SUM_TERMS as f64) {
            let shown = count.map_or("too many".to_string(), |n| format!("{n:.0}"));
            return Err(MathError::new(format!(
                "{}(…) from {a} to {b} has {shown} terms; the most is {MAX_SUM_TERMS}",
                kind.name()
            )));
        }
        terms = count;
    }
    Ok(Node::Sum { kind, f: Box::new(body), slot, lo: Box::new(lo_node), hi: Box::new(hi_node), terms })
}

/// How many whole numbers from ⌊a⌋ to ⌊b⌋ (0 when b is below a): `None` when a bound is NaN
/// or beyond what an f64 holds exactly.
fn term_count(a: f64, b: f64) -> Option<f64> {
    const EXACT: f64 = 9_007_199_254_740_992.0; // 2^53
    let (a, b) = (a.floor(), b.floor());
    if !(a.abs() <= EXACT && b.abs() <= EXACT) {
        return None;
    }
    Some((b - a + 1.0).max(0.0))
}

/// A piecewise function, lowered. Out of `lower`'s frame.
#[inline(never)]
fn lower_piecewise(
    pieces: &[(Condition, Expr)],
    otherwise: Option<&Expr>,
    scope: &mut Vec<String>,
    slot_count: &mut usize,
) -> Result<Node> {
    let mut lowered = Vec::with_capacity(pieces.len());
    for (condition, value) in pieces {
        let mut check = lower_checks(std::slice::from_ref(condition), scope, slot_count)?;
        let check = check.pop().expect("one check for one condition");
        lowered.push((check, lower(value, scope, slot_count)?));
    }
    let otherwise = otherwise.map(|e| lower(e, scope, slot_count)).transpose()?.map(Box::new);
    Ok(Node::Piecewise { pieces: lowered, otherwise })
}

/// The conditions of a guard, compiled. Out of `lower`'s frame, which every level of a tree
/// takes in a debug build (C4c's arm here put the deepest `hessdet` past half the stack).
#[inline(never)]
fn lower_checks(
    conditions: &[Condition],
    scope: &mut Vec<String>,
    slot_count: &mut usize,
) -> Result<Vec<Check>> {
    let mut go = |e: &Expr, scope: &mut Vec<String>| lower(e, scope, slot_count);
    let mut checks = Vec::with_capacity(conditions.len());
    for c in conditions {
        checks.push(match c {
            Condition::NonZero(e) => Check::NonZero(go(e, scope)?),
            Condition::Defined(e) => Check::Defined(go(e, scope)?),
            Condition::Integer(e) => Check::Integer(go(e, scope)?),
            Condition::Compare { sides, ops } => {
                Check::Compare(sides.iter().map(|e| go(e, scope)).collect::<Result<_>>()?, ops.clone())
            }
        });
    }
    Ok(checks)
}

/// c·u / (d·v) with c and d exact, as Canon writes a coefficient (`n*y^18/d`), when c or
/// d alone is past f64's range: (c/d)·u / v, the quotient worked out exactly first, so it
/// isn't ∞/∞. `None` otherwise, to round each number as written.
fn coefficient_over(op: BinOp, a: &Expr, b: &Expr) -> Option<(Expr, Expr)> {
    if op != BinOp::Div {
        return None;
    }
    let (Number::Exact(c), Number::Exact(d)) = (leading_number(a)?, leading_number(b)?) else {
        return None;
    };
    if c.to_f64().is_finite() && d.to_f64().is_finite() {
        return None;
    }
    let quotient = Number::Exact(c.checked_div(d)?);
    Some((with_leading_number(a, quotient), with_leading_number(b, Number::int(1))))
}

/// The number a product starts with: e itself, or the leftmost factor of a · b · ….
fn leading_number(e: &Expr) -> Option<&Number> {
    match e {
        Expr::Num(n) => Some(n),
        Expr::Bin(BinOp::Mul, a, _) => leading_number(a),
        Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// e with `leading_number(e)` replaced by n.
fn with_leading_number(e: &Expr, n: Number) -> Expr {
    match e {
        Expr::Bin(BinOp::Mul, a, b) => Expr::bin(BinOp::Mul, with_leading_number(a, n), (**b).clone()),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => Expr::Num(n),
    }
}

impl Compiled {
    #[must_use]
    pub fn inputs(&self) -> &[String] {
        &self.inputs
    }

    /// The tree, with variables as slots (inputs first, in order).
    pub(crate) fn root(&self) -> &Node {
        &self.root
    }

    /// How many nodes one `eval` visits: a measure of how slow it is.
    #[must_use]
    pub fn cost(&self) -> f64 {
        node_cost(&self.root)
    }

    /// The value at one point. `args` holds one value per input, in input order.
    ///
    /// Panics if `args` has the wrong length: that's a bug in the caller, not bad input.
    #[must_use]
    pub fn eval(&self, args: &[f64]) -> f64 {
        assert_eq!(
            args.len(),
            self.inputs.len(),
            "expected {} argument(s) {:?}",
            self.inputs.len(),
            self.inputs
        );
        let mut slots = vec![0.0; self.slot_count];
        slots[..args.len()].copy_from_slice(args);
        eval_node(&self.root, &mut slots)
    }

    /// The value at `args` and the derivative there in `direction`: (f(p), J(p)·u), by dual
    /// numbers (D1, docs/design/derivatives.md), exact to float precision. A direction of
    /// one 1 and the rest 0 gives that input's partial derivative. The derivative is NaN
    /// where there is none (a kink, a jump), or ±∞ where it's infinite (√x at 0).
    ///
    /// Panics if `args` or `direction` has the wrong length: a bug in the caller.
    #[must_use]
    pub fn eval_jvp(&self, args: &[f64], direction: &[f64]) -> (f64, f64) {
        assert_eq!(
            args.len(),
            self.inputs.len(),
            "expected {} argument(s) {:?}",
            self.inputs.len(),
            self.inputs
        );
        assert_eq!(direction.len(), args.len(), "one direction component per input");
        let mut slots = vec![Dual::constant(0.0); self.slot_count];
        for (slot, (&x, &u)) in slots.iter_mut().zip(args.iter().zip(direction)) {
            *slot = Dual::seeded(x, u);
        }
        let result = eval_node(&self.root, &mut slots);
        (result.re, result.du)
    }

    /// Every partial derivative at `args`, in input order: one `eval_jvp` per input, each
    /// along that input's axis (∇f at a point, or the row of J(p) for this output).
    #[must_use]
    pub fn gradient_at(&self, args: &[f64]) -> Vec<f64> {
        let n = self.inputs.len();
        (0..n)
            .map(|i| {
                let axis: Vec<f64> = (0..n).map(|k| if k == i { 1.0 } else { 0.0 }).collect();
                self.eval_jvp(args, &axis).1
            })
            .collect()
    }
}

/// What the evaluator computes with: `f64` for values, `Dual` for a value and a derivative
/// (D1). One evaluator, compiled once per type, so the f64 copy is the evaluator as it
/// always was; Step 8's `Complex` is the next (complex.md approved this generic).
pub(crate) trait Scalar:
    Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Neg<Output = Self>
{
    fn constant(x: f64) -> Self;
    /// No value at all: NaN, and with dual numbers no derivative either.
    fn undefined() -> Self;
    /// The plain number: what conditions are checked on.
    fn value(self) -> f64;
    fn pow(self, exponent: Self) -> Self;
    fn apply(func: Func, u: Self) -> Self;
    /// Never called with a NaN value (the evaluator answers NaN first).
    fn apply2(func: Func2, a: Self, b: Self) -> Self;
}

impl Scalar for f64 {
    fn constant(x: f64) -> f64 {
        x
    }

    fn undefined() -> f64 {
        f64::NAN
    }

    fn value(self) -> f64 {
        self
    }

    fn pow(self, exponent: f64) -> f64 {
        self.powf(exponent)
    }

    fn apply(func: Func, u: f64) -> f64 {
        apply(func, u)
    }

    fn apply2(func: Func2, a: f64, b: f64) -> f64 {
        apply2(func, a, b)
    }
}

/// `slots` is scratch space: integrals write their variable into their own slot.
fn eval_node<S: Scalar>(node: &Node, slots: &mut [S]) -> S {
    match node {
        Node::Const(value) => S::constant(*value),
        Node::Slot(i) => slots[*i],
        Node::Neg(a) => -eval_node(a, slots),
        Node::Bin(op, a, b) => {
            let (a, b) = (eval_node(a, slots), eval_node(b, slots));
            match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
                BinOp::Pow => a.pow(b),
            }
        }
        Node::Call(func, a) => S::apply(*func, eval_node(a, slots)),
        Node::Call2(func, a, b) => {
            let (a, b) = (eval_node(a, slots), eval_node(b, slots));
            if a.value().is_nan() || b.value().is_nan() {
                return S::undefined(); // like numpy's minimum/maximum, unlike f64::min
            }
            S::apply2(*func, a, b)
        }
        Node::Integrate { f, slot, lo, hi } => integrate(f, *slot, lo, hi, slots),
        Node::RootSum(sum) => eval_root_sum(sum, slots),
        Node::Sum { kind, f, slot, lo, hi, .. } => eval_sum(*kind, f, *slot, lo, hi, slots),
        Node::Piecewise { pieces, otherwise } => eval_piecewise(pieces, otherwise.as_deref(), slots),
        Node::Guarded(value, checks) => {
            if checks.iter().all(|check| passes(check, slots)) {
                eval_node(value, slots)
            } else {
                S::undefined()
            }
        }
    }
}

/// ∫ from lo to hi of f, by the 64-node Gauss–Legendre rule. With dual numbers the bounds
/// and the integrand carry their derivatives through the sum, so Leibniz's rule and
/// differentiating under the integral sign come out by themselves. Out of `eval_node`'s
/// frame, which every level of nesting takes.
#[inline(never)]
fn integrate<S: Scalar>(f: &Node, slot: usize, lo: &Node, hi: &Node, slots: &mut [S]) -> S {
    // map [-1, 1] onto [lo, hi]: t = mid + half·x
    let (lo, hi) = (eval_node(lo, slots), eval_node(hi, slots));
    let two = S::constant(2.0);
    let (half, mid) = ((hi - lo) / two, (hi + lo) / two);
    let rule = &*GAUSS_LEGENDRE_64;
    let mut sum = S::constant(0.0);
    for (x, w) in rule.nodes.iter().zip(&rule.weights) {
        slots[slot] = mid + half * S::constant(*x);
        sum = sum + S::constant(*w) * eval_node(f, slots);
    }
    sum * half
}

/// The terms of f for n from ⌊lo⌋ to ⌊hi⌋, added (or multiplied). Undefined for more than
/// `MAX_SUM_TERMS` terms, or a NaN bound. With dual numbers the terms carry their derivatives
/// (the bounds' own are dropped: they're steps). Out of `eval_node`'s frame.
#[inline(never)]
fn eval_sum<S: Scalar>(kind: SumKind, f: &Node, slot: usize, lo: &Node, hi: &Node, slots: &mut [S]) -> S {
    let (lo, hi) = (eval_node(lo, slots).value(), eval_node(hi, slots).value());
    let Some(count) = term_count(lo, hi).filter(|n| *n <= MAX_SUM_TERMS as f64) else {
        return S::undefined();
    };
    let first = lo.floor();
    let mut total = S::constant(kind.identity());
    for k in 0..count as u64 {
        slots[slot] = S::constant(first + k as f64);
        let term = eval_node(f, slots);
        total = match kind {
            SumKind::Sum => total + term,
            SumKind::Product => total * term,
        };
    }
    total
}

/// The first piece whose check passes, its value; else the otherwise; else undefined.
#[inline(never)]
fn eval_piecewise<S: Scalar>(pieces: &[(Check, Node)], otherwise: Option<&Node>, slots: &mut [S]) -> S {
    for (check, value) in pieces {
        if passes(check, slots) {
            return eval_node(value, slots);
        }
    }
    otherwise.map_or_else(S::undefined, |value| eval_node(value, slots))
}

/// Whether a condition holds at the point: a number not 0, a number at all, or every
/// comparison of the chain (NaN fails them all). Checked on the plain numbers.
fn passes<S: Scalar>(check: &Check, slots: &mut [S]) -> bool {
    match check {
        Check::NonZero(e) => {
            let v = eval_node(e, slots).value();
            v.is_finite() && v != 0.0
        }
        Check::Defined(e) => eval_node(e, slots).value().is_finite(),
        Check::Integer(e) => {
            let v = eval_node(e, slots).value();
            v.is_finite() && v == v.trunc()
        }
        Check::Compare(sides, ops) => {
            let values: Vec<f64> = sides.iter().map(|e| eval_node(e, slots).value()).collect();
            values.windows(2).zip(ops).all(|(pair, op)| op.holds(pair[0], pair[1]))
        }
    }
}

/// A two-argument function of plain numbers (neither NaN).
pub(crate) fn apply2(func: Func2, a: f64, b: f64) -> f64 {
    match func {
        Func2::Min => a.min(b),
        Func2::Max => a.max(b),
        Func2::Polygamma => special::polygamma(a, b),
        Func2::Beta => special::beta(a, b),
        Func2::BesselJ => special::bessel_j(a, b),
    }
}

/// A one-argument function of a plain number.
pub(crate) fn apply(func: Func, u: f64) -> f64 {
    match func {
        Func::Sin => u.sin(),
        Func::Cos => u.cos(),
        Func::Tan => u.tan(),
        Func::Asin => u.asin(),
        Func::Acos => u.acos(),
        Func::Atan => u.atan(),
        Func::Sinh => u.sinh(),
        Func::Cosh => u.cosh(),
        Func::Tanh => u.tanh(),
        Func::Asinh => u.asinh(),
        Func::Acosh => u.acosh(),
        Func::Atanh => u.atanh(),
        Func::Sec => 1.0 / u.cos(),
        Func::Csc => 1.0 / u.sin(),
        Func::Cot => u.cos() / u.sin(),
        Func::Asec => (1.0 / u).acos(),
        Func::Acsc => (1.0 / u).asin(),
        Func::Acot => std::f64::consts::FRAC_PI_2 - u.atan(),
        Func::Sech => 1.0 / u.cosh(),
        Func::Csch => 1.0 / u.sinh(),
        Func::Coth => 1.0 / u.tanh(),
        Func::Asech => (1.0 / u).acosh(),
        Func::Acsch => (1.0 / u).asinh(),
        Func::Acoth => (1.0 / u).atanh(),
        Func::Exp => u.exp(),
        Func::Log | Func::Ln => u.ln(),
        Func::Sqrt => u.sqrt(),
        Func::Cbrt => u.cbrt(),
        Func::Abs => u.abs(),
        Func::Floor => u.floor(),
        Func::Ceil => u.ceil(),
        // f64::signum(0.0) is 1, but the sign of 0 is 0
        Func::Sign if u == 0.0 || u.is_nan() => u,
        Func::Sign => u.signum(),
        Func::Gamma => special::gamma(u),
        Func::Lgamma => special::lgamma(u),
        Func::Digamma => special::digamma(u),
        Func::Factorial => special::gamma(u + 1.0),
        Func::Erf => special::erf(u),
        Func::Erfc => special::erfc(u),
    }
}

fn node_cost(node: &Node) -> f64 {
    match node {
        Node::Const(_) | Node::Slot(_) => 1.0,
        Node::Neg(a) | Node::Call(_, a) => 1.0 + node_cost(a),
        // polygamma of a high order at negative x builds a polynomial (up to ~2 500 steps)
        Node::Call2(Func2::Polygamma, a, b) => POLYGAMMA_COST + node_cost(a) + node_cost(b),
        Node::Call2(Func2::BesselJ, a, b) => BESSEL_COST + node_cost(a) + node_cost(b),
        Node::Bin(_, a, b) | Node::Call2(Func2::Min | Func2::Max | Func2::Beta, a, b) => {
            1.0 + node_cost(a) + node_cost(b)
        }
        Node::Integrate { f, lo, hi, .. } => {
            1.0 + node_cost(lo) + node_cost(hi) + NODE_COUNT as f64 * node_cost(f)
        }
        Node::RootSum(sum) => root_sum_cost(sum),
        // the term cap when the bounds move with the point (a short range costs less, the
        // worst case is what counts)
        Node::Sum { f, lo, hi, terms, .. } => {
            let count = terms.unwrap_or(MAX_SUM_TERMS as f64);
            1.0 + node_cost(lo) + node_cost(hi) + count * (1.0 + node_cost(f))
        }
        // every check may run, and one value
        Node::Piecewise { pieces, otherwise } => {
            let pieces: f64 = pieces.iter().map(|(check, value)| check_cost(check) + node_cost(value)).sum();
            1.0 + pieces + otherwise.as_deref().map_or(0.0, node_cost)
        }
        Node::Guarded(value, checks) => 1.0 + node_cost(value) + checks.iter().map(check_cost).sum::<f64>(),
    }
}

fn check_cost(check: &Check) -> f64 {
    match check {
        Check::NonZero(e) | Check::Defined(e) | Check::Integer(e) => node_cost(e),
        Check::Compare(sides, _) => sides.iter().map(node_cost).sum(),
    }
}
