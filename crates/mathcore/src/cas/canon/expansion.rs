//! Expanding (C2a): multiplying products of sums out, within a term and work budget.

use super::*;

// ---- expanding (C2a) --------------------------------------------------------

/// The most terms expanding may give, checked before each multiplication of two sums (the
/// product of their sizes), so a huge expansion is refused at once, never a long wait.
pub(crate) const MAX_TERMS: usize = 5_000;
/// The most pairs of terms one expansion multiplies, all multiplications together. A
/// formula holds about 100 terms (`MAX_DEPTH`), and the costliest way to get there,
/// (x + 1)^99 one factor at a time, takes about 10 000; so does a product of two 100-term
/// sums. `meaning` expands every plot it compares, so this keeps a hostile one to a
/// fraction of a second in a debug build.
pub(super) const MAX_WORK: usize = 20_000;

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

    pub(super) fn expanded_within(
        &self,
        depth: Depth,
        work: &mut usize,
    ) -> std::result::Result<Canon, TooBig> {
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
pub(super) enum Depth {
    Everywhere,
    OnTop,
}

impl Atom {
    /// What this atom becomes in an expansion, before its power: a group (its power
    /// positive) expanded, to be multiplied out; anything else with what's inside it
    /// expanded (unless only the top is). A group in a denominator is kept as written.
    pub(super) fn expanded(
        &self,
        k: i64,
        depth: Depth,
        work: &mut usize,
    ) -> std::result::Result<Factor, TooBig> {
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
    pub(super) fn rebuilt(&self, parts: Vec<Canon>) -> std::result::Result<Factor, TooBig> {
        if let Atom::Analysis(shape, _) = self {
            return Ok(Factor::Kept(atom(Atom::Analysis(shape.clone(), parts))));
        }
        let mut parts = parts.into_iter();
        let mut next = || Box::new(parts.next().expect("an expanded form for each canonical form inside"));
        Ok(Factor::Kept(match self {
            Atom::Num(_) | Atom::Const(_) | Atom::Parity(_) | Atom::Var(_) => atom(self.clone()),
            Atom::Group(_) => return Ok(Factor::Sum(*next())),
            // through `call`: an argument can expand to one with an exact value (sin((x + 1)π − xπ))
            Atom::Call(f, _) => call(*f, next()),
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
                power(*base, *exponent).ok_or(TooBig::Number)?
            }
            Atom::Diff(_, var) => atom(Atom::Diff(next(), var.clone())),
            Atom::Integrate { var, .. } => {
                atom(Atom::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() })
            }
            Atom::RootSum { var, .. } => atom(Atom::RootSum { poly: next(), var: var.clone(), body: next() }),
            Atom::Analysis(..) => unreachable!("kept above"),
        }))
    }
}

/// One factor of a term being expanded.
pub(super) enum Factor {
    /// An expanded sum, multiplied out once per power.
    Sum(Canon),
    /// Anything else, raised to its power as a whole.
    Kept(Canon),
}

/// The sum of the terms, each a coefficient times its factors to their powers, multiplied
/// out; plus `constant`.
#[inline(never)]
pub(super) fn multiply_out(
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
                    let f = power(f, number(Number::int(k))).ok_or(TooBig::Number)?;
                    product = times_kept(product, f, work)?;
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
        sum = add(sum, product).ok_or(TooBig::Number)?;
        if term_count(&sum) > MAX_TERMS {
            return Err(TooBig::Terms);
        }
    }
    settle(sum).ok_or(TooBig::Number)
}

/// The terms of a sum, the number among them if it isn't 0.
pub(super) fn term_count(s: &Canon) -> usize {
    s.terms.len() + usize::from(!is_zero(&s.constant))
}

/// a·b with both multiplied out, term by term: refused when that's more pairs of terms
/// than `MAX_TERMS`, or than what's left of the work.
pub(super) fn times(a: &Canon, b: &Canon, work: &mut usize) -> std::result::Result<Canon, TooBig> {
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
            sum = plus_product(sum, c, factors).ok_or(TooBig::Number)?;
        }
    }
    Ok(sum)
}

/// `times` for a factor kept whole. One term times one, which is what every call in a nest
/// comes to, is put together without copying what's inside them.
fn times_kept(a: Canon, b: Canon, work: &mut usize) -> std::result::Result<Canon, TooBig> {
    if term_count(&a) != 1 || term_count(&b) != 1 || *work == 0 {
        return times(&a, &b, work);
    }
    *work -= 1;
    let ((ca, pa), (cb, pb)) = (into_factor(a), into_factor(b));
    let c = Number::fold(BinOp::Mul, &ca, &cb).ok_or(TooBig::Number)?;
    let mut factors = pa.0;
    for (atom, k) in pb.0 {
        add_power(&mut factors, atom, k).ok_or(TooBig::Number)?;
    }
    plus_product(number(Number::int(0)), c, factors).ok_or(TooBig::Number)
}

/// sum + c·(the product of `factors`).
fn plus_product(mut sum: Canon, c: Number, factors: SortedMap<Atom, i64>) -> Option<Canon> {
    if factors.iter().any(|(atom, &k)| reduces(atom, k))
        || unmerged_base(&factors).is_some()
        || may_group(&factors)
    {
        // a number power that may now work out (2^1000·2^-999 is 2), or a power of
        // i or √m that does (i² is −1, √2² is 2): the slow way
        return add(sum, from_term(c, factors)?);
    }
    add_term(&mut sum, Product(factors), c)?;
    Some(sum)
}

/// Whether atom^k in a product is something `from_term` works out: a number's power, or a
/// power other than 1 of i, of √m or of (−1)ⁿ.
pub(super) fn reduces(atom: &Atom, k: i64) -> bool {
    let i = Atom::Const(Constant::I);
    matches!(atom, Atom::Num(_))
        || (k != 1 && (*atom == i || matches!(atom, Atom::Parity(_)) || radical_base(atom).is_some()))
}

/// The terms of a sum with their coefficients, the number as the empty product (when it
/// isn't 0).
pub(super) fn pieces(s: &Canon) -> Vec<(&Product, Number)> {
    static ONE: Product = Product(SortedMap::new());
    let mut pieces: Vec<(&Product, Number)> = s.terms.iter().map(|(p, c)| (p, c.clone())).collect();
    if !is_zero(&s.constant) {
        pieces.push((&ONE, s.constant.clone()));
    }
    pieces
}

/// Adds c·product to `sum` in place (no copies, unlike `add`): what `times` does a million
/// times. An exact 0 coefficient is removed.
pub(super) fn add_term(sum: &mut Canon, product: Product, c: Number) -> Option<()> {
    if product.0.is_empty() {
        sum.constant = Number::fold(BinOp::Add, &sum.constant, &c)?;
        return Some(());
    }
    sum.terms.add(product, c, |x, y| Number::fold(BinOp::Add, x, y), is_zero)
}
