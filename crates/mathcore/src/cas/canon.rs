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
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use crate::exact::{Integer, Rational};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, Func2, MAX_DEPTH, Rel, children};
use crate::lang::number::Number;

/// An expression in canonical form: a number plus terms (product ↦ coefficient). An exact 0
/// coefficient never appears (an approximate one can: only an exact 0 vanishes).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Canon {
    terms: BTreeMap<Product, Number>,
    constant: Number,
}

/// Atoms with their whole-number powers, never 0. Ordered the way terms print, in textbook
/// order (C2e, the user's choice): terms with no denominator first, by their atoms (the
/// first atom where two differ decides, the higher power first: x² before x before 1; x
/// before y); then terms with one, by the denominator's atoms in order, a lower power of
/// the same one first (1/x before 1/x² before 1/(x + 1)); a shared denominator by the
/// numerator, as before.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Product(BTreeMap<Atom, i64>);

/// The pieces products are made of. Their order is the order factors print in: numbers,
/// constants, variables alphabetically, then the rest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Atom {
    /// A number whose power doesn't work out: 2^1000 (too big), 0⁻¹ (undefined).
    Num(Number),
    Const(Constant),
    /// (−1)ⁿ for a variable n known to be a whole number (`{n in Z}`, C4c): ±1, so its
    /// powers reduce like i's, ((−1)ⁿ)² = 1. Made only where n ∈ ℤ is known (`parity`).
    Parity(String),
    Var(String),
    Call(Func, Box<Canon>),
    Call2(Func2, Box<Canon>, Box<Canon>),
    /// A power that isn't a whole number: base and exponent.
    Pow(Box<Canon>, Box<Canon>),
    /// A sum of two or more parts used as a factor, leading coefficient 1 when exact.
    Group(Box<Canon>),
    Diff(Box<Canon>, Option<String>),
    Integrate {
        f: Box<Canon>,
        var: String,
        lo: Box<Canon>,
        hi: Box<Canon>,
    },
    /// `rootsum(p, z, f)` (I3c2): an atom, its parts each in canonical form.
    RootSum {
        poly: Box<Canon>,
        var: String,
        body: Box<Canon>,
    },
}

impl Ord for Product {
    fn cmp(&self, other: &Product) -> Ordering {
        // a term with no denominator before one with
        let below = |p: &Product| p.0.values().any(|&k| k < 0);
        match (below(self), below(other)) {
            (false, true) => return Ordering::Less,
            (true, false) => return Ordering::Greater,
            (false, false) => return walk(self, other, false),
            (true, true) => {}
        }
        walk(self, other, true)
    }
}

/// `a` against `b`, walking both in atom order once (a missing atom has power 0; atoms
/// hold whole canonical forms, so comparing them twice would double the work at every
/// level of nesting). Without `denominators`: the first atom where the powers differ
/// decides, the higher power first. With: the first atom where the denominators differ
/// decides, the one where it's present first, else the lower power first; if none does,
/// the numerators decide as without.
fn walk(a: &Product, b: &Product, denominators: bool) -> Ordering {
    let below = |k: i64| if k < 0 { -k } else { 0 };
    let mut numerators = Ordering::Equal;
    let (mut xs, mut ys) = (a.0.iter().peekable(), b.0.iter().peekable());
    loop {
        // walk both in atom order, the atom each is at, or past its end
        let (i, j) = match (xs.peek(), ys.peek()) {
            (None, None) => return numerators,
            (Some(&(_, &i)), None) => {
                xs.next();
                (i, 0)
            }
            (None, Some(&(_, &j))) => {
                ys.next();
                (0, j)
            }
            (Some(&(x, &i)), Some(&(y, &j))) => match x.cmp(y) {
                Ordering::Equal => {
                    xs.next();
                    ys.next();
                    (i, j)
                }
                Ordering::Less => {
                    xs.next();
                    (i, 0)
                }
                Ordering::Greater => {
                    ys.next();
                    (0, j)
                }
            },
        };
        if !denominators {
            if i != j {
                return j.cmp(&i); // the higher power first
            }
            continue;
        }
        let (bi, bj) = (below(i), below(j));
        if bi != bj {
            return match (bi, bj) {
                (0, _) => Ordering::Greater,
                (_, 0) => Ordering::Less,
                _ => bi.cmp(&bj),
            };
        }
        let (ai, aj) = (i.max(0), j.max(0));
        if numerators == Ordering::Equal && ai != aj {
            numerators = aj.cmp(&ai);
        }
    }
}

impl PartialOrd for Product {
    fn partial_cmp(&self, other: &Product) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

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
}

/// The variables known to be whole numbers: those the `{n in Z}` guards at the top of the
/// tree name (C4c; `integers_named`).
type Integers = BTreeSet<String>;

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
        // > 0), and it's noted whole (I3c2)
        let mut nothing = None;
        let inner = if matches!(expr, Expr::RootSum { .. }) { &mut nothing } else { &mut *pieces };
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
        let known_positive = |c: &Canon| c.exact_sign() == Some(Ordering::Greater);
        let positive = |a: &Atom| match a {
            Atom::Const(Constant::Pi | Constant::E) => true,
            Atom::Const(Constant::I) => false, // no sign: not a real number
            // √u > 0 and b^u > 0 for u, b > 0 known; e^u > 0 for any number u: so √3 ≠ 0
            // (what partial fractions over x² − x + 1 leave as a guard)
            Atom::Call(Func::Sqrt, u) => known_positive(u),
            Atom::Call(Func::Exp, u) => u.exact_sign().is_some(),
            Atom::Pow(base, exponent) => known_positive(base) && exponent.exact_sign().is_some(),
            Atom::Num(_)
            | Atom::Parity(_)
            | Atom::Var(_)
            | Atom::Call(..)
            | Atom::Call2(..)
            | Atom::Group(_)
            | Atom::Diff(..)
            | Atom::Integrate { .. }
            | Atom::RootSum { .. } => false,
        };
        (is_zero(&self.constant) && product.0.keys().all(positive)).then(|| sign(coefficient))?
    }

    /// Whether this is known not to be a real number (C4b): a + b·i with a and b real, a's
    /// sign known exactly and b known not to be 0 (`(1 - sqrt(3)*i)/2`, `i - 2`). So it
    /// isn't 0, and no comparison holds of it. False when that isn't known.
    pub(crate) fn is_non_real(&self) -> bool {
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
            | Atom::RootSum { .. } => false,
        };
        let imaginary =
            product.0.get(&Atom::Const(Constant::I)) == Some(&1) && product.0.keys().all(number_like);
        (imaginary && !is_zero(&self.constant)).then_some((product, c))
    }
}

// ---- building ---------------------------------------------------------------

/// f(arg) as an exact number, where it's one by an identity: f(0) for the functions that
/// are 0 or 1 there (what F(b) − F(a) leaves when a bound is 0: sin(0), cos(0), e⁰), and
/// ln(1) = 0, ln(e) = 1 (log is the natural log here too: d/dx eˣ once printed ln(e)·eˣ),
/// and the six trig functions at multiples of π/2 (`trig_at_quarter_turn`: sin(π) = 0,
/// what F(π) − F(0) leaves). Every one is defined there, so no condition is lost
/// (tan(π/2) stays as it is). `None` for everything else.
fn exact_value(f: Func, arg: &Canon) -> Option<Number> {
    let is = |n: i64| arg.as_number().is_some_and(|value| value.is_exact() && value.is_int(n));
    let zero = Number::int(0);
    let one = Number::int(1);
    match f {
        Func::Ln | Func::Log if is(1) => Some(zero),
        Func::Ln | Func::Log => (*arg == atom(Atom::Const(Constant::E))).then_some(one),
        Func::Sin | Func::Cos | Func::Tan | Func::Sec | Func::Csc | Func::Cot => trig_at_quarter_turn(f, arg),
        Func::Asin
        | Func::Atan
        | Func::Sinh
        | Func::Tanh
        | Func::Asinh
        | Func::Atanh
        | Func::Sqrt
        | Func::Cbrt
        | Func::Abs
        | Func::Sign
        | Func::Floor
        | Func::Ceil
        | Func::Erf => is(0).then_some(zero),
        Func::Cosh | Func::Exp | Func::Sech | Func::Erfc | Func::Factorial => is(0).then_some(one),
        // no identity used here (some have values elsewhere: acos(1) = 0, Γ(1) = 1)
        Func::Acos
        | Func::Acosh
        | Func::Asec
        | Func::Acsc
        | Func::Acot
        | Func::Csch
        | Func::Coth
        | Func::Asech
        | Func::Acsch
        | Func::Acoth
        | Func::Gamma
        | Func::Lgamma
        | Func::Digamma => None,
    }
}

