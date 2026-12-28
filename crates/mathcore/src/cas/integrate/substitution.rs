//! What u-substitution works with: which u to try, and an integrand written in it.

use super::*;

impl Integrator {
    /// Derivative-divides: for a subexpression u, if the integrand over u′ is a function of
    /// u alone, integrate that in u and put u back.
    pub(super) fn substitution(&mut self, whole: &Expr, x: &str) -> Option<(Expr, Step)> {
        let mut taken = free_vars(whole);
        taken.insert(x.to_string());
        let t = fresh_name(&taken).ok()?;
        for u in candidates(whole, x).into_iter().take(MAX_SUBSTITUTIONS) {
            let du = diff(&u, x).ok()?;
            if matches!(&du, Expr::Num(n) if n.is_int(0)) {
                continue;
            }
            let cost = size(whole) + size(&du);
            let Some(left) = self.substitution_work.checked_sub(cost) else {
                if vanishes_somewhere(&du) {
                    continue;
                }
                return None;
            };
            self.substitution_work = left;
            // a root is named t before simplifying: its square would simplify to what's
            // under it, which is no longer written in u
            let name = Expr::Var(t.clone());
            let (top, bottom) = if is_root(&u) {
                (replace(whole, &u, &name), replace(&du, &u, &name))
            } else {
                (whole.clone(), du.clone())
            };
            let over = simplify(&Expr::bin(BinOp::Div, top, bottom)).expr;
            let Some(in_t) = written_in(&over, &u, &du, &name, x) else { continue };
            // never divide by a u′ that's 0, everywhere or on an interval. Asked only of a u
            // that would be used: it simplifies u′ once more, which is as dear as the try
            if vanishes_somewhere(&du) {
                self.substitution_work += cost;
                continue;
            }
            let Some(found) = self.integrate_or_risch(&in_t, t.as_str()) else { continue };
            let back = substitute(&found, t.as_str(), &u).ok()?;
            return Some((back, Step::Substitution { u }));
        }
        None
    }
}

/// Subexpressions of `e` that depend on x and aren't x, as u-substitution's candidates:
/// arguments of functions, bases and exponents of powers, and whole sums; after those,
/// powers of a constant (u = 2ˣ in 1/((2ˣ)² + 1), where a canonical form has 2^(2x)). Not of
/// e: those are the Risch algorithm's, which refuses the others (ln 2 isn't rational).
pub(super) fn candidates(e: &Expr, x: &str) -> Vec<Expr> {
    let mut found = Vec::new();
    collect_candidates(e, x, &mut found);
    collect_exponentials(e, x, &mut found);
    found
}

fn collect_exponentials(e: &Expr, x: &str, found: &mut Vec<Expr>) {
    let e_itself = |b: &Expr| *b == Expr::Const(Constant::E);
    if matches!(e, Expr::Bin(BinOp::Pow, b, v) if !depends_on(b, x) && !e_itself(b) && depends_on(v, x))
        && !found.contains(e)
    {
        found.push(e.clone());
    }
    for child in children(e) {
        collect_exponentials(child, x, found);
    }
}

