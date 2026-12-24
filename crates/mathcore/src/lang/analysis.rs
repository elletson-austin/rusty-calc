//! Sums, products and piecewise functions (Step 7, docs/design/analysis.md): the kind of a
//! sum, the shape Canon keeps these nodes by, how they print, and how conditions written
//! inside them go up. Their `Expr` variants are in expr.rs.

use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Condition, Expr, Rel, Var, free_vars, lifted, to_text};

/// The most pieces one piecewise function may have: a chain of that many selects is still
/// quick to evaluate, and a longer one is a mistake.
pub const MAX_PIECES: usize = 64;

/// What `sum(f, n, a, b)` and `product(f, n, a, b)` have in common (7a): one variant of
/// `Expr` for both, told apart by this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SumKind {
    Sum,
    Product,
}

impl SumKind {
    pub const ALL: [SumKind; 2] = [SumKind::Sum, SumKind::Product];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            SumKind::Sum => "sum",
            SumKind::Product => "product",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<SumKind> {
        SumKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The value of one with no terms: a sum of none is 0, a product of none is 1.
    #[must_use]
    pub fn identity(self) -> f64 {
        match self {
            SumKind::Sum => 0.0,
            SumKind::Product => 1.0,
        }
    }
}

/// `sum(f, n, a, b)` / `product(f, n, a, b)`, read from the arguments of the call.
pub(crate) fn sum_call(kind: SumKind, args: Vec<Expr>, pos: usize) -> Result<Expr> {
    match <[Expr; 4]>::try_from(args) {
        Ok([f, Expr::Var(var), lo, hi]) => {
            Ok(Expr::Sum { kind, f: Box::new(f), var, lo: Box::new(lo), hi: Box::new(hi) })
        }
        Ok(_) | Err(_) => {
            let name = kind.name();
            let what = match kind {
                SumKind::Sum => "the sum of f for n from a to b",
                SumKind::Product => "the product of f for n from a to b",
            };
            Err(MathError::at(format!("{name}() is written {name}(f, n, a, b): {what}"), pos))
        }
    }
}

/// What kind of condition a piece of a piecewise function has, without its expressions.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ConditionKind {
    NonZero,
    Defined,
    Integer,
    NotInteger,
    Compare(Vec<Rel>),
}

impl ConditionKind {
    fn of(condition: &Condition) -> ConditionKind {
        match condition {
            Condition::NonZero(_) => ConditionKind::NonZero,
            Condition::Defined(_) => ConditionKind::Defined,
            Condition::Integer(_) => ConditionKind::Integer,
            Condition::NotInteger(_) => ConditionKind::NotInteger,
            Condition::Compare { ops, .. } => ConditionKind::Compare(ops.clone()),
        }
    }

    /// How many expressions the condition holds.
    fn sides(&self) -> usize {
        match self {
            ConditionKind::NonZero
            | ConditionKind::Defined
            | ConditionKind::Integer
            | ConditionKind::NotInteger => 1,
            ConditionKind::Compare(ops) => ops.len() + 1,
        }
    }

    fn condition(&self, mut exprs: Vec<Expr>) -> Condition {
        match self {
            ConditionKind::NonZero => Condition::NonZero(exprs.remove(0)),
            ConditionKind::Defined => Condition::Defined(exprs.remove(0)),
            ConditionKind::Integer => Condition::Integer(exprs.remove(0)),
            ConditionKind::NotInteger => Condition::NotInteger(exprs.remove(0)),
            ConditionKind::Compare(ops) => Condition::Compare { sides: exprs, ops: ops.clone() },
        }
    }
}

/// Everything about a sum, a product or a piecewise function except its children: what Canon
/// keeps beside the children's canonical forms, so it can put the node back together.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Shape {
    Sum(SumKind, Var),
    Piecewise { conditions: Vec<ConditionKind>, otherwise: bool },
}