/// A trig function of an exact multiple of π/2 (0 included), as an exact number: from
/// (sin, cos) at the quarter turn, (0, 1), (1, 0), (0, −1) or (−1, 0), the others as their
/// ratios. `None` where it's undefined (tan(π/2), csc(π), cot(0)), or for any other
/// argument.
fn trig_at_quarter_turn(f: Func, arg: &Canon) -> Option<Number> {
    let multiple_of_pi = match arg.as_number() {
        Some(Number::Exact(r)) if r.is_zero() => Rational::ZERO,
        Some(_) => return None,
        None => {
            let [(product, Number::Exact(r))] = arg.terms.iter().collect::<Vec<_>>()[..] else { return None };
            let pi = Product(BTreeMap::from([(Atom::Const(Constant::Pi), 1)]));
            if !is_zero(&arg.constant) || *product != pi {
                return None;
            }
            r.clone()
        }
    };
    // which quarter turn, 0 to 3: 2·(the multiple), a whole number, modulo 4
    let quarters = multiple_of_pi.checked_mul(&Rational::integer(2))?.to_integer()?;
    let turn = quarters.magnitude_rem(4);
    let turn = if quarters.signum() < 0 { (4 - turn) % 4 } else { turn };
    let (sin, cos): (i64, i64) = [(0, 1), (1, 0), (0, -1), (-1, 0)][usize::try_from(turn).ok()?];
    // n/d for d ∈ {−1, 0, 1}: n·d, or undefined
    let ratio = |n: i64, d: i64| (d != 0).then_some(n * d);
    let value = match f {
        Func::Sin => Some(sin),
        Func::Cos => Some(cos),
        Func::Tan => ratio(sin, cos),
        Func::Sec => ratio(1, cos),
        Func::Csc => ratio(1, sin),
        Func::Cot => ratio(cos, sin),
        _ => None,
    }?;
    Some(Number::int(value))
}

/// f(arg) as one node: its exact value where it has one (`exact_value`, `radical`), or an
/// atom.
fn call(f: Func, arg: Box<Canon>) -> Canon {
    match exact_value(f, &arg) {
        Some(value) => number(value),
        None if f == Func::Sqrt => match radical(&arg) {
            Some(root) => root,
            None => atom(Atom::Call(f, arg)),
        },
        None => atom(Atom::Call(f, arg)),
    }
}

// ---- whole numbers (C4c) ----------------------------------------------------
//
// A `{n in Z}` guard says n is a whole number; below it Canon uses that for the sign
// (−1)ⁿ (`parity`) and the trig functions at r + π·m (`shifted`). Nothing else changes: a
// tree with no such guard builds exactly as before.

/// The variables the `{n in Z}` guards at the top of `expr` name: known all the way down,
/// since guards are lifted to the top when parsed. (One set for the whole walk: a set per
/// level, for guards deeper down, put the deepest `hessdet` in tests/stress.rs past half
/// the stack.)
fn integers_named(expr: &Expr) -> Integers {
    let Expr::Guarded(_, conditions) = expr else { return Integers::new() };
    conditions
        .iter()
        .filter_map(|c| if let Condition::Integer(Expr::Var(name)) = c { Some(name.clone()) } else { None })
        .collect()
}

/// A whole number written with whole variables: c + Σ kᵥ·v, every k and c whole and some
/// k ≠ 0. Only its parity matters here: whether c is odd, and the variables whose k is.
struct Whole {
    odd: bool,
    odd_vars: Vec<String>,
}

/// `m` as a `Whole`, when it is one: an exact whole number plus exact whole multiples of
/// variables in `integers` (each to the power 1), at least one of them.
fn whole(m: &Canon, integers: &Integers) -> Option<Whole> {
    let odd = |n: &Number| n.exact_integer().map(|k| !k.is_even());
    let mut whole = Whole { odd: odd(&m.constant)?, odd_vars: Vec::new() };
    for (product, k) in &m.terms {
        let [(Atom::Var(v), 1)] = product.0.iter().map(|(a, &p)| (a, p)).collect::<Vec<_>>()[..] else {
            return None;
        };
        if !integers.contains(v) {
            return None;
        }
        if odd(k)? {
            whole.odd_vars.push(v.clone());
        }
    }
    (!m.terms.is_empty()).then_some(whole)
}

impl Whole {
    /// (−1) to this: ±1 times (−1)ᵛ for each odd variable, (−1)^(2n + 1) = −1.
    fn sign(&self) -> Option<Canon> {
        let factors = self.odd_vars.iter().map(|v| (Atom::Parity(v.clone()), 1)).collect();
        from_term(Number::int(if self.odd { -1 } else { 1 }), factors)
    }
}

/// base^exponent when base is −1 and the exponent a whole number in whole variables
/// (`Whole`): (−1)^(2n) is 1, (−1)^(n + 1) is −(−1)ⁿ. `None` for anything else.
#[inline(never)]
fn parity(base: &Canon, exponent: &Canon, integers: &Integers) -> Option<Canon> {
    if integers.is_empty() || !base.as_number().is_some_and(|b| b.is_exact() && b.is_int(-1)) {
        return None;
    }
    whole(exponent, integers)?.sign()
}

/// f(r + π·m) as a sign times f(r) (see `shifted`).
struct Shift {
    sign: Canon,
    value: Canon,
}

/// A trig function at r + π·m, m a `Whole` (the terms of the argument that are a whole
/// multiple of π times a whole variable, and π's own whole multiple): sin, cos, sec and
/// csc are (−1)ᵐ times their value at r, tan and cot their value at r. So sin(π·n) is 0,
/// cos(π·n) is (−1)ⁿ, sin(x + 2π·n) is sin(x). csc and cot at π·m alone aren't changed:
/// they're undefined there, as written. `None` for anything else.
#[inline(never)]
fn shifted(f: Func, arg: &Canon, integers: &Integers) -> Option<Shift> {
    use Func::{Cos, Cot, Csc, Sec, Sin, Tan};
    if integers.is_empty() || !matches!(f, Sin | Cos | Tan | Sec | Csc | Cot) {
        return None;
    }
    // π·(n + 1) is a product: its sums multiplied out, it's π·n + π
    shifted_as_written(f, arg, integers)
        .or_else(|| shifted_as_written(f, &arg.expanded_on_top().ok().filter(|e| e != arg)?, integers))
}

/// `shifted`, reading the argument's terms as they are.
fn shifted_as_written(f: Func, arg: &Canon, integers: &Integers) -> Option<Shift> {
    use Func::{Cot, Csc, Tan};
    let pi = Atom::Const(Constant::Pi);
    let (mut m, mut r) = (number(Number::int(0)), number(arg.constant.clone()));
    for (product, k) in &arg.terms {
        let whole_multiple = k.exact_integer().is_some() && product.0.get(&pi) == Some(&1);
        let mut rest = product.0.clone();
        rest.remove(&pi);
        let in_m = whole_multiple
            && match rest.iter().collect::<Vec<_>>()[..] {
                [] => true,
                [(Atom::Var(v), 1)] => integers.contains(v),
                _ => false,
            };
        if in_m {
            add_term(&mut m, Product(rest), k.clone())?;
        } else {
            add_term(&mut r, product.clone(), k.clone())?;
        }
    }
    let m = whole(&m, integers)?;
    let r = settle(r)?;
    if r.as_number().is_some_and(|n| is_zero(&n)) && matches!(f, Csc | Cot) {
        return None;
    }
    let sign = if matches!(f, Tan | Cot) { number(Number::int(1)) } else { m.sign()? };
    Some(Shift { sign, value: call(f, Box::new(r)) })
}

