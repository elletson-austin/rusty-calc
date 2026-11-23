//! The canonical form (ROADMAP Track C, C1c): one way of writing each expression, so that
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
//! Nothing is multiplied out (that's C2's polynomials): `x(x + 1)` stays a product, and
//! `(x + 1)²` a power. Only a number times a sum is distributed (`2(x + 1)` is `2x + 2`), so
//! that `x + 1 − (x + 1)` cancels; and a sum used as a factor has a leading coefficient of
//! 1 (`2y(x + 1)`, never `y(2x + 2)`), so `(1 − x)²` and `(x − 1)²` meet.
//!
//! Building it never grows the expression, and never removes a hole by itself deciding: it
//! does what algebra says, so `x/x` is 1. Recording that x ≠ 0 there is C1d's guards.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::expr::{BinOp, Constant, Expr, Func, Func2, MAX_DEPTH, children};
use crate::number::Number;
use crate::rational::Rational;

/// An expression in canonical form: a number plus terms (product ↦ coefficient). An exact 0
/// coefficient never appears (an approximate one can: only an exact 0 vanishes).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Canon {
    terms: BTreeMap<Product, Number>,
    constant: Number,
}

/// Atoms with their whole-number powers, never 0. Ordered the way terms print: the first
/// atom where two products differ decides, and the higher power comes first (x² before x
/// before 1 before x⁻¹; x before y).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Product(BTreeMap<Atom, i64>);

/// The pieces products are made of. Their order is the order factors print in: numbers,
/// constants, variables alphabetically, then the rest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Atom {
    /// A number whose power doesn't work out: 2^1000 (too big), 0⁻¹ (undefined).
    Num(Number),
    Const(Constant),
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
}

impl Ord for Product {
    fn cmp(&self, other: &Product) -> Ordering {
        // walk both in atom order; a missing atom has power 0
        let (mut a, mut b) = (self.0.iter().peekable(), other.0.iter().peekable());
        loop {
            let (i, j) = match (a.peek(), b.peek()) {
                (None, None) => return Ordering::Equal,
                (Some(&(_, &i)), None) => (i, 0),
                (None, Some(&(_, &j))) => (0, j),
                (Some(&(x, &i)), Some(&(y, &j))) => match x.cmp(y) {
                    Ordering::Equal => (i, j),
                    Ordering::Less => (i, 0),
                    Ordering::Greater => (0, j),
                },
            };
            if i != j {
                return j.cmp(&i); // the higher power first
            }
            a.next();
            b.next();
        }
    }
}

