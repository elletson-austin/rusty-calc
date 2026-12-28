//! The words of each refusal: the only place they are written.

use std::fmt;

use super::{Cause, CurveShape, IntegralStop, Part, UNLISTED_NON_REAL, ZeroTest};
use crate::lang::expr::format_number;

/// The words of the refusal, as the user reads them.
impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            Cause::ZeroTest(why) => {
                let why = match why {
                    ZeroTest::Richardson => "no method can decide it",
                    ZeroTest::NoProcedure => "deciding it isn't built here",
                    ZeroTest::Schanuel => "deciding it waits on Schanuel's conjecture",
                    ZeroTest::NotBuilt => "deciding it exactly isn't built here",
                };
                return write!(f, "whether this is zero: {why}");
            }
            Cause::NumericIntegral(stop) => return integral_stop(*stop, f),
            Cause::NumbersNotExact => "solve needs exact numbers (numeric roots are for later)",
            Cause::ErrorHidesRoot(range) => {
                return write!(
                    f,
                    "the search saw a root in {range} that the function's numeric error is too large to show"
                );
            }
            Cause::ErrorHidesPoint => "the numeric error is too large to say where or what value",
            Cause::ErrorHidesKind => "the numeric error could change which kind of point it is",
            Cause::Error(error) => &error.message,
            Cause::NoExactMethod(shown) => return write!(f, "solve can't solve {shown} = 0 exactly yet"),
            Cause::NotSolvedExactly(factors) => {
                f.write_str("not solved exactly: ")?;
                for (i, factor) in factors.iter().enumerate() {
                    let comma = if i > 0 { ", " } else { "" };
                    write!(f, "{comma}{factor} = 0")?;
                }
                return Ok(());
            }
            Cause::UnlistedNonReal => UNLISTED_NON_REAL,
            Cause::TooManySolveCases => "solve: too many cases",
            Cause::CantTellThat(why) => return write!(f, "can't tell: {why}"),
            Cause::SystemNotLinear { equation, unknowns, rationals } => {
                write!(f, "solve can't solve this system exactly yet: {equation} = 0 isn't linear in ")?;
                for (i, unknown) in unknowns.iter().enumerate() {
                    let comma = if i > 0 { ", " } else { "" };
                    write!(f, "{comma}{unknown}")?;
                }
                return f.write_str(if *rationals { " with rational coefficients" } else { "" });
            }
            Cause::SystemNumbersTooBig => "solve: the numbers are too big to solve this system exactly",
            Cause::ParametersWithI => "solve: parameters with i in a system aren't solved yet",
            Cause::SystemOnlyWhere(c) => {
                return write!(
                    f,
                    "solve: this system has solutions only where {c} = 0, an equation in its \
                     parameters that solve can't state yet"
                );
            }
            Cause::NoRootsFound(range) => return write!(f, "no roots found in {range}, approximate"),
            Cause::RootsFormInterval(range) => {
                return write!(f, "can't tell: the roots form an interval in {range}");
            }
            Cause::IntervalNotListed => "some roots form an interval: they aren't listed",
            Cause::MoreRootsThanListed(listed) => {
                return write!(f, "more than {listed} roots: the first ones are listed");
            }
            Cause::SearchCanMiss => {
                "a numeric search finds the roots it sees: one where the sign doesn't change, or between \
                 samples, can be missed"
            }
            Cause::NothingProven { found, why } => return write!(f, "{found}: {why}"),
            Cause::NotAllProven(why) => return write!(f, "not proven to be all the roots: {why}"),
            Cause::RangeEndsNotProvable => "the range's ends aren't numbers that can be proven with",
            Cause::TooManyRootsToProve(most) => return write!(f, "there are more than {most} roots"),
            Cause::UnprovenRootListed => "a root the search lists isn't one that was proven",
            Cause::TooManyBoxes => "too many boxes would be needed to prove it",
            Cause::FunctionTooBigToProve => "the function is too big to prove it with",
            Cause::NoIntervalBounds => "a function or number in the equation has no interval bounds here",
            Cause::ProofNumbersTooBig => "the numbers got too big to prove it",
            Cause::RootNearEnd => "a root is too near an end of the range to prove which side it is on",
            Cause::NotDifferentiable => "the function can't be differentiated",
            Cause::DomainEdge => {
                "the function may have no value, or no bounds, where a root could be (the edge of its \
                 domain, or a pole)"
            }
            Cause::NoDerivativeThere => {
                "the function may have no derivative at a point of the range (a corner, a jump, or a \
                 steep edge)"
            }
            Cause::PoleNearRoot => "a zero of the denominator can't be told apart from a root",
            Cause::FlatRoot => {
                "a root where the function is flat (of even or higher order), or a near miss, can't be \
                 proven single"
            }
            Cause::UnprovenPointListed => "a point the search lists isn't one that was proven",
            Cause::NoAntiderivative { integrand, why } => {
                return write!(
                    f,
                    "no antiderivative found for {integrand} (it may have none in elementary functions; \
                     undecided because {why})"
                );
            }
            Cause::Risch(why) => return why.fmt(f),
            Cause::NotContinuous { part, bounds } => {
                let [lo, hi] = &**bounds;
                let what = match part {
                    Part::Integrand => "the integrand",
                    Part::Antiderivative => "the antiderivative",
                    Part::RootSum => "a root sum in the antiderivative",
                };
                return write!(
                    f,
                    "{what} isn't shown continuous from {lo} to {hi}, so F(b) − F(a) may not be the integral"
                );
            }
            Cause::NoElementaryForm(proof) => {
                return write!(
                    f,
                    "{proof}, so no F(b) − F(a): the value is a number with no elementary form found"
                );
            }
            Cause::UndefinedOnAPart { bounds } => {
                let [lo, hi] = &**bounds;
                return write!(
                    f,
                    "the integrand has no value on a whole part of the range from {lo} to {hi}, so there is \
                     no integral"
                );
            }
            Cause::HoldsOnlyWhereDefined(exact) => {
                return write!(
                    f,
                    "F(b) − F(a) = {exact} holds only where it is defined, and the integral may differ \
                     elsewhere"
                );
            }
            Cause::SumTooLarge { nodes, most } => {
                return write!(
                    f,
                    "a sum of {nodes} nodes is more than the {most} this finds a closed form for"
                );
            }
            Cause::SumTooManyTerms { terms, most } => {
                return write!(
                    f,
                    "a sum of {terms} additive terms is more than the {most} this finds a closed form for"
                );
            }
            Cause::SumNoClosedForm { term, max_power } => {
                return write!(
                    f,
                    "no closed form found for the term {term} of the sum (telescoping, hypergeometric \
                     terms and Gosper's algorithm aren't built; a whole-number power of the index up to \
                     {max_power}, or a base free of it to the power of the index, are)"
                );
            }
            Cause::EigenLettersTooLarge { name, size } => {
                return write!(
                    f,
                    "eigen of a matrix with letters in it is for 2×2 and 3×3; {name} is {size}×{size}"
                );
            }
            Cause::NoEigenvector => {
                "eigen: couldn't find an eigenvector for an eigenvalue (a root that is not exact enough)"
            }
            Cause::EigenvalueFactorUnknown => {
                "eigen: couldn't tell which factor of the characteristic polynomial an eigenvalue is a \
                 root of"
            }
            Cause::RepeatedEigenvalueNotRational => {
                "eigen: couldn't find the eigenvectors of a repeated eigenvalue that isn't a whole number \
                 or a fraction"
            }
            Cause::EigenNumbersTooBig => "the numbers got too big to work out the eigenvectors",
            Cause::StationaryNamesTwo => "stationary points need two different unknowns, neither called n",
            Cause::StationaryNamesThree => "stationary points need three different unknowns, none called n",
            Cause::FactorOfBoth => "the two equations share a factor, so the solutions may form a curve",
            Cause::HoldsEverywhere => "an equation holds everywhere, so the solutions may form a curve",
            Cause::ExactPointsNeedExactNumbers => "exact critical points need exact numbers",
            Cause::TooManyFactors => "too many factors to solve exactly",
            Cause::StationaryNumbersTooBig => "the numbers got too big",
            Cause::TwoPointsMayBeOne => "two points that may be one",
            Cause::EveryValueIsRoot => "every value is a root",
            Cause::FactorWithoutExactRoots => "a factor with no exact roots",
            Cause::RootUnderConditions => "a root that holds under conditions",
            Cause::FamilyUnderConditions => "a family that holds under conditions",
            Cause::RootOfBoth => "the two equations share a root, so the solutions may form a curve",
            Cause::CurveOrUndecided => "a curve of solutions, or undecided",
            Cause::ResultantsNeedPolynomials => "resultants need polynomials in the two unknowns",
            Cause::SharedFactor => "the resultant is 0: the equations have a factor in common",
            Cause::TooManyCandidates => "too many candidate points",
            Cause::TooManyEquations => "too many equations to solve exactly",
            Cause::TooManyCases => "too many cases to solve exactly",
            Cause::FewerEquations => "fewer equations than unknowns, which isn't solved here",
            Cause::NoEquationSolves => "no equation solves for an unknown",
            Cause::NoPairSolved => "no pair could be solved",
            Cause::FamilyInsideEquation => "a family of roots inside another equation",
            Cause::FamilyHoldsSometimes => "a family that holds at some of its whole numbers only",
            Cause::NoPlainRoots => "no plain roots",
            Cause::TooManyPoints => "too many points to list",
            Cause::TooManyCriticalPoints => "too many critical points to list",
            Cause::DefinednessUndecided => "can't tell whether a point is where the function is defined",
            Cause::CurveTestFails => "the second-order test along the curve fails: Q = 0",
            Cause::SecondDerivativeTestFails => "the second derivative test fails: D = 0",
            Cause::CurveOfExtrema { name, values, shape, all } => {
                let which = if *all { "the extrema form" } else { "some extrema form" };
                let shape = match shape {
                    CurveShape::Curve => "a curve",
                    CurveShape::CurveOrSurface => "a curve or a surface",
                };
                // no values: the errors leave no digit of them
                if values.is_empty() {
                    return write!(f, "{which} {shape}");
                }
                return write!(f, "{which} {shape}: {name} ≈ {} all along it", Listed(values));
            }
            Cause::CurveOfCriticalPoints { name, values, region, all } => {
                let some = if *all { "the" } else { "some" };
                let (shape, how) =
                    if *region { ("fill a region", "over it") } else { ("form a curve", "along it") };
                if values.is_empty() {
                    return write!(f, "{some} critical points {shape}");
                }
                let values = Listed(values);
                return write!(f, "{some} critical points {shape}: {name} ≈ {values} all {how}");
            }
        };
        f.write_str(words)
    }
}

