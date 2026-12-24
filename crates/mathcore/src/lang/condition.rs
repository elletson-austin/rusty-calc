//! Conditions (O9f B, organization.md): where an expression has a value, as written in
//! braces after it (`x {x ≠ 0}`), and a piecewise function's pieces. The same language as
//! a drawing line's restrictions (M6d). Its own file because it grows into a logic of its
//! own: when `or` arrives it becomes a formula type beside `Expr` (O9e: `Expr` stays a
//! scalar).

use std::cmp::Ordering;
use std::fmt;

use crate::lang::expr::Expr;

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
    /// `{x not in Z}` (x ∉ ℤ): *not* a whole number — where `floor` and `ceil` are flat and
    /// so have a derivative (D3, derivatives.md decision 5). The negation of `Integer`, and
    /// the only one: a condition says what must hold, and nothing else needs a "not".
    NotInteger(Expr),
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
            Condition::NonZero(e)
            | Condition::Defined(e)
            | Condition::Integer(e)
            | Condition::NotInteger(e) => vec![e],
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
            Condition::NotInteger(e) => Condition::NotInteger(f(e)),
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

/// `{x ≠ 0}`, `{-1 ≤ x ≤ 1}`, `{tan(x) defined}`, `{n in Z}`, `{x not in Z}`.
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
            Condition::NotInteger(e) => format!("{e} not in Z"),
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
