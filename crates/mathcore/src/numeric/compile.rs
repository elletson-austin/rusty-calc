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
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Func2, Rel, SumKind, Var, children, free_vars, infinite_bound,
    mentions,
};
use crate::lang::number::Number;

use crate::numeric::complex::Complex;
use crate::numeric::dual::Dual;
use crate::numeric::quadrature::{GAUSS_LEGENDRE_64, NODE_COUNT, Unbounded};
use crate::numeric::root_sum::{Range, RootSumNode, eval_root_sum, lower_root_sum, root_sum_cost};
use crate::numeric::scalar::Scalar;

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
    pub(super) inputs: Vec<String>,
    pub(super) root: Node,
    /// Inputs plus one slot per level of nested `integrate()`.
    pub(super) slot_count: usize,
}

/// Like `Expr`, but variables are slot numbers and there's no `diff` left. Read by the
/// evaluators here and by `wgsl.rs`, which writes it out for the GPU.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Const(f64),
    /// i, the imaginary unit: only in a tree from `compile_complex`.
    I,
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
    RootSum(Box<CompiledRootSum>),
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
    /// Not a whole number: where floor and ceil are flat, so have a derivative (D3).
    NotInteger(Node),
}

/// Compile `expr` into a function of `inputs`, in that order. Its values are real: `i` is
/// refused, except under an absolute value with no variables (`|3 + 4i|` is a real number).
pub fn compile(expr: &Expr, inputs: &[&str]) -> Result<Compiled> {
    let mut expr = expand_calculus(expr)?;
    if mentions(&expr, Constant::I) {
        check_inputs(&expr, inputs)?;
        expr = real_moduli(&expr)?;
        if mentions(&expr, Constant::I) {
            Constant::I.real_value()?;
        }
    }
    build(&expr, inputs)
}

/// A compiled expression over the complex numbers (docs/design/complex.md): the same tree as
/// `Compiled`, evaluated with `Complex`. Where a function has branches it takes the
/// principal one; a function that only makes sense for reals gives NaN elsewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledComplex(Compiled);

/// Compile `expr` into a complex function of `inputs`, in that order.
pub fn compile_complex(expr: &Expr, inputs: &[&str]) -> Result<CompiledComplex> {
    build(&expand_calculus(expr)?, inputs).map(CompiledComplex)
}

impl CompiledComplex {
    #[must_use]
    pub fn inputs(&self) -> &[String] {
        &self.0.inputs
    }

    /// The tree, with variables as slots (inputs first, in order).
    pub(crate) fn root(&self) -> &Node {
        &self.0.root
    }

    /// How many nodes one `eval` visits (a complex node takes a few times a real one's time).
    #[must_use]
    pub fn cost(&self) -> f64 {
        node_cost(self.root())
    }

    pub(super) fn slot_count(&self) -> usize {
        self.0.slot_count
    }

    /// The value at one point. `args` holds one value per input, in input order. An undefined
    /// value has both parts NaN.
    ///
    /// Panics if `args` has the wrong length: that's a bug in the caller, not bad input.
    #[must_use]
    pub fn eval(&self, args: &[Complex]) -> Complex {
        let value = self.0.run(args);
        if value.re.is_nan() || value.im.is_nan() { Complex::new(f64::NAN, f64::NAN) } else { value }
    }
}

/// `expr` with each `abs` of something with `i` and no variables worked out to its number.
/// Out of the recursive frames of `lower`; only a formula that mentions `i` comes here.
#[inline(never)]
fn real_moduli(expr: &Expr) -> Result<Expr> {
    if is_complex_modulus(expr) {
        let value = compile_complex(expr, &[])?.eval(&[]);
        return Ok(Expr::Num(Number::Approx(value.re)));
    }
    let mut parts = Vec::new();
    for child in children(expr) {
        parts.push(real_moduli(child)?);
    }
    Ok(expr.with_children(parts))
}

/// Whether `expr` is `|z|` for a z with `i` in it and no variables: a real number.
pub(crate) fn is_complex_modulus(expr: &Expr) -> bool {
    matches!(expr, Expr::Call(Func::Abs, a) if mentions(a, Constant::I) && free_vars(a).is_empty())
}

fn check_inputs(expr: &Expr, inputs: &[&str]) -> Result<()> {
    let unknown: Vec<String> =
        free_vars(expr).into_iter().filter(|name| !inputs.contains(&name.as_str())).collect();
    if !unknown.is_empty() {
        return Err(MathError::new(format!("Unknown variable(s): {}", unknown.join(", "))));
    }
    Ok(())
}

