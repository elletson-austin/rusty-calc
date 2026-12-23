//! What J's eigenvalues say about an equilibrium: the kinds, their words, and the exact
//! classification by signs.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cas::calculus::substitute_all;
use crate::cas::simplify::simplify;
use crate::exact_points::sign;
use crate::lang::error::Result;
use crate::lang::expr::{BinOp, Expr};

/// Stable (trajectories near it go in) or unstable (they leave).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stability {
    Stable,
    Unstable,
}

/// The dimension of a saddle's unstable manifold in space: how many of J's eigenvalues have
/// a positive real part (the other 3 − that many are stable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnstableDimension {
    One,
    Two,
}

/// What J's eigenvalues say about an equilibrium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquilibriumKind {
    /// In the plane: real eigenvalues of opposite signs.
    Saddle,
    /// Real eigenvalues of one sign (a repeated one too).
    Node(Stability),
    /// In the plane: complex eigenvalues, their real part not 0.
    Spiral(Stability),
    /// In space: a complex pair, and all three real parts of one sign.
    FocusNode(Stability),
    /// In space: real eigenvalues of both signs.
    SpaceSaddle(UnstableDimension),
    /// In space: a complex pair and a real eigenvalue of the other sign than its real part.
    SaddleFocus(UnstableDimension),
    /// In the plane: purely imaginary eigenvalues, a center of the linearization, which
    /// doesn't decide what the system does (decision 4).
    LinearCenter,
    /// In space: two eigenvalues purely imaginary; the linearization doesn't decide either.
    ImaginaryPair,
    /// An eigenvalue 0: the linearization doesn't decide either.
    Degenerate,
}

impl EquilibriumKind {
    /// The label beside its dot and in its list: `saddle`, `stable spiral`, `saddle-focus
    /// (2-D unstable)`, `linear center: can't tell`.
    #[must_use]
    pub fn label(self) -> &'static str {
        use UnstableDimension::{One, Two};
        match self {
            EquilibriumKind::Saddle => "saddle",
            EquilibriumKind::Node(Stability::Stable) => "stable node",
            EquilibriumKind::Node(Stability::Unstable) => "unstable node",
            EquilibriumKind::Spiral(Stability::Stable) => "stable spiral",
            EquilibriumKind::Spiral(Stability::Unstable) => "unstable spiral",
            EquilibriumKind::FocusNode(Stability::Stable) => "stable focus-node",
            EquilibriumKind::FocusNode(Stability::Unstable) => "unstable focus-node",
            EquilibriumKind::SpaceSaddle(One) => "saddle (1-D unstable)",
            EquilibriumKind::SpaceSaddle(Two) => "saddle (2-D unstable)",
            EquilibriumKind::SaddleFocus(One) => "saddle-focus (1-D unstable)",
            EquilibriumKind::SaddleFocus(Two) => "saddle-focus (2-D unstable)",
            EquilibriumKind::LinearCenter => "linear center: can't tell",
            EquilibriumKind::ImaginaryPair => "imaginary pair: can't tell",
            EquilibriumKind::Degenerate => "degenerate: can't tell",
        }
    }

    /// Why it can't be told, for those that can't (said with the label in a list).
    #[must_use]
    pub fn reason(self) -> Option<&'static str> {
        match self {
            EquilibriumKind::LinearCenter => Some(
                "the eigenvalues are purely imaginary, so the linearization doesn't decide: the nonlinear terms make it a center or a spiral",
            ),
            EquilibriumKind::ImaginaryPair => Some(
                "two eigenvalues are purely imaginary, so the linearization doesn't decide what the system does",
            ),
            EquilibriumKind::Degenerate => Some("an eigenvalue is 0, so the linearization doesn't decide"),
            EquilibriumKind::Saddle
            | EquilibriumKind::Node(_)
            | EquilibriumKind::Spiral(_)
            | EquilibriumKind::FocusNode(_)
            | EquilibriumKind::SpaceSaddle(_)
            | EquilibriumKind::SaddleFocus(_) => None,
        }
    }

    /// Whether it has a one-dimensional manifold apart from the rest, which
    /// `separatrices` traces.
    #[must_use]
    pub fn has_separatrices(self) -> bool {
        match self {
            EquilibriumKind::Saddle | EquilibriumKind::SpaceSaddle(_) | EquilibriumKind::SaddleFocus(_) => {
                true
            }
            EquilibriumKind::Node(_)
            | EquilibriumKind::Spiral(_)
            | EquilibriumKind::FocusNode(_)
            | EquilibriumKind::LinearCenter
            | EquilibriumKind::ImaginaryPair
            | EquilibriumKind::Degenerate => false,
        }
    }

    /// In the plane, from the signs of det J, tr J and tr² − 4 det.
    #[must_use]
    pub(super) fn of(det: Ordering, trace: Ordering, discriminant: Ordering) -> EquilibriumKind {
        let stability = if trace == Ordering::Less { Stability::Stable } else { Stability::Unstable };
        match (det, trace, discriminant) {
            (Ordering::Less, _, _) => EquilibriumKind::Saddle,
            (Ordering::Equal, _, _) => EquilibriumKind::Degenerate,
            (Ordering::Greater, Ordering::Equal, _) => EquilibriumKind::LinearCenter,
            (Ordering::Greater, _, Ordering::Less) => EquilibriumKind::Spiral(stability),
            (Ordering::Greater, _, Ordering::Equal | Ordering::Greater) => EquilibriumKind::Node(stability),
        }
    }

    /// In space, for a hyperbolic point: from how many real parts are positive (more than
    /// three is three) and whether there is a complex pair.
    #[must_use]
    pub(super) fn in_space(positive: usize, pair: bool) -> EquilibriumKind {
        use UnstableDimension::{One, Two};
        let node = |s| if pair { EquilibriumKind::FocusNode(s) } else { EquilibriumKind::Node(s) };
        let saddle = |d| if pair { EquilibriumKind::SaddleFocus(d) } else { EquilibriumKind::SpaceSaddle(d) };
        match positive {
            0 => node(Stability::Stable),
            1 => saddle(One),
            2 => saddle(Two),
            3.. => node(Stability::Unstable),
        }
    }
}

