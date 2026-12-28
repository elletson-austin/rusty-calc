//! What stopped a method that can't tell (docs/design/verdict-structure.md, §4.2): one
//! `Cause` per refusal, holding its specifics. This file is the only place a refusal's words
//! are written (`words.rs`) and its reason is chosen (`Cause::reason`), so the two can't be
//! paired wrongly, and a refusal can be matched by what it is, not by its words.
//!
//! A new refusal is a variant here, its arm in each exhaustive `match` below, and an example
//! in the test at the end.

mod undecided;
mod words;

#[cfg(test)]
mod tests;

use std::fmt;

use crate::lang::error::MathError;
use crate::lang::expr::{Expr, Var, format_number};
use crate::lang::verdict::{OpenProblem, Proof, Reason, Theorem};
pub use undecided::{Undecided, Unread};

/// What an answer says when it has found roots and knows there are others it doesn't list.
pub const UNLISTED_NON_REAL: &str = "more roots in ℂ, not listed";

/// Why a method can't tell, grouped by the area that says it. What is large is boxed: a
/// `Cause` travels up recursive calls, and a tree may use only 1 MB of stack.
#[derive(Debug, Clone, PartialEq)]
pub enum Cause {
    // --- Any method ---
    /// A zero test of a number that nothing here settles (§4.4).
    ZeroTest(ZeroTest),
    /// An exact method was given an approximate number.
    NumbersNotExact,
    /// An error on the way, where the method's caller has its own answer without it.
    Error(Box<MathError>),

    // --- A numeric integral's error (`numeric/bounded.rs`) ---
    NumericIntegral(IntegralStop),

    // --- A search's answer on values with errors (`numeric/measured.rs`) ---
    /// The search saw a root in the range, and the function's error there hides it.
    ErrorHidesRoot(Box<SearchedRange>),
    /// The same for a point of a system, or a value or number at one.
    ErrorHidesPoint,
    /// The error could change what kind of point it is.
    ErrorHidesKind,

    // --- One equation (`cas/solve.rs`) ---
    /// No method takes this equation (`… = 0`).
    NoExactMethod(Box<Expr>),
    /// The factors left unsolved: the roots listed aren't all.
    NotSolvedExactly(Box<[Expr]>),
    /// A power's non-real roots weren't listed.
    UnlistedNonReal,
    TooManySolveCases,
    /// An exact method's refusal as `solve`'s whole answer: it says it can't tell.
    CantTellThat(Box<Cause>),

    // --- Systems (`cas/system.rs`) ---
    /// An equation isn't linear in the unknowns. `rationals`: the system has no
    /// parameters, so its coefficients had to be rationals.
    SystemNotLinear {
        equation: Box<Expr>,
        unknowns: Box<[Var]>,
        rationals: bool,
    },
    SystemNumbersTooBig,
    ParametersWithI,
    /// Solutions only where this is 0, an equation in the parameters.
    SystemOnlyWhere(Box<Expr>),

    // --- A numeric search's roots (`solve_call.rs`) ---
    NoRootsFound(Box<SearchedRange>),
    RootsFormInterval(Box<SearchedRange>),
    IntervalNotListed,
    MoreRootsThanListed(usize),
    SearchCanMiss,
    /// The search found nothing, and why it isn't proven that there is nothing.
    NothingProven {
        found: Box<Cause>,
        why: Box<Cause>,
    },
    /// The search found roots, and why they aren't proven to be all.
    NotAllProven(Box<Cause>),

    // --- Proving the roots of a range (`cas/certify.rs`, V1) ---
    RangeEndsNotProvable,
    TooManyRootsToProve(usize),
    UnprovenRootListed,
    TooManyBoxes,
    FunctionTooBigToProve,
    NoIntervalBounds,
    ProofNumbersTooBig,
    RootNearEnd,
    NotDifferentiable,
    /// A root may be where the function has no value or no bounds.
    DomainEdge,
    NoDerivativeThere,
    PoleNearRoot,
    FlatRoot,
    /// A search in the plane lists a point that the proof of its zeros doesn't have.
    UnprovenPointListed,

