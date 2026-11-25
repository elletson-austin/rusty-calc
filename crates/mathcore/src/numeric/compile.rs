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
use crate::lang::expr::{BinOp, Condition, Expr, Func, Func2, Rel, free_vars};
use crate::numeric::quadrature::{GAUSS_LEGENDRE_64, NODE_COUNT};
use crate::numeric::special;

/// The most node evaluations one point may take. Each nested `integrate()` multiplies its
/// integrand's cost by 64, so 4 nested integrals of anything reach this; 3 are fine.
pub const MAX_COST: f64 = 50_000_000.0;

/// What one `polygamma` counts as, in nodes: its worst case (order 50 at negative x) takes
/// about as long as 300 ordinary nodes. Measured; see the cost test in tests/special.rs.
const POLYGAMMA_COST: f64 = 300.0;

/// What one `besselJ` counts as, in nodes: its worst case (order 1000 with x below it, ~1 400
/// steps of backward recurrence) takes 53× as long as `sin` in a debug build, measured
/// 2026-11-24 (polygamma's worst case, 300×). Order 3 is 2–3×.
const BESSEL_COST: f64 = 60.0;

/// A compiled expression: call `eval` with one value per input, in input order.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    inputs: Vec<String>,
    root: Node,
    /// Inputs plus one slot per level of nested `integrate()`.
    slot_count: usize,
}

/// Like `Expr`, but variables are slot numbers and there's no `diff` left.
#[derive(Debug, Clone, PartialEq)]
enum Node {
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
    /// The value where every check passes, NaN elsewhere (C2c′).
    Guarded(Box<Node>, Vec<Check>),
}

/// A `Condition`, compiled.
#[derive(Debug, Clone, PartialEq)]
enum Check {
    NonZero(Node),
    Defined(Node),
    Compare(Vec<Node>, Vec<Rel>),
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
    let root = lower(&expr, &mut scope, &mut slot_count);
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
/// their integrand, so an inner `t` shadows an outer one.
fn lower(expr: &Expr, scope: &mut Vec<String>, slot_count: &mut usize) -> Node {
    let mut go = |e: &Expr, scope: &mut Vec<String>| Box::new(lower(e, scope, slot_count));
    match expr {
        Expr::Num(value) => Node::Const(value.to_f64()),
        Expr::Const(c) => Node::Const(c.value()),
        Expr::Var(name) => {
            let slot = scope.iter().rposition(|v| v == name);
            Node::Slot(slot.expect("compile() checked every free variable is an input"))
        }
        Expr::Neg(f) => Node::Neg(go(f, scope)),
        Expr::Bin(op, a, b) => Node::Bin(*op, go(a, scope), go(b, scope)),
        Expr::Call(func, a) => Node::Call(*func, go(a, scope)),
        Expr::Call2(func, a, b) => Node::Call2(*func, go(a, scope), go(b, scope)),
        Expr::Diff(_, _) => unreachable!("expand_calculus() replaced every diff()"),
        Expr::Integrate { f, var, lo, hi } => {
            let (lo, hi) = (go(lo, scope), go(hi, scope));
            let slot = scope.len();
            scope.push(var.clone());
            let f = go(f, scope);
            scope.pop();
            *slot_count = (*slot_count).max(slot + 1);
            Node::Integrate { f, slot, lo, hi }
        }
        Expr::Guarded(value, conditions) => {
            let value = go(value, scope);
            let checks = conditions
                .iter()
                .map(|c| match c {
                    Condition::NonZero(e) => Check::NonZero(*go(e, scope)),
                    Condition::Defined(e) => Check::Defined(*go(e, scope)),
                    Condition::Compare { sides, ops } => {
                        Check::Compare(sides.iter().map(|e| *go(e, scope)).collect(), ops.clone())
                    }
                })
                .collect();
            Node::Guarded(value, checks)
        }
    }
}

impl Compiled {
    pub fn inputs(&self) -> &[String] {
        &self.inputs
    }

    /// How many nodes one `eval` visits: a measure of how slow it is.
    pub fn cost(&self) -> f64 {
        node_cost(&self.root)
    }

    /// The value at one point. `args` holds one value per input, in input order.
    ///
    /// Panics if `args` has the wrong length: that's a bug in the caller, not bad input.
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
}

/// `slots` is scratch space: integrals write their variable into their own slot.
fn eval_node(node: &Node, slots: &mut [f64]) -> f64 {
    match node {
        Node::Const(value) => *value,
        Node::Slot(i) => slots[*i],
        Node::Neg(a) => -eval_node(a, slots),
        Node::Bin(op, a, b) => {
            let (a, b) = (eval_node(a, slots), eval_node(b, slots));
            match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
                BinOp::Pow => a.powf(b),
            }
        }
        Node::Call(func, a) => apply(*func, eval_node(a, slots)),
        Node::Call2(func, a, b) => {
            let (a, b) = (eval_node(a, slots), eval_node(b, slots));
            if a.is_nan() || b.is_nan() {
                return f64::NAN; // like numpy's minimum/maximum, unlike f64::min
            }
            match func {
                Func2::Min => a.min(b),
                Func2::Max => a.max(b),
                Func2::Polygamma => special::polygamma(a, b),
                Func2::Beta => special::beta(a, b),
                Func2::BesselJ => special::bessel_j(a, b),
            }
        }
        Node::Integrate { f, slot, lo, hi } => {
            // map [-1, 1] onto [lo, hi]: t = mid + half·x
            let (lo, hi) = (eval_node(lo, slots), eval_node(hi, slots));
            let (half, mid) = ((hi - lo) / 2.0, (hi + lo) / 2.0);
            let rule = &*GAUSS_LEGENDRE_64;
            let mut sum = 0.0;
            for (x, w) in rule.nodes.iter().zip(&rule.weights) {
                slots[*slot] = mid + half * x;
                sum += w * eval_node(f, slots);
            }
            sum * half
        }
        Node::Guarded(value, checks) => {
            if checks.iter().all(|check| passes(check, slots)) {
                eval_node(value, slots)
            } else {
                f64::NAN
            }
        }
    }
}

/// Whether a condition holds at the point: a number not 0, a number at all, or every
/// comparison of the chain (NaN fails them all).
fn passes(check: &Check, slots: &mut [f64]) -> bool {
    match check {
        Check::NonZero(e) => {
            let v = eval_node(e, slots);
            v.is_finite() && v != 0.0
        }
        Check::Defined(e) => eval_node(e, slots).is_finite(),
        Check::Compare(sides, ops) => {
            let values: Vec<f64> = sides.iter().map(|e| eval_node(e, slots)).collect();
            values.windows(2).zip(ops).all(|(pair, op)| op.holds(pair[0], pair[1]))
        }
    }
}

fn apply(func: Func, u: f64) -> f64 {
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
        Node::Guarded(value, checks) => {
            let check_cost = |check: &Check| match check {
                Check::NonZero(e) | Check::Defined(e) => node_cost(e),
                Check::Compare(sides, _) => sides.iter().map(node_cost).sum(),
            };
            1.0 + node_cost(value) + checks.iter().map(check_cost).sum::<f64>()
        }
    }
}
