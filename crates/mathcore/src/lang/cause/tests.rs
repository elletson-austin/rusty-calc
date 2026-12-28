//! Every variant's words, listed so that none is forgotten.

use super::*;
use crate::lang::expr::Func;

/// How many variants `Cause` has: `number`'s arms.
const VARIANTS: usize = 83;

/// Each variant's own number. A new one doesn't compile until it has an arm here.
fn number(cause: &Cause) -> usize {
    macro_rules! numbered {
        ($($variant:ident)*) => {{
            #[derive(Clone, Copy)]
            enum Number { $($variant),* }
            match cause {
                $(Cause::$variant { .. } => Number::$variant as usize),*
            }
        }};
    }
    numbered!(
        ZeroTest NumbersNotExact Error NoExactMethod NotSolvedExactly UnlistedNonReal
        TooManySolveCases CantTellThat SystemNotLinear SystemNumbersTooBig ParametersWithI
        SystemOnlyWhere NoRootsFound RootsFormInterval IntervalNotListed MoreRootsThanListed
        SearchCanMiss NothingProven NotAllProven RangeEndsNotProvable TooManyRootsToProve
        UnprovenRootListed TooManyBoxes FunctionTooBigToProve NoIntervalBounds ProofNumbersTooBig
        RootNearEnd NotDifferentiable DomainEdge NoDerivativeThere PoleNearRoot FlatRoot UnprovenPointListed
        NoAntiderivative Risch NotContinuous UndefinedOnAPart NoElementaryForm HoldsOnlyWhereDefined SumTooLarge
        SumTooManyTerms SumNoClosedForm EigenLettersTooLarge NoEigenvector EigenvalueFactorUnknown
        RepeatedEigenvalueNotRational EigenNumbersTooBig StationaryNamesTwo StationaryNamesThree
        FactorOfBoth HoldsEverywhere ExactPointsNeedExactNumbers TooManyFactors
        StationaryNumbersTooBig TwoPointsMayBeOne EveryValueIsRoot FactorWithoutExactRoots
        RootUnderConditions FamilyUnderConditions RootOfBoth CurveOrUndecided
        ResultantsNeedPolynomials SharedFactor TooManyCandidates TooManyEquations TooManyCases
        FewerEquations NoEquationSolves NoPairSolved FamilyInsideEquation FamilyHoldsSometimes
        NoPlainRoots TooManyPoints TooManyCriticalPoints DefinednessUndecided CurveTestFails
        SecondDerivativeTestFails CurveOfExtrema CurveOfCriticalPoints NumericIntegral ErrorHidesRoot ErrorHidesPoint ErrorHidesKind
    )
}

