//! Two equations in two unknowns, solved exactly (docs/design/critical-points.md, "Exact
//! critical points"): where p(x, y) = 0 and q(x, y) = 0, for ∇f = 0 (`critical_exact.rs`) and
//! for Lagrange's h = 0 with g = 0 (`constrained_exact.rs`): any two equations in two unknowns.
//!
//! ```text
//! p, q → their numerators, factored: p = g₁·g₂…, q = h₁·h₂…   (a product is 0 where a factor is)
//! for each pair (gᵢ, hⱼ), the points where both are 0:
//!   1. isolation   gᵢ solved for one unknown by `solve_equation` (the other a parameter),
//!                  the roots put in hⱼ, one unknown left, solved again: x³ − 3xy + y³ gives
//!                  x² − y = 0 → y = x², then y² − x → x⁴ − x = 0
//!                  (independent factors, cos x = 0 and cos y = 0, are solved apart: two
//!                  families, in the whole numbers m and k)
//!   2. resultants  both polynomials: the roots of Res_y and of Res_x are all the candidates
//!                  for x and for y, each pair tried exactly in both polynomials
//! ```
//!
//! Can't tell (a `Stop`, O9a) says "no exact method here": the numeric search then answers.
//! That is also what comes of a curve of solutions (a factor in both p and q, a root that makes the other
//! equation vanish for every value of the second unknown), a factor with no formula for its
//! roots, a candidate whose value can't be decided exactly, or work past a limit.
//!
//! A family (`pi/2 + pi*m`) is a whole number's worth of solutions: infinitely many. When a
//! family's solutions are compared with another equation's (the roots of g in h, where both
//! have one unknown) they are tried at the whole numbers 0 up to `FAMILY_SAMPLES`: a check,
//! not a proof, which holds for the periodic functions a family comes from, whose values
//! repeat with a short period in the index.
//!
//! Never numeric (O2). Bounded: at most `MAX_FACTORS` factors each, `MAX_CANDIDATES` pairs of
//! roots in the resultant step, `MAX_STATIONARY_POINTS` points in all.

use std::collections::BTreeMap;

use crate::cas::calculus::{substitute, substitute_all};
use crate::cas::canon::{Canon, expand};
use crate::cas::factor::{factors_of, over_one_denominator};
use crate::cas::isolate::coefficients::is_zero;
use crate::cas::poly::Poly;
use crate::cas::real_roots::real_root_count;
use crate::cas::resultant::resultant_canon;
use crate::cas::simplify::simplify;
use crate::cas::solve::{equation_solutions, unguarded};
use crate::lang::error::MathError;
use crate::lang::expr::{BinOp, Condition, Constant, Expr, Func, free_vars};
use crate::lang::verdict::{CantTell, Methods, Stop, Stopped};

/// The most factors each of p and q may have (so at most the square of it pairs).
pub const MAX_FACTORS: usize = 8;
/// The most candidate points (a root of Res_y by a root of Res_x) tried in one pair.
pub const MAX_CANDIDATES: usize = 64;
/// The most points an answer may have.
pub const MAX_STATIONARY_POINTS: usize = 64;
/// The whole numbers 0 up to this a family is tried at, against another equation.
pub const FAMILY_SAMPLES: i64 = 12;

/// The solutions of p = q = 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Stationary {
    /// (x, y) of each point, exact. A family has a free whole number in it (`m` for x, `k`
    /// for y; names not among the unknowns): infinitely many points.
    pub points: Vec<[Expr; 2]>,
    /// Which methods solved some pair.
    pub methods: Methods,
}

/// The whole-number names a family may use, for x and for y: the first ones that aren't an
/// unknown.
#[must_use]
pub fn index_names(names: [&str; 2]) -> [String; 2] {
    let mut free = ["m", "k", "j", "i", "l", "p", "q"].into_iter().filter(|c| !names.contains(c));
    let mut next = || free.next().expect("seven names, two unknowns").to_string();
    [next(), next()]
}

#[derive(Clone, Copy, PartialEq)]
enum Method {
    Isolation,
    Resultants,
}

struct Unknowns<'a> {
    names: [&'a str; 2],
    indices: [String; 2],
}