/// √q for an exact q > 0, in the one form a square root of a fraction has here (C4): a
/// fraction times √m, m whole with its square part taken out (`Integer::square_part`) and
/// the denominator cleared, as SymPy writes them: √8 = 2√2, √4 = 2, √(1/2) = √2/2.
/// `None` for anything else (√x, √π and √(−1) stay atoms; √0 is `exact_value`'s).
fn radical(arg: &Canon) -> Option<Canon> {
    let Number::Exact(q) = arg.as_number()? else { return None };
    if q.signum() <= 0 {
        return None;
    }
    // √(a/b) = √(a·b)/b
    let (k, m) = q.numer().checked_mul(q.denom())?.square_part()?;
    let coefficient = Rational::of(k, q.denom().clone())?;
    if m == Integer::ONE {
        return Some(number(Number::Exact(coefficient)));
    }
    let root = Atom::Call(Func::Sqrt, Box::new(number(Number::Exact(Rational::from(m)))));
    from_term(Number::Exact(coefficient), BTreeMap::from([(root, 1)]))
}

/// The sign of a + b·√m (a ≠ 0 and b exact, m from `radical`), exactly: what a root from
/// the quadratic formula needs to be checked against a condition (C4). With a and b of one
/// sign, that sign; otherwise the larger of a² and b²·m decides (they're never equal: √m is
/// irrational). `None` for any other shape, or on overflow.
fn quadratic_irrational_sign(a: &Number, product: &Product, b: &Number) -> Option<Ordering> {
    let (Number::Exact(a), Number::Exact(b)) = (a, b) else { return None };
    let [(root, 1)] = product.0.iter().map(|(atom, &k)| (atom, k)).collect::<Vec<_>>()[..] else {
        return None;
    };
    let m = radical_base(root)?;
    let (sa, sb) = (a.signum(), b.signum());
    if sa == 0 || sa == sb {
        return Some(sb.cmp(&0));
    }
    let a_squared = a.checked_mul(a)?;
    let b_squared_m = b.checked_mul(b)?.checked_mul(&m)?;
    Some(if a_squared > b_squared_m { sa.cmp(&0) } else { sb.cmp(&0) })
}

/// The whole number m ≥ 2 when `a` is √m (made by `radical`, so m has no square part).
fn radical_base(a: &Atom) -> Option<Rational> {
    let Atom::Call(Func::Sqrt, arg) = a else { return None };
    match arg.as_number()? {
        Number::Exact(m) if m.is_integer() && m.signum() > 0 && m != Rational::ONE => Some(m),
        Number::Exact(_) | Number::Approx(_) => None,
    }
}

/// The canonical form of one node, from its children's (in `children`'s order). Out of
/// `walk`'s frame, which every level of a tree takes.
#[inline(never)]
fn combine(expr: &Expr, parts: Vec<Canon>, integers: &Integers) -> Option<Canon> {
    let mut parts = parts.into_iter();
    let mut next = || Box::new(parts.next().expect("a canonical form for each child"));
    settle(match expr {
        Expr::Num(n) => number(n.clone()),
        Expr::Const(c) => atom(Atom::Const(*c)),
        Expr::Var(name) => atom(Atom::Var(name.clone())),
        Expr::Neg(_) => scale(&next(), &Number::int(-1))?,
        Expr::Bin(op, ..) => {
            let (a, b) = (*next(), *next());
            match op {
                BinOp::Add => add(a, &b)?,
                BinOp::Sub => add(a, &scale(&b, &Number::int(-1))?)?,
                BinOp::Mul => multiply(&a, &b)?,
                BinOp::Div => multiply(&a, &power(&b, &number(Number::int(-1)))?)?,
                BinOp::Pow => match parity(&a, &b, integers) {
                    Some(sign) => sign,
                    None => power(&a, &b)?,
                },
            }
        }
        Expr::Call(f, _) => {
            let arg = next();
            match shifted(*f, &arg, integers) {
                Some(Shift { sign, value }) => multiply(&sign, &value)?,
                None => call(*f, arg),
            }
        }
        Expr::Call2(f, ..) => atom(Atom::Call2(*f, next(), next())),
        Expr::Diff(_, var) => atom(Atom::Diff(next(), var.clone())),
        Expr::Integrate { var, .. } => {
            atom(Atom::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() })
        }
        Expr::RootSum { var, .. } => atom(Atom::RootSum { poly: next(), var: var.clone(), body: next() }),
        // the value; its conditions are pieces that must hold (`note`), which is how
        // `simplify` gives them back as guards
        Expr::Guarded(..) => *next(),
    })
}

/// Adds the pieces of one node that must be defined, from its children's canonical forms.
#[inline(never)]
fn note(expr: &Expr, parts: &[Canon], pieces: &mut BTreeSet<Piece>, integers: &Integers) {
    let alone = |a: Atom| Piece::Defined(atom(a));
    let child = |i: usize| Box::new(parts[i].clone());
    match expr {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) | Expr::Neg(_) | Expr::Diff(..) => {}
        Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul, ..) => {}
        Expr::Bin(BinOp::Div, ..) => nonzero(&parts[1], pieces),
        Expr::Bin(BinOp::Pow, ..) => match whole_power(&parts[1]) {
            Some(k) if k < 0 => nonzero(&parts[0], pieces),
            Some(_) => {}
            // (−1)ⁿ for n ∈ ℤ is ±1, defined (C4c)
            None if parity(&parts[0], &parts[1], integers).is_some() => {}
            None => {
                if let Some(p) = power(&parts[0], &parts[1]) {
                    pieces.insert(Piece::Defined(p));
                }
            }
        },
        Expr::Call(f, _) if f.is_total() => {}
        // tan(x + π·n) is tan(x): defined where that is (C4c)
        Expr::Call(f, _) => match shifted(*f, &parts[0], integers) {
            Some(Shift { value, .. }) if value.as_number().is_some() => {}
            Some(Shift { value, .. }) => {
                pieces.insert(Piece::Defined(value));
            }
            None => {
                pieces.insert(alone(Atom::Call(*f, child(0))));
            }
        },
        Expr::Call2(Func2::Min | Func2::Max, ..) => {}
        Expr::Call2(f @ (Func2::Polygamma | Func2::Beta | Func2::BesselJ), ..) => {
            pieces.insert(alone(Atom::Call2(*f, child(0), child(1))));
        }
        Expr::Integrate { var, .. } => {
            pieces.insert(alone(Atom::Integrate {
                f: child(0),
                var: var.clone(),
                lo: child(1),
                hi: child(2),
            }));
        }
        // defined where every ln in its body is: like an integral, the whole must be
        Expr::RootSum { var, .. } => {
            pieces.insert(alone(Atom::RootSum { poly: child(0), var: var.clone(), body: child(1) }));
        }
        Expr::Guarded(_, conditions) => {
            // parts[0] is the value; then each condition's expressions, in order
            let mut at = 1;
            for c in conditions {
                let n = c.exprs().len();
                let mine = &parts[at..at + n];
                at += n;
                match c {
                    Condition::NonZero(_) => nonzero(&mine[0], pieces),
                    Condition::Defined(_) => {
                        pieces.insert(Piece::Defined(mine[0].clone()));
                    }
                    Condition::Compare { ops, .. } => {
                        pieces.insert(Piece::Holds(mine.to_vec(), ops.clone()));
                    }
                    Condition::Integer(_) => {
                        pieces.insert(Piece::Integer(mine[0].clone()));
                    }
                }
            }
        }
    }
}

/// Notes that `s` must not be 0: each of its factors (a sum that is one factor is noted
/// as itself, with its leading coefficient taken out, since that doesn't change where it's
/// 0). A number is noted too; `simplify` drops the ones that aren't 0.
fn nonzero(s: &Canon, pieces: &mut BTreeSet<Piece>) {
    let (c, product) = as_factor(s);
    if product.0.is_empty() {
        pieces.insert(Piece::NonZero(number(c)));
    }
    for a in product.0.into_keys() {
        pieces.insert(Piece::NonZero(match a {
            Atom::Group(sum) => *sum,
            Atom::Parity(_) => continue, // ±1 (C4c)
            a => atom(a),
        }));
    }
}

