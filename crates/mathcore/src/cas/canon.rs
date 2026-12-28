//! The canonical form (docs/design/cas/c1-canon.md, C1c): one way of writing each expression, so that
//! simplifying mostly happens just by building it.
//!
//! A `Canon` is a **sum**: a number plus terms, each a coefficient times a **product**; a
//! product is atoms raised to whole-number powers. Both are maps, so like terms meet as
//! equal keys:
//!
//! ```text
//! 3x + 2y − x + 5     →  5 + {x ↦ 2, y ↦ 2}
//! x·y·x⁻¹             →  {y ↦ 1}            (inside a term with coefficient 1)
//! x − x               →  0                  (the coefficients add to exactly 0)
//! ```
//!
//! There is no subtraction or division inside: a − b is a + (−1)·b, and a/b is a·b⁻¹.
//! An **atom** is anything that isn't a sum or product: a variable, `pi`, a function call
//! (its argument canonical too, so `sin(x + x)` is `sin(2x)`), `diff` and `integrate`, a
//! power whose exponent isn't an exact whole number (`x^(1/3)`, `x^y`: combining those
//! changes where things are defined), and a sum used as a factor (`x(x + 1)`).
//!
//! Nothing is multiplied out (that's `expand`, C2a, at the end of this file): `x(x + 1)`
//! stays a product, and `(x + 1)²` a power. A number times a sum is distributed inside a
//! bigger sum, so that `x + 1 − (x + 1)` cancels; as the whole expression it stays a
//! product (`2(x + 1)`, C2 decision 5; see `stays_a_product`). A sum used as a factor has
//! a leading coefficient of 1 (`2y(x + 1)`, never `y(2x + 2)`), so `(1 − x)²` and
//! `(x − 1)²` meet; it prints with whole coefficients, the number shared out
//! (6·(x − 1/2)·(x + 1/3) prints as `(2*x - 1)*(3*x + 1)`: see `sharing`).
//!
//! The constant i is an atom with i² = −1 (C4b): its powers reduce to ±1 or ±i in every
//! product, and a group that is an exact complex number a + b·i is worked out with the
//! rest of its term's numbers (`gaussian_term`), so (1 + i)² is 2i and 1/(1 + i) is
//! 1/2 − i/2. Such a number prints as it's written, `0.5 - i/2`, the real part first.
//!
//! Building it never grows the expression, and never removes a hole by itself deciding: it
//! does what algebra says, so `x/x` is 1. Recording that x ≠ 0 there is `simplify`'s job
//! (simplify.rs): `of_noting` lists the pieces that must be defined (`Piece`), and the
//! ones the result lost become its guards.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::exact::{Integer, Rational};
use crate::lang::analysis::{Shape, holds_a_guard};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Func2, MAX_DEPTH, Rel, Var, children};
use crate::lang::number::Number;

/// An expression in canonical form: a number plus terms (product ↦ coefficient). An exact 0
/// coefficient never appears (an approximate one can: only an exact 0 vanishes).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Canon {
    terms: SortedMap<Product, Number>,
    constant: Number,
}

/// Atoms with their whole-number powers, never 0. Ordered the way terms print, in textbook
/// order (C2e, the user's choice): terms with no denominator first, by their atoms (the
/// first atom where two differ decides, the higher power first: x² before x before 1; x
/// before y); then terms with one, by the denominator's atoms in order, a lower power of
/// the same one first (1/x before 1/x² before 1/(x + 1)); a shared denominator by the
/// numerator, as before.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Product(SortedMap<Atom, i64>);

