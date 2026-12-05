//! Expression trees.
//!
//! An expression like `2*sin(x) + y` is stored as a tree:
//!
//! ```text
//! Bin(Add, Bin(Mul, Num(2), Call(Sin, Var("x"))), Var("y"))
//! ```
//!
//! Trees are values: every operation (diff, simplify, substitute, ...) takes `&Expr`
//! and builds a *new* tree, so the input is never changed.
//!
//! Each kind of node is its own variant, so a malformed tree can't be built:
//! `sin` always has exactly one argument, and the variable of `integrate` is always
//! a name, never an arbitrary expression. A `match` over `Expr` that forgets a
//! variant doesn't compile.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;

pub use crate::lang::analysis::SumKind;
use crate::lang::analysis::{Shape, piecewise_lifted, piecewise_text, sum_lifted};
pub use crate::lang::func::{Constant, Func, Func2};
use crate::lang::number::Number;
pub use crate::lang::var::Var;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A number, exact (`0.1`, `1/3`) or approximate (`approx(0.1)`): see `Number`.
    Num(Number),
    /// A named constant, `pi` or `e`: exact, and a number only when compiled.
    Const(Constant),
    Var(Var),
    Neg(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// A one-argument function: `sin(x)`.
    Call(Func, Box<Expr>),
    /// A two-argument function: `min(a, b)`.
    Call2(Func2, Box<Expr>, Box<Expr>),
    /// `diff(f, x)` is ∂f/∂x. `diff(f)` (var `None`) only works when f has one variable.
    Diff(Box<Expr>, Option<Var>),
    /// `integrate(f, t, lo, hi)` is ∫ from lo to hi of f dt. `t` is bound inside `f`.
    Integrate {
        f: Box<Expr>,
        var: Var,
        lo: Box<Expr>,
        hi: Box<Expr>,
    },
    /// `rootsum(p, z, f)` is the sum of f over the roots z of the polynomial p, complex ones
    /// included, each as often as it's a root (I3c2, docs/design/cas/i3-risch.md, decision
    /// 6): the log part of a rational function's antiderivative when the roots can't be
    /// written with ln and atan over ℚ, ∫ 1/(x³ + x + 1). `z` is bound in `p` and `f`. p has
    /// exact rational coefficients; the sum is real when f's coefficients are.
    RootSum {
        poly: Box<Expr>,
        var: Var,
        body: Box<Expr>,
    },
    /// `sum(f, n, a, b)` and `product(f, n, a, b)` (7a, docs/design/analysis.md): f's terms
    /// for the whole numbers from ⌊a⌋ to ⌊b⌋. `var` is bound in `f` only, not in the bounds.
    Sum {
        kind: SumKind,
        f: Box<Expr>,
        var: Var,
        lo: Box<Expr>,
        hi: Box<Expr>,
    },
    /// A piecewise function (7d), `{x < 0: -x, x}`: the value of the first piece whose
    /// condition holds, else `otherwise`, else no value. Never without pieces. Each value
    /// keeps its own conditions (`{x < 0: 1/x {x ≠ 0}, 0}`): they aren't lifted to the top.
    Piecewise {
        pieces: Vec<(Condition, Expr)>,
        otherwise: Option<Box<Expr>>,
    },
    /// An expression and the conditions it holds under: `x {x ≠ 0}`, the value x except at
    /// 0, where it has none (C2c′). The list is never empty. After `lift_guards` it's only
    /// at the top of a tree (or at the top of an integral's body, when a condition uses the
    /// integration variable): the domain of a whole is where every part is defined.
    Guarded(Box<Expr>, Vec<Condition>),
}

