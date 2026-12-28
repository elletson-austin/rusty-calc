//! Printing a canonical form back to an Expr (C2a).

use super::*;

// ---- printing ---------------------------------------------------------------

/// The most a term's number, and the product of what its groups are multiplied by, may be
/// for `sharing`: so reading the printed term back multiplies numbers no bigger than
/// 10^24, never near i128's edge, and gives exactly the same coefficient.
pub(super) const SHARE_LIMIT: i64 = 1_000_000_000_000;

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
///
/// A number left that's a power of a number raised to something goes into that exponent:
/// 2·2ˣ, the one form of 2^(x + 1) (`merge_positive_power_bases`), prints as `2^(x + 1)`.
/// Not where the exponent is a number: 2·2^(1/3) prints as it is, as 2√2 does (C4).
#[inline(never)]
pub(super) fn sharing(c: &Number, product: &Product) -> (Number, Vec<Option<Canon>>) {
    let (mut left, mut shared) = shared_with_groups(c, product);
    turn_surd_pair(&mut left, product, &mut shared);
    let Number::Exact(q) = &left else { return (left, shared) };
    let sign = q.signum();
    let size = if sign < 0 { -q } else { q.clone() };
    for ((factor, &k), slot) in product.0.iter().zip(&mut shared) {
        if k == 1
            && let Atom::Pow(base, exponent) = factor
            && !exponent.terms.is_empty()
            && let Some(Number::Exact(b)) = base.as_number()
            && let Some(m) = exponent_of(&size, &b)
            && let Some(exponent) = add((**exponent).clone(), number(Number::int(m)))
        {
            *slot = Some(atom(Atom::Pow(base.clone(), Box::new(exponent))));
            return (Number::int(sign.into()), shared);
        }
    }
    (left, shared)
}

/// −(√2 − √6)/4 is printed (√6 − √2)/4: a negative number goes into a sum that is a pair of
/// surds (`is_surd_pair`) to an odd power, so no minus is pulled out of it.
fn turn_surd_pair(c: &mut Number, product: &Product, shared: &mut [Option<Canon>]) {
    if !c.is_negative() {
        return;
    }
    for ((factor, &k), slot) in product.0.iter().zip(shared) {
        let Atom::Group(group) = factor else { continue };
        let sum = slot.as_ref().unwrap_or(group);
        if k % 2 != 0
            && is_surd_pair(sum)
            && let Some(turned) = scale(sum.clone(), &Number::int(-1))
        {
            *slot = Some(turned);
            *c = -c.clone();
            return;
        }
    }
}

/// Whether `s` is a sum of exactly two terms, numbers and roots of numbers only, one positive
/// and one negative: printed with the positive one first (2 − √3).
pub(super) fn is_surd_pair(s: &Canon) -> bool {
    let root = |a: &Atom| match a {
        Atom::Call(Func::Sqrt | Func::Cbrt, u) => u.as_number().is_some(),
        Atom::Pow(base, exponent) => base.as_number().is_some() && exponent.as_number().is_some(),
        Atom::Num(_)
        | Atom::Const(_)
        | Atom::Parity(_)
        | Atom::Var(_)
        | Atom::Call(..)
        | Atom::Call2(..)
        | Atom::Group(_)
        | Atom::Diff(..)
        | Atom::Integrate { .. }
        | Atom::RootSum { .. }
        | Atom::Analysis(..) => false,
    };
    let constant = (!is_zero(&s.constant)).then_some(&s.constant);
    let mut numbers = s.terms.values().chain(constant);
    let (Some(a), Some(b), None) = (numbers.next(), numbers.next(), numbers.next()) else { return false };
    a.is_exact()
        && b.is_exact()
        && a.is_negative() != b.is_negative()
        && s.terms.keys().all(|p| p.0.keys().all(root))
}

/// m ≠ 0, when q is bᵐ (q > 0). One multiplication per bit of q at most: past 1, the
/// numerator of b's powers at least doubles.
pub(super) fn exponent_of(q: &Rational, b: &Rational) -> Option<i64> {
    if b.signum() <= 0 || *b == Rational::ONE {
        return None;
    }
    let above_one = |r: &Rational| if *r < Rational::ONE { r.recip() } else { Some(r.clone()) };
    let (target, step) = (above_one(q)?, above_one(b)?);
    let (mut power, mut m) = (step.clone(), 1);
    while power.numer() < target.numer() {
        power = power.checked_mul(&step)?;
        m += 1;
    }
    let same_side = (*q < Rational::ONE) == (*b < Rational::ONE);
    (power == target).then_some(if same_side { m } else { -m })
}