/// The pieces products are made of. Their order is the order factors print in: numbers,
/// constants, variables alphabetically, then the rest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Atom {
    /// A number whose power doesn't work out: 2^1000 (too big), 0⁻¹ (undefined).
    Num(Number),
    Const(Constant),
    /// (−1)ⁿ for a variable n known to be a whole number (`{n in Z}`, C4c): ±1, so its
    /// powers reduce like i's, ((−1)ⁿ)² = 1. Made only where n ∈ ℤ is known (`parity`).
    Parity(Var),
    Var(Var),
    Call(Func, Box<Canon>),
    Call2(Func2, Box<Canon>, Box<Canon>),
    /// A power that isn't a whole number: base and exponent.
    Pow(Box<Canon>, Box<Canon>),
    /// A sum of two or more parts used as a factor, leading coefficient 1 when exact.
    Group(Box<Canon>),
    Diff(Box<Canon>, Option<Var>),
    Integrate {
        f: Box<Canon>,
        var: Var,
        lo: Box<Canon>,
        hi: Box<Canon>,
    },
    /// `rootsum(p, z, f)` (I3c2): an atom, its parts each in canonical form.
    RootSum {
        poly: Box<Canon>,
        var: Var,
        body: Box<Canon>,
    },
    /// A sum, product or piecewise function (7a, 7d): an atom, its children in canonical
    /// form, in `children`'s order, and what else it is.
    Analysis(Shape, Vec<Canon>),
}

mod arith;
mod expansion;
mod guards;
mod order;
mod print;
mod roots;
mod rules;
mod sorted;

pub use self::expansion::expand;
pub(crate) use self::guards::add_implied;
use self::{arith::*, expansion::*, guards::*, print::*, roots::*, rules::*, sorted::SortedMap};

/// A part of an expression that must be defined for the whole to be (C1d's guards): a
/// denominator, which must not be 0 (one per factor: x·y ≠ 0 is x ≠ 0 and y ≠ 0), or a
/// call or power that's only defined for some arguments (ln, sqrt, tan, x^(1/3)). Each is
/// in canonical form, so the same piece written two ways is one piece.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Piece {
    NonZero(Canon),
    Defined(Canon),
    /// A chain of comparisons that must hold: a guard's `{0 < x ≤ 1}` (C2c′).
    Holds(Vec<Canon>, Vec<Rel>),
    /// A whole number: a guard's `{n in Z}` (C4c).
    Integer(Canon),
    /// *Not* a whole number: a guard's `{x not in Z}`, where floor and ceil are flat (D3).
    NotInteger(Canon),
}

/// The variables known to be whole numbers: those the `{n in Z}` guards at the top of the
/// tree name (C4c; `integers_named`).
type Integers = BTreeSet<Var>;

impl Canon {
    /// The canonical form of `expr`. `None` when a number in it can't be worked out: an
    /// approximate coefficient past f64's range, or a power past i64's.
    pub fn of(expr: &Expr) -> Option<Canon> {
        Canon::walk(expr, &mut None, &integers_named(expr))
    }

    /// The canonical form of `expr`, adding to `pieces` every piece of it that must be
    /// defined (see `Piece`).
    pub(crate) fn of_noting(expr: &Expr, pieces: &mut BTreeSet<Piece>) -> Option<Canon> {
        Canon::walk(expr, &mut Some(pieces), &integers_named(expr))
    }

    fn walk(expr: &Expr, pieces: &mut Option<&mut BTreeSet<Piece>>, integers: &Integers) -> Option<Canon> {
        // Only the recursion happens in this frame, which stays small; the work is in
        // `note` and `combine`. (Written in one match, the frame was 7 KB in a debug build:
        // a tree MAX_DEPTH deep overflowed the 1 MB stack tests/stress.rs runs on.)
        let mut parts = Vec::new();
        // inside a root sum nothing is noted: its pieces are about a complex root (ln(x − z)
        // > 0), and it's noted whole (I3c2). The same in a sum or piecewise function: what
        // a term or a piece needs is needed only where it's used. A condition written
        // inside would be lost, so those keep their form.
        let mut nothing = None;
        let opaque = matches!(expr, Expr::RootSum { .. } | Expr::Sum { .. } | Expr::Piecewise { .. });
        if opaque && holds_a_guard(expr) {
            return None;
        }
        let inner = if opaque { &mut nothing } else { &mut *pieces };
        for child in children(expr) {
            parts.push(Canon::walk(child, inner, integers)?);
        }
        if let Some(pieces) = pieces {
            note(expr, &parts, pieces, integers);
        }
        combine(expr, parts, integers)
    }

    /// The number this is, exactly, when it's an exact number (C4c: whether `{q in Z}`
    /// holds).
    pub(crate) fn exact_number(&self) -> Option<Rational> {
        match self.as_number()? {
            Number::Exact(q) => Some(q),
            Number::Approx(_) => None,
        }
    }