/// A condition on where an expression has a value (C2c′), as it's written in braces after
/// it. The same language as a drawing line's restrictions (M6d).
#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    /// `{e ≠ 0}`: a denominator that cancelled away.
    NonZero(Expr),
    /// `{0 < x}`, `{-1 ≤ x ≤ 1}`: a chain of comparisons, `ops[i]` between `sides[i]` and
    /// `sides[i + 1]`. At least two sides, one more than the ops.
    Compare { sides: Vec<Expr>, ops: Vec<Rel> },
    /// `{tan(x) defined}`: a piece with no simpler condition to say where it's defined.
    Defined(Expr),
    /// `{n in Z}` (n ∈ ℤ, C4c): a whole number. Typed `{n ∈ ℤ}` too; printed with ASCII
    /// until the app has a font with ℤ (egui's default fonts don't: front U's math font).
    /// Canon reads it when it's a variable: sin(π·n) = 0, cos(π·n) = (−1)ⁿ.
    Integer(Expr),
}

/// A comparison in a `Condition::Compare` chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rel {
    Less,
    LessEq,
    Greater,
    GreaterEq,
}

impl Rel {
    #[must_use]
    pub fn symbol(self) -> &'static str {
        match self {
            Rel::Less => "<",
            Rel::LessEq => "≤",
            Rel::Greater => ">",
            Rel::GreaterEq => "≥",
        }
    }

    /// Whether `a rel b` holds (false when either is NaN).
    #[must_use]
    pub fn holds(self, a: f64, b: f64) -> bool {
        a.partial_cmp(&b).is_some_and(|ordering| self.admits(ordering))
    }

    /// Whether two values ordered by `ordering` (the first against the second) meet this.
    /// The one place a comparison is decided, for f64 (`holds`) and exact numbers alike.
    #[must_use]
    pub fn admits(self, ordering: Ordering) -> bool {
        match self {
            Rel::Less => ordering.is_lt(),
            Rel::LessEq => ordering.is_le(),
            Rel::Greater => ordering.is_gt(),
            Rel::GreaterEq => ordering.is_ge(),
        }
    }
}

impl Condition {
    /// The expressions in it, in order.
    #[must_use]
    pub fn exprs(&self) -> Vec<&Expr> {
        match self {
            Condition::NonZero(e) | Condition::Defined(e) | Condition::Integer(e) => vec![e],
            Condition::Compare { sides, .. } => sides.iter().collect(),
        }
    }

    /// The same condition with each expression replaced by `f` of it (`exprs`' order).
    #[must_use]
    pub fn map(&self, mut f: impl FnMut(&Expr) -> Expr) -> Condition {
        match self {
            Condition::NonZero(e) => Condition::NonZero(f(e)),
            Condition::Defined(e) => Condition::Defined(f(e)),
            Condition::Integer(e) => Condition::Integer(f(e)),
            Condition::Compare { sides, ops } => {
                Condition::Compare { sides: sides.iter().map(f).collect(), ops: ops.clone() }
            }
        }
    }