impl PartialOrd for Product {
    fn partial_cmp(&self, other: &Product) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Canon {
    /// The canonical form of `expr`. `None` when a number in it can't be worked out: an
    /// approximate coefficient past f64's range, or a power past i64's.
    pub fn of(expr: &Expr) -> Option<Canon> {
        // Only the recursion happens in this frame, which stays small; the work is in
        // `combine`. (Written in one match, the frame was 7 KB in a debug build: a tree
        // MAX_DEPTH deep overflowed the 1 MB stack tests/stress.rs runs on.)
        let mut parts = Vec::new();
        for child in children(expr) {
            parts.push(Canon::of(child)?);
        }
        combine(expr, parts)
    }

    /// Back to an expression, printed in order: terms by the variables alphabetically and
    /// higher powers first, the number last (`x^2 + 2*x + 1`); a negative coefficient as
    /// subtraction; negative powers under one division (`-x/(2*y)`). `None` when that
    /// would be deeper than `MAX_DEPTH` (a sum of more terms than a chain can hold).
    pub fn to_expr(&self) -> Option<Expr> {
        self.build().map(|built| built.expr)
    }

    /// The number this is, when it has no terms.
    fn as_number(&self) -> Option<Number> {
        self.terms.is_empty().then_some(self.constant)
    }

    /// Prints every atom first (the recursion, in a small frame, as in `of`), then puts
    /// the sum together.
    fn build(&self) -> Option<Built> {
        let mut atoms = Vec::new();
        for product in self.terms.keys() {
            let mut printed = Vec::new();
            for atom in product.0.keys() {
                printed.push(atom.build()?);
            }
            atoms.push(printed);
        }
        self.sum_of(atoms)
    }

    /// The sum, from each term's atoms printed.
    #[inline(never)]
    fn sum_of(&self, atoms: Vec<Vec<Built>>) -> Option<Built> {
        let mut sum: Option<Built> = None;
        for ((product, &c), printed) in self.terms.iter().zip(atoms) {
            sum = Some(match sum {
                None => term(c, product, printed, true)?,
                Some(acc) => join(sign_op(c), acc, term(c, product, printed, false)?)?,
            });
        }
        let c = self.constant;
        match sum {
            None => Some(leaf(Expr::Num(c))),
            Some(acc) if is_zero(c) => Some(acc),
            Some(acc) => join(sign_op(c), acc, leaf(Expr::Num(if c.is_negative() { -c } else { c }))),
        }
    }
}

// ---- building ---------------------------------------------------------------

/// The canonical form of one node, from its children's (in `children`'s order).
#[inline(never)]
fn combine(expr: &Expr, parts: Vec<Canon>) -> Option<Canon> {
    let mut parts = parts.into_iter();
    let mut next = || Box::new(parts.next().expect("a canonical form for each child"));
    Some(match expr {
        Expr::Num(n) => number(*n),
        Expr::Const(c) => atom(Atom::Const(*c)),
        Expr::Var(name) => atom(Atom::Var(name.clone())),
        Expr::Neg(_) => scale(&next(), Number::int(-1))?,
        Expr::Bin(op, ..) => {
            let (a, b) = (*next(), *next());
            match op {
                BinOp::Add => add(a, &b)?,
                BinOp::Sub => add(a, &scale(&b, Number::int(-1))?)?,
                BinOp::Mul => multiply(&a, &b)?,
                BinOp::Div => multiply(&a, &power(&b, &number(Number::int(-1)))?)?,
                BinOp::Pow => power(&a, &b)?,
            }
        }
        Expr::Call(f, _) => atom(Atom::Call(*f, next())),
        Expr::Call2(f, ..) => atom(Atom::Call2(*f, next(), next())),
        Expr::Diff(_, var) => atom(Atom::Diff(next(), var.clone())),
        Expr::Integrate { var, .. } => {
            atom(Atom::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() })
        }
    })
}