/// Bounded by the tree (at most `MAX_DEPTH` deep).
fn collect_candidates(e: &Expr, x: &str, found: &mut Vec<Expr>) {
    let mut push = |u: &Expr| {
        if depends_on(u, x) && *u != var(x) && linear(u, x).is_none() && !found.contains(u) {
            found.push(u.clone());
        }
    };
    match e {
        // the call itself (u = ln x in ln(x)/x) and its argument (u = x² in cos(x²))
        Expr::Call(_, u) => {
            push(e);
            push(u);
        }
        Expr::Bin(BinOp::Pow, base, exponent) => {
            push(base);
            push(exponent);
        }
        Expr::Bin(BinOp::Add | BinOp::Sub, ..) => push(e),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(BinOp::Mul | BinOp::Div, ..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {}
    }
    for child in children(e) {
        collect_candidates(child, x, found);
    }
}

/// The most arguments of |g| and sign g a u′ may have: each doubles the cases read.
const MAX_SIGNS: usize = 3;

/// Whether u′ may be 0 all over some interval, so that nothing can be divided by it: it is
/// 0 (under a guard or not: floor's is `0 {t not in Z}`), has a step function or cases in
/// it (t·floor(t)'s is floor(t)), or is 0 where each g of its |g| and sign g has one sign
/// (|t| + t's is sign t + 1).
pub(super) fn vanishes_somewhere(du: &Expr) -> bool {
    let du = match du {
        Expr::Guarded(value, _) => value,
        other => other,
    };
    let mut signs = Vec::new();
    if !sign_arguments(du, &mut signs) || signs.len() > MAX_SIGNS {
        return true;
    }
    (0..1_u32 << signs.len()).any(|case| {
        let mut at = du.clone();
        for (k, g) in signs.iter().enumerate() {
            let s = if case >> k & 1 == 0 { 1 } else { -1 };
            at = replace(&at, &Expr::call(Func::Sign, g.clone()), &Expr::int(s));
            at = replace(&at, &Expr::call(Func::Abs, g.clone()), &mul(Expr::int(s), g.clone()));
        }
        matches!(&simplify(&at).expr, Expr::Num(n) if n.is_int(0))
    })
}

/// The g of each |g| and sign g in `e`; false when `e` has floor, ceil or cases.
fn sign_arguments(e: &Expr, found: &mut Vec<Expr>) -> bool {
    match e {
        Expr::Call(Func::Floor | Func::Ceil, _) | Expr::Piecewise { .. } => return false,
        Expr::Call(Func::Sign | Func::Abs, g) if !found.contains(g) => found.push((**g).clone()),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Guarded(..) => {}
    }
    children(e).into_iter().all(|c| sign_arguments(c, found))
}

/// `e` with every subtree equal to `target` replaced by `with`.
pub(super) fn replace(e: &Expr, target: &Expr, with: &Expr) -> Expr {
    if e == target {
        return with.clone();
    }
    let children = children(e);
    if children.is_empty() {
        return e.clone();
    }
    e.with_children(children.into_iter().map(|c| replace(c, target, with)).collect())
}

/// `e` written in `t` for u: where u itself is written, and where that leaves an x, what u
/// says about the rest (`InU`). A canonical form has 1/eˣ as `e^(-x)`, 2·2ˣ as `2^(x + 1)`
/// and x + √2/2 as `(2*x + sqrt(2))/2`: none of them has the u it's made of written in it.
/// `None` when an x is left over.
pub(super) fn written_in(e: &Expr, u: &Expr, du: &Expr, t: &Expr, x: &str) -> Option<Expr> {
    let replaced = replace(e, u, t);
    if !depends_on(&replaced, x) {
        return Some(replaced);
    }
    let found = InU { u, du, t, x, factor: factor_in(u, x) }.rewritten(&replaced)?;
    let found = simplify(&found).expr;
    // x scaled or shifted is still x: only where the integrand is no bigger for it, or
    // u = c·x in xˣ would be scaled again by the next u
    let settles = depends_on(du, x) || size(&found) <= size(e);
    (settles && !depends_on(&found, x)).then_some(found)
}

struct InU<'a> {
    u: &'a Expr,
    /// u′ in x.
    du: &'a Expr,
    t: &'a Expr,
    x: &'a str,
    /// g and c, when u is c·g with x in g.
    factor: Option<(&'a Expr, Expr)>,
}

impl InU<'_> {
    /// A sum q·u + d (d without x) as q·t + d, and with u = c·g, g as t/c and, when g is a
    /// power bᵛ of a constant, b^(k·v + d) as (t/c)ᵏ·bᵈ for a whole k. `None` at the first x
    /// that stays, unless an x in c can still cancel it.
    fn rewritten(&self, e: &Expr) -> Option<Expr> {
        if !depends_on(e, self.x) {
            return Some(e.clone());
        }
        let is_sum = |e: &Expr| matches!(e, Expr::Bin(BinOp::Add | BinOp::Sub, ..));
        if is_sum(e)
            && is_sum(self.u)
            && let Some((q, d)) = self.multiple(e, self.u, self.du)
            // (u = x − y in e^(x + y) would be shifted back next, no bigger each time)
            && (depends_on(self.du, self.x) || d == Expr::int(0))
        {
            return Some(add(mul(q, self.t.clone()), d));
        }
        if let Some((g, c)) = &self.factor {
            let of_t = || div(self.t.clone(), c.clone());
            if e == *g {
                return Some(of_t());
            }
            if let (Expr::Bin(BinOp::Pow, b, v), Expr::Bin(BinOp::Pow, base, w)) = (g, e)
                && b == base
                && !depends_on(b, self.x)
                && let Ok(slope) = diff(v, self.x)
                && let Some((k, d)) = self.multiple(w, v, &slope)
                && matches!(&k, Expr::Num(k) if k.exact_integer().is_some())
            {
                return Some(mul(Expr::bin(BinOp::Pow, of_t(), k), Expr::bin(BinOp::Pow, (**b).clone(), d)));
            }
        }
        if matches!(e, Expr::Var(_)) {
            let may_cancel = self.factor.as_ref().is_some_and(|(_, c)| depends_on(c, self.x));
            return may_cancel.then(|| e.clone());
        }
        let parts: Option<Vec<Expr>> = children(e).into_iter().map(|child| self.rewritten(child)).collect();
        Some(e.with_children(parts?))
    }

    /// q ≠ 0 a number and d without x, when `w` is q·v + d; `dv` is v′.
    fn multiple(&self, w: &Expr, v: &Expr, dv: &Expr) -> Option<(Expr, Expr)> {
        let q = simplify(&div(diff(w, self.x).ok()?, dv.clone())).expr;
        if !matches!(&q, Expr::Num(n) if n.is_exact() && !n.is_int(0)) {
            return None;
        }
        let d = simplify(&Expr::bin(BinOp::Sub, w.clone(), mul(q.clone(), v.clone()))).expr;
        (!depends_on(&d, self.x)).then_some((q, d))
    }
}

/// A factor g of `u` with x in it, a power of a constant if there is one, and u/g.
fn factor_in<'a>(u: &'a Expr, x: &str) -> Option<(&'a Expr, Expr)> {
    let mut factors = Vec::new();
    collect_factors(u, &mut factors);
    factors.retain(|g| depends_on(g, x));
    let exponential = |g: &&Expr| matches!(g, Expr::Bin(BinOp::Pow, b, _) if !depends_on(b, x));
    let g = factors.iter().copied().find(exponential).or(factors.first().copied())?;
    let rest = simplify(&div(u.clone(), g.clone())).expr;
    (*g != *u || exponential(&g)).then_some((g, rest))
}

fn collect_factors<'a>(e: &'a Expr, found: &mut Vec<&'a Expr>) {
    if let Expr::Bin(BinOp::Mul | BinOp::Div, a, b) = e {
        collect_factors(a, found);
        collect_factors(b, found);
    } else if let Expr::Neg(a) = e {
        collect_factors(a, found);
    } else {
        found.push(e);
    }
}