/// The points where p = 0 and q = 0, `names` the two unknowns (the only variables). See the
/// module. An error for names that aren't two unknowns, or equations with other variables;
/// can't tell when no exact method answered (an error on the way counts as that too: the
/// method didn't answer).
pub fn solve_stationary(p: &Expr, q: &Expr, names: [&str; 2]) -> Stopped<Stationary> {
    if names[0] == names[1] || names.contains(&"n") {
        return Err(CantTell::outside_scope(
            "stationary points need two different unknowns, neither called n",
        )
        .into());
    }
    for e in [p, q] {
        if free_vars(e).iter().any(|v| !names.contains(&v.as_str())) {
            return Err(MathError::new("stationary points need equations in the two unknowns only").into());
        }
    }
    let unknowns = Unknowns { names, indices: index_names(names) };
    solve_pairs(p, q, &unknowns).map_err(|stop| match stop {
        Stop::Error(e) => CantTell::outside_scope(e.message).into(),
        Stop::CantTell(why) => Stop::CantTell(why),
    })
}

/// `solve_stationary` past its checks of the input.
fn solve_pairs(p: &Expr, q: &Expr, unknowns: &Unknowns<'_>) -> Stopped<Stationary> {
    let (fp, fq) = (factors(p)?, factors(q)?);
    let mut out = Stationary { points: Vec::new(), methods: Methods::default() };
    for g in &fp {
        for h in &fq {
            if g == h {
                return Err(
                    CantTell::outside_scope("a factor of both equations: a curve of solutions").into()
                );
            }
            let (points, method) = solve_pair(g, h, unknowns)?;
            match method {
                Method::Isolation => out.methods.isolation = true,
                Method::Resultants => out.methods.resultants = true,
            }
            for point in points {
                if !out.points.contains(&point) {
                    out.points.push(point);
                }
            }
            if out.points.len() > MAX_STATIONARY_POINTS {
                return Err(CantTell::too_costly("too many points to list").into());
            }
        }
    }
    Ok(out)
}

fn too_big() -> Stop {
    CantTell::too_costly("the numbers got too big").into()
}

/// The irreducible factors of `e`'s numerator that can be 0 (none that are a number, and not
/// e^u): their product's zeros are `e`'s. An error when `e` is 0 everywhere (a curve), more than
/// `MAX_FACTORS`, or isn't exact.
fn factors(e: &Expr) -> Stopped<Vec<Expr>> {
    let canon = Canon::of(e).ok_or_else(too_big)?;
    let (top, _) = over_one_denominator(&canon).ok_or_else(too_big)?;
    if top.term_views().iter().any(|(n, _)| !n.is_exact()) {
        return Err(CantTell::outside_scope("exact critical points need exact numbers").into());
    }
    if is_zero(&top) {
        return Err(CantTell::outside_scope("an equation that holds everywhere: a curve of solutions").into());
    }
    let mut found = Vec::new();
    for factor in factors_of(&top).ok_or_else(too_big)? {
        let expr = factor.to_expr().ok_or_else(too_big)?;
        if !free_vars(&expr).is_empty() && !never_zero(&expr) {
            found.push(expr);
        }
    }
    if found.len() > MAX_FACTORS {
        return Err(CantTell::too_costly("too many factors to solve exactly").into());
    }
    Ok(found)
}

/// e^u, which is 0 nowhere.
fn never_zero(e: &Expr) -> bool {
    matches!(e, Expr::Call(Func::Exp, _))
        || matches!(e, Expr::Bin(BinOp::Pow, base, _) if **base == Expr::Const(Constant::E))
}

fn mentions_var(e: &Expr, v: &str) -> bool {
    free_vars(e).contains(v)
}

