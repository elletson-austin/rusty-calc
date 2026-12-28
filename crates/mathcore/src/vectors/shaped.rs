//! Points and vectors as values (Step 9c, docs/design/vectors-matrices.md): `P = (2, 1)`,
//! `v = vector(2, 1)`, `ihat`. A shaped value above `Expr` (docs/design/values.md, decisions
//! 3 and 9): its tag, and one scalar `Expr` per coordinate, each simplified by Canon, so the
//! results are exact where the entries are. `Expr` itself doesn't change.
//!
//! ```text
//! (2, 1)               a point            drawn as a dot
//! vector(2, 1)         a vector           drawn as an arrow from the origin
//! 2*ihat + jhat        a vector           (2, 1) again
//! P + v, P - Q, 3*P    a point            the tag is kept, permissively (decision 4)
//! u + v, 2*v           a vector
//! vector(P)            a vector           the same coordinates
//! ```
//! This file is the arithmetic; reading the text is `work_out.rs` (its `value`).

use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Expr};
use crate::lang::tokenizer::UNIT_VECTORS;
use crate::numeric::compile::compile;
use crate::settled::{check_divisor, settled};
use crate::types::value::{Space, Type, set_of};

/// Whether a value is a point or a vector: how it is written says (decision 3), and drawing
/// is the reason it matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tag {
    /// `(2, 1)`: drawn as a dot, and a named one can be dragged.
    Point,
    /// `vector(2, 1)`, `ihat`: drawn as an arrow from the origin.
    Vector,
}

impl Tag {
    /// The word for it in messages.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Tag::Point => "point",
            Tag::Vector => "vector",
        }
    }
}

/// A point or a vector in the plane or in space: 2 or 3 scalar entries and a tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Shaped {
    tag: Tag,
    parts: Vec<Expr>,
}

impl Shaped {
    /// A value of `tag` with these entries (each simplified), if there are 2 or 3.
    pub fn new(tag: Tag, parts: Vec<Expr>) -> Result<Shaped> {
        if !(2..=3).contains(&parts.len()) {
            return Err(MathError::new(format!(
                "a {} has 2 or 3 coordinates, like (2, 1) or (2, 1, 0), not {}",
                tag.word(),
                parts.len()
            )));
        }
        let parts = parts.into_iter().map(settled).collect::<Result<Vec<_>>>()?;
        Ok(Shaped { tag, parts })
    }

    #[must_use]
    pub fn tag(&self) -> Tag {
        self.tag
    }

    /// The entries, in order x, y (z).
    #[must_use]
    pub fn parts(&self) -> &[Expr] {
        &self.parts
    }

    /// 2 or 3.
    #[must_use]
    pub fn dimension(&self) -> usize {
        self.parts.len()
    }

    /// Its type (R3a): ℝ² or ℝ³ (ℂ if `i` is left in it), a value.
    #[must_use]
    pub fn ty(&self) -> Type {
        Type::value(Space::reals(self.dimension()).over(set_of(&self.parts)))
    }

    /// The same tag with `parts` in place of the entries, as they are (as many of them).
    pub(crate) fn with_parts(&self, parts: Vec<Expr>) -> Shaped {
        assert_eq!(parts.len(), self.parts.len(), "a shaped value keeps its size");
        Shaped { tag: self.tag, parts }
    }

    /// The same entries under another tag: `vector(P)`, and a vector drawn as a dot.
    #[must_use]
    pub fn with_tag(&self, tag: Tag) -> Shaped {
        Shaped { tag, parts: self.parts.clone() }
    }

    /// Where it is, as (x, y, z) with 0 for a plane value's z. `None` if an entry isn't a
    /// finite number (it uses a variable, or is undefined).
    #[must_use]
    pub fn position(&self) -> Option<[f64; 3]> {
        let mut at = [0.0; 3];
        for (slot, part) in at.iter_mut().zip(&self.parts) {
            let value = compile(part, &[]).ok()?.eval(&[]);
            if !value.is_finite() {
                return None;
            }
            *slot = value;
        }
        Some(at)
    }

    /// `self` and `other`'s entries, the shorter padded with 0s (a plane value meeting a
    /// space one, decision 6).
    #[must_use]
    pub(crate) fn padded_with(&self, other: &Shaped) -> (Vec<Expr>, Vec<Expr>) {
        let n = self.dimension().max(other.dimension());
        let pad = |s: &Shaped| -> Vec<Expr> {
            s.parts.iter().cloned().chain(std::iter::repeat_n(Expr::int(0), n - s.dimension())).collect()
        };
        (pad(self), pad(other))
    }
}

/// `ihat`, `jhat` (in the plane) and `khat` (in space): the built-in vectors (decision 6).
/// `None` for any other name.
#[must_use]
pub(crate) fn unit_vector(name: &str) -> Option<Shaped> {
    let index = UNIT_VECTORS.iter().position(|unit| *unit == name)?;
    let size = if index == 2 { 3 } else { 2 };
    let parts = (0..size).map(|i| Expr::int(i64::from(i == index))).collect();
    Some(Shaped { tag: Tag::Vector, parts })
}

/// `a + b` or `a - b`: a point if either is one, else a vector (decision 4: point ± vector,
/// vector + point and point ± point are points). Entry by entry.
pub(crate) fn sum(a: &Shaped, b: &Shaped, op: BinOp) -> Result<Shaped> {
    let (p, q) = a.padded_with(b);
    let parts = p.into_iter().zip(q).map(|(x, y)| Expr::bin(op, x, y)).collect();
    let tag = if a.tag == Tag::Point || b.tag == Tag::Point { Tag::Point } else { Tag::Vector };
    Shaped::new(tag, parts)
}

/// `-a`.
pub(crate) fn negated(a: &Shaped) -> Result<Shaped> {
    Shaped::new(a.tag, a.parts.iter().cloned().map(Expr::negate).collect())
}

/// `a * factor` or `a / factor`, the factor a number: the tag stays.
pub(crate) fn scaled(a: &Shaped, factor: &Expr, op: BinOp) -> Result<Shaped> {
    check_divisor(factor, op)?;
    let parts = a.parts.iter().map(|x| Expr::bin(op, x.clone(), factor.clone())).collect();
    Shaped::new(a.tag, parts)
}

/// `factor * a`, written with the factor first.
pub(crate) fn scaled_by(factor: &Expr, a: &Shaped) -> Result<Shaped> {
    let parts = a.parts.iter().map(|x| Expr::bin(BinOp::Mul, factor.clone(), x.clone())).collect();
    Shaped::new(a.tag, parts)
}
