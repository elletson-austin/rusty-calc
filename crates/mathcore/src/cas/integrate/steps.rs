//! The methods an antiderivative was found by, one `Step` each (decision 4: the `steps`
//! command shows them).

use crate::lang::expr::{Expr, Var};

/// What the integrator did, in order (decision 4: recorded now, shown later).
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// ∫ (f + g) = ∫ f + ∫ g, and constants out: ∫ c·f = c·∫ f.
    Linearity,
    /// A table entry, by the function it integrates (`"power"`, `"sin"`, …), its argument
    /// linear (ax + b).
    Table(&'static str),
    /// ∫ 1/Q or ∫ x/Q for a quadratic Q, by completing the square.
    Quadratic,
    /// A polynomial, term by term.
    Polynomial,
    /// Partial fractions (`apart`), then each fraction.
    PartialFractions,
    /// Multiplied out, then term by term: y·(cos x + 1) = y·cos x + y.
    Expanded,
    /// u-substitution: the integrand is g(u)·u′.
    Substitution { u: Expr },
    /// By parts: ∫ u dv = u·v − ∫ v du.
    Parts { u: Expr, dv: Expr },
    /// Trig powers by the reduction formulas of a family: `"sinᵐcosⁿ"`, `"tanᵐsecⁿ"` or
    /// `"cotᵐcscⁿ"` (I2).
    Reduction(&'static str),
    /// Two angles' product as a sum (sin A cos B = ½[sin(A − B) + sin(A + B)], …), then
    /// each term (I2).
    ProductToSum,
    /// Powers and products of sines and cosines written as a sum of single ones, then each
    /// term, by parts when a polynomial multiplies them.
    TrigSum { by_parts: bool },
    /// P·e^(ax)·sin bx (or cos): the answer is e^(ax)·(Q sin bx + R cos bx), deg Q, R ≤ deg P.
    Undetermined,
    /// A rational function of the sine and cosine of one angle: the substitution t = `t`.
    TrigRational { t: Expr },
    /// A rational function of x and an odd power of a quadratic's root: the substitution
    /// x = `to`, in θ (x = 2·sin θ).
    TrigSubstitution { x: Var, to: Expr },
    /// A rational function by the Risch algorithm's rational case (I3c): Hermite reduction,
    /// then Lazard–Rioboo–Trager, written with real ln and atan.
    Risch,
}

/// One line for the `steps` command (decision 4: shown later).
impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Step::Linearity => f.write_str("split the sum, constants out front (linearity)"),
            Step::Table(name) => write!(f, "table: the integral of {name}"),
            Step::Quadratic => f.write_str("a quadratic denominator: complete the square"),
            Step::Polynomial => f.write_str("a polynomial: term by term"),
            Step::PartialFractions => f.write_str("partial fractions, then each fraction"),
            Step::Expanded => f.write_str("multiply out, then term by term"),
            Step::Substitution { u } => write!(f, "u-substitution with u = {u}"),
            Step::Parts { u, dv } => write!(f, "by parts with u = {u}, dv = {dv} dx"),
            Step::Reduction(family) => write!(f, "reduction formula for {family}"),
            Step::ProductToSum => f.write_str("product of two angles as a sum"),
            Step::TrigSum { by_parts } => {
                f.write_str("powers and products of sines and cosines as a sum, then each term")?;
                f.write_str(if *by_parts { " by parts" } else { "" })
            }
            Step::Undetermined => f.write_str("undetermined coefficients: e^(ax)·(Q sin bx + R cos bx)"),
            Step::TrigRational { t } => write!(f, "a rational function of sin and cos: t = {t}"),
            Step::TrigSubstitution { x, to } => write!(f, "trig substitution {} = {to}", x.as_str()),
            Step::Risch => f.write_str("the Risch algorithm (Hermite reduction, then the log part)"),
        }
    }
}