/// The values of f along curves, to six digits, with "or" between.
struct Listed<'a>(&'a [f64]);

impl fmt::Display for Listed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, v) in self.0.iter().enumerate() {
            let or = if i > 0 { " or " } else { "" };
            let rounded: f64 = format!("{v:.5e}").parse().unwrap_or(*v);
            // 0 to rounding reads as 0
            let shown = if v.abs() < 1e-12 { 0.0 } else { rounded + 0.0 };
            write!(f, "{or}{shown}")?;
        }
        Ok(())
    }
}

/// Why a numeric integral has no digit to offer.
fn integral_stop(stop: IntegralStop, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let words = match stop {
        IntegralStop::Undefined(at) => {
            return write!(f, "the integrand has no finite value near {}", format_number(rounded(at)));
        }
        IntegralStop::NotSettling(at) => {
            return write!(
                f,
                "the numeric integral doesn't settle: its error stays large near {}",
                format_number(rounded(at))
            );
        }
        IntegralStop::TooCostly => "the numeric integral takes too much work to settle",
        IntegralStop::AllZero => {
            "the integrand is 0 at every point sampled, which doesn't show that it is 0 everywhere"
        }
        IntegralStop::Undecided => {
            "a condition or a bound is nearer its limit than the numeric integral's error"
        }
        IntegralStop::NoDigits => "the numeric error is as large as the value, so no digit of it is known",
    };
    f.write_str(words)
}

/// A place, to three digits: it says where to look, not what the value is.
fn rounded(x: f64) -> f64 {
    if x.abs() < 1e-12 { 0.0 } else { format!("{x:.2e}").parse().unwrap_or(x) }
}