/// Adds what `pieces` imply: ln(u) defined means u > 0, and u^(−1/2) defined means
/// u ≠ 0, so both say u ≠ 0. (Used on a result's pieces: `diff(x^x)` keeps ln(x), so the
/// x/x it cancelled lost nothing.)
pub(crate) fn add_implied(pieces: &mut BTreeSet<Piece>) {
    let mut implied = BTreeSet::new();
    for piece in pieces.iter() {
        let Piece::Defined(c) = piece else { continue };
        match lone_atom(c) {
            Some(Atom::Call(Func::Ln | Func::Log, u)) => nonzero(u, &mut implied),
            Some(Atom::Pow(base, exponent)) if exponent.as_number().is_some_and(|n| n.is_negative()) => {
                nonzero(base, &mut implied)
            }
            _ => {}
        }
    }
    pieces.append(&mut implied);
}

/// The atom `c` is, when it's one atom alone (coefficient 1, power 1).
fn lone_atom(c: &Canon) -> Option<&Atom> {
    let (product, coefficient) = c.terms.iter().next()?;
    let mut atoms = product.0.iter();
    match (c.terms.len(), is_zero(&c.constant), coefficient.is_int(1), atoms.next(), atoms.next()) {
        (1, true, true, Some((a, 1)), None) => Some(a),
        _ => None,
    }
}

/// The exponent as a whole number, if it is one (and fits an i64).
fn whole_power(exponent: &Canon) -> Option<i64> {
    exponent.as_number().and_then(|n| n.exact_integer()).and_then(|n| n.to_i64())
}

fn is_zero(n: &Number) -> bool {
    n.is_int(0)
}

fn number(n: Number) -> Canon {
    Canon { terms: BTreeMap::new(), constant: n }
}

fn atom(a: Atom) -> Canon {
    let product = Product(BTreeMap::from([(a, 1)]));
    Canon { terms: BTreeMap::from([(product, Number::int(1))]), constant: Number::int(0) }
}

/// a + b.
fn add(mut a: Canon, b: &Canon) -> Option<Canon> {
    a.constant = Number::fold(BinOp::Add, &a.constant, &b.constant)?;
    for (product, c) in &b.terms {
        match a.terms.entry(product.clone()) {
            Entry::Vacant(slot) => {
                slot.insert(c.clone());
            }
            Entry::Occupied(mut slot) => {
                let sum = Number::fold(BinOp::Add, slot.get(), c)?;
                if is_zero(&sum) {
                    slot.remove();
                } else {
                    slot.insert(sum);
                }
            }
        }
    }
    Some(a)
}

/// k·s, distributed over the terms. An exact 0 times anything is exactly 0.
fn scale(s: &Canon, k: &Number) -> Option<Canon> {
    if is_zero(k) {
        return Some(number(Number::int(0)));
    }
    let constant =
        if is_zero(&s.constant) { s.constant.clone() } else { Number::fold(BinOp::Mul, k, &s.constant)? };
    let mut terms = BTreeMap::new();
    for (product, c) in &s.terms {
        terms.insert(product.clone(), Number::fold(BinOp::Mul, k, c)?);
    }
    Some(Canon { terms, constant })
}

/// a·b: coefficients multiply, powers of the same atom add.
fn multiply(a: &Canon, b: &Canon) -> Option<Canon> {
    let ((ca, pa), (cb, pb)) = (as_factor(a), as_factor(b));
    if is_zero(&ca) || is_zero(&cb) {
        return Some(number(Number::int(0)));
    }
    let mut factors = pa.0;
    for (atom, k) in pb.0 {
        add_power(&mut factors, atom, k)?;
    }
    from_term(Number::fold(BinOp::Mul, &ca, &cb)?, factors)
}

/// a^b. Whole-number powers combine with the powers inside a product; any other power is
/// an atom, unless both are numbers and it works out (approx(2)^approx(0.5)).
fn power(base: &Canon, exponent: &Canon) -> Option<Canon> {
    if let (Some(a), Some(b)) = (base.as_number(), exponent.as_number())
        && let Some(value) = Number::fold(BinOp::Pow, &a, &b)
    {
        return Some(number(value));
    }
    let Some(k) = whole_power(exponent) else {
        return Some(atom(Atom::Pow(Box::new(base.clone()), Box::new(exponent.clone()))));
    };
    if k == 0 {
        return Some(number(Number::int(1)));
    }
    let (c, product) = as_factor(base);
    let mut factors = BTreeMap::new();
    for (atom, power) in product.0 {
        factors.insert(atom, power.checked_mul(k)?);
    }
    let coefficient = match Number::fold(BinOp::Pow, &c, &Number::int(k)) {
        Some(value) => value,
        None => {
            add_power(&mut factors, Atom::Num(c), k)?; // 2^1000, 0^-1: kept as written
            Number::int(1)
        }
    };
    from_term(coefficient, factors)
}

/// Multiplies in atom^k: adds to its power, removing it if that makes 0.
fn add_power(factors: &mut BTreeMap<Atom, i64>, atom: Atom, k: i64) -> Option<()> {
    match factors.entry(atom) {
        Entry::Vacant(slot) => {
            slot.insert(k);
        }
        Entry::Occupied(mut slot) => {
            let sum = slot.get().checked_add(k)?;
            if sum == 0 {
                slot.remove();
            } else {
                slot.insert(sum);
            }
        }
    }
    Some(())
}

/// A sum seen as a factor: a coefficient times a product. A sum of two or more parts is a
/// group atom with its leading coefficient taken out (2x + 2 is 2·(x + 1)).
fn as_factor(s: &Canon) -> (Number, Product) {
    if s.terms.is_empty() {
        return (s.constant.clone(), Product(BTreeMap::new()));
    }
    if is_zero(&s.constant) && s.terms.len() == 1 {
        let (product, c) = s.terms.iter().next().expect("one term");
        return (c.clone(), product.clone());
    }
    let lead = s.terms.values().next().expect("a group has a term").clone();
    let normalized = match &lead {
        Number::Exact(q) if *q == Rational::ONE => None,
        Number::Exact(q) => divide(s, q).map(|group| (lead.clone(), group)),
        // dividing by an approximate number isn't exact, but negating is: the first
        // coefficient that isn't 0 is made positive, so a group and its negative meet
        Number::Approx(_) => {
            let mut coefficients = s.terms.values().chain([&s.constant]).map(|n| n.to_f64());
            let negative = coefficients.find(|&x| x != 0.0).is_some_and(|x| x < 0.0);
            negative.then(|| (Number::int(-1), scale(s, &Number::int(-1)).expect("negating never overflows")))
        }
    };
    // an exact lead of 1, a positive approximate one, or dividing overflowed: as it is
    let (c, group) = normalized.unwrap_or_else(|| (Number::int(1), s.clone()));
    // dividing can leave a part to multiply out (−2·(pi + approx(0)) − 2, over −2, has
    // 1·(pi + approx(0)) in it): then it's a different sum, seen as a factor afresh
    if let Some(settled) = settle(group.clone())
        && settled != group
        && let (k, product) = as_factor(&settled)
        && let Some(coefficient) = Number::fold(BinOp::Mul, &c, &k)
    {
        return (coefficient, product);
    }
    (c, Product(BTreeMap::from([(Atom::Group(Box::new(group)), 1)])))
}