    // --- Integrals (`cas/integrate.rs`, `cas/risch/`) ---
    /// No method found an antiderivative, and why the Risch algorithm doesn't decide it.
    NoAntiderivative {
        integrand: Box<Expr>,
        why: Box<Cause>,
    },
    /// What the Risch algorithm doesn't decide.
    Risch(Undecided),
    /// F(b) − F(a) needs `part` continuous over `[lo, hi]`, and it isn't shown to be.
    NotContinuous {
        part: Part,
        bounds: Box<[Expr; 2]>,
    },
    /// The integrand is proven to have no value on a whole part of `[lo, hi]`.
    UndefinedOnAPart {
        bounds: Box<[Expr; 2]>,
    },
    /// A definite integral whose integrand has no elementary antiderivative.
    NoElementaryForm(Box<Proof>),
    /// F(b) − F(a) is this, but only where it is defined.
    HoldsOnlyWhereDefined(Box<Expr>),

    // --- Sums (`cas/sums.rs`) ---
    SumTooLarge {
        nodes: usize,
        most: usize,
    },
    SumTooManyTerms {
        terms: usize,
        most: usize,
    },
    SumNoClosedForm {
        term: Box<Expr>,
        max_power: u32,
    },

    // --- Eigenvalues (`matrix/eigen.rs`) ---
    /// `name` is the matrix as typed; `size` its rows (and columns).
    EigenLettersTooLarge {
        name: Box<str>,
        size: usize,
    },
    NoEigenvector,
    EigenvalueFactorUnknown,
    RepeatedEigenvalueNotRational,
    EigenNumbersTooBig,

    // --- Equations in two or three unknowns (`cas/stationary.rs`) ---
    StationaryNamesTwo,
    StationaryNamesThree,
    FactorOfBoth,
    HoldsEverywhere,
    ExactPointsNeedExactNumbers,
    TooManyFactors,
    StationaryNumbersTooBig,
    TwoPointsMayBeOne,
    EveryValueIsRoot,
    FactorWithoutExactRoots,
    RootUnderConditions,
    FamilyUnderConditions,
    RootOfBoth,
    CurveOrUndecided,
    ResultantsNeedPolynomials,
    /// The resultant is 0: the two equations have a factor in common.
    SharedFactor,
    TooManyCandidates,
    TooManyEquations,
    TooManyCases,
    FewerEquations,
    NoEquationSolves,
    NoPairSolved,
    FamilyInsideEquation,
    FamilyHoldsSometimes,
    NoPlainRoots,

    // --- Lists of points (critical points, extrema, equilibria) ---
    TooManyPoints,
    TooManyCriticalPoints,
    DefinednessUndecided,
    /// The second-order test along a constraint: Q = 0.
    CurveTestFails,
    /// The second derivative test: D = 0.
    SecondDerivativeTestFails,

    // --- Points that aren't apart (`constrained/curves.rs`) ---
    /// Extrema all along a curve, f's value on each. `all`: no point is left to list.
    CurveOfExtrema {
        name: Box<Var>,
        values: Box<[f64]>,
        shape: CurveShape,
        all: bool,
    },
    /// The same for critical points, which may also fill a `region`.
    CurveOfCriticalPoints {
        name: Box<Var>,
        values: Box<[f64]>,
        region: bool,
        all: bool,
    },
}

/// Why a zero test of a number can't be decided (`CantTell::cannot_decide_zero`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroTest {
    /// Richardson's class: no method can.
    Richardson,
    /// No procedure is known, and no theorem says there is none.
    NoProcedure,
    /// Decidable if Schanuel's conjecture holds.
    Schanuel,
    /// Decidable, by a test that isn't built.
    NotBuilt,
}

/// Why a numeric integral has no digit to offer. A point is one of the variable of
/// integration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IntegralStop {
    /// The integrand has no finite value there.
    Undefined(f64),
    /// The error estimate stays large there however finely the range is cut.
    NotSettling(f64),
    /// The limit on pieces or on evaluations was reached.
    TooCostly,
    /// The integrand was 0 at every point sampled.
    AllZero,
    /// A condition or a bound reads a value nearer its limit than its error.
    Undecided,
    /// The error is as large as the value.
    NoDigits,
}

/// The range a numeric search searched, as it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchedRange {
    pub unknown: Var,
    /// The ends, already rounded as they are printed.
    pub lo: f64,
    pub hi: f64,
}

/// The range: `-5 ≤ x ≤ 5`.
impl fmt::Display for SearchedRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ≤ {} ≤ {}", format_number(self.lo), self.unknown, format_number(self.hi))
    }
}