fn is_zero(n: Number) -> bool {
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
    a.constant = Number::fold(BinOp::Add, a.constant, b.constant)?;
    for (product, &c) in &b.terms {
        match a.terms.entry(product.clone()) {
            Entry::Vacant(slot) => {
                slot.insert(c);
            }
            Entry::Occupied(mut slot) => {
                let sum = Number::fold(BinOp::Add, *slot.get(), c)?;
                if is_zero(sum) {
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
fn scale(s: &Canon, k: Number) -> Option<Canon> {
    if is_zero(k) {
        return Some(number(Number::int(0)));
    }
    let constant = if is_zero(s.constant) { s.constant } else { Number::fold(BinOp::Mul, k, s.constant)? };
    let mut terms = BTreeMap::new();
    for (product, &c) in &s.terms {
        terms.insert(product.clone(), Number::fold(BinOp::Mul, k, c)?);
    }
    Some(Canon { terms, constant })
}

/// a·b: coefficients multiply, powers of the same atom add.
fn multiply(a: &Canon, b: &Canon) -> Option<Canon> {
    let ((ca, pa), (cb, pb)) = (as_factor(a), as_factor(b));
    if is_zero(ca) || is_zero(cb) {
        return Some(number(Number::int(0)));
    }
    let mut factors = pa.0;
    for (atom, k) in pb.0 {
        add_power(&mut factors, atom, k)?;
    }
    from_term(Number::fold(BinOp::Mul, ca, cb)?, factors)
}

/// a^b. Whole-number powers combine with the powers inside a product; any other power is
/// an atom, unless both are numbers and it works out (approx(2)^approx(0.5)).
fn power(base: &Canon, exponent: &Canon) -> Option<Canon> {
    if let (Some(a), Some(b)) = (base.as_number(), exponent.as_number())
        && let Some(value) = Number::fold(BinOp::Pow, a, b)
    {
        return Some(number(value));
    }
    let whole = exponent.as_number().and_then(Number::exact_integer).and_then(|k| i64::try_from(k).ok());
    let Some(k) = whole else {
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
    let coefficient = match Number::fold(BinOp::Pow, c, Number::int(k)) {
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
        return (s.constant, Product(BTreeMap::new()));
    }
    if is_zero(s.constant) && s.terms.len() == 1 {
        let (product, &c) = s.terms.iter().next().expect("one term");
        return (c, product.clone());
    }
    let lead = *s.terms.values().next().expect("a group has a term");
    let normalized = match lead {
        Number::Exact(q) if q == Rational::ONE => None,
        Number::Exact(q) => divide(s, q).map(|group| (lead, group)),
        // dividing by an approximate number isn't exact, but negating is: the first
        // coefficient that isn't 0 is made positive, so a group and its negative meet
        Number::Approx(_) => {
            let mut coefficients = s.terms.values().chain([&s.constant]).map(|n| n.to_f64());
            let negative = coefficients.find(|&x| x != 0.0).is_some_and(|x| x < 0.0);
            negative.then(|| (Number::int(-1), scale(s, Number::int(-1)).expect("negating never overflows")))
        }
    };
    // an exact lead of 1, a positive approximate one, or dividing overflowed: as it is
    let (c, group) = normalized.unwrap_or_else(|| (Number::int(1), s.clone()));
    (c, Product(BTreeMap::from([(Atom::Group(Box::new(group)), 1)])))
}

/// s/q, keeping exact numbers exact (`None` if one overflows).
fn divide(s: &Canon, q: Rational) -> Option<Canon> {
    let divide = |n: Number| match n {
        Number::Exact(r) => r.checked_div(q).map(Number::Exact),
        Number::Approx(_) => Number::fold(BinOp::Div, n, Number::Exact(q)),
    };
    let constant = if is_zero(s.constant) { s.constant } else { divide(s.constant)? };
    let mut terms = BTreeMap::new();
    for (product, &c) in &s.terms {
        terms.insert(product.clone(), divide(c)?);
    }
    Some(Canon { terms, constant })
}

/// A coefficient times a product, as a sum: a number power that now works out joins the
/// coefficient (2^1000·2^-999 is 2), and a lone group is distributed (2·(x + 1) is 2x + 2)
/// when that can be undone exactly (see `distribute`).
fn from_term(mut c: Number, mut factors: BTreeMap<Atom, i64>) -> Option<Canon> {
    let numbers: Vec<(Number, i64)> = factors
        .iter()
        .filter_map(|(atom, &k)| match atom {
            Atom::Num(n) => Some((*n, k)),
            _ => None,
        })
        .collect();
    for (n, k) in numbers {
        let worked_out =
            Number::fold(BinOp::Pow, n, Number::int(k)).and_then(|v| Number::fold(BinOp::Mul, c, v));
        if let Some(value) = worked_out {
            c = value;
            factors.remove(&Atom::Num(n));
        } else if n.to_f64() == 0.0 && k < -1 {
            // 0 to any negative power is the same hole: 1/0^2 would read back as 1/0
            factors.insert(Atom::Num(n), -1);
        }
    }
    if is_zero(c) {
        return Some(number(Number::int(0)));
    }
    if factors.is_empty() {
        return Some(number(c));
    }
    if factors.len() == 1
        && let Some((Atom::Group(sum), 1)) = factors.iter().next()
        && let Some(distributed) = distribute(c, sum)
    {
        return Some(distributed);
    }
    Some(Canon { terms: BTreeMap::from([(Product(factors), c)]), constant: Number::int(0) })
}

/// c·(sum) multiplied out, when taking c back out (as `as_factor` does when the sum is used
/// as a factor) gives back exactly the same sum; otherwise reading the printed form would
/// give a different canonical form. So: a sign, which is exact for any number, or an exact
/// c times exact numbers with nothing overflowing. `None` keeps c·(sum) as a term:
/// 3·approx(0.1)/3 isn't approx(0.1) in floats, and 10^20·10^20 doesn't fit an i128.
fn distribute(c: Number, sum: &Canon) -> Option<Canon> {
    let q = match c {
        _ if c.is_int(1) || c.is_int(-1) => return scale(sum, c),
        Number::Exact(q) => q,
        Number::Approx(_) => return None,
    };
    let times = |n: Number| match n {
        Number::Exact(r) => r.checked_mul(q).map(Number::Exact),
        Number::Approx(_) => None,
    };
    let constant = if is_zero(sum.constant) { sum.constant } else { times(sum.constant)? };
    let mut terms = BTreeMap::new();
    for (product, &coefficient) in &sum.terms {
        terms.insert(product.clone(), times(coefficient)?);
    }
    Some(Canon { terms, constant })
}

// ---- printing ---------------------------------------------------------------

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

fn sign_op(c: Number) -> BinOp {
    if c.is_negative() { BinOp::Sub } else { BinOp::Add }
}

/// One term, c times the product (its atoms already printed): its size, or with its sign
/// when `signed` (the first term of a sum, where there's no subtraction to carry it).
fn term(c: Number, product: &Product, printed: Vec<Built>, signed: bool) -> Option<Built> {
    let whole =
        |n: i128| Expr::Num(Number::Exact(Rational::integer(n).expect("a numerator is never i128::MIN")));
    let size = if c.is_negative() { -c } else { c };
    // the denominators go under one bar (x/(2*y), not 1/2*x/y), unless a number atom is
    // there too: 0 would swallow the rest, as 1/(2*0) and 1/(0*y) read back as 1/0. Then
    // the coefficient stays whole and each denominator divides on its own (1/2/0, 1/0/y).
    let split = !product.0.keys().any(|atom| matches!(atom, Atom::Num(_)));
    let (top, bottom) = match size {
        Number::Exact(q) if split => (whole(q.numer()), whole(q.denom())),
        _ => (Expr::Num(size), Expr::int(1)),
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
    if signed && c.is_negative() {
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
    let exponent = Number::Exact(Rational::integer(i128::from(k)).expect("a u64 fits in an i128"));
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
            Atom::Num(_) | Atom::Const(_) | Atom::Var(_) => vec![],
            Atom::Call(_, a) | Atom::Group(a) | Atom::Diff(a, _) => vec![a],
            Atom::Call2(_, a, b) | Atom::Pow(a, b) => vec![a, b],
            Atom::Integrate { f, lo, hi, .. } => vec![f, lo, hi],
        }
    }

    /// The atom, from what's inside it printed (in `inside`'s order).
    #[inline(never)]
    fn assemble(&self, parts: Vec<Built>) -> Option<Built> {
        let below = parts.iter().map(|part| part.depth).max().unwrap_or(0);
        let mut parts = parts.into_iter().map(|part| Box::new(part.expr));
        let mut next = || parts.next().expect("a printed form for each canonical form inside");
        let expr = match self {
            Atom::Num(n) => return Some(leaf(Expr::Num(*n))),
            Atom::Const(c) => return Some(leaf(Expr::Const(*c))),
            Atom::Var(name) => return Some(leaf(Expr::Var(name.clone()))),
            Atom::Group(_) => return Some(Built { expr: *next(), depth: below }),
            Atom::Call(f, _) => Expr::Call(*f, next()),
            Atom::Call2(f, ..) => Expr::Call2(*f, next(), next()),
            Atom::Pow(..) => Expr::Bin(BinOp::Pow, next(), next()),
            Atom::Diff(_, var) => Expr::Diff(next(), var.clone()),
            Atom::Integrate { var, .. } => {
                Expr::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() }
            }
        };
        deeper(expr, below)
    }
}