/// The tree of an expression with no `diff` left, and its cost checked.
fn build(expr: &Expr, inputs: &[&str]) -> Result<Compiled> {
    check_inputs(expr, inputs)?;
    let mut scope: Vec<String> = inputs.iter().map(|s| s.to_string()).collect();
    let mut slot_count = scope.len();
    let root = lower(expr, &mut scope, &mut slot_count)?;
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
        // only `compile_complex` gets here with i (`compile` refused it)
        Expr::Const(Constant::I) => Node::I,
        Expr::Const(c) => Node::Const(c.real_value()?),
        Expr::Var(name) => {
            let slot = scope.iter().rposition(|v| v.as_str() == name.as_str());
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
            // the one place inf is a number: the bound the quadrature is handed
            let mut bound = |b: &Expr, scope: &mut Vec<String>| match infinite_bound(b) {
                Some(1) => Ok(Box::new(Node::Const(f64::INFINITY))),
                Some(_) => Ok(Box::new(Node::Const(f64::NEG_INFINITY))),
                None => go(b, scope),
            };
            let (lo, hi) = (bound(lo, scope)?, bound(hi, scope)?);
            let slot = scope.len();
            scope.push(var.as_str().to_string());
            let f = go(f, scope);
            scope.pop();
            *slot_count = (*slot_count).max(slot + 1);
            Node::Integrate { f: f?, slot, lo, hi }
        }
        Expr::RootSum { poly, var, body } => lower_sum_over_roots(poly, var, body, scope)?,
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
    var: &Var,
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
fn lower_body(f: &Expr, var: &Var, scope: &mut Vec<String>, slot_count: &mut usize) -> (usize, Result<Node>) {
    let slot = scope.len();
    scope.push(var.as_str().to_string());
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
    // bounds with i in them are only known when evaluated (they must come out real)
    if free_vars(lo).is_empty()
        && free_vars(hi).is_empty()
        && !mentions(lo, Constant::I)
        && !mentions(hi, Constant::I)
    {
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
            Condition::NotInteger(e) => Check::NotInteger(go(e, scope)?),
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
        self.run(args)
    }

    /// `eval` over any scalar: one value per input, in input order.
    fn run<S: Evaluate>(&self, args: &[S]) -> S {
        assert_eq!(
            args.len(),
            self.inputs.len(),
            "expected {} argument(s) {:?}",
            self.inputs.len(),
            self.inputs
        );
        let mut slots = vec![S::constant(0.0); self.slot_count];
        slots[..args.len()].copy_from_slice(args);
        eval_node(&self.root, &mut slots)
    }
}

/// What the evaluator does by its value type, beyond arithmetic (`Scalar`). The defaults are
/// the plain evaluator's; `bounded.rs`'s values, which carry their error, override them.
pub(super) trait Evaluate: Scalar {
    /// ∫ from lo to hi of f, the variable in `slot`.
    fn integrate(f: &Node, slot: usize, lo: &Node, hi: &Node, slots: &mut [Self]) -> Self {
        integrate(f, slot, lo, hi, slots)
    }
    /// A condition or a bound is about to read on which side of `limit` this is.
    fn compared(self, _limit: f64, _slots: &mut [Self]) {}
    /// A root sum's value, worked out in plain numbers.
    fn root_sum(value: f64) -> Self {
        Self::constant(value)
    }
}

impl Evaluate for f64 {}
impl Evaluate for Complex {}
impl Evaluate for Dual {}
impl Evaluate for Range {}

/// `slots` is scratch space: integrals write their variable into their own slot.
pub(super) fn eval_node<S: Evaluate>(node: &Node, slots: &mut [S]) -> S {
    match node {
        Node::Const(value) => S::constant(*value),
        Node::I => S::imaginary(),
        Node::Slot(i) => slots[*i],
        Node::Neg(a) => -eval_node(a, slots),
        Node::Bin(op, a, b) => {
            let (a, b) = (eval_node(a, slots), eval_node(b, slots));
            S::binary(*op, a, b)
        }
        Node::Call(func, a) => S::apply(*func, eval_node(a, slots)),
        Node::Call2(func, a, b) => {
            let (a, b) = (eval_node(a, slots), eval_node(b, slots));
            if a.value().is_nan() || b.value().is_nan() {
                return S::undefined(); // like numpy's minimum/maximum, unlike f64::min
            }
            S::apply2(*func, a, b)
        }
        Node::Integrate { f, slot, lo, hi } => S::integrate(f, *slot, lo, hi, slots),
        Node::RootSum(sum) => eval_compiled_root_sum(sum, slots),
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
fn integrate<S: Evaluate>(f: &Node, slot: usize, lo: &Node, hi: &Node, slots: &mut [S]) -> S {
    let ends = (eval_node(lo, slots).real_bound(), eval_node(hi, slots).real_bound());
    let (from, to) = (ends.0.value(), ends.1.value());
    if from.is_infinite() || to.is_infinite() {
        return match infinity_as_written(lo, from) && infinity_as_written(hi, to) {
            true => integrate_unbounded(f, slot, [ends.0, ends.1], slots),
            false => S::undefined(),
        };
    }
    // map [-1, 1] onto [lo, hi]: t = mid + half·x
    let (lo, hi) = ends;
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

/// The same with an infinite end, by a change of variable (`quadrature.rs`). `ends` holds an
/// infinity; ∫ from ∞ to ∞ has no value.
#[inline(never)]
fn integrate_unbounded<S: Evaluate>(f: &Node, slot: usize, ends: [S; 2], slots: &mut [S]) -> S {
    let [from, to] = [ends[0].value(), ends[1].value()];
    if from.is_nan() || to.is_nan() || from == to {
        return S::undefined();
    }
    let turned = from > to;
    let [lo, hi] = if turned { [ends[1], ends[0]] } else { ends };
    let (map, base) = match (lo.value().is_finite(), hi.value().is_finite()) {
        (true, _) => (Unbounded::Above, lo),
        (false, true) => (Unbounded::Below, hi),
        (false, false) => (Unbounded::Line, S::constant(0.0)),
    };
    let rule = &*GAUSS_LEGENDRE_64;
    let mut sum = S::constant(0.0);
    for (x, w) in rule.nodes.iter().zip(&rule.weights) {
        let (offset, jacobian) = map.at(*x);
        slots[slot] = base + S::constant(offset);
        let y = eval_node(f, slots);
        // where f has died out, a huge jacobian is times nothing
        if y.value() != 0.0 {
            sum = sum + S::constant(*w * jacobian) * y;
        }
    }
    if turned { -sum } else { sum }
}

/// Whether an infinite value of this bound means the range has no end: an infinity written as
/// one, moved or turned by + − ×. `1/0` and `ln(0)` come out infinite too, and are poles,
/// where the integral stays undefined. A finite value passes too.
pub(super) fn infinity_as_written(bound: &Node, value: f64) -> bool {
    value.is_finite() || written(bound)
}

fn written(bound: &Node) -> bool {
    match bound {
        Node::Const(_) | Node::Slot(_) => true,
        Node::Neg(a) => written(a),
        Node::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul, a, b) => written(a) && written(b),
        Node::Bin(BinOp::Div | BinOp::Pow, _, _)
        | Node::I
        | Node::Call(..)
        | Node::Call2(..)
        | Node::Integrate { .. }
        | Node::RootSum(_)
        | Node::Sum { .. }
        | Node::Piecewise { .. }
        | Node::Guarded(..) => false,
    }
}

/// The terms of f for n from ⌊lo⌋ to ⌊hi⌋, added (or multiplied). Undefined for more than
/// `MAX_SUM_TERMS` terms, or a NaN bound. With dual numbers the terms carry their derivatives
/// (the bounds' own are dropped: they're steps). Out of `eval_node`'s frame.
#[inline(never)]
fn eval_sum<S: Evaluate>(kind: SumKind, f: &Node, slot: usize, lo: &Node, hi: &Node, slots: &mut [S]) -> S {
    let (lo, hi) = (whole_bound(lo, slots), whole_bound(hi, slots));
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

/// A sum's bound or a whole-number check's value, whose floor is what counts.
fn whole_bound<S: Evaluate>(bound: &Node, slots: &mut [S]) -> f64 {
    let v = eval_node(bound, slots);
    v.compared(v.value().round(), slots);
    v.value()
}

/// The first piece whose check passes, its value; else the otherwise; else undefined.
#[inline(never)]
fn eval_piecewise<S: Evaluate>(pieces: &[(Check, Node)], otherwise: Option<&Node>, slots: &mut [S]) -> S {
    for (check, value) in pieces {
        if passes(check, slots) {
            return eval_node(value, slots);
        }
    }
    otherwise.map_or_else(S::undefined, |value| eval_node(value, slots))
}

/// Whether a condition holds at the point: a number not 0, a number at all, or every
/// comparison of the chain (NaN fails them all). Checked on the plain numbers.
fn passes<S: Evaluate>(check: &Check, slots: &mut [S]) -> bool {
    match check {
        Check::NonZero(e) => {
            let v = eval_node(e, slots);
            v.compared(0.0, slots);
            v.is_nonzero()
        }
        Check::Defined(e) => eval_node(e, slots).is_defined(),
        Check::Integer(e) => {
            let v = whole_bound(e, slots);
            v.is_finite() && v == v.trunc()
        }
        Check::NotInteger(e) => {
            let v = whole_bound(e, slots);
            v.is_finite() && v != v.trunc()
        }
        Check::Compare(sides, ops) => {
            let values: Vec<S> = sides.iter().map(|e| eval_node(e, slots)).collect();
            for pair in values.windows(2) {
                (pair[0] - pair[1]).compared(0.0, slots);
            }
            values.windows(2).zip(ops).all(|(pair, op)| op.holds(pair[0].value(), pair[1].value()))
        }
    }
}

fn node_cost(node: &Node) -> f64 {
    cost_with(node, NODE_COUNT as f64)
}

/// What one sample of an integrand costs the adaptive rule: its nodes, an integral inside
/// counting none of its samples (it counts its own).
pub(super) fn work_per_sample(f: &Node) -> f64 {
    cost_with(f, 0.0)
}

/// The nodes one evaluation visits, an integral's integrand `samples` times.
fn cost_with(node: &Node, samples: f64) -> f64 {
    let node_cost = |n: &Node| cost_with(n, samples);
    let check_cost = |c: &Check| check_cost(c, samples);
    match node {
        Node::Const(_) | Node::I | Node::Slot(_) => 1.0,
        Node::Neg(a) | Node::Call(_, a) => 1.0 + node_cost(a),
        // polygamma of a high order at negative x builds a polynomial (up to ~2 500 steps)
        Node::Call2(Func2::Polygamma, a, b) => POLYGAMMA_COST + node_cost(a) + node_cost(b),
        Node::Call2(Func2::BesselJ, a, b) => BESSEL_COST + node_cost(a) + node_cost(b),
        Node::Bin(_, a, b) | Node::Call2(Func2::Min | Func2::Max | Func2::Beta, a, b) => {
            1.0 + node_cost(a) + node_cost(b)
        }
        Node::Integrate { f, lo, hi, .. } => 1.0 + node_cost(lo) + node_cost(hi) + samples * node_cost(f),
        Node::RootSum(sum) => {
            root_sum_cost(&sum.sum) + sum.atoms.iter().map(|a| node_cost(&a.node)).sum::<f64>()
        }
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

/// Whether there is an integral anywhere in the tree.
pub(super) fn integral_within(node: &Node) -> bool {
    match node {
        Node::Integrate { .. } => true,
        Node::Const(_) | Node::I | Node::Slot(_) => false,
        Node::Neg(a) | Node::Call(_, a) => integral_within(a),
        Node::Bin(_, a, b) | Node::Call2(_, a, b) => integral_within(a) || integral_within(b),
        Node::RootSum(sum) => sum.atoms.iter().any(|a| integral_within(&a.node)),
        Node::Sum { f, lo, hi, .. } => integral_within(f) || integral_within(lo) || integral_within(hi),
        Node::Piecewise { pieces, otherwise } => {
            pieces.iter().any(|(check, value)| check_integral(check) || integral_within(value))
                || otherwise.as_deref().is_some_and(integral_within)
        }
        Node::Guarded(value, checks) => integral_within(value) || checks.iter().any(check_integral),
    }
}

fn check_integral(check: &Check) -> bool {
    match check {
        Check::NonZero(e) | Check::Defined(e) | Check::Integer(e) | Check::NotInteger(e) => {
            integral_within(e)
        }
        Check::Compare(sides, _) => sides.iter().any(integral_within),
    }
}

fn check_cost(check: &Check, samples: f64) -> f64 {
    match check {
        Check::NonZero(e) | Check::Defined(e) | Check::Integer(e) | Check::NotInteger(e) => {
            cost_with(e, samples)
        }
        Check::Compare(sides, _) => sides.iter().map(|side| cost_with(side, samples)).sum(),
    }
}

/// `body` with each function call that uses no variable (`sin(1)`, `e^2` written `exp(2)`)
/// worked out to its number, and whether `body` uses no variable at all. A root sum's body
/// may hold only + − × ÷, whole powers and ln (`root_sum.rs`); a number is one, whatever
/// wrote it, so `∫ atan((x + sin(1))²) dx`, whose root sum has sin(1) in it, evaluates.
/// Depth is bounded by `MAX_DEPTH`, like every tree.
#[inline(never)]
fn numbers_worked_out(body: &Expr) -> Result<(Expr, bool)> {
    if let Expr::Var(_) = body {
        return Ok((body.clone(), false));
    }
    let mut parts = Vec::new();
    let mut constant = true;
    for child in crate::lang::expr::children(body) {
        let (part, part_constant) = numbers_worked_out(child)?;
        constant &= part_constant;
        parts.push(part);
    }
    // a bound variable (a sum's, an integral's) is free inside, not outside: ask the node
    let constant = constant && free_vars(body).is_empty();
    let rebuilt = body.with_children(parts);
    if constant && matches!(rebuilt, Expr::Call(..) | Expr::Call2(..)) {
        let value = compile(&rebuilt, &[])?.eval(&[]);
        return Ok((Expr::Num(crate::lang::number::Number::Approx(value)), true));
    }
    Ok((rebuilt, constant))
}

/// A root sum, lowered with its body's numbers worked out (`numbers_worked_out`). Out of
/// `lower`'s frame, which every level of a tree takes.
#[inline(never)]
fn lower_sum_over_roots(poly: &Expr, var: &Var, body: &Expr, scope: &[String]) -> Result<Node> {
    let body = numbers_worked_out(body)?.0;
    let inputs: Vec<&str> = scope.iter().map(String::as_str).collect();
    let value_at = |g: &Expr, input: &str, x: f64| -> Result<f64> {
        let f = compile(g, &inputs)?;
        let mut slots = vec![0.0; f.slot_count];
        let slot = scope.iter().rposition(|v| v == input).expect("the input is in scope");
        slots[slot] = x;
        Ok(eval_node(&f.root, &mut slots))
    };
    let mut sum = lower_root_sum(poly, var, &body, scope, &value_at)?;
    let mut atoms = Vec::new();
    for atom in sum.atoms() {
        let f = compile(atom, &inputs)?;
        atoms.push(AtomNode { node: f.root, slot_count: f.slot_count });
    }
    // the atoms over a range of one input (I3i: a log's argument followed along it)
    let sizes: Vec<usize> = atoms.iter().map(|a| node_cost(&a.node) as usize).collect();
    let bounds = |i: usize, slot: usize, x: Range| {
        let mut ranges = vec![Range::constant(0.0); atoms[i].slot_count.max(scope.len())];
        ranges[slot] = x;
        eval_node(&atoms[i].node, &mut ranges)
    };
    sum.unwind(&sizes, &bounds)?;
    Ok(Node::RootSum(Box::new(CompiledRootSum { sum, atoms })))
}

/// A `rootsum`, with its atoms (functions of the inputs alone, I3i) compiled: their values at
/// a point go to `eval_root_sum`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CompiledRootSum {
    sum: RootSumNode,
    atoms: Vec<AtomNode>,
}

#[derive(Debug, Clone, PartialEq)]
struct AtomNode {
    node: Node,
    slot_count: usize,
}

fn eval_compiled_root_sum<S: Evaluate>(compiled: &CompiledRootSum, slots: &mut [S]) -> S {
    let values: Vec<S> = compiled
        .atoms
        .iter()
        .map(|a| {
            let mut scratch = slots.to_vec();
            scratch.resize(a.slot_count.max(slots.len()), S::constant(0.0));
            eval_node(&a.node, &mut scratch)
        })
        .collect();
    if S::ROOT_SUMS_OF_REALS_ONLY {
        let reals = |values: &[S]| values.iter().map(|v| v.value()).collect::<Vec<f64>>();
        return S::root_sum(eval_root_sum(&compiled.sum, &reals(slots), &reals(&values)));
    }
    eval_root_sum(&compiled.sum, slots, &values)
}
