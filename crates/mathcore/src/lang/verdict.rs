//! Every answer is one of three kinds (O9a, docs/design/verdict.md; `cas/decisions.md`,
//! decision 4): the answer, exact or approximate, all of them or only those found; none,
//! only when proven, with its proof; or can't tell, with its reason. `Verdict<T>` is that
//! answer for any found value `T`.
//!
//! ```text
//! solve(x^2 = 2, x)            Found { [-√2, √2], Exact, All }
//! solve(x^2 = -1, x) over ℝ    Found { in ℂ: ±i, … }        (the value lists non-real roots)
//! solve(sin(x) = 2, x)         None(NotReal)
//! integrate(e^(x^2), x)        None(Risch)
//! integrate(sin(x)/x^(1/2), x) CantTell { OutsideScope, "roots aren't decided" }
//! solve(cos(x) = x, x, -5, 5)  Found { [0.739…], Approximate, Some(a search sees only …) }
//! ```
//!
//! Inside mathcore a method that stops early returns `Stop`: bad input (a `MathError`,
//! still an error) or can't tell. The function that answers turns it into a `Verdict`
//! (`Stop::into_verdict`), so the two are never one type told apart by its words.

use std::fmt;

use crate::lang::error::{MathError, Result};

/// An answer: found, none (proven), or can't tell (and why).
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict<T> {
    /// The answer.
    Found(Found<T>),
    /// There is none, and this is the proof.
    None(Proof),
    /// The method can't tell, and why.
    CantTell(CantTell),
}

/// A found answer, and what it covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Found<T> {
    pub value: T,
    pub exactness: Exactness,
    pub coverage: Coverage,
}

/// Whether a found answer is exact, or approximate (and marked so where it's shown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exactness {
    Exact,
    Approximate,
}

impl Exactness {
    /// The less exact of two: exact only if both are.
    #[must_use]
    pub fn and(self, other: Exactness) -> Exactness {
        match (self, other) {
            (Exactness::Exact, Exactness::Exact) => Exactness::Exact,
            (Exactness::Approximate, _) | (_, Exactness::Approximate) => Exactness::Approximate,
        }
    }
}

/// Whether a found answer is all of them, or only those found.
#[derive(Debug, Clone, PartialEq)]
pub enum Coverage {
    /// Every one: proven complete by the method.
    All,
    /// Only those found; why the rest isn't known.
    Some(CantTell),
}

/// How "none" is proven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    /// The Risch algorithm decided there is no elementary antiderivative (I3).
    Risch,
    /// The equations reduce to a contradiction (0 = c, c ≠ 0), or the domain of the
    /// equations as written fails at their solution.
    Contradiction,
    /// Every solution would have to be non-real (sin(x) = 2, e^x = −1), and the unknown
    /// ranges over ℝ (C4d).
    NotReal,
    /// An exact method that gives every solution gave none in the domain: one equation
    /// factored or undone, or ∇f = 0 solved by `cas/stationary.rs` (which methods it took).
    Exhausted(Methods),
}

/// Which of `cas/stationary.rs`'s two methods answered: neither when no pair of
/// equations needed solving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Methods {
    pub isolation: bool,
    pub resultants: bool,
}

impl Methods {
    /// The methods in words, "" for neither: shown after "exact" (`(isolation)`).
    #[must_use]
    pub fn words(self) -> &'static str {
        match (self.isolation, self.resultants) {
            (true, true) => "isolation and resultants",
            (true, false) => "isolation",
            (false, true) => "resultants",
            (false, false) => "",
        }
    }

    /// The methods in parentheses after "exact", with a space before: ` (isolation)`, or ""
    /// for neither (`no critical points, exact`).
    #[must_use]
    pub fn after_exact(self) -> String {
        match self.words() {
            "" => String::new(),
            words => format!(" ({words})"),
        }
    }
}

/// Why the method can't tell: one of decision 4's four reasons, and the words that say
/// what stopped it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CantTell {
    pub reason: Reason,
    /// What stopped it, as the user reads it: "roots aren't decided".
    pub detail: String,
}

/// Decision 4's four reasons for "can't tell".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// No algorithm can decide it, proven; the theorem says so.
    Undecidable(Theorem),
    /// It depends on an open problem.
    Unknown(OpenProblem),
    /// Decidable, but a work limit was reached.
    TooCostly,
    /// Decidable, but not built here (yet).
    OutsideScope,
}

/// A theorem that a question is undecidable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Theorem {
    /// Zero-equivalence of expressions with x, π, ln 2, sin, exp and |·| (D. Richardson,
    /// "Some undecidable problems involving elementary functions of a real variable",
    /// J. Symbolic Logic 33, 1968).
    Richardson,
    /// Whole-number solutions of polynomial equations, Hilbert's tenth problem
    /// (Yu. Matiyasevich, "Enumerable sets are Diophantine", Soviet Math. Dokl. 11, 1970).
    Matiyasevich,
}