    /// The same, from new expressions in `exprs`' order (as many as it has).
    #[must_use]
    pub fn rebuilt(&self, mut exprs: impl Iterator<Item = Expr>) -> Condition {
        let mut next = || exprs.next().expect("an expression for each one in the condition");
        self.map(|_| next())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

impl BinOp {
    #[must_use]
    pub fn symbol(self) -> char {
        match self {
            BinOp::Add => '+',
            BinOp::Sub => '-',
            BinOp::Mul => '*',
            BinOp::Div => '/',
            BinOp::Pow => '^',
        }
    }

    /// How tightly the operator binds; unary minus sits at 3, between `*` and `^`.
    #[must_use]
    pub fn precedence(self) -> u8 {
        match self {
            BinOp::Add | BinOp::Sub => 1,
            BinOp::Mul | BinOp::Div => 2,
            BinOp::Pow => 4,
        }
    }
}

const NEG_PRECEDENCE: u8 = 3; // -x^2 is -(x^2), but -x*y is (-x)*y

/// A postfix `!` binds tighter than anything: 2^3! is 2^(3!), -3! is -(3!).
const POSTFIX_PRECEDENCE: u8 = 5;

// ---- constructors, so building trees reads like the math --------------------

impl Expr {
    /// An exact whole number.
    #[must_use]
    pub fn int(n: i64) -> Expr {
        Expr::Num(Number::int(n))
    }

    #[must_use]
    pub fn var(name: &str) -> Expr {
        Expr::Var(Var::literal(name))
    }

    #[must_use]
    pub fn negate(operand: Expr) -> Expr {
        Expr::Neg(Box::new(operand))
    }

    #[must_use]
    pub fn bin(op: BinOp, left: Expr, right: Expr) -> Expr {
        Expr::Bin(op, Box::new(left), Box::new(right))
    }

    #[must_use]
    pub fn call(func: Func, arg: Expr) -> Expr {
        Expr::Call(func, Box::new(arg))
    }

    #[must_use]
    pub fn call2(func: Func2, a: Expr, b: Expr) -> Expr {
        Expr::Call2(func, Box::new(a), Box::new(b))
    }

    /// `value` under `conditions`: itself when there are none; a guarded value gets them
    /// added to its own (each once).
    #[must_use]
    pub fn guarded(value: Expr, conditions: Vec<Condition>) -> Expr {
        if conditions.is_empty() {
            return value;
        }
        let (value, mut all) = match value {
            Expr::Guarded(value, own) => (*value, own),
            value => (value, Vec::new()),
        };
        for c in conditions {
            if !all.contains(&c) {
                all.push(c);
            }
        }
        Expr::Guarded(Box::new(value), all)
    }

    /// The same kind of node with new children (in `children`'s order).
    pub(crate) fn with_children(&self, parts: Vec<Expr>) -> Expr {
        if let Some(shape @ Shape::Piecewise { .. }) = Shape::of(self) {
            return shape.rebuild(parts);
        }
        let mut parts = parts.into_iter();
        if let Expr::Guarded(_, conditions) = self {
            let value = parts.next().expect("a guarded node has a value");
            let conditions = conditions.iter().map(|c| c.rebuilt(&mut parts)).collect();
            return Expr::Guarded(Box::new(value), conditions);
        }
        let mut next = || Box::new(parts.next().expect("a new child for each child"));
        match self {
            Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => self.clone(),
            Expr::Neg(_) => Expr::Neg(next()),
            Expr::Bin(op, ..) => Expr::Bin(*op, next(), next()),
            Expr::Call(f, _) => Expr::Call(*f, next()),
            Expr::Call2(f, ..) => Expr::Call2(*f, next(), next()),
            Expr::Diff(_, var) => Expr::Diff(next(), var.clone()),
            Expr::Integrate { var, .. } => {
                Expr::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() }
            }
            Expr::RootSum { var, .. } => Expr::RootSum { poly: next(), var: var.clone(), body: next() },
            Expr::Sum { kind, var, .. } => {
                Expr::Sum { kind: *kind, f: next(), var: var.clone(), lo: next(), hi: next() }
            }
            Expr::Piecewise { .. } | Expr::Guarded(..) => unreachable!("handled above"),
        }
    }
}

// ---- guards at the top (C2c′) ---------------------------------------------------

/// `expr` with every condition inside it moved to the top, each once: `(x {x ≠ 0}) + 1` is
/// `x + 1 {x ≠ 0}` (the domain of a whole is where every part is defined). A condition on
/// an integral's body that uses the integration variable stays on the body: it says where
/// the integrand is defined, not where the integral is.
#[must_use]
pub fn lift_guards(expr: &Expr) -> Expr {
    let mut conditions = Vec::new();
    let value = lifted(expr, &mut conditions);
    Expr::guarded(value, conditions)
}

/// The recursion only, in a small frame; the work is in `assemble_lifted`.
pub(crate) fn lifted(expr: &Expr, out: &mut Vec<Condition>) -> Expr {
    if let Expr::Integrate { .. } = expr {
        return integral_lifted(expr, out);
    }
    if let Expr::RootSum { .. } = expr {
        return root_sum_lifted(expr, out);
    }
    if let Expr::Sum { .. } = expr {
        return sum_lifted(expr, out);
    }
    if let Expr::Piecewise { .. } = expr {
        return piecewise_lifted(expr, out);
    }
    let mut parts = Vec::new();
    for child in children(expr) {
        parts.push(lifted(child, out));
    }
    assemble_lifted(expr, parts, out)
}

#[inline(never)]
fn assemble_lifted(expr: &Expr, parts: Vec<Expr>, out: &mut Vec<Condition>) -> Expr {
    let Expr::Guarded(_, conditions) = expr else { return expr.with_children(parts) };
    let mut parts = parts.into_iter();
    let value = parts.next().expect("a guarded node has a value");
    for c in conditions {
        let c = c.rebuilt(&mut parts);
        if !out.contains(&c) {
            out.push(c);
        }
    }
    value
}

#[inline(never)]
fn integral_lifted(expr: &Expr, out: &mut Vec<Condition>) -> Expr {
    let Expr::Integrate { f, var, lo, hi } = expr else { unreachable!("called on an integral") };
    let mut inner = Vec::new();
    let body = lifted(f, &mut inner);
    let (kept, up): (Vec<Condition>, Vec<Condition>) =
        inner.into_iter().partition(|c| c.exprs().iter().any(|e| free_vars(e).contains(var.as_str())));
    for c in up {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    let (lo, hi) = (lifted(lo, out), lifted(hi, out));
    Expr::Integrate {
        f: Box::new(Expr::guarded(body, kept)),
        var: var.clone(),
        lo: Box::new(lo),
        hi: Box::new(hi),
    }
}

/// A root sum's conditions (I3c2): those on its root z are dropped. They're conditions on
/// real numbers (ln's argument > 0), and the root is complex: the body is defined wherever
/// it doesn't divide by 0 or take ln of 0, which no root sum the Risch algorithm writes
/// does on ℝ but at its log singularities. The rest go up as everywhere else.
#[inline(never)]
fn root_sum_lifted(expr: &Expr, out: &mut Vec<Condition>) -> Expr {
    let Expr::RootSum { poly, var, body } = expr else { unreachable!("called on a root sum") };
    let mut inner = Vec::new();
    let body = lifted(body, &mut inner);
    let poly = lifted(poly, &mut inner);
    for c in inner {
        if !c.exprs().iter().any(|e| free_vars(e).contains(var.as_str())) && !out.contains(&c) {
            out.push(c);
        }
    }
    Expr::RootSum { poly: Box::new(poly), var: var.clone(), body: Box::new(body) }
}

// ---- limits -----------------------------------------------------------------------
//
// Every operation on a tree (printing, simplify, diff, compile, evaluate) recurses once per
// level, and the app's main thread has a fixed stack. A tree deeper than this would crash
// the app instead of giving an error, so parsing and diff refuse to build one.

/// The deepest tree any operation builds: `x+x+…+x` with 100 terms is 100 levels deep. Every
/// operation on a tree this deep fits in a 1 MB stack even in a debug build (tests/stress.rs
/// checks); the app's main thread has 8 MB. Parsing the deepest of any shape takes about
/// 320 KB in a debug build, and must fit 512 KB (O2, 2026-11-24; it was ~833 KB). So must
/// `hessdet`, three derivatives deep: ~450 KB for the deepest `sin(sin(…))` (2026-11-25; it
/// was ~900 KB, in `derivative`). A new frame on a recursive path per level needs care.
pub const MAX_DEPTH: usize = 100;
/// The most nodes a derivative may have: repeated `diff` of a product grows exponentially.
pub const MAX_SIZE: usize = 20_000;

/// Levels in the tree: 1 for `x`, 2 for `-x`, 3 for `x + y*z`. A sum, product or piecewise
/// function counts as `HEAVY_LEVELS`: the frames it takes on every recursive path (compile,
/// simplify, diff) are ~2× a call's in a debug build, so a tree of them nests a third as
/// deep, and `MAX_DEPTH` still means what it promises about the stack (7a, 7d).
#[must_use]
pub fn depth(expr: &Expr) -> usize {
    let own = if matches!(expr, Expr::Sum { .. } | Expr::Piecewise { .. }) { HEAVY_LEVELS } else { 1 };
    own + children(expr).iter().map(|c| depth(c)).max().unwrap_or(0)
}

/// What one `Sum` or `Piecewise` node counts as in `depth`.
const HEAVY_LEVELS: usize = 3;

/// Nodes in the tree: 1 for `x`, 5 for `x + y*z`.
#[must_use]
pub fn size(expr: &Expr) -> usize {
    1 + children(expr).iter().map(|c| size(c)).sum::<usize>()
}

pub fn children(expr: &Expr) -> Vec<&Expr> {
    match expr {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => vec![],
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => vec![f],
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => vec![a, b],
        Expr::Integrate { f, lo, hi, .. } => vec![f, lo, hi],
        Expr::Sum { f, lo, hi, .. } => vec![f, lo, hi],
        Expr::RootSum { poly, body, .. } => vec![poly, body],
        // each piece's condition, then its value; then the otherwise
        Expr::Piecewise { pieces, otherwise } => {
            let mut all: Vec<&Expr> = Vec::new();
            for (condition, value) in pieces {
                all.extend(condition.exprs());
                all.push(value);
            }
            all.extend(otherwise.iter().map(|e| &**e));
            all
        }
        Expr::Guarded(value, conditions) => {
            let mut all = vec![&**value];
            all.extend(conditions.iter().flat_map(Condition::exprs));
            all
        }
    }
}

/// Whether `c` appears anywhere in the expression (`i` in `2 + 3*i`, C4b).
#[must_use]
pub fn mentions(expr: &Expr, c: Constant) -> bool {
    *expr == Expr::Const(c) || children(expr).into_iter().any(|child| mentions(child, c))
}

/// Variables the expression's value depends on, sorted by name.
///
/// Bound variables don't count: in `integrate(t^2, t, 0, x)`, `t` is bound and
/// only `x` is free.
#[must_use]
pub fn free_vars(expr: &Expr) -> BTreeSet<String> {
    let mut vars = BTreeSet::new();
    collect_free_vars(expr, &mut vars);
    vars
}

fn collect_free_vars(expr: &Expr, vars: &mut BTreeSet<String>) {
    match expr {
        Expr::Num(_) | Expr::Const(_) => {}
        Expr::Var(name) => {
            vars.insert(name.as_str().to_string());
        }
        Expr::Integrate { f, var, lo, hi } | Expr::Sum { f, var, lo, hi, .. } => {
            let mut inner = free_vars(f);
            inner.remove(var.as_str());
            vars.extend(inner);
            collect_free_vars(lo, vars);
            collect_free_vars(hi, vars);
        }
        Expr::RootSum { poly, var, body } => {
            let mut inner = free_vars(poly);
            inner.extend(free_vars(body));
            inner.remove(var.as_str());
            vars.extend(inner);
        }
        // the conditions count: x^0 {x ≠ 0} depends on x (it has no value at 0)
        Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {
            for child in children(expr) {
                collect_free_vars(child, vars);
            }
        }
    }
}

// ---- printing ---------------------------------------------------------------

/// Prints text that `parse` reads back to the same tree.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&to_text(self, 0))
    }
}

