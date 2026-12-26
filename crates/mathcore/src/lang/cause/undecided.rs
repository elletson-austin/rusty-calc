//! What the Risch algorithm doesn't decide (`Cause::Risch`): why, and its words.

use std::fmt;

use crate::lang::expr::{Expr, Func, Func2, SumKind, Var};
use crate::lang::verdict::Reason;

/// Why an integrand is outside what the Risch algorithm decides (decision 3: then the
/// message says "may have none", and why).
#[derive(Debug, Clone, PartialEq)]
pub enum Undecided {
    /// sin, cos, tan and their reciprocals (decision 1: the tan case is out of scope).
    Trig(Func),
    /// A root or a fractional power (decision 2: algebraic integrands are out of scope).
    Root,
    /// asin and the like, whose derivatives have roots.
    InverseWithRoot(Func),
    /// A constant that isn't rational: π, e^2 (decision 3).
    Constant(Box<Expr>),
    /// The same for the ln of a number, shown as `ln(…)`.
    LnOf(Box<Expr>),
    /// The same for its atan.
    AtanOf(Box<Expr>),
    /// Another letter, a constant to the integral (decision 3: only rational constants).
    Letter(Var),
    /// A quotient whose divisor is 0 everywhere: there is no function to integrate.
    DivisionByZero,
    /// An approximate number (decision 7: a zero test on an f64 decides nothing).
    Approximate,
    /// A function none of the above.
    Function(Unread),
    /// The structure theorems found a relation this can't use, or couldn't decide one.
    Relation,
    /// A Risch differential equation whose degree bound needs a cancellation this doesn't
    /// decide (a leading coefficient that may be a logarithmic derivative, I3f2).
    Cancellation,
    /// Past a bound: the tower's height, a power, or the numbers.
    TooBig,
}

/// A piece of an integrand that no tower is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    Func(Func),
    Func2(Func2),
    Diff,
    Integrate,
    RootSum,
    Sum(SumKind),
    Piecewise,
    Condition,
}

impl Unread {
    fn name(self) -> &'static str {
        match self {
            Unread::Func(f) => f.name(),
            Unread::Func2(f) => f.name(),
            Unread::Diff => "diff",
            Unread::Integrate => "integrate",
            Unread::RootSum => "rootsum",
            Unread::Sum(kind) => kind.name(),
            Unread::Piecewise => "a piecewise function",
            Unread::Condition => "a condition in braces",
        }
    }
}

impl Undecided {
    /// Past a bound, or a relation the structure theorem couldn't settle in its own tries
    /// (`cas/risch/structure.rs`'s `Relation::Undecided`: "the points were singular every
    /// time, or the numbers got past a bound", a work limit), is too costly; everything
    /// else is decidable but not built here (i3-risch.md's decisions).
    #[must_use]
    pub fn reason(&self) -> Reason {
        match self {
            Undecided::TooBig | Undecided::Relation => Reason::TooCostly,
            Undecided::Trig(_)
            | Undecided::Root
            | Undecided::InverseWithRoot(_)
            | Undecided::Constant(_)
            | Undecided::LnOf(_)
            | Undecided::AtanOf(_)
            | Undecided::Letter(_)
            | Undecided::Approximate
            | Undecided::DivisionByZero
            | Undecided::Function(_)
            | Undecided::Cancellation => Reason::OutsideScope,
        }
    }
}

/// A clause after "undecided because" in the integrator's message.
impl fmt::Display for Undecided {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const ONLY_RATIONAL: &str = "isn't rational, and only rational constants are decided";
        match self {
            Undecided::Trig(func) => {
                write!(f, "{} is a trig function, and those aren't decided yet", func.name())
            }
            Undecided::Root => f.write_str("roots aren't decided"),
            Undecided::InverseWithRoot(func) => {
                write!(f, "{}'s derivative has a root, and roots aren't decided", func.name())
            }
            Undecided::Constant(c) => write!(f, "the constant {c} {ONLY_RATIONAL}"),
            Undecided::LnOf(c) => write!(f, "the constant ln({c}) {ONLY_RATIONAL}"),
            Undecided::AtanOf(c) => write!(f, "the constant atan({c}) {ONLY_RATIONAL}"),
            Undecided::Letter(a) => {
                write!(f, "the letter {a} is a constant, and only rational constants are decided")
            }
            Undecided::DivisionByZero => f.write_str("it divides by zero"),
            Undecided::Approximate => f.write_str("approximate numbers aren't decided, only exact ones"),
            Undecided::Function(name) => write!(f, "{} isn't one of ln, exp and atan", name.name()),
            Undecided::Relation => {
                f.write_str("a relation between its ln, exp and atan parts wasn't decided")
            }
            Undecided::Cancellation => f.write_str(
                "a Risch differential equation on the way has a case that isn't decided (a cancellation)",
            ),
            Undecided::TooBig => f.write_str("it's past the Risch algorithm's bounds"),
        }
    }
}