fn examples() -> Vec<Cause> {
    let x = || Box::new(Expr::var("x"));
    let range = || Box::new(SearchedRange { unknown: Var::literal("x"), lo: -5.0, hi: 5.0 });
    let inner = || Box::new(Cause::TooManyBoxes);
    let values = || vec![1.0].into_boxed_slice();
    vec![
        Cause::ZeroTest(ZeroTest::Richardson),
        Cause::ZeroTest(ZeroTest::NoProcedure),
        Cause::ZeroTest(ZeroTest::Schanuel),
        Cause::ZeroTest(ZeroTest::NotBuilt),
        Cause::NumbersNotExact,
        Cause::ErrorHidesRoot(range()),
        Cause::ErrorHidesPoint,
        Cause::ErrorHidesKind,
        Cause::NumericIntegral(IntegralStop::Undefined(0.5)),
        Cause::NumericIntegral(IntegralStop::NotSettling(0.0)),
        Cause::NumericIntegral(IntegralStop::TooCostly),
        Cause::NumericIntegral(IntegralStop::AllZero),
        Cause::NumericIntegral(IntegralStop::Undecided),
        Cause::NumericIntegral(IntegralStop::NoDigits),
        Cause::Error(Box::new(MathError::new("too deep"))),
        Cause::NoExactMethod(x()),
        Cause::NotSolvedExactly(vec![*x(), *x()].into()),
        Cause::UnlistedNonReal,
        Cause::TooManySolveCases,
        Cause::CantTellThat(inner()),
        Cause::SystemNotLinear { equation: x(), unknowns: vec![Var::literal("x")].into(), rationals: true },
        Cause::SystemNumbersTooBig,
        Cause::ParametersWithI,
        Cause::SystemOnlyWhere(x()),
        Cause::NoRootsFound(range()),
        Cause::RootsFormInterval(range()),
        Cause::IntervalNotListed,
        Cause::MoreRootsThanListed(50),
        Cause::SearchCanMiss,
        Cause::NothingProven { found: Box::new(Cause::NoRootsFound(range())), why: inner() },
        Cause::NotAllProven(inner()),
        Cause::RangeEndsNotProvable,
        Cause::TooManyRootsToProve(50),
        Cause::UnprovenRootListed,
        Cause::TooManyBoxes,
        Cause::FunctionTooBigToProve,
        Cause::NoIntervalBounds,
        Cause::ProofNumbersTooBig,
        Cause::RootNearEnd,
        Cause::NotDifferentiable,
        Cause::DomainEdge,
        Cause::NoDerivativeThere,
        Cause::PoleNearRoot,
        Cause::FlatRoot,
        Cause::UnprovenPointListed,
        Cause::NoAntiderivative { integrand: x(), why: inner() },
        Cause::Risch(Undecided::Trig(Func::Sin)),
        Cause::Risch(Undecided::Root),
        Cause::Risch(Undecided::InverseWithRoot(Func::Asin)),
        Cause::Risch(Undecided::Constant(x())),
        Cause::Risch(Undecided::LnOf(x())),
        Cause::Risch(Undecided::AtanOf(x())),
        Cause::Risch(Undecided::Letter(Var::literal("a"))),
        Cause::Risch(Undecided::Approximate),
        Cause::Risch(Undecided::DivisionByZero),
        Cause::Risch(Undecided::Function(Unread::Piecewise)),
        Cause::Risch(Undecided::Relation),
        Cause::Risch(Undecided::Cancellation),
        Cause::Risch(Undecided::TooBig),
        Cause::NotContinuous { part: Part::Integrand, bounds: Box::new([*x(), *x()]) },
        Cause::UndefinedOnAPart { bounds: Box::new([*x(), *x()]) },
        Cause::NoElementaryForm(Box::new(Proof::Risch)),
        Cause::HoldsOnlyWhereDefined(x()),
        Cause::SumTooLarge { nodes: 300, most: 200 },
        Cause::SumTooManyTerms { terms: 40, most: 32 },
        Cause::SumNoClosedForm { term: x(), max_power: 10 },
        Cause::EigenLettersTooLarge { name: "A".into(), size: 4 },
        Cause::NoEigenvector,
        Cause::EigenvalueFactorUnknown,
        Cause::RepeatedEigenvalueNotRational,
        Cause::EigenNumbersTooBig,
        Cause::StationaryNamesTwo,
        Cause::StationaryNamesThree,
        Cause::FactorOfBoth,
        Cause::HoldsEverywhere,
        Cause::ExactPointsNeedExactNumbers,
        Cause::TooManyFactors,
        Cause::StationaryNumbersTooBig,
        Cause::TwoPointsMayBeOne,
        Cause::EveryValueIsRoot,
        Cause::FactorWithoutExactRoots,
        Cause::RootUnderConditions,
        Cause::FamilyUnderConditions,
        Cause::RootOfBoth,
        Cause::CurveOrUndecided,
        Cause::ResultantsNeedPolynomials,
        Cause::SharedFactor,
        Cause::TooManyCandidates,
        Cause::TooManyEquations,
        Cause::TooManyCases,
        Cause::FewerEquations,
        Cause::NoEquationSolves,
        Cause::NoPairSolved,
        Cause::FamilyInsideEquation,
        Cause::FamilyHoldsSometimes,
        Cause::NoPlainRoots,
        Cause::TooManyPoints,
        Cause::TooManyCriticalPoints,
        Cause::DefinednessUndecided,
        Cause::CurveTestFails,
        Cause::SecondDerivativeTestFails,
        Cause::CurveOfExtrema {
            name: Box::new(Var::literal("z")),
            values: values(),
            shape: CurveShape::Curve,
            all: true,
        },
        Cause::CurveOfCriticalPoints {
            name: Box::new(Var::literal("f")),
            values: values(),
            region: false,
            all: true,
        },
    ]
}

#[test]
fn every_variant_has_words() {
    let mut seen = [false; VARIANTS];
    for cause in examples() {
        seen[number(&cause)] = true;
        let words = cause.to_string();
        assert!(!words.is_empty(), "{cause:?}");
        // `Q`, `D`, `F(b)` and ℂ are names; a sentence doesn't start with a capital
        assert!(!words.starts_with(char::is_uppercase) || words.starts_with("F("), "{words}");
        assert!(!words.ends_with('.'), "{words}");
        assert_eq!(cause.says_cant(), words.contains("can't"), "{words}");
    }
    let missing: Vec<usize> = (0..VARIANTS).filter(|&i| !seen[i]).collect();
    assert!(missing.is_empty(), "no example of variants {missing:?}");
}

#[test]
fn a_cause_is_small_enough_to_pass_up_a_deep_tree() {
    assert!(size_of::<Cause>() <= 32, "{}", size_of::<Cause>());
}