/// The points where g = h = 0, and how they were found.
fn solve_pair(g: &Expr, h: &Expr, u: &Unknowns<'_>) -> Stopped<(Vec<[Expr; 2]>, Method)> {
    let [x, y] = u.names;
    let in_x_only = |e: &Expr| !mentions_var(e, y);
    let in_y_only = |e: &Expr| !mentions_var(e, x);
    // two unknowns apart: g(x) = 0 and h(y) = 0, or the other way round
    for (a, b) in [(g, h), (h, g)] {
        if in_x_only(a) && in_y_only(b) {
            let xs = solve_one(a, x, &u.indices[0])?;
            let ys = solve_one(b, y, &u.indices[1])?;
            let points = xs.iter().flat_map(|px| ys.iter().map(move |py| [px.clone(), py.clone()])).collect();
            return Ok((points, Method::Isolation));
        }
    }
    // both in one unknown: a common root would make the other free, a curve
    if (in_x_only(g) && in_x_only(h)) || (in_y_only(g) && in_y_only(h)) {
        let side = usize::from(in_y_only(g));
        no_common_root(g, h, u.names[side], &u.indices[side])?;
        return Ok((Vec::new(), Method::Isolation));
    }
    if let Some(points) = by_isolation(g, h, u)? {
        return Ok((points, Method::Isolation));
    }
    Ok((by_resultants(g, h, u)?, Method::Resultants))
}

/// The roots of `e` in `v`, exact, as expressions (a family in the whole number `index`).
/// An error when `e` isn't solved completely and plainly: a factor left unsolved, every
/// value a solution, or a root that holds only under conditions.
fn solve_one(e: &Expr, v: &str, index: &str) -> Stopped<Vec<Expr>> {
    let solved = equation_solutions(e, &Expr::int(0), v)?;
    if solved.everything.is_some() {
        return Err(CantTell::outside_scope("every value is a root").into());
    }
    // a factor with no formula is harmless when it has no real root (Sturm: x⁴ + 1)
    let atom = Canon::of(&Expr::var(v)).ok_or_else(too_big)?;
    for factor in &solved.unsolved {
        let poly = Canon::of(factor).and_then(|c| Poly::of(&c, &atom));
        if poly.and_then(|p| real_root_count(&p)) != Some(0) {
            return Err(CantTell::outside_scope("a factor with no exact roots").into());
        }
    }
    let mut roots = Vec::new();
    for root in solved.roots {
        if matches!(root, Expr::Guarded(..)) {
            return Err(CantTell::outside_scope("a root that holds under conditions").into());
        }
        roots.push(root);
    }
    let whole = [Condition::Integer(Expr::var("n"))];
    for family in solved.families {
        let (value, conditions) = unguarded(family);
        if conditions != whole {
            return Err(CantTell::outside_scope("a family that holds under conditions").into());
        }
        roots.push(substitute(&value, "n", &Expr::var(index))?);
    }
    Ok(roots)
}

/// Whether `e` (no variables) is 0: `Some(true)`, nonzero `Some(false)`, or not decided.
fn is_zero_exactly(e: &Expr) -> Stopped<Option<bool>> {
    let simple = simplify(&expand(e)?).expr;
    if simple == Expr::int(0) {
        return Ok(Some(true));
    }
    Ok(Canon::of(&simple).and_then(|c| c.exact_sign()).map(std::cmp::Ordering::is_eq))
}

/// Ok when g and h (both in `v` alone) have no root in common; an error when they do (the
/// other unknown is then free) or it can't be told.
fn no_common_root(g: &Expr, h: &Expr, v: &str, index: &str) -> Stopped<()> {
    for root in solve_one(g, v, index)? {
        let at_root = substitute(h, v, &root)?;
        let tried: Vec<Expr> = if mentions_var(&root, index) {
            (0..FAMILY_SAMPLES)
                .map(|k| substitute(&at_root, index, &Expr::int(k)))
                .collect::<Result<_, MathError>>()?
        } else {
            vec![at_root]
        };
        for value in tried {
            if is_zero_exactly(&value)? != Some(false) {
                return Err(
                    CantTell::outside_scope("a root of both: a curve of solutions, or undecided").into()
                );
            }
        }
    }
    Ok(())
}

/// Isolation: one of g, h solved for one unknown (the other a parameter), the roots put in
/// the other, which is then in one unknown. `None` when no order of the four works.
fn by_isolation(g: &Expr, h: &Expr, u: &Unknowns<'_>) -> Stopped<Option<Vec<[Expr; 2]>>> {
    for (a, b) in [(g, h), (h, g)] {
        for (side, v) in u.names.iter().enumerate() {
            if !mentions_var(a, v) {
                continue;
            }
            if let Ok(points) = isolate_in(a, b, side, u) {
                return Ok(Some(points));
            }
        }
    }
    Ok(None)
}