    /// u, when this is √u alone.
    pub(crate) fn sqrt_argument(&self) -> Option<&Canon> {
        let Atom::Call(Func::Sqrt, u) = lone_atom(self)? else { return None };
        Some(u)
    }

    /// r, when this is ln(r) alone for an exact r > 0 (`log` is the natural log too).
    pub(crate) fn log_argument(&self) -> Option<Rational> {
        let Atom::Call(Func::Ln | Func::Log, r) = lone_atom(self)? else { return None };
        r.exact_number().filter(|r| r.signum() > 0)
    }

    /// Back to an expression, printed in order: terms by the variables alphabetically and
    /// higher powers first, the number last (`x^2 + 2*x + 1`); a negative coefficient as
    /// subtraction; negative powers under one division (`-x/(2*y)`). `None` when that
    /// would be deeper than `MAX_DEPTH` (a sum of more terms than a chain can hold).
    #[must_use]
    pub fn to_expr(&self) -> Option<Expr> {
        self.build().map(|built| built.expr)
    }

    /// The number this is, when it has no terms.
    fn as_number(&self) -> Option<Number> {
        self.terms.is_empty().then(|| self.constant.clone())
    }

    /// Whether this is below, at or above 0, when that's known exactly (O2): an exact
    /// number, or one term that is an exact number times powers of π and e, which are
    /// positive (`2π`, `-1/e²`). `None` for anything else, even when it has a sign
    /// (π − 3, sin(1)): deciding those needs bounds, a later step.
    pub(crate) fn exact_sign(&self) -> Option<Ordering> {
        let sign = |n: &Number| match n {
            Number::Exact(r) => Some(r.signum().cmp(&0)),
            Number::Approx(_) => None,
        };
        if self.terms.is_empty() {
            return sign(&self.constant);
        }
        let [(product, coefficient)] = self.terms.iter().collect::<Vec<_>>()[..] else {
            return None;
        };
        if let Some(sign) = quadratic_irrational_sign(&self.constant, product, coefficient) {
            return Some(sign);
        }
        // √u > 0 and b^u > 0 for u, b > 0 known; e^u > 0 for any number u: so √3 ≠ 0 (what
        // partial fractions over x² − x + 1 leave as a guard). `atom_is_positive` (arith.rs):
        // one home, shared with `merge_positive_power_bases`'s own use of the same fact.
        (is_zero(&self.constant) && product.0.keys().all(atom_is_positive)).then(|| sign(coefficient))?
    }

    /// Whether this is a power that is 0 nowhere it's defined, real or not: bᵘ for a known
    /// positive b, eᵘ. An equation can lose such a factor (`x*e^(-x) = 0` is x = 0).
    pub(crate) fn is_never_zero(&self) -> bool {
        lone_atom(self).is_some_and(|a| match a {
            Atom::Pow(base, _) => known_positive(base),
            Atom::Call(Func::Exp, _) => true,
            Atom::Num(_)
            | Atom::Parity(_)
            | Atom::Const(_)
            | Atom::Var(_)
            | Atom::Call(..)
            | Atom::Call2(..)
            | Atom::Group(_)
            | Atom::Diff(..)
            | Atom::Integrate { .. }
            | Atom::RootSum { .. }
            | Atom::Analysis(..) => false,
        })
    }

    /// Whether this is known not to be a real number (C4b): a + b·i with a and b real, a's
    /// sign known exactly and b known not to be 0 (`(1 - sqrt(3)*i)/2`, `i - 2`). So it
    /// isn't 0, and no comparison holds of it. False when that isn't known. Read off the
    /// terms as they are, then multiplied out: (−1 + √3·i)/4 is kept as ¼ of one sum.
    pub(crate) fn is_non_real(&self) -> bool {
        self.has_imaginary_part() || self.expanded().is_ok_and(|e| e.has_imaginary_part())
    }