/// `s` with every term that is a lone group multiplied out, when its coefficient multiplies
/// in exactly (see `distribute`) and the group is part of a bigger sum or has no number to
/// take out (see `stays_a_product`). `from_term` does that as it builds a term, but adding
/// (3·G − 2·G is 1·G, G + 1) and dividing can make one later; left in, it would print as
/// a plain sum and read back as a different canonical form.
fn settle(mut s: Canon) -> Option<Canon> {
    let alone = s.terms.len() == 1 && is_zero(&s.constant);
    let ready: Vec<(Product, Canon)> = s
        .terms
        .iter()
        .filter_map(|(product, c)| {
            let g = lone_group(product)?;
            if alone && stays_a_product(c, g) {
                return None;
            }
            distribute(c, g).map(|d| (product.clone(), d))
        })
        .collect();
    if ready.is_empty() {
        return Some(s);
    }
    for (product, distributed) in ready {
        s.terms.remove(&product);
        s = add(s, &distributed)?;
    }
    // what was multiplied out can meet a term and make another (bounded: each round
    // takes a level of groups away)
    settle(s)
}

/// The group a product is, when it's one group to the power 1.
fn lone_group(product: &Product) -> Option<&Canon> {
    let mut atoms = product.0.iter();
    match (atoms.next(), atoms.next()) {
        (Some((Atom::Group(g), 1)), None) => Some(g),
        _ => None,
    }
}

/// s/q, keeping exact numbers exact (`None` if one overflows).
fn divide(s: &Canon, q: &Rational) -> Option<Canon> {
    let divide = |n: &Number| match n {
        Number::Exact(r) => r.checked_div(q).map(Number::Exact),
        Number::Approx(_) => Number::fold(BinOp::Div, n, &Number::Exact(q.clone())),
    };
    let constant = if is_zero(&s.constant) { s.constant.clone() } else { divide(&s.constant)? };
    let mut terms = BTreeMap::new();
    for (product, c) in &s.terms {
        terms.insert(product.clone(), divide(c)?);
    }
    Some(Canon { terms, constant })
}

/// A coefficient times a product, as a sum: a number power that now works out joins the
/// coefficient (2^1000·2^-999 is 2), and a lone group is distributed when it has no number
/// to take out (`(2x + 1)·1` is 2x + 1, but 2·(x + 1) stays: see `stays_a_product`) and
/// that can be undone exactly (see `distribute`).
fn from_term(mut c: Number, mut factors: BTreeMap<Atom, i64>) -> Option<Canon> {
    // (√m)^k = m^⌊k/2⌋ · √m^(k mod 2): √2·√2 is 2, 1/√2 is √2/2 (C4)
    let radicals: Vec<(Atom, Rational, i64)> = factors
        .iter()
        .filter(|&(_, &k)| k != 1)
        .filter_map(|(a, &k)| radical_base(a).map(|m| (a.clone(), m, k)))
        .collect();
    for (root, m, k) in radicals {
        let whole = i32::try_from(k.div_euclid(2)).ok();
        if let Some(value) =
            whole.and_then(|q| m.pow(q)).and_then(|v| Number::fold(BinOp::Mul, &c, &Number::Exact(v)))
        {
            c = value;
            if k.rem_euclid(2) == 0 {
                factors.remove(&root);
            } else {
                factors.insert(root, 1);
            }
        }
    }
    // iᵏ = (−1)^⌊k/2⌋ · i^(k mod 2): i² is −1, 1/i is −i (C4b)
    let i = Atom::Const(Constant::I);
    if let Some(&k) = factors.get(&i)
        && k != 1
    {
        if k.div_euclid(2).rem_euclid(2) == 1 {
            c = -c;
        }
        if k.rem_euclid(2) == 0 {
            factors.remove(&i);
        } else {
            factors.insert(i, 1);
        }
    }
    // ((−1)ⁿ)ᵏ is (−1)ⁿ for odd k, 1 for even (C4c)
    let even: Vec<(Atom, i64)> = factors
        .iter()
        .filter(|&(a, &k)| matches!(a, Atom::Parity(_)) && k != 1)
        .map(|(a, &k)| (a.clone(), k))
        .collect();
    for (parity, k) in even {
        if k.rem_euclid(2) == 0 {
            factors.remove(&parity);
        } else {
            factors.insert(parity, 1);
        }
    }
    if let Some(number) = gaussian_term(&mut c, &mut factors) {
        return Some(number);
    }
    let numbers: Vec<(Number, i64)> = factors
        .iter()
        .filter_map(|(atom, &k)| {
            let Atom::Num(n) = atom else { return None };
            Some((n.clone(), k))
        })
        .collect();
    for (n, k) in numbers {
        let worked_out =
            Number::fold(BinOp::Pow, &n, &Number::int(k)).and_then(|v| Number::fold(BinOp::Mul, &c, &v));
        if let Some(value) = worked_out {
            c = value;
            factors.remove(&Atom::Num(n));
        } else if n.to_f64() == 0.0 && k < -1 {
            // 0 to any negative power is the same hole: 1/0^2 would read back as 1/0
            factors.insert(Atom::Num(n), -1);
        }
    }
    if is_zero(&c) {
        return Some(number(Number::int(0)));
    }
    if factors.is_empty() {
        return Some(number(c));
    }
    if factors.len() == 1
        && let Some((Atom::Group(sum), 1)) = factors.iter().next()
        && !stays_a_product(&c, sum)
        && let Some(distributed) = distribute(&c, sum)
    {
        return Some(distributed);
    }
    Some(Canon { terms: BTreeMap::from([(Product(factors), c)]), constant: Number::int(0) })
}

/// An exact complex number a + b·i as a pair of rationals (C4b; values.md decision 4: the
/// exact complex numbers are Canon's a + b·i, `Number` is unchanged).
type Gaussian = (Rational, Rational);

/// The groups of a term that are exact complex numbers a + b·i, multiplied into its
/// coefficient and its i (C4b): c·iᵉ·∏(a + b·i)ᵏ worked out exactly, so (1 + i)² is 2i and
/// 1/(1 + i) is 1/2 − i/2. A term that is that number alone is returned as the number;
/// with other factors (x·(1 + i)) what's left of it goes back into `c` and `factors`: a
/// real or imaginary number, or b times one group i + a/b (lead 1, like any group). `None`,
/// with nothing changed, when c is approximate, no group is such a number, or a number
/// overflows (past `MAX_BITS`, which also bounds the powers).
fn gaussian_term(c: &mut Number, factors: &mut BTreeMap<Atom, i64>) -> Option<Canon> {
    let Number::Exact(q) = &*c else { return None };
    let groups: Vec<(Atom, Gaussian, i64)> = factors
        .iter()
        .filter_map(|(a, &k)| {
            let Atom::Group(g) = a else { return None };
            gaussian(g).map(|z| (a.clone(), z, k))
        })
        .collect();
    if groups.is_empty() {
        return None;
    }
    let i = Atom::Const(Constant::I);
    let mut w =
        if factors.contains_key(&i) { (Rational::ZERO, q.clone()) } else { (q.clone(), Rational::ZERO) };
    for (_, z, k) in &groups {
        w = gaussian_mul(&w, &gaussian_pow(z, *k)?)?;
    }
    let (re, im) = w;
    let others = factors.len() - groups.len() - usize::from(factors.contains_key(&i));
    if others == 0 {
        return Some(gaussian_canon(re, im));
    }
    let lead_one = if re.is_zero() || im.is_zero() { None } else { Some(re.checked_div(&im)?) };
    for (a, ..) in groups {
        factors.remove(&a);
    }
    factors.remove(&i);
    match lead_one {
        None if im.is_zero() => *c = Number::Exact(re),
        None => {
            *c = Number::Exact(im);
            factors.insert(i, 1);
        }
        Some(ratio) => {
            *c = Number::Exact(im);
            factors.insert(Atom::Group(Box::new(gaussian_canon(ratio, Rational::ONE))), 1);
        }
    }
    None
}

/// The exact complex number a group is: a + b·i with a and b exact (b ≠ 0, since i is in it).
fn gaussian(group: &Canon) -> Option<Gaussian> {
    let Number::Exact(a) = &group.constant else { return None };
    let [(product, Number::Exact(b))] = group.terms.iter().collect::<Vec<_>>()[..] else { return None };
    let i = Product(BTreeMap::from([(Atom::Const(Constant::I), 1)]));
    (*product == i).then(|| (a.clone(), b.clone()))
}