/// `a` solved for the unknown `side` (0 is x), its roots put in `b`, which is solved for
/// the other unknown.
fn isolate_in(a: &Expr, b: &Expr, side: usize, u: &Unknowns<'_>) -> Stopped<Vec<[Expr; 2]>> {
    let (v, w) = (u.names[side], u.names[1 - side]);
    let solved = equation_solutions(a, &Expr::int(0), v)?;
    if solved.everything.is_some() || !solved.unsolved.is_empty() || !solved.families.is_empty() {
        return Err(CantTell::outside_scope("no plain roots").into());
    }
    let mut points = Vec::new();
    for root in solved.roots {
        if matches!(root, Expr::Guarded(..)) {
            return Err(CantTell::outside_scope("a root that holds under conditions").into());
        }
        let in_w = simplify(&substitute(b, v, &root)?).expr;
        if !mentions_var(&in_w, w) {
            // b doesn't depend on w there: 0 for every w is a curve, nonzero no point
            match is_zero_exactly(&in_w)? {
                Some(false) => continue,
                Some(true) | None => {
                    return Err(CantTell::outside_scope("a curve of solutions, or undecided").into());
                }
            }
        }
        for value in solve_one(&in_w, w, &u.indices[1 - side])? {
            let own = simplify(&substitute(&root, w, &value)?).expr;
            points.push(if side == 0 { [own, value] } else { [value, own] });
        }
    }
    Ok(points)
}

/// `top` as a polynomial in the two unknowns: multiplied out, a whole-number power of each
/// atom, no function of them.
fn polynomial(e: &Expr, names: [&str; 2]) -> Stopped<Canon> {
    let top = Canon::of(e).ok_or_else(too_big)?.expanded_on_top().map_err(|_| too_big())?;
    for (_, factors) in top.term_views() {
        for (atom, k) in factors {
            let own = atom.to_expr().ok_or_else(too_big)?;
            let named = names.iter().any(|n| own == Expr::var(n));
            if !named || k <= 0 {
                return Err(CantTell::outside_scope("resultants need polynomials in the two unknowns").into());
            }
        }
    }
    Ok(top)
}

/// Resultants: the candidates are the roots of Res_y(g, h) (for x) and of Res_x(g, h) (for
/// y), every pair tried exactly in g and h.
fn by_resultants(g: &Expr, h: &Expr, u: &Unknowns<'_>) -> Stopped<Vec<[Expr; 2]>> {
    let [x, y] = u.names;
    let (gc, hc) = (polynomial(g, u.names)?, polynomial(h, u.names)?);
    let atom = |v: &str| Canon::of(&Expr::var(v)).ok_or_else(too_big);
    let (rx, ry) = (
        resultant_canon(&gc, &hc, &atom(y)?, y)?, // the polynomial in x
        resultant_canon(&gc, &hc, &atom(x)?, x)?, // the polynomial in y
    );
    if is_zero(&rx) || is_zero(&ry) {
        return Err(CantTell::outside_scope("the resultant is 0: a curve of solutions").into());
    }
    let roots = |r: &Canon, v: &str, index: &str| -> Stopped<Vec<Expr>> {
        let e = r.to_expr().ok_or_else(too_big)?;
        if free_vars(&e).is_empty() {
            return Ok(Vec::new()); // a nonzero number
        }
        solve_one(&e, v, index)
    };
    let (xs, ys) = (roots(&rx, x, &u.indices[0])?, roots(&ry, y, &u.indices[1])?);
    if xs.len() * ys.len() > MAX_CANDIDATES {
        return Err(CantTell::too_costly("too many candidate points").into());
    }
    let mut points = Vec::new();
    for px in &xs {
        for py in &ys {
            let at: BTreeMap<String, Expr> =
                [(x.to_string(), px.clone()), (y.to_string(), py.clone())].into_iter().collect();
            let mut both = true;
            for e in [g, h] {
                match is_zero_exactly(&substitute_all(e, &at)?)? {
                    Some(true) => {}
                    Some(false) => both = false,
                    None => {
                        return Err(CantTell::outside_scope("a candidate point that can't be decided").into());
                    }
                }
            }
            if both {
                points.push([px.clone(), py.clone()]);
            }
        }
    }
    Ok(points)
}