    /// `is_non_real`, by the terms as they are.
    fn has_imaginary_part(&self) -> bool {
        let i = Atom::Const(Constant::I);
        let (mut real, mut imaginary) = (number(self.constant.clone()), number(Number::int(0)));
        for (product, c) in &self.terms {
            let mut rest = product.clone();
            // i's power is 1 in a built product (`from_term`): the rest of the term is b's
            let part = match rest.0.remove(&i) {
                None => &mut real,
                Some(1) => &mut imaginary,
                Some(_) => return false,
            };
            if add_term(part, rest, c.clone()).is_none() {
                return false;
            }
        }
        real.exact_sign().is_some() && imaginary.exact_sign().is_some_and(Ordering::is_ne)
    }

    /// Prints every atom first (the recursion, in a small frame, as in `of`), then puts
    /// the sum together.
    fn build(&self) -> Option<Built> {
        let mut terms = Vec::new();
        for (product, c) in &self.terms {
            let (left, shared) = sharing(c, product);
            let mut printed = Vec::new();
            for (atom, group) in product.0.keys().zip(&shared) {
                printed.push(match group {
                    Some(group) => group.build()?,
                    None => atom.build()?,
                });
            }
            terms.push((left, printed));
        }
        if let (Some((product, _)), [(c, _)]) = (self.imaginary_part(), &terms[..]) {
            // a complex number as it's written, a + b·i: the real part first (C4b)
            let op = sign_op(c);
            let (c, printed) = terms.pop().expect("one term");
            let imaginary = term(c, product, printed, false)?;
            return join(op, leaf(Expr::Num(self.constant.clone())), imaginary);
        }
        self.sum_of(terms)
    }

    /// The sum, from each term's coefficient as printed and its atoms printed.
    #[inline(never)]
    fn sum_of(&self, terms: Vec<(Number, Vec<Built>)>) -> Option<Built> {
        if is_surd_pair(self) && terms[0].0.is_negative() {
            return self.positive_first(terms);
        }
        let mut sum: Option<Built> = None;
        for (product, (c, printed)) in self.terms.keys().zip(terms) {
            sum = Some(match sum {
                None => term(c, product, printed, true)?,
                Some(acc) => join(sign_op(&c), acc, term(c, product, printed, false)?)?,
            });
        }
        let c = &self.constant;
        match sum {
            None => Some(leaf(Expr::Num(c.clone()))),
            Some(acc) if is_zero(c) => Some(acc),
            Some(acc) => {
                join(sign_op(c), acc, leaf(Expr::Num(if c.is_negative() { -c.clone() } else { c.clone() })))
            }
        }
    }

    /// A pair of surds whose first term is negative: the positive one, then it taken away
    /// (√6 − √2, 2 − √3).
    fn positive_first(&self, mut terms: Vec<(Number, Vec<Built>)>) -> Option<Built> {
        let mut products = self.terms.keys();
        let (first, second) = (products.next()?, products.next());
        let (c, printed) = terms.remove(0);
        let (op, size) = (sign_op(&c), if c.is_negative() { -c } else { c });
        let positive = match second {
            Some(product) => {
                let (c, printed) = terms.pop()?;
                term(c, product, printed, true)?
            }
            None => leaf(Expr::Num(self.constant.clone())),
        };
        join(op, positive, term(size, first, printed, false)?)
    }

    /// The term b·i of a complex number a + b·i (a ≠ 0), when this is one: one term, i
    /// times numbers and constants (`2*i`, `sqrt(3)*i/2`). It prints the real part first.
    fn imaginary_part(&self) -> Option<(&Product, &Number)> {
        let [(product, c)] = self.terms.iter().collect::<Vec<_>>()[..] else { return None };
        let number_like = |a: &Atom| match a {
            Atom::Const(_) => true,
            Atom::Call(Func::Sqrt, u) => u.as_number().is_some(),
            Atom::Num(_)
            | Atom::Parity(_)
            | Atom::Var(_)
            | Atom::Call(..)
            | Atom::Call2(..)
            | Atom::Pow(..)
            | Atom::Group(_)
            | Atom::Diff(..)
            | Atom::Integrate { .. }
            | Atom::RootSum { .. }
            | Atom::Analysis(..) => false,
        };
        let imaginary =
            product.0.get(&Atom::Const(Constant::I)) == Some(&1) && product.0.keys().all(number_like);
        (imaginary && !is_zero(&self.constant)).then_some((product, c))
    }
}

// ---- polynomials in one atom (C2b) ------------------------------------------