fn shared_with_groups(c: &Number, product: &Product) -> (Number, Vec<Option<Canon>>) {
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
pub(super) struct Built {
    pub(super) expr: Expr,
    pub(super) depth: usize,
}

pub(super) fn leaf(expr: Expr) -> Built {
    Built { expr, depth: 1 }
}

pub(super) fn deeper(expr: Expr, below: usize) -> Option<Built> {
    (below < MAX_DEPTH).then_some(Built { expr, depth: below + 1 })
}

pub(super) fn join(op: BinOp, a: Built, b: Built) -> Option<Built> {
    let below = a.depth.max(b.depth);
    deeper(Expr::bin(op, a.expr, b.expr), below)
}

/// a · b · c, left to right.
pub(super) fn chain(op: BinOp, parts: Vec<Built>) -> Option<Built> {
    let mut parts = parts.into_iter();
    let first = parts.next().expect("a chain has a part");
    parts.try_fold(first, |acc, part| join(op, acc, part))
}

pub(super) fn sign_op(c: &Number) -> BinOp {
    if c.is_negative() { BinOp::Sub } else { BinOp::Add }
}

/// One term, c times the product (its atoms already printed): its size, or with its sign
/// when `signed` (the first term of a sum, where there's no subtraction to carry it).
pub(super) fn term(c: Number, product: &Product, printed: Vec<Built>, signed: bool) -> Option<Built> {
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
    // i after the radicals of numbers, as a root is written (C4: `sqrt(3)*i`), though
    // constants come before calls in the atoms' order
    let is_radical = |a: &Atom| matches!(a, Atom::Call(Func::Sqrt, u) if u.as_number().is_some());
    let radicals = product.0.keys().filter(|a| is_radical(a)).count();
    let (mut seen, mut held) = (0, None);
    for ((atom, &k), base) in product.0.iter().zip(printed) {
        let factor = power_of(base, k.unsigned_abs())?;
        if radicals > 0 && k > 0 && *atom == Atom::Const(Constant::I) {
            held = Some(factor);
            continue;
        }
        if k > 0 {
            ups.push(factor)
        } else {
            downs.push(factor)
        }
        seen += usize::from(is_radical(atom));
        if seen == radicals {
            ups.extend(held.take());
        }
    }
    ups.extend(held);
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
pub(super) fn power_of(base: Built, k: u64) -> Option<Built> {
    if k == 1 {
        return Some(base);
    }
    let exponent = Number::Exact(Rational::integer(i128::from(k)));
    join(BinOp::Pow, base, leaf(Expr::Num(exponent)))
}

impl Atom {
    /// Prints the canonical forms inside first (the recursion, in a small frame), then the
    /// atom.
    pub(super) fn build(&self) -> Option<Built> {
        let mut parts = Vec::new();
        for inner in self.inside() {
            parts.push(inner.build()?);
        }
        self.assemble(parts)
    }

    pub(super) fn inside(&self) -> Vec<&Canon> {
        match self {
            Atom::Num(_) | Atom::Const(_) | Atom::Parity(_) | Atom::Var(_) => vec![],
            Atom::Call(_, a) | Atom::Group(a) | Atom::Diff(a, _) => vec![a],
            Atom::Call2(_, a, b) | Atom::Pow(a, b) => vec![a, b],
            Atom::Integrate { f, lo, hi, .. } => vec![f, lo, hi],
            Atom::RootSum { poly, body, .. } => vec![poly, body],
            Atom::Analysis(_, parts) => parts.iter().collect(),
        }
    }

    /// The atom, from what's inside it printed (in `inside`'s order).
    #[inline(never)]
    pub(super) fn assemble(&self, parts: Vec<Built>) -> Option<Built> {
        let below = parts.iter().map(|part| part.depth).max().unwrap_or(0);
        if let Atom::Analysis(shape, _) = self {
            return deeper(shape.rebuild(parts.into_iter().map(|part| part.expr).collect()), below);
        }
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
            Atom::Analysis(..) => unreachable!("built above"),
        };
        deeper(expr, below)
    }
}