/// What of F(b) − F(a) has to be continuous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Integrand,
    Antiderivative,
    RootSum,
}

/// Where points that aren't apart lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveShape {
    Curve,
    /// In space, where a surface can't be told from a curve.
    CurveOrSurface,
}

impl Cause {
    /// Which of decision 4's four reasons this is. A limit reached is too costly; a thing
    /// not built is outside the scope; a composed cause has the reason of what stopped it.
    #[must_use]
    pub fn reason(&self) -> Reason {
        match self {
            Cause::ZeroTest(ZeroTest::Richardson) => Reason::Undecidable(Theorem::Richardson),
            Cause::ZeroTest(ZeroTest::Schanuel) => Reason::Unknown(OpenProblem::Schanuel),
            Cause::ZeroTest(ZeroTest::NoProcedure | ZeroTest::NotBuilt) => Reason::OutsideScope,
            Cause::NumericIntegral(stop) => match stop {
                IntegralStop::TooCostly => Reason::TooCostly,
                IntegralStop::Undefined(_)
                | IntegralStop::NotSettling(_)
                | IntegralStop::AllZero
                | IntegralStop::Undecided
                | IntegralStop::NoDigits => Reason::OutsideScope,
            },
            Cause::Risch(why) => why.reason(),
            Cause::CantTellThat(why)
            | Cause::NothingProven { why, .. }
            | Cause::NotAllProven(why)
            | Cause::NoAntiderivative { why, .. } => why.reason(),

            Cause::TooManySolveCases
            | Cause::SystemNumbersTooBig
            | Cause::MoreRootsThanListed(_)
            | Cause::TooManyRootsToProve(_)
            | Cause::TooManyBoxes
            | Cause::FunctionTooBigToProve
            | Cause::ProofNumbersTooBig
            | Cause::SumTooLarge { .. }
            | Cause::SumTooManyTerms { .. }
            | Cause::EigenNumbersTooBig
            | Cause::TooManyFactors
            | Cause::StationaryNumbersTooBig
            | Cause::TooManyCandidates
            | Cause::TooManyEquations
            | Cause::TooManyCases
            | Cause::TooManyPoints
            | Cause::TooManyCriticalPoints => Reason::TooCostly,

            Cause::NumbersNotExact
            | Cause::Error(_)
            | Cause::NoExactMethod(_)
            | Cause::NotSolvedExactly(_)
            | Cause::UnlistedNonReal
            | Cause::ErrorHidesRoot(_)
            | Cause::ErrorHidesPoint
            | Cause::ErrorHidesKind
            | Cause::SystemNotLinear { .. }
            | Cause::ParametersWithI
            | Cause::SystemOnlyWhere(_)
            | Cause::NoRootsFound(_)
            | Cause::RootsFormInterval(_)
            | Cause::IntervalNotListed
            | Cause::SearchCanMiss
            | Cause::RangeEndsNotProvable
            | Cause::UnprovenRootListed
            | Cause::NoIntervalBounds
            | Cause::RootNearEnd
            | Cause::NotDifferentiable
            | Cause::DomainEdge
            | Cause::NoDerivativeThere
            | Cause::PoleNearRoot
            | Cause::FlatRoot
            | Cause::UnprovenPointListed
            | Cause::NotContinuous { .. }
            | Cause::UndefinedOnAPart { .. }
            | Cause::NoElementaryForm(_)
            | Cause::HoldsOnlyWhereDefined(_)
            | Cause::SumNoClosedForm { .. }
            | Cause::EigenLettersTooLarge { .. }
            | Cause::NoEigenvector
            | Cause::EigenvalueFactorUnknown
            | Cause::RepeatedEigenvalueNotRational
            | Cause::StationaryNamesTwo
            | Cause::StationaryNamesThree
            | Cause::FactorOfBoth
            | Cause::HoldsEverywhere
            | Cause::ExactPointsNeedExactNumbers
            | Cause::TwoPointsMayBeOne
            | Cause::EveryValueIsRoot
            | Cause::FactorWithoutExactRoots
            | Cause::RootUnderConditions
            | Cause::FamilyUnderConditions
            | Cause::RootOfBoth
            | Cause::CurveOrUndecided
            | Cause::ResultantsNeedPolynomials
            | Cause::SharedFactor
            | Cause::FewerEquations
            | Cause::NoEquationSolves
            | Cause::NoPairSolved
            | Cause::FamilyInsideEquation
            | Cause::FamilyHoldsSometimes
            | Cause::NoPlainRoots
            | Cause::DefinednessUndecided
            | Cause::CurveTestFails
            | Cause::SecondDerivativeTestFails
            | Cause::CurveOfExtrema { .. }
            | Cause::CurveOfCriticalPoints { .. } => Reason::OutsideScope,
        }
    }

