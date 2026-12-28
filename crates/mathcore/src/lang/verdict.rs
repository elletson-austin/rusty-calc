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
//! integrate(sin(x)/x^(1/2), x) CantTell(… Risch(Root): "… roots aren't decided" )
//! solve(cos(x) = x, x, -5, 5)  Found { [0.739…], Approximate, Some(a search sees only …) }
//! ```
//!
//! Inside mathcore a method that stops early returns `Stop`: bad input (a `MathError`,
//! still an error) or can't tell. The function that answers turns it into a `Verdict`
//! (`Stop::into_verdict`), so the two are never one type told apart by its words.

use std::fmt;

use crate::lang::cause::{Cause, ZeroTest};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, Func, Func2, children};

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
    Approximate(Rigour),
}

/// Whether an approximate answer is backed by a proven enclosure or is only an estimate
/// (`docs/design/verdict-structure.md`, §4.1): the distinction "bulletproof when certain"
/// needs for a numeric answer, since not every approximate answer is equally approximate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rigour {
    /// The value encloses the true answer (a certified box: `exact/interval.rs`'s interval
    /// evaluation; V1's roots, `cas/certify.rs`).
    Enclosed,
    /// A float estimate from sampling or iteration: no bound is claimed. Every other numeric
    /// answer in the program.
    Estimated,
}

impl Exactness {
    /// The less exact of two: exact only if both are; where both are approximate, the
    /// less rigorous of the two (an estimate anywhere taints an enclosure elsewhere).
    #[must_use]
    pub fn and(self, other: Exactness) -> Exactness {
        match (self, other) {
            (Exactness::Exact, Exactness::Exact) => Exactness::Exact,
            (Exactness::Approximate(a), Exactness::Approximate(b)) => Exactness::Approximate(a.and(b)),
            (Exactness::Approximate(a), Exactness::Exact) | (Exactness::Exact, Exactness::Approximate(a)) => {
                Exactness::Approximate(a)
            }
        }
    }
}