impl Canon {
    /// This as a polynomial in `x`, as (power, coefficient) pairs, each power once: when `x`
    /// is one atom alone (a variable, `pi`, `sin(x)`: C2 decision 8) and every term is an
    /// exact number times a whole, non-negative power of it. `None` otherwise (another
    /// atom, x⁻¹, an approximate coefficient). `Poly::of` is the public face of this.
    pub(crate) fn coefficients_in(&self, x: &Canon) -> Option<Vec<(u64, Rational)>> {
        let x = polynomial_atom(x)?;
        let Number::Exact(c0) = &self.constant else { return None };
        let mut coefficients = vec![(0, c0.clone())];
        for (product, c) in &self.terms {
            let Number::Exact(c) = c else { return None };
            let mut atoms = product.0.iter();
            match (atoms.next(), atoms.next()) {
                (Some((a, &k)), None) if a == x && k > 0 => coefficients.push((k.unsigned_abs(), c.clone())),
                _ => return None,
            }
        }
        Some(coefficients)
    }

    /// The sum of cₖ·xᵏ, `coefficients` lowest power first (the way back from
    /// `coefficients_in`). `None` when `x` isn't one atom alone.
    pub(crate) fn from_coefficients(x: &Canon, coefficients: &[Rational]) -> Option<Canon> {
        let x = polynomial_atom(x)?;
        let mut terms = SortedMap::new();
        for (k, c) in coefficients.iter().enumerate().skip(1) {
            if !c.is_zero() {
                let product = Product(SortedMap::one(x.clone(), i64::try_from(k).ok()?));
                terms.insert(product, Number::Exact(c.clone()));
            }
        }
        let constant = Number::Exact(coefficients.first().cloned().unwrap_or(Rational::ZERO));
        Some(Canon { terms, constant })
    }
}

/// The atom `x` is, when a polynomial can be read in it: one atom alone, and not a number
/// (a polynomial in 2^1000 means nothing; a lone group never stays one, see `settle`).
fn polynomial_atom(x: &Canon) -> Option<&Atom> {
    lone_atom(x).filter(|a| !matches!(a, Atom::Num(_) | Atom::Group(_)))
}

// ---- factoring's view of a canonical form (C2c) -----------------------------

/// One term as `factor` sees it: its coefficient, and its factors with their powers. Each
/// factor is a canonical form: an atom alone (`x`, `sin(x)`), or for a group the sum inside
/// it (lead 1), which `Canon::product` turns back into the group.
pub(crate) type TermView = (Number, Vec<(Canon, i64)>);

impl Canon {
    /// The terms in print order, the number last as a term with no factors (left out when it
    /// is 0). A number alone is one term with no factors, 0 included.
    pub(crate) fn term_views(&self) -> Vec<TermView> {
        let mut views: Vec<TermView> = self
            .terms
            .iter()
            .map(|(product, c)| {
                let factors = product
                    .0
                    .iter()
                    .map(|(a, &k)| match a {
                        Atom::Group(sum) => ((**sum).clone(), k),
                        a => (atom(a.clone()), k),
                    })
                    .collect();
                (c.clone(), factors)
            })
            .collect();
        if views.is_empty() || !is_zero(&self.constant) {
            views.push((self.constant.clone(), Vec::new()));
        }
        views
    }

    /// c times each factor to its power, as a canonical form (`None` if a number
    /// overflows). Equal factors meet, and opposite powers cancel, as in any product.
    pub(crate) fn product(c: Number, factors: &[(Canon, i64)]) -> Option<Canon> {
        let mut product = number(c);
        for (f, k) in factors {
            product = multiply(product, power(f.clone(), number(Number::int(*k)))?)?;
        }
        settle(product)
    }

    /// Whether a polynomial can be read in this: one atom alone, not a number kept as written
    /// (2^1000, an approximate number past f64).
    pub(crate) fn is_polynomial_atom(&self) -> bool {
        polynomial_atom(self).is_some()
    }

    /// The sum of `parts`, as a canonical form (`None` if a number overflows).
    pub(crate) fn sum(parts: &[Canon]) -> Option<Canon> {
        let mut sum = number(Number::int(0));
        for part in parts {
            sum = add(sum, part.clone())?;
        }
        settle(sum)
    }
}