    /// Whether its words already say "can't", so that `solve` needn't put "can't tell:"
    /// before them.
    #[must_use]
    pub fn says_cant(&self) -> bool {
        match self {
            Cause::NoExactMethod(_)
            | Cause::CantTellThat(_)
            | Cause::SystemNotLinear { .. }
            | Cause::SystemOnlyWhere(_)
            | Cause::RootsFormInterval(_)
            | Cause::NotDifferentiable
            | Cause::PoleNearRoot
            | Cause::FlatRoot
            | Cause::DefinednessUndecided => true,
            Cause::NothingProven { found, why } => found.says_cant() || why.says_cant(),
            Cause::NotAllProven(why) | Cause::NoAntiderivative { why, .. } => why.says_cant(),
            // an error's words are its own: no error is `solve`'s whole refusal
            Cause::NumericIntegral(_)
            | Cause::Error(_)
            | Cause::ZeroTest(_)
            | Cause::Risch(_)
            | Cause::NumbersNotExact
            | Cause::NotSolvedExactly(_)
            | Cause::UnlistedNonReal
            | Cause::ErrorHidesRoot(_)
            | Cause::ErrorHidesPoint
            | Cause::ErrorHidesKind
            | Cause::TooManySolveCases
            | Cause::SystemNumbersTooBig
            | Cause::ParametersWithI
            | Cause::NoRootsFound(_)
            | Cause::IntervalNotListed
            | Cause::MoreRootsThanListed(_)
            | Cause::SearchCanMiss
            | Cause::RangeEndsNotProvable
            | Cause::TooManyRootsToProve(_)
            | Cause::UnprovenRootListed
            | Cause::TooManyBoxes
            | Cause::FunctionTooBigToProve
            | Cause::NoIntervalBounds
            | Cause::ProofNumbersTooBig
            | Cause::RootNearEnd
            | Cause::DomainEdge
            | Cause::NoDerivativeThere
            | Cause::UnprovenPointListed
            | Cause::NotContinuous { .. }
            | Cause::UndefinedOnAPart { .. }
            | Cause::NoElementaryForm(_)
            | Cause::HoldsOnlyWhereDefined(_)
            | Cause::SumTooLarge { .. }
            | Cause::SumTooManyTerms { .. }
            | Cause::SumNoClosedForm { .. }
            | Cause::EigenLettersTooLarge { .. }
            | Cause::NoEigenvector
            | Cause::EigenvalueFactorUnknown
            | Cause::RepeatedEigenvalueNotRational
            | Cause::EigenNumbersTooBig
            | Cause::StationaryNamesTwo
            | Cause::StationaryNamesThree
            | Cause::FactorOfBoth
            | Cause::HoldsEverywhere
            | Cause::ExactPointsNeedExactNumbers
            | Cause::TooManyFactors
            | Cause::StationaryNumbersTooBig
            | Cause::TwoPointsMayBeOne
            | Cause::EveryValueIsRoot
            | Cause::FactorWithoutExactRoots
            | Cause::RootUnderConditions
            | Cause::FamilyUnderConditions
            | Cause::RootOfBoth
            | Cause::CurveOrUndecided
            | Cause::ResultantsNeedPolynomials
            | Cause::SharedFactor
            | Cause::TooManyCandidates
            | Cause::TooManyEquations
            | Cause::TooManyCases
            | Cause::FewerEquations
            | Cause::NoEquationSolves
            | Cause::NoPairSolved
            | Cause::FamilyInsideEquation
            | Cause::FamilyHoldsSometimes
            | Cause::NoPlainRoots
            | Cause::TooManyPoints
            | Cause::TooManyCriticalPoints
            | Cause::CurveTestFails
            | Cause::SecondDerivativeTestFails
            | Cause::CurveOfExtrema { .. }
            | Cause::CurveOfCriticalPoints { .. } => false,
        }
    }
}