impl Rigour {
    /// The less rigorous of two: estimated if either is.
    #[must_use]
    pub fn and(self, other: Rigour) -> Rigour {
        match (self, other) {
            (Rigour::Enclosed, Rigour::Enclosed) => Rigour::Enclosed,
            (Rigour::Estimated, _) | (_, Rigour::Estimated) => Rigour::Estimated,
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Every part of a range was proven to hold no root (`cas/certify.rs`, V1). The range as
    /// it is shown: `2 ≤ x ≤ 3`.
    NoneInRange(String),
    /// A definite integral improper at an end, its antiderivative infinite there.
    Diverges,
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

/// Why the method can't tell: what stopped it (`Cause`), which says which of decision 4's
/// four reasons that is, and in what words.
#[derive(Debug, Clone, PartialEq)]
pub struct CantTell {
    pub cause: Cause,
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
    /// Which of decision 4's four reasons it is.
    #[must_use]
    pub fn reason(&self) -> Reason {
        self.cause.reason()
    }

    /// Why a zero test of `e` (a number: no variables) can't be decided, from what the
    /// number is built from (`docs/design/verdict-structure.md`, §4.4). "Is this zero?" is
    /// the constant problem, and which of the three reasons is the true one depends on the
    /// class:
    ///
    /// ```text
    /// sin(1) − 1/2        undecidable (Richardson)   no implementation can decide it
    /// π − e               unknown (Schanuel)         decidable only if the conjecture holds
    /// √2 − 1, π² − 9      outside the scope          decidable; Sturm would do it
    /// ```
    ///
    /// Before this, all three said "outside the scope", documented as *decidable, but not
    /// built here (yet)* — true only of the third.
    #[must_use]
    pub fn cannot_decide_zero(e: &Expr) -> CantTell {
        let uses = Uses::of(e);
        let why = if uses.richardson {
            // A superset of an undecidable class is undecidable, so this outranks the rest.
            ZeroTest::Richardson
        } else if uses.unknown_class {
            // Γ, erf, Bessel, floor, inverse trig: no decision procedure is known, and no
            // theorem names it either. "Not built" is the least wrong of the four.
            ZeroTest::NoProcedure
        } else if uses.exp_log || (uses.pi && uses.e) {
            ZeroTest::Schanuel
        } else {
            // Rationals, roots, and π or e alone: a decidable test that isn't built yet.
            ZeroTest::NotBuilt
        };
        Cause::ZeroTest(why).into()
    }
}

/// Which kinds of function a number is built from, for `cannot_decide_zero`.
#[derive(Default)]
struct Uses {
    pi: bool,
    e: bool,
    /// exp, ln, log, and the hyperbolics, which are exp and ln written another way.
    exp_log: bool,
    /// sin, cos, tan (and sec, csc, cot) or |·|: with π, ln 2 and exp, Richardson's class.
    richardson: bool,
    /// Outside every class above and below: Γ, erf, Bessel, floor, inverse trig.
    unknown_class: bool,
}

impl Uses {
    /// What `e` is built from.
    fn of(e: &Expr) -> Uses {
        let mut uses = Uses::default();
        uses.walk(e);
        uses
    }

    /// Whether nothing above the rationals and their roots is used: an algebraic number,
    /// whose sign is decidable (Sturm).
    fn algebraic(&self) -> bool {
        !(self.pi || self.e || self.exp_log || self.richardson || self.unknown_class)
    }

    /// Note everything `e` is built from. One `&Expr` and five flags per level, and every
    /// tree is at most `MAX_DEPTH` deep (`derivatives.md`, "derivative's stack": nothing
    /// heavy goes in a recursive frame).
    fn walk(&mut self, e: &Expr) {
        match e {
            Expr::Const(Constant::Pi) => self.pi = true,
            Expr::Const(Constant::E) => self.e = true,
            // i is no real number: a zero test of it is not this question at all.
            Expr::Const(Constant::I | Constant::Inf) => self.unknown_class = true,
            Expr::Call(f, _) => self.note(*f),
            // min and max are decided by their arguments; the rest are their own class.
            Expr::Call2(f, _, _) => match f {
                Func2::Min | Func2::Max => {}
                Func2::Polygamma | Func2::Beta | Func2::BesselJ => self.unknown_class = true,
            },
            // A number holding one of these is past what any of the three reasons says.
            Expr::Diff(_, _) | Expr::Integrate { .. } | Expr::RootSum { .. } | Expr::Sum { .. } => {
                self.unknown_class = true;
            }
            // aᵇ is e^(b·ln a) unless b is algebraic, where the power stays algebraic over
            // the base (√2, π², 2^√2 by Gelfond and Schneider). A transcendental exponent
            // (e^e, 2^π) is an exp and a ln, and so waits on Schanuel.
            Expr::Bin(BinOp::Pow, base, exponent) => {
                let of_exponent = Uses::of(exponent);
                if !of_exponent.algebraic() {
                    self.exp_log = true;
                }
                self.merge(&of_exponent);
                self.walk(base);
                return;
            }
            Expr::Num(_) | Expr::Var(_) | Expr::Neg(_) | Expr::Bin(_, _, _) => {}
            Expr::Piecewise { .. } | Expr::Guarded(_, _) => {}
        }
        for child in children(e) {
            self.walk(child);
        }
    }

    /// Everything `other` uses, used here too.
    fn merge(&mut self, other: &Uses) {
        self.pi |= other.pi;
        self.e |= other.e;
        self.exp_log |= other.exp_log;
        self.richardson |= other.richardson;
        self.unknown_class |= other.unknown_class;
    }

    /// Note one function's class.
    fn note(&mut self, f: Func) {
        match f {
            // Richardson's class: zero-equivalence with these is undecidable.
            Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot | Func::Abs => {
                self.richardson = true;
            }
            // exp and ln, including the hyperbolics and their inverses, which are both.
            Func::Exp
            | Func::Log
            | Func::Ln
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Sech
            | Func::Csch
            | Func::Coth
            | Func::Asinh
            | Func::Acosh
            | Func::Atanh
            | Func::Asech
            | Func::Acsch
            | Func::Acoth => self.exp_log = true,
            // Roots are algebraic: a real algebraic number's sign is decidable (Sturm).
            Func::Sqrt | Func::Cbrt => {}
            // No class above covers these, and no theorem names them.
            Func::Asin
            | Func::Acos
            | Func::Atan
            | Func::Asec
            | Func::Acsc
            | Func::Acot
            | Func::Floor
            | Func::Ceil
            | Func::Sign
            | Func::Gamma
            | Func::Lgamma
            | Func::Digamma
            | Func::Factorial
            | Func::Erf
            | Func::Erfc => self.unknown_class = true,
        }
    }
}

impl<T> Verdict<T> {
    /// Found, exact, and all of them.
    #[must_use]
    pub fn exact(value: T) -> Verdict<T> {
        Verdict::Found(Found { value, exactness: Exactness::Exact, coverage: Coverage::All })
    }

    /// Found, approximate (in floating point, by sampling or iteration: `Rigour::Estimated`,
    /// never a proven enclosure), and the whole answer: one value, not a list.
    #[must_use]
    pub fn approximate(value: T) -> Verdict<T> {
        Verdict::Found(Found {
            value,
            exactness: Exactness::Approximate(Rigour::Estimated),
            coverage: Coverage::All,
        })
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
    pub fn methods(&self) -> Methods {
        match self {
            Proof::Exhausted(methods) => *methods,
            Proof::Risch
            | Proof::Contradiction
            | Proof::NotReal
            | Proof::NoneInRange(_)
            | Proof::Diverges => Methods::default(),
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
            Proof::Diverges => "the integral diverges",
            Proof::NoneInRange(range) => return write!(f, "no roots in {range}"),
        })
    }
}

/// What an equation's answer says when it has none.
pub const NO_SOLUTIONS: &str = "no solutions";

/// What it says when only non-real ones could exist and they weren't looked for (C4d).
pub const NO_REAL_SOLUTIONS: &str = "no real solutions";

/// The value, the proof's words, or why it can't tell.
impl<T: fmt::Display> fmt::Display for Verdict<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Found(found) => found.value.fmt(f),
            Verdict::None(proof) => proof.fmt(f),
            Verdict::CantTell(why) => why.fmt(f),
        }
    }
}

impl From<Cause> for CantTell {
    fn from(cause: Cause) -> CantTell {
        CantTell { cause }
    }
}

/// The words of its cause.
impl fmt::Display for CantTell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cause.fmt(f)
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

impl From<Cause> for Stop {
    fn from(cause: Cause) -> Stop {
        Stop::CantTell(cause.into())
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