impl Shape {
    /// The shape of `expr`, when it's a sum, a product or a piecewise function.
    pub(crate) fn of(expr: &Expr) -> Option<Shape> {
        match expr {
            Expr::Sum { kind, var, .. } => Some(Shape::Sum(*kind, var.clone())),
            Expr::Piecewise { pieces, otherwise } => Some(Shape::Piecewise {
                conditions: pieces.iter().map(|(c, _)| ConditionKind::of(c)).collect(),
                otherwise: otherwise.is_some(),
            }),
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
            | Expr::Guarded(..) => None,
        }
    }

    /// The node again, from new children (in `children`'s order).
    pub(crate) fn rebuild(&self, parts: Vec<Expr>) -> Expr {
        let mut parts = parts.into_iter();
        let mut next = || parts.next().expect("a new child for each child");
        match self {
            Shape::Sum(kind, var) => {
                let (f, lo, hi) = (next(), next(), next());
                Expr::Sum {
                    kind: *kind,
                    f: Box::new(f),
                    var: var.clone(),
                    lo: Box::new(lo),
                    hi: Box::new(hi),
                }
            }
            Shape::Piecewise { conditions, otherwise } => {
                let mut pieces = Vec::with_capacity(conditions.len());
                for kind in conditions {
                    let exprs = (0..kind.sides()).map(|_| next()).collect();
                    pieces.push((kind.condition(exprs), next()));
                }
                let otherwise = otherwise.then(|| Box::new(next()));
                Expr::Piecewise { pieces, otherwise }
            }
        }
    }
}

// ---- printing -------------------------------------------------------------------

/// `{x < 0: -x, x}`. Out of `to_text`'s frame, which every level of a tree takes.
#[inline(never)]
pub(crate) fn piecewise_text(pieces: &[(Condition, Expr)], otherwise: Option<&Expr>) -> String {
    let mut items: Vec<String> =
        pieces.iter().map(|(c, value)| format!("{}: {}", c.inside(), to_text(value, 0))).collect();
    items.extend(otherwise.map(|value| to_text(value, 0)));
    format!("{{{}}}", items.join(", "))
}

// ---- guards at the top (C2c′) -----------------------------------------------------

/// A sum's conditions: those on its body that use its variable stay on the body (they say
/// where a term is defined, not where the sum is), the rest go up as everywhere else, with
/// those of the bounds.
#[inline(never)]
pub(crate) fn sum_lifted(expr: &Expr, out: &mut Vec<Condition>) -> Expr {
    let Expr::Sum { kind, f, var, lo, hi } = expr else { unreachable!("called on a sum") };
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
    Expr::Sum {
        kind: *kind,
        f: Box::new(Expr::guarded(body, kept)),
        var: var.clone(),
        lo: Box::new(lo),
        hi: Box::new(hi),
    }
}

/// A piecewise function's conditions: those on a value stay on that value (it's only a
/// value where its piece is chosen), those inside a piece's own condition go up.
#[inline(never)]
pub(crate) fn piecewise_lifted(expr: &Expr, out: &mut Vec<Condition>) -> Expr {
    let Expr::Piecewise { pieces, otherwise } = expr else { unreachable!("called on a piecewise function") };
    let local = |value: &Expr| {
        let mut own = Vec::new();
        let value = lifted(value, &mut own);
        Expr::guarded(value, own)
    };
    let mut lifted_pieces = Vec::with_capacity(pieces.len());
    for (condition, value) in pieces {
        let exprs: Vec<Expr> = condition.exprs().into_iter().map(|e| lifted(e, out)).collect();
        lifted_pieces.push((condition.rebuilt(exprs.into_iter()), local(value)));
    }
    let otherwise = otherwise.as_ref().map(|value| Box::new(local(value)));
    Expr::Piecewise { pieces: lifted_pieces, otherwise }
}

/// Whether a condition in braces is written anywhere inside `expr` (as part of a value).
#[must_use]
pub(crate) fn holds_a_guard(expr: &Expr) -> bool {
    matches!(expr, Expr::Guarded(..)) || crate::lang::expr::children(expr).into_iter().any(holds_a_guard)
}