/// Whole numbers print without a decimal point: `2`, not `2.0`.
#[must_use]
pub fn format_number(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value:?}") // shortest text that reads back to the same f64, e.g. 0.1, 1e-20
    }
}

pub(crate) fn to_text(expr: &Expr, parent_prec: u8) -> String {
    let wrap = |text: String, needs_parens: bool| if needs_parens { format!("({text})") } else { text };
    match expr {
        // an exact negative number reads like unary minus, and a fraction like a division:
        // both need parentheses wherever something tighter than `*` holds them (`x^(-1)`,
        // `x/(1/3)`); `approx(…)` never does
        Expr::Num(n) => {
            let loose = n.is_exact() && (n.is_negative() || n.prints_as_fraction());
            wrap(n.to_string(), loose && parent_prec >= NEG_PRECEDENCE)
        }
        Expr::Const(c) => c.name().to_string(),
        Expr::Var(name) => name.to_string(),
        Expr::Neg(operand) => {
            wrap(format!("-{}", to_text(operand, NEG_PRECEDENCE)), parent_prec >= NEG_PRECEDENCE)
        }
        Expr::Bin(op, left, right) => {
            let prec = op.precedence();
            let (left, right) = if *op == BinOp::Pow {
                // an exact fractional exponent is a fraction, `x^(1/4)`, even where it has a
                // finite decimal: `x^0.25` reads as a measurement, not as a root
                let exponent = match &**right {
                    Expr::Num(Number::Exact(q)) if !q.is_integer() => {
                        format!("({}/{})", q.numer(), q.denom())
                    }
                    other => to_text(other, prec),
                };
                (to_text(left, prec + 1), exponent) // right-associative
            } else {
                (to_text(left, prec), to_text(right, prec + 1)) // left-associative
            };
            let symbol = op.symbol();
            let text =
                if prec == 1 { format!("{left} {symbol} {right}") } else { format!("{left}{symbol}{right}") };
            wrap(text, prec < parent_prec)
        }
        // `x!`, with parentheses around anything but a single term; `(x!)!`, since `x!!`
        // would read as a double factorial
        Expr::Call(Func::Factorial, arg) => {
            let nested = matches!(**arg, Expr::Call(Func::Factorial, _));
            format!("{}!", wrap(to_text(arg, POSTFIX_PRECEDENCE), nested))
        }
        Expr::Call(func, arg) => format!("{}({})", func.name(), to_text(arg, 0)),
        Expr::Call2(func, a, b) => format!("{}({}, {})", func.name(), to_text(a, 0), to_text(b, 0)),
        Expr::Diff(f, None) => format!("diff({})", to_text(f, 0)),
        Expr::Diff(f, Some(var)) => format!("diff({}, {var})", to_text(f, 0)),
        Expr::Integrate { f, var, lo, hi } => {
            format!("integrate({}, {var}, {}, {})", to_text(f, 0), to_text(lo, 0), to_text(hi, 0))
        }
        Expr::RootSum { poly, var, body } => {
            format!("rootsum({}, {var}, {})", to_text(poly, 0), to_text(body, 0))
        }
        Expr::Sum { kind, f, var, lo, hi } => {
            format!("{}({}, {var}, {}, {})", kind.name(), to_text(f, 0), to_text(lo, 0), to_text(hi, 0))
        }
        Expr::Piecewise { pieces, otherwise } => piecewise_text(pieces, otherwise.as_deref()),
        // braces bind loosest: anywhere but at the top (or in an argument) it's in parentheses
        Expr::Guarded(value, conditions) => {
            wrap(guarded_text(to_text(value, 0), conditions), parent_prec > 0)
        }
    }
}