/// a + b·i as a canonical form.
fn gaussian_canon(a: Rational, b: Rational) -> Canon {
    let mut terms = BTreeMap::new();
    if !b.is_zero() {
        terms.insert(Product(BTreeMap::from([(Atom::Const(Constant::I), 1)])), Number::Exact(b));
    }
    Canon { terms, constant: Number::Exact(a) }
}

/// (a + bi)(c + di) = (ac − bd) + (ad + bc)i.
fn gaussian_mul((a, b): &Gaussian, (c, d): &Gaussian) -> Option<Gaussian> {
    let re = a.checked_mul(c)?.checked_sub(&b.checked_mul(d)?)?;
    let im = a.checked_mul(d)?.checked_add(&b.checked_mul(c)?)?;
    Some((re, im))
}

/// zᵏ by repeated squaring (at most 64 squarings; the numbers' size stops it sooner), for
/// z ≠ 0; a negative k is a power of 1/z = (a − bi)/(a² + b²).
fn gaussian_pow(z: &Gaussian, k: i64) -> Option<Gaussian> {
    let mut base = if k < 0 {
        let (a, b) = z;
        let norm = a.checked_mul(a)?.checked_add(&b.checked_mul(b)?)?;
        (a.checked_div(&norm)?, (-b).checked_div(&norm)?)
    } else {
        z.clone()
    };
    let mut result = (Rational::ONE, Rational::ZERO);
    let mut k = k.unsigned_abs();
    while k > 0 {
        if k & 1 == 1 {
            result = gaussian_mul(&result, &base)?;
        }
        k >>= 1;
        if k > 0 {
            base = gaussian_mul(&base, &base)?;
        }
    }
    Some(result)
}

/// Whether c·(group), as a whole expression, stays a product (C2 decision 5): when it has a
/// number to take out, so 2·(x + 1) stays and `factor` can show its content. Not a sign
/// (−(x + 1) is −x − 1), nor what only clears the group's fractions: 2·(x + 1/2) is 2x + 1,
/// a sum with whole coefficients and nothing in common (see `whole_multiplier`). Inside a
/// bigger sum, a group is always multiplied out (`settle`), so x + 1 − (x + 1) cancels.
fn stays_a_product(c: &Number, group: &Canon) -> bool {
    if c.is_int(1) || c.is_int(-1) {
        return false; // the sum itself (pi − 1/2 has 1/2 in common, but it's written as a sum)
    }
    let left = match (c, whole_multiplier(group)) {
        (Number::Exact(q), Some(m)) => q.checked_div(&m).map(Number::Exact),
        _ => Some(c.clone()),
    };
    !left.is_some_and(|n| n.is_int(1) || n.is_int(-1))
}

/// The smallest whole number m making every coefficient of `group` (lead 1) whole: the
/// lcm of their denominators, so m·group has whole coefficients with nothing in common
/// (the lead is m; every prime of m is all of some denominator's, which the numerator over
/// it doesn't share). `None` when a coefficient is approximate or the lcm overflows.
fn whole_multiplier(group: &Canon) -> Option<Rational> {
    let mut m = Integer::ONE;
    for n in group.terms.values().chain([&group.constant]) {
        let Number::Exact(q) = n else { return None };
        m = m.checked_lcm(q.denom())?;
    }
    Some(Rational::from(m))
}

/// c·(sum) multiplied out, when taking c back out (as `as_factor` does when the sum is used
/// as a factor) gives back exactly the same sum; otherwise reading the printed form would
/// give a different canonical form. So: a sign, which is exact for any number, or an exact
/// c times exact numbers with nothing overflowing. `None` keeps c·(sum) as a term:
/// 3·approx(0.1)/3 isn't approx(0.1) in floats, and a product past `MAX_BITS` is no number.
fn distribute(c: &Number, sum: &Canon) -> Option<Canon> {
    let q = match c {
        _ if c.is_int(1) || c.is_int(-1) => return scale(sum, c),
        Number::Exact(q) => q,
        Number::Approx(_) => return None,
    };
    let times = |n: &Number| match n {
        Number::Exact(r) => r.checked_mul(q).map(Number::Exact),
        Number::Approx(_) => None,
    };
    let constant = if is_zero(&sum.constant) { sum.constant.clone() } else { times(&sum.constant)? };
    let mut terms = BTreeMap::new();
    for (product, coefficient) in &sum.terms {
        terms.insert(product.clone(), times(coefficient)?);
    }
    Some(Canon { terms, constant })
}

// ---- expanding (C2a) --------------------------------------------------------

/// The most terms expanding may give, checked before each multiplication of two sums (the
/// product of their sizes), so a huge expansion is refused at once, never a long wait.
pub(crate) const MAX_TERMS: usize = 5_000;
/// The most pairs of terms one expansion multiplies, all multiplications together. A
/// formula holds about 100 terms (`MAX_DEPTH`), and the costliest way to get there,
/// (x + 1)^99 one factor at a time, takes about 10 000; so does a product of two 100-term
/// sums. `meaning` expands every plot it compares, so this keeps a hostile one to a
/// fraction of a second in a debug build.
const MAX_WORK: usize = 20_000;

/// Why something couldn't be expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TooBig {
    /// More than `MAX_TERMS` terms.
    Terms,
    /// More than `MAX_WORK` pairs of terms to multiply.
    Work,
    /// A coefficient past what even an approximate number holds.
    Number,
}

/// `expr` with every product of sums multiplied out (C2a): `(x + 1)^2` is x² + 2x + 1, and
/// `(x + 1)^2/x` is x + 2 + 1/x (a denominator is a factor like any other: C2 decision 7).
/// A sum raised to a negative power, a denominator, stays as written (`1/(x + 1)^2`), and
/// so does everything inside it; everywhere else expanding reaches inside calls and powers
/// too (`sin((x + 1)^2)` is sin(x² + 2x + 1)). Coefficients stay exact; one past i128
/// turns approximate and prints as `approx(…)`, so it can't pass for exact.
pub fn expand(expr: &Expr) -> Result<Expr> {
    let canon =
        Canon::of(expr).ok_or_else(|| MathError::new("expand: a number in it can't be worked out"))?;
    let expanded = canon.expanded().map_err(|why| match why {
        TooBig::Terms => MathError::new(format!("expanding gives more than {MAX_TERMS} terms")),
        TooBig::Work => {
            MathError::new(format!("expanding takes more than {MAX_WORK} multiplications of terms"))
        }
        TooBig::Number => MathError::new("expanding gives a number too big to work out"),
    })?;
    let too_long =
        || MathError::new(format!("expanding gives too many terms to write out (more than {MAX_DEPTH})"));
    let result = expanded.to_expr().ok_or_else(too_long)?;
    // what Canon cancelled stays a hole: expand(x^2/x) is x {x ≠ 0} (C2c′)
    let result = crate::cas::simplify::keeping_domain(expr, result);
    if crate::lang::expr::depth(&result) > MAX_DEPTH {
        return Err(too_long());
    }
    Ok(result)
}

impl Canon {
    /// The canonical form with every product of sums multiplied out (see `expand`).
    pub(crate) fn expanded(&self) -> std::result::Result<Canon, TooBig> {
        let mut work = MAX_WORK;
        self.expanded_within(Depth::Everywhere, &mut work)
    }

    /// Like `expanded`, but only the sums this is made of are multiplied out: what's inside
    /// any other atom stays as it is (`x*(x + 1) + sin((x + 1)^2)` is x² + x + sin((x + 1)²)).
    /// What `factor` reads a polynomial from (C2c).
    pub(crate) fn expanded_on_top(&self) -> std::result::Result<Canon, TooBig> {
        let mut work = MAX_WORK;
        self.expanded_within(Depth::OnTop, &mut work)
    }

    fn expanded_within(&self, depth: Depth, work: &mut usize) -> std::result::Result<Canon, TooBig> {
        // the recursion only, in a small frame (as `walk`); the work is in `multiply_out`
        let mut terms = Vec::new();
        for (product, c) in &self.terms {
            let mut factors = Vec::new();
            for (atom, &k) in &product.0 {
                factors.push((atom.expanded(k, depth, work)?, k));
            }
            terms.push((c.clone(), factors));
        }
        multiply_out(self.constant.clone(), terms, work)
    }
}