/// An open problem a question depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpenProblem {
    /// Schanuel's conjecture (S. Lang, "Introduction to Transcendental Numbers", 1966):
    /// zero tests of constants mixing π, e and logs.
    Schanuel,
}

impl CantTell {
    #[must_use]
    pub fn outside_scope(detail: impl Into<String>) -> CantTell {
        CantTell { reason: Reason::OutsideScope, detail: detail.into() }
    }

    #[must_use]
    pub fn too_costly(detail: impl Into<String>) -> CantTell {
        CantTell { reason: Reason::TooCostly, detail: detail.into() }
    }
}

impl<T> Verdict<T> {
    /// Found, exact, and all of them.
    #[must_use]
    pub fn exact(value: T) -> Verdict<T> {
        Verdict::Found(Found { value, exactness: Exactness::Exact, coverage: Coverage::All })
    }

    /// Found, approximate (in floating point), and the whole answer: one value, not a list.
    #[must_use]
    pub fn approximate(value: T) -> Verdict<T> {
        Verdict::Found(Found { value, exactness: Exactness::Approximate, coverage: Coverage::All })
    }

    /// Found, exact or approximate as `exactness` says, and the whole answer.
    #[must_use]
    pub fn found_as(value: T, exactness: Exactness) -> Verdict<T> {
        Verdict::Found(Found { value, exactness, coverage: Coverage::All })
    }

    /// The found value, if found.
    #[must_use]
    pub fn found(&self) -> Option<&T> {
        match self {
            Verdict::Found(found) => Some(&found.value),
            Verdict::None(_) | Verdict::CantTell(_) => None,
        }
    }

    /// The found value, if found, taken.
    #[must_use]
    pub fn into_found(self) -> Option<T> {
        match self {
            Verdict::Found(found) => Some(found.value),
            Verdict::None(_) | Verdict::CantTell(_) => None,
        }
    }

    /// The same verdict with its found value changed by `f`.
    #[must_use]
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Verdict<U> {
        match self {
            Verdict::Found(Found { value, exactness, coverage }) => {
                Verdict::Found(Found { value: f(value), exactness, coverage })
            }
            Verdict::None(proof) => Verdict::None(proof),
            Verdict::CantTell(why) => Verdict::CantTell(why),
        }
    }
}

impl Proof {
    /// The exact methods it took (`Exhausted`'s); none for the other proofs.
    #[must_use]
    pub fn methods(self) -> Methods {
        match self {
            Proof::Exhausted(methods) => methods,
            Proof::Risch | Proof::Contradiction | Proof::NotReal => Methods::default(),
        }
    }
}

/// The words of "none": the answer a proof gives.
impl fmt::Display for Proof {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Proof::Risch => "no elementary antiderivative",
            Proof::Contradiction | Proof::Exhausted(_) => NO_SOLUTIONS,
            Proof::NotReal => NO_REAL_SOLUTIONS,
        })
    }
}

/// What an equation's answer says when it has none.
pub const NO_SOLUTIONS: &str = "no solutions";

/// What it says when only non-real ones could exist and they weren't looked for (C4d).
pub const NO_REAL_SOLUTIONS: &str = "no real solutions";

/// The value, the proof's words, or the detail of why it can't tell.
impl<T: fmt::Display> fmt::Display for Verdict<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Found(found) => found.value.fmt(f),
            Verdict::None(proof) => proof.fmt(f),
            Verdict::CantTell(why) => f.write_str(&why.detail),
        }
    }
}

/// Why a method stopped before its answer: bad input, or it can't tell.
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    Error(MathError),
    CantTell(CantTell),
}

impl From<MathError> for Stop {
    fn from(error: MathError) -> Stop {
        Stop::Error(error)
    }
}

impl From<CantTell> for Stop {
    fn from(why: CantTell) -> Stop {
        Stop::CantTell(why)
    }
}

/// A method's result inside mathcore, before it is a verdict.
pub type Stopped<T> = std::result::Result<T, Stop>;

impl Stop {
    /// A method's result as an answer: what it gave, judged by `judge`; a can't-tell as
    /// one; bad input as the error.
    pub fn into_verdict<T, U>(result: Stopped<T>, judge: impl FnOnce(T) -> Verdict<U>) -> Result<Verdict<U>> {
        match result {
            Ok(value) => Ok(judge(value)),
            Err(Stop::CantTell(why)) => Ok(Verdict::CantTell(why)),
            Err(Stop::Error(error)) => Err(error),
        }
    }
}