/// `value {…}{…}`. Out of `to_text`'s frame, which every level of a tree takes.
#[inline(never)]
fn guarded_text(value: String, conditions: &[Condition]) -> String {
    let braces: String = conditions.iter().map(Condition::to_string).collect();
    format!("{value} {braces}")
}

/// `{x ≠ 0}`, `{-1 ≤ x ≤ 1}`, `{tan(x) defined}`, `{n in Z}`.
impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{{}}}", self.inside())
    }
}

impl Condition {
    /// What's between the braces: `x ≠ 0`, `-1 ≤ x ≤ 1`. Also what a piecewise function's
    /// piece starts with, before its colon.
    #[must_use]
    pub fn inside(&self) -> String {
        match self {
            Condition::NonZero(e) => format!("{e} ≠ 0"),
            Condition::Defined(e) => format!("{e} defined"),
            Condition::Integer(e) => format!("{e} in Z"),
            Condition::Compare { sides, ops } => {
                let mut text = sides[0].to_string();
                for (op, side) in ops.iter().zip(&sides[1..]) {
                    text.push_str(&format!(" {} {side}", op.symbol()));
                }
                text
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_names_are_unique_and_read_back() {
        let mut names: Vec<&str> = Func::ALL.iter().map(|f| f.name()).collect();
        names.extend(Func2::ALL.iter().map(|f| f.name()));
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count, "two functions share a name");
        for f in Func::ALL {
            assert_eq!(Func::from_name(f.name()), Some(f));
        }
        for f in Func2::ALL {
            assert_eq!(Func2::from_name(f.name()), Some(f));
        }
    }
}