/// How far expanding reaches: everywhere (`expand`), or only into the sums an expression is
/// made of (`factor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    Everywhere,
    OnTop,
}

impl Atom {
    /// What this atom becomes in an expansion, before its power: a group (its power
    /// positive) expanded, to be multiplied out; anything else with what's inside it
    /// expanded (unless only the top is). A group in a denominator is kept as written.
    fn expanded(&self, k: i64, depth: Depth, work: &mut usize) -> std::result::Result<Factor, TooBig> {
        let group = matches!(self, Atom::Group(_));
        if (group && k < 0) || (!group && depth == Depth::OnTop) {
            return Ok(Factor::Kept(atom(self.clone())));
        }
        let mut parts = Vec::new();
        for inner in self.inside() {
            parts.push(inner.expanded_within(depth, work)?);
        }
        self.rebuilt(parts)
    }

    /// The atom again from its insides expanded (in `inside`'s order).
    #[inline(never)]
    fn rebuilt(&self, parts: Vec<Canon>) -> std::result::Result<Factor, TooBig> {
        let mut parts = parts.into_iter();
        let mut next = || Box::new(parts.next().expect("an expanded form for each canonical form inside"));
        Ok(Factor::Kept(match self {
            Atom::Num(_) | Atom::Const(_) | Atom::Parity(_) | Atom::Var(_) => atom(self.clone()),
            Atom::Group(_) => return Ok(Factor::Sum(*next())),
            Atom::Call(f, _) => atom(Atom::Call(*f, next())),
            Atom::Call2(f, ..) => atom(Atom::Call2(*f, next(), next())),
            Atom::Pow(..) => {
                let (base, exponent) = (next(), next());
                // a whole power past i64 of a sum (an atom only because it's too big to
                // combine) would be that many terms: not left silently unexpanded
                let whole =
                    exponent.as_number().and_then(|n| n.exact_integer()).is_some_and(|k| k.signum() > 0);
                if whole && term_count(&base) > 1 {
                    return Err(TooBig::Terms);
                }
                // expanding the inside can make it a number: 2^((x + 1)^2 − x^2 − 2x) is 2
                power(&base, &exponent).ok_or(TooBig::Number)?
            }
            Atom::Diff(_, var) => atom(Atom::Diff(next(), var.clone())),
            Atom::Integrate { var, .. } => {
                atom(Atom::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() })
            }
            Atom::RootSum { var, .. } => atom(Atom::RootSum { poly: next(), var: var.clone(), body: next() }),
        }))
    }
}

/// One factor of a term being expanded.
enum Factor {
    /// An expanded sum, multiplied out once per power.
    Sum(Canon),
    /// Anything else, raised to its power as a whole.
    Kept(Canon),
}

/// The sum of the terms, each a coefficient times its factors to their powers, multiplied
/// out; plus `constant`.
#[inline(never)]
fn multiply_out(
    constant: Number,
    terms: Vec<(Number, Vec<(Factor, i64)>)>,
    work: &mut usize,
) -> std::result::Result<Canon, TooBig> {
    let mut sum = number(constant);
    for (c, factors) in terms {
        let mut product = number(c);
        for (factor, k) in factors {
            match factor {
                Factor::Kept(f) => {
                    let f = power(&f, &number(Number::int(k))).ok_or(TooBig::Number)?;
                    product = times(&product, &f, work)?;
                }
                Factor::Sum(s) => {
                    // a sum has at least two terms, so a power past the limit is too many
                    if k.unsigned_abs() > MAX_TERMS as u64 {
                        return Err(TooBig::Terms);
                    }
                    for _ in 0..k {
                        product = times(&product, &s, work)?;
                    }
                }
            }
        }
        sum = add(sum, &product).ok_or(TooBig::Number)?;
        if term_count(&sum) > MAX_TERMS {
            return Err(TooBig::Terms);
        }
    }
    settle(sum).ok_or(TooBig::Number)
}

/// The terms of a sum, the number among them if it isn't 0.
fn term_count(s: &Canon) -> usize {
    s.terms.len() + usize::from(!is_zero(&s.constant))
}

/// a·b with both multiplied out, term by term: refused when that's more pairs of terms
/// than `MAX_TERMS`, or than what's left of the work.
fn times(a: &Canon, b: &Canon, work: &mut usize) -> std::result::Result<Canon, TooBig> {
    let pairs = term_count(a).saturating_mul(term_count(b));
    if pairs > MAX_TERMS {
        return Err(TooBig::Terms);
    }
    if pairs > *work {
        return Err(TooBig::Work);
    }
    *work -= pairs;
    let mut sum = number(Number::int(0));
    for (pa, ca) in pieces(a) {
        for (pb, cb) in pieces(b) {
            let c = Number::fold(BinOp::Mul, &ca, &cb).ok_or(TooBig::Number)?;
            let mut factors = pa.0.clone();
            for (atom, &k) in &pb.0 {
                add_power(&mut factors, atom.clone(), k).ok_or(TooBig::Number)?;
            }
            if factors.iter().any(|(atom, &k)| reduces(atom, k)) {
                // a number power that may now work out (2^1000·2^-999 is 2), or a power of
                // i or √m that does (i² is −1, √2² is 2): the slow way
                let term = from_term(c, factors).ok_or(TooBig::Number)?;
                sum = add(sum, &term).ok_or(TooBig::Number)?;
            } else {
                add_term(&mut sum, Product(factors), c).ok_or(TooBig::Number)?;
            }
        }
    }
    Ok(sum)
}

/// Whether atom^k in a product is something `from_term` works out: a number's power, or a
/// power other than 1 of i, of √m or of (−1)ⁿ.
fn reduces(atom: &Atom, k: i64) -> bool {
    let i = Atom::Const(Constant::I);
    matches!(atom, Atom::Num(_))
        || (k != 1 && (*atom == i || matches!(atom, Atom::Parity(_)) || radical_base(atom).is_some()))
}

/// The terms of a sum with their coefficients, the number as the empty product (when it
/// isn't 0).
fn pieces(s: &Canon) -> Vec<(&Product, Number)> {
    static ONE: Product = Product(BTreeMap::new());
    let mut pieces: Vec<(&Product, Number)> = s.terms.iter().map(|(p, c)| (p, c.clone())).collect();
    if !is_zero(&s.constant) {
        pieces.push((&ONE, s.constant.clone()));
    }
    pieces
}

/// Adds c·product to `sum` in place (no copies, unlike `add`): what `times` does a million
/// times. An exact 0 coefficient is removed.
fn add_term(sum: &mut Canon, product: Product, c: Number) -> Option<()> {
    if product.0.is_empty() {
        sum.constant = Number::fold(BinOp::Add, &sum.constant, &c)?;
        return Some(());
    }
    match sum.terms.entry(product) {
        Entry::Vacant(slot) => {
            slot.insert(c);
        }
        Entry::Occupied(mut slot) => {
            let total = Number::fold(BinOp::Add, slot.get(), &c)?;
            if is_zero(&total) {
                slot.remove();
            } else {
                slot.insert(total);
            }
        }
    }
    Some(())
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
        let mut terms = BTreeMap::new();
        for (k, c) in coefficients.iter().enumerate().skip(1) {
            if !c.is_zero() {
                let product = Product(BTreeMap::from([(x.clone(), i64::try_from(k).ok()?)]));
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
            product = multiply(&product, &power(f, &number(Number::int(*k)))?)?;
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
            sum = add(sum, part)?;
        }
        settle(sum)
    }
}

// ---- printing ---------------------------------------------------------------

/// The most a term's number, and the product of what its groups are multiplied by, may be
/// for `sharing`: so reading the printed term back multiplies numbers no bigger than
/// 10^24, never near i128's edge, and gives exactly the same coefficient.
const SHARE_LIMIT: i64 = 1_000_000_000_000;