/// J with a point put in, each entry simplified.
pub(super) fn jacobian_there(jacobian: &[Vec<Expr>], at: &BTreeMap<String, Expr>) -> Result<Vec<Vec<Expr>>> {
    let there = |e: &Expr| -> Result<Expr> { Ok(simplify(&substitute_all(e, at)?).expr) };
    jacobian.iter().map(|row| row.iter().map(there).collect()).collect()
}

/// The kind an exact 2×2 or 3×3 J says, by signs alone.
///
/// In space, for λ³ − T λ² + M λ − D (T the trace, M the principal minors' sum, D the
/// determinant), with D ≠ 0: a pair is on the imaginary axis exactly when M > 0 and
/// T M = D; otherwise Routh–Hurwitz counts the positive real parts (none exactly when
/// T < 0, D < 0 and T M < D; all three the mirror of it; else two for D < 0, one for D > 0,
/// the sign of the product); a complex pair where the cubic's discriminant is negative.
pub(super) fn kind_exact(rows: &[Vec<Expr>]) -> Result<EquilibriumKind> {
    let add = |a: Expr, b: Expr| Expr::bin(BinOp::Add, a, b);
    let sub = |a: Expr, b: Expr| Expr::bin(BinOp::Sub, a, b);
    let mul = |a: Expr, b: Expr| Expr::bin(BinOp::Mul, a, b);
    let tidy = |e: Expr| simplify(&e).expr;
    let entry = |i: usize, j: usize| rows[i][j].clone();
    let minor = |i: usize, j: usize| sub(mul(entry(i, i), entry(j, j)), mul(entry(i, j), entry(j, i)));
    if rows.len() == 2 {
        let trace = tidy(add(entry(0, 0), entry(1, 1)));
        let det = tidy(minor(0, 1));
        let discriminant = tidy(sub(mul(trace.clone(), trace.clone()), mul(Expr::int(4), det.clone())));
        return Ok(EquilibriumKind::of(sign(&det)?, sign(&trace)?, sign(&discriminant)?));
    }
    let trace = tidy(add(add(entry(0, 0), entry(1, 1)), entry(2, 2)));
    let principal = tidy(add(add(minor(0, 1), minor(0, 2)), minor(1, 2)));
    let cofactor = |j: usize, k: usize| sub(mul(entry(1, j), entry(2, k)), mul(entry(1, k), entry(2, j)));
    let det = tidy(add(
        sub(mul(entry(0, 0), cofactor(1, 2)), mul(entry(0, 1), cofactor(0, 2))),
        mul(entry(0, 2), cofactor(0, 1)),
    ));
    let det_sign = sign(&det)?;
    if det_sign == Ordering::Equal {
        return Ok(EquilibriumKind::Degenerate);
    }
    let hurwitz = sign(&tidy(sub(mul(trace.clone(), principal.clone()), det.clone())))?;
    if hurwitz == Ordering::Equal && sign(&principal)? == Ordering::Greater {
        return Ok(EquilibriumKind::ImaginaryPair);
    }
    let trace_sign = sign(&trace)?;
    let positive = if det_sign == Ordering::Less {
        if trace_sign == Ordering::Less && hurwitz == Ordering::Less { 0 } else { 2 }
    } else if trace_sign == Ordering::Greater && hurwitz == Ordering::Greater {
        3
    } else {
        1
    };
    // λ³ + a λ² + b λ + c
    let (a, b, c) = (Expr::negate(trace), principal, Expr::negate(det));
    let square = |e: &Expr| mul(e.clone(), e.clone());
    let cube = |e: &Expr| mul(square(e), e.clone());
    let terms = [
        mul(square(&a), square(&b)),
        mul(Expr::int(-4), cube(&b)),
        mul(Expr::int(-4), mul(cube(&a), c.clone())),
        mul(Expr::int(-27), square(&c)),
        mul(Expr::int(18), mul(a.clone(), mul(b.clone(), c.clone()))),
    ];
    let discriminant = tidy(terms.into_iter().fold(Expr::int(0), add));
    Ok(EquilibriumKind::in_space(positive, sign(&discriminant)? == Ordering::Less))
}
