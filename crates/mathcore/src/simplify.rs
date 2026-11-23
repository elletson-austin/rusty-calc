//! Simplifying (ROADMAP Track C, C1d): into the canonical form and back, remembering what
//! disappeared.
//!
//! ```text
//! simplify(x^2/x)          →  x    {x ≠ 0}
//! simplify(ln(x) - ln(x))  →  0    {x > 0}
//! simplify(1/x + 1/x)      →  2/x  (nothing lost: no guards)
//! ```
//!
//! The canonical form cancels like a textbook does, so it can fill a hole (x/x is 1, but
//! x/x isn't defined at 0). The **guards** say what the input needed that the result no
//! longer does: every piece of the input that must be defined (a denominator, a call like
//! ln or sqrt: `canon::Piece`), minus those still in the result. They're printed after
//! the result in Desmos's braces.
//!
//! A drawn result keeps its holes without needing the guards: `simplify_keeping_holes`
//! (what `diff` gives) is the simplified tree only when nothing was lost, and otherwise the
//! tree as it was, which is undefined in the same places on its own.

use std::collections::BTreeSet;
use std::fmt;

use crate::canon::{Canon, Piece, add_implied};
use crate::compile::compile;
use crate::expr::{BinOp, Expr, Func, free_vars};

/// An expression simplified, and what it must still satisfy to mean the same as before.
#[derive(Debug, Clone, PartialEq)]
pub struct Simplified {
    pub expr: Expr,
    /// In order: the nonzero ones, then the defined ones, each in canonical order.
    pub guards: Vec<Guard>,
}

/// A condition that disappeared while simplifying.
#[derive(Debug, Clone, PartialEq)]
pub enum Guard {
    /// A denominator (or one factor of it) that cancelled away: it must not be 0.
    NonZero(Expr),
    /// A call or power, defined only for some arguments, that disappeared: ln(x), x^(1/3).
    Defined(Expr),
}

/// `expr` in canonical form, with its guards. Unchanged, with no guards, when it has no
/// canonical form (a number past what can be worked out) or that would print too deep.
pub fn simplify(expr: &Expr) -> Simplified {
    simplified(expr).unwrap_or_else(|| Simplified { expr: expr.clone(), guards: Vec::new() })
}

/// The simplified tree when simplifying loses nothing; otherwise `expr` as it is, so a
/// plot of it keeps every hole (`show` simplifies it again and prints the guards).
pub(crate) fn simplify_keeping_holes(expr: Expr) -> Expr {
    let s = simplify(&expr);
    if s.guards.is_empty() { s.expr } else { expr }
}

fn simplified(expr: &Expr) -> Option<Simplified> {
    let mut before = BTreeSet::new();
    let result = Canon::of_noting(expr, &mut before)?.to_expr()?;
    let mut after = BTreeSet::new();
    Canon::of_noting(&result, &mut after)?;
    add_implied(&mut after);
    // a nonzero guard already says it's defined
    let nonzero = |c: &Canon| {
        let piece = Piece::NonZero(c.clone());
        before.contains(&piece) || after.contains(&piece)
    };
    let mut guards = Vec::new();
    for piece in before.difference(&after) {
        let guard = match piece {
            Piece::NonZero(c) => Guard::NonZero(c.to_expr()?),
            Piece::Defined(c) if nonzero(c) => continue,
            Piece::Defined(c) => Guard::Defined(c.to_expr()?),
        };
        if !always_holds(&guard) {
            guards.push(guard);
        }
    }
    Some(Simplified { expr: result, guards })
}

/// A guard with no variables that holds (sqrt(2) is defined, 2 ≠ 0): no condition at all.
fn always_holds(guard: &Guard) -> bool {
    let (Guard::NonZero(e) | Guard::Defined(e)) = guard;
    if !free_vars(e).is_empty() {
        return false;
    }
    let Ok(value) = compile(e, &[]).map(|f| f.eval(&[])) else { return false };
    match guard {
        Guard::NonZero(_) => value.is_finite() && value != 0.0,
        Guard::Defined(_) => value.is_finite(),
    }
}

/// `{x ≠ 0}`; a defined piece as the comparison it means where there's a simple one
/// (`{x > 0}` for ln(x)), otherwise `{tan(x) defined}`.
impl fmt::Display for Guard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let e = match self {
            Guard::NonZero(e) => return write!(f, "{{{e} ≠ 0}}"),
            Guard::Defined(e) => e,
        };
        match e {
            Expr::Call(Func::Ln | Func::Log, u) => write!(f, "{{{u} > 0}}"),
            Expr::Call(Func::Sqrt, u) => write!(f, "{{{u} ≥ 0}}"),
            Expr::Call(Func::Asin | Func::Acos, u) => write!(f, "{{-1 ≤ {u} ≤ 1}}"),
            Expr::Call(Func::Acosh, u) => write!(f, "{{{u} ≥ 1}}"),
            Expr::Call(Func::Atanh, u) => write!(f, "{{-1 < {u} < 1}}"),
            // an exact power that isn't whole (those are never guards): a negative base
            // has no real power, and 0 has none below 0
            Expr::Bin(BinOp::Pow, base, power) => match &**power {
                Expr::Num(n) if n.is_exact() && n.is_negative() => write!(f, "{{{base} > 0}}"),
                Expr::Num(n) if n.is_exact() => write!(f, "{{{base} ≥ 0}}"),
                _ => write!(f, "{{{e} defined}}"),
            },
            _ => write!(f, "{{{e} defined}}"),
        }
    }
}

/// The result, then its guards: `1 {x ≠ 0}{y ≠ 0}`.
impl fmt::Display for Simplified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.expr)?;
        if !self.guards.is_empty() {
            write!(f, " ")?;
        }
        for guard in &self.guards {
            write!(f, "{guard}")?;
        }
        Ok(())
    }
}