/// How a term prints its groups (C2a): each with whole coefficients, sharing out the term's
/// number. Canonically (2x − 1)(3x + 1) is 6·(x − 1/2)·(x + 1/3); it prints as
/// (2x − 1)(3x + 1), and 1/(2·(x + 1/2)) as 1/(2x + 1). Gives the number left to print in
/// front (here 1) and, for each atom in order, the group multiplied by its whole
/// multiplier, or `None` to print the atom as it is. Reading it back takes each lead out
/// again, so it's the same canonical form. An approximate number, groups with approximate
/// coefficients, and numbers past `SHARE_LIMIT` print as they are. So does a group that
/// multiplying would leave unsettled: in pi² − ½·(pi + approx(0)), the inner group stays
/// a term because ½ can't go into an approximate number exactly, but doubling makes it
/// −1·(pi + approx(0)), which reading spreads out (`settle`), giving a different canonical
/// form (found 2026-11-24 by `simplify_is_idempotent`).
#[inline(never)]
fn sharing(c: &Number, product: &Product) -> (Number, Vec<Option<Canon>>) {
    let mut shared = vec![None; product.0.len()];
    let Number::Exact(q) = c else { return (c.clone(), shared) };
    let limit = Integer::from(SHARE_LIMIT);
    if q.numer().abs() > limit || *q.denom() > limit {
        return (c.clone(), shared);
    }
    let (mut left, mut total) = (q.clone(), Integer::ONE);
    for ((atom, &k), slot) in product.0.iter().zip(&mut shared) {
        let Atom::Group(group) = atom else { continue };
        let Some(m) = whole_multiplier(group).filter(|m| *m != Rational::ONE) else { continue };
        let Some(power) = i32::try_from(k.unsigned_abs()).ok().and_then(|k| m.pow(k)) else { continue };
        let Some(next) = total.checked_mul(power.numer()).filter(|t| *t <= limit) else { continue };
        let Some(whole) = distribute(&Number::Exact(m), group) else { continue };
        if settle(whole.clone()).as_ref() != Some(&whole) {
            continue; // reading it back would spread a term out: print the group as it is
        }
        let Some(rest) = (if k > 0 { left.checked_div(&power) } else { left.checked_mul(&power) }) else {
            continue;
        };
        (left, total, *slot) = (rest, next, Some(whole));
    }
    (Number::Exact(left), shared)
}

/// An expression and its depth, so building one deeper than `MAX_DEPTH` stops early
/// (measuring afterwards would recurse through the too-deep tree).
struct Built {
    expr: Expr,
    depth: usize,
}

fn leaf(expr: Expr) -> Built {
    Built { expr, depth: 1 }
}

fn deeper(expr: Expr, below: usize) -> Option<Built> {
    (below < MAX_DEPTH).then_some(Built { expr, depth: below + 1 })
}

fn join(op: BinOp, a: Built, b: Built) -> Option<Built> {
    let below = a.depth.max(b.depth);
    deeper(Expr::bin(op, a.expr, b.expr), below)
}

/// a · b · c, left to right.
fn chain(op: BinOp, parts: Vec<Built>) -> Option<Built> {
    let mut parts = parts.into_iter();
    let first = parts.next().expect("a chain has a part");
    parts.try_fold(first, |acc, part| join(op, acc, part))
}

fn sign_op(c: &Number) -> BinOp {
    if c.is_negative() { BinOp::Sub } else { BinOp::Add }
}

/// One term, c times the product (its atoms already printed): its size, or with its sign
/// when `signed` (the first term of a sum, where there's no subtraction to carry it).
fn term(c: Number, product: &Product, printed: Vec<Built>, signed: bool) -> Option<Built> {
    let whole = |n: &Integer| Expr::Num(Number::Exact(Rational::from(n.clone())));
    let negative = c.is_negative();
    let size = if negative { -c } else { c };
    // the denominators go under one bar (x/(2*y), not 1/2*x/y), unless a number atom is
    // there too: 0 would swallow the rest, as 1/(2*0) and 1/(0*y) read back as 1/0. Then
    // the coefficient stays whole and each denominator divides on its own (1/2/0, 1/0/y).
    let split = !product.0.keys().any(|atom| matches!(atom, Atom::Num(_)));
    let (top, bottom) = match size {
        Number::Exact(q) if split => (whole(q.numer()), whole(q.denom())),
        Number::Exact(_) | Number::Approx(_) => (Expr::Num(size), Expr::int(1)),
    };
    let one = |e: &Expr| matches!(e, Expr::Num(n) if n.is_int(1));
    let (mut ups, mut downs) = (Vec::new(), Vec::new());
    if !one(&top) {
        ups.push(leaf(top));
    }
    if !one(&bottom) {
        downs.push(leaf(bottom));
    }
    for (&k, base) in product.0.values().zip(printed) {
        let factor = power_of(base, k.unsigned_abs())?;
        if k > 0 { ups.push(factor) } else { downs.push(factor) }
    }
    if ups.is_empty() {
        ups.push(leaf(Expr::int(1)));
    }
    if signed && negative {
        let first = ups.remove(0);
        ups.insert(
            0,
            match first.expr {
                Expr::Num(n) => leaf(Expr::Num(-n)),
                expr => deeper(Expr::negate(expr), first.depth)?,
            },
        );
    }
    let top = chain(BinOp::Mul, ups)?;
    if downs.is_empty() {
        Some(top)
    } else if split {
        join(BinOp::Div, top, chain(BinOp::Mul, downs)?)
    } else {
        downs.into_iter().try_fold(top, |acc, down| join(BinOp::Div, acc, down))
    }
}

/// base^k, k ≥ 1.
fn power_of(base: Built, k: u64) -> Option<Built> {
    if k == 1 {
        return Some(base);
    }
    let exponent = Number::Exact(Rational::integer(i128::from(k)));
    join(BinOp::Pow, base, leaf(Expr::Num(exponent)))
}

impl Atom {
    /// Prints the canonical forms inside first (the recursion, in a small frame), then the
    /// atom.
    fn build(&self) -> Option<Built> {
        let mut parts = Vec::new();
        for inner in self.inside() {
            parts.push(inner.build()?);
        }
        self.assemble(parts)
    }

    fn inside(&self) -> Vec<&Canon> {
        match self {
            Atom::Num(_) | Atom::Const(_) | Atom::Parity(_) | Atom::Var(_) => vec![],
            Atom::Call(_, a) | Atom::Group(a) | Atom::Diff(a, _) => vec![a],
            Atom::Call2(_, a, b) | Atom::Pow(a, b) => vec![a, b],
            Atom::Integrate { f, lo, hi, .. } => vec![f, lo, hi],
            Atom::RootSum { poly, body, .. } => vec![poly, body],
        }
    }

    /// The atom, from what's inside it printed (in `inside`'s order).
    #[inline(never)]
    fn assemble(&self, parts: Vec<Built>) -> Option<Built> {
        let below = parts.iter().map(|part| part.depth).max().unwrap_or(0);
        let mut parts = parts.into_iter().map(|part| Box::new(part.expr));
        let mut next = || parts.next().expect("a printed form for each canonical form inside");
        let expr = match self {
            Atom::Num(n) => return Some(leaf(Expr::Num(n.clone()))),
            Atom::Const(c) => return Some(leaf(Expr::Const(*c))),
            Atom::Var(name) => return Some(leaf(Expr::Var(name.clone()))),
            // (-1)^n: two levels
            Atom::Parity(name) => {
                return deeper(Expr::bin(BinOp::Pow, Expr::int(-1), Expr::Var(name.clone())), 1);
            }
            Atom::Group(_) => return Some(Built { expr: *next(), depth: below }),
            Atom::Call(f, _) => Expr::Call(*f, next()),
            Atom::Call2(f, ..) => Expr::Call2(*f, next(), next()),
            Atom::Pow(..) => Expr::Bin(BinOp::Pow, next(), next()),
            Atom::Diff(_, var) => Expr::Diff(next(), var.clone()),
            Atom::Integrate { var, .. } => {
                Expr::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() }
            }
            Atom::RootSum { var, .. } => Expr::RootSum { poly: next(), var: var.clone(), body: next() },
        };
        deeper(expr, below)
    }
}
