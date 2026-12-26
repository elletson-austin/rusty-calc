//! Equations in two unknowns (or three: `solve_stationary3`, below), solved exactly (docs/design/critical-points.md, "Exact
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
//! Three unknowns (up to four equations: ∇f = 0 in space, F = 0 of three rates, Lagrange's
//! three cross products with the constraint): a factor is taken from each equation, one
//! equation of the case is solved for one unknown, and what is left is in two unknowns,
//! solved as above with the remaining equations checked at its points. At most `MAX_CASES`
//! cases, and `MAX_STATIONARY_POINTS` points. No resultants in three unknowns: a case where
//! no equation has roots that hold unconditionally is can't tell.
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
use crate::cas::simplify::{decided, simplify};
use crate::cas::solve::{equation_solutions, unguarded};
use crate::lang::error::MathError;
use crate::lang::expr::{BinOp, Condition, Expr, free_vars};
use crate::lang::verdict::{CantTell, Methods, Reason, Stop, Stopped};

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
                add_point(&mut out.points, point)?;
            }
            if out.points.len() > MAX_STATIONARY_POINTS {
                return Err(CantTell::too_costly("too many points to list").into());
            }
        }
    }
    Ok(out)
}

/// `point` added to `points` unless it is there already. Two different factors can cross
/// at one point and find it in two forms, which a list must not show twice: nothing says a
/// cosine from the cubic formula (C4m) and a polynomial in it are one number. So a point
/// that can't be told from one already listed (no coordinate proven different, not all
/// proven equal) is can't tell. Families aren't compared: their forms are all there is.
fn add_point<const N: usize>(points: &mut Vec<[Expr; N]>, point: [Expr; N]) -> Stopped<()> {
    if points.contains(&point) {
        return Ok(());
    }
    let number = |p: &[Expr; N]| p.iter().all(|e| free_vars(e).is_empty());
    if number(&point) {
        for other in points.iter().filter(|p| number(p)) {
            let apart: Vec<Option<bool>> = point
                .iter()
                .zip(other)
                .map(|(a, b)| {
                    if a == b {
                        return Some(false);
                    }
                    decided(&Condition::NonZero(Expr::bin(BinOp::Sub, a.clone(), b.clone())))
                })
                .collect();
            if apart.contains(&Some(true)) {
                continue;
            }
            if apart.iter().all(|a| *a == Some(false)) {
                return Ok(());
            }
            return Err(CantTell::outside_scope("two points that may be one").into());
        }
    }
    points.push(point);
    Ok(())
}

fn too_big() -> Stop {
    CantTell::too_costly("the numbers got too big").into()
}

/// The irreducible factors of `e`'s numerator that can be 0 (none that are a number, and not
/// a power that is 0 nowhere, e^u): their product's zeros are `e`'s. An error when `e` is 0
/// everywhere (a curve), more than `MAX_FACTORS`, or isn't exact.
fn factors(e: &Expr) -> Stopped<Vec<Expr>> {
    factors_unless_zero(e)?.ok_or_else(|| {
        CantTell::outside_scope("an equation that holds everywhere: a curve of solutions").into()
    })
}

/// `factors`, `None` when `e` is 0 everywhere.
fn factors_unless_zero(e: &Expr) -> Stopped<Option<Vec<Expr>>> {
    let canon = Canon::of(e).ok_or_else(too_big)?;
    let (top, _) = over_one_denominator(&canon).ok_or_else(too_big)?;
    if top.term_views().iter().any(|(n, _)| !n.is_exact()) {
        return Err(CantTell::outside_scope("exact critical points need exact numbers").into());
    }
    if is_zero(&top) {
        return Ok(None);
    }
    let mut found = Vec::new();
    for factor in factors_of(&top).ok_or_else(too_big)? {
        let expr = factor.to_expr().ok_or_else(too_big)?;
        if !free_vars(&expr).is_empty() && !factor.is_never_zero() {
            found.push(expr);
        }
    }
    if found.len() > MAX_FACTORS {
        return Err(CantTell::too_costly("too many factors to solve exactly").into());
    }
    Ok(Some(found))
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
            // Two different failures, so two different reasons (as `holds_at` below):
            // a proven shared root is a curve, honestly `OutsideScope`; a zero test
            // nothing can settle is §4.4's finer reason, not the same thing as "unbuilt".
            match is_zero_exactly(&value)? {
                Some(false) => {}
                Some(true) => {
                    return Err(CantTell::outside_scope("a root of both: a curve of solutions").into());
                }
                None => return Err(CantTell::cannot_decide_zero(&value).into()),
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
    let mut points = Vec::new();
    for root in plain_roots(a, v)? {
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
                let value = substitute_all(e, &at)?;
                match is_zero_exactly(&value)? {
                    Some(true) => {}
                    Some(false) => both = false,
                    // A candidate point stands or falls on whether the equation is 0
                    // there: the reason is that zero test's (§4.4).
                    None => return Err(CantTell::cannot_decide_zero(&value).into()),
                }
            }
            if both {
                points.push([px.clone(), py.clone()]);
            }
        }
    }
    Ok(points)
}

// --- Three unknowns ---

/// The most equations a three-unknown system may have (Lagrange's three cross products and
/// the constraint).
pub const MAX_EQUATIONS: usize = 4;
/// The most cases (a factor chosen from each equation) tried at one level.
pub const MAX_CASES: usize = 64;

/// The solutions of equations in three unknowns, as `Stationary` is for two.
#[derive(Debug, Clone, PartialEq)]
pub struct Stationary3 {
    /// (x, y, z) of each point, exact; families have their whole numbers in them.
    pub points: Vec<[Expr; 3]>,
    /// Which methods solved some case.
    pub methods: Methods,
}

/// The whole-number names a family may use, for x, y and z.
#[must_use]
pub fn index_names3(names: [&str; 3]) -> [String; 3] {
    let mut free = ["m", "k", "j", "l", "p", "q", "r"].into_iter().filter(|c| !names.contains(c));
    let mut next = || free.next().expect("seven names, three unknowns").to_string();
    [next(), next(), next()]
}

/// The points where every one of `equations` (each read as `e = 0`; at most
/// `MAX_EQUATIONS`) holds, in three unknowns. A product is 0 where a factor is, so a factor
/// is taken from each equation; in each such case one equation is solved for one unknown
/// (roots that hold under no conditions only), the roots put in the others, and what is left
/// is in two unknowns: a pair of them is solved as `solve_stationary` does, the rest
/// checked at its points. An equation that holds everywhere (h = 0 identically) is dropped.
/// Errors and can't tells as for `solve_stationary`.
pub fn solve_stationary3(equations: &[Expr], names: [&str; 3]) -> Stopped<Stationary3> {
    let [x, y, z] = names;
    if x == y || y == z || x == z || names.contains(&"n") {
        return Err(CantTell::outside_scope(
            "stationary points need three different unknowns, none called n",
        )
        .into());
    }
    if equations.len() > MAX_EQUATIONS {
        return Err(CantTell::too_costly("too many equations to solve exactly").into());
    }
    for e in equations {
        if free_vars(e).iter().any(|v| !names.contains(&v.as_str())) {
            return Err(MathError::new("stationary points need equations in the three unknowns only").into());
        }
    }
    solve_triples(equations, names).map_err(|stop| match stop {
        Stop::Error(e) => CantTell::outside_scope(e.message).into(),
        Stop::CantTell(why) => Stop::CantTell(why),
    })
}

/// `solve_stationary3` past its checks of the input.
fn solve_triples(equations: &[Expr], names: [&str; 3]) -> Stopped<Stationary3> {
    let indices = index_names3(names);
    let mut methods = Methods::default();
    let mut points: Vec<[Expr; 3]> = Vec::new();
    for case in cases(equations)? {
        for point in solve_case3(&case, names, &indices, &mut methods)? {
            add_point(&mut points, point)?;
        }
        if points.len() > MAX_STATIONARY_POINTS {
            return Err(CantTell::too_costly("too many points to list").into());
        }
    }
    Ok(Stationary3 { points, methods })
}

/// The cases of a system: one factor from each equation, no factor twice in a case and no
/// case twice. No case at all when an equation holds nowhere; an equation that holds
/// everywhere takes no part.
fn cases(equations: &[Expr]) -> Stopped<Vec<Vec<Expr>>> {
    let mut cases: Vec<Vec<Expr>> = vec![Vec::new()];
    for e in equations {
        let factors = if free_vars(e).is_empty() {
            match is_zero_exactly(e)? {
                Some(true) => continue,
                Some(false) => return Ok(Vec::new()),
                None => return Err(CantTell::cannot_decide_zero(e).into()),
            }
        } else {
            match factors_unless_zero(e)? {
                Some(factors) => factors,
                None => continue,
            }
        };
        let mut next: Vec<Vec<Expr>> = Vec::new();
        for case in &cases {
            for factor in &factors {
                let mut with = case.clone();
                if !with.contains(factor) {
                    with.push(factor.clone());
                }
                if !next.contains(&with) {
                    next.push(with);
                }
                if next.len() > MAX_CASES {
                    return Err(CantTell::too_costly("too many cases to solve exactly").into());
                }
            }
        }
        cases = next;
    }
    Ok(cases)
}

/// Whether an equation of the case in one unknown has no real root at all: the case holds
/// nowhere.
fn holds_nowhere(case: &[Expr], names: &[&str], index: &str) -> bool {
    case.iter().any(|e| {
        let vars = free_vars(e);
        let mine: Vec<&&str> = names.iter().filter(|v| vars.contains(**v)).collect();
        matches!(mine[..], [v] if solve_one(e, v, index).is_ok_and(|roots| roots.is_empty()))
    })
}

/// Keeps a too-costly reason over the others: what to say when no way of solving worked.
fn worse(kept: Option<Stop>, new: Stop) -> Option<Stop> {
    let too_costly = |s: &Stop| matches!(s, Stop::CantTell(why) if why.reason == Reason::TooCostly);
    match kept {
        Some(old) if too_costly(&old) || !too_costly(&new) => Some(old),
        Some(_) | None => Some(new),
    }
}

/// The points of one case (irreducible equations, no two the same) in three unknowns.
fn solve_case3(
    case: &[Expr],
    names: [&str; 3],
    indices: &[String; 3],
    methods: &mut Methods,
) -> Stopped<Vec<[Expr; 3]>> {
    if holds_nowhere(case, &names, &indices[0]) {
        return Ok(Vec::new());
    }
    if case.len() < 3 {
        return Err(CantTell::outside_scope("fewer equations than unknowns: a curve of solutions").into());
    }
    // the equations in fewest unknowns first
    let unknowns_in = |e: &Expr| names.iter().filter(|v| mentions_var(e, v)).count();
    let mut order: Vec<usize> = (0..case.len()).collect();
    order.sort_by_key(|&i| unknowns_in(&case[i]));
    let mut why = None;
    for at in order {
        for (side, v) in names.iter().enumerate() {
            if !mentions_var(&case[at], v) {
                continue;
            }
            let mut tried = *methods;
            match isolate_of_three(case, at, side, names, indices, &mut tried) {
                Ok(points) => {
                    *methods = tried;
                    methods.isolation = true;
                    return Ok(points);
                }
                Err(stop) => why = worse(why, stop),
            }
        }
    }
    Err(why.unwrap_or_else(|| CantTell::outside_scope("no equation solves for an unknown").into()))
}

/// `case[at]` solved for the unknown `side`, its roots put in the others, which are then in
/// the other two unknowns.
fn isolate_of_three(
    case: &[Expr],
    at: usize,
    side: usize,
    names: [&str; 3],
    indices: &[String; 3],
    methods: &mut Methods,
) -> Stopped<Vec<[Expr; 3]>> {
    let v = names[side];
    let others: Vec<usize> = (0..3).filter(|&i| i != side).collect();
    let pair = Unknowns {
        names: [names[others[0]], names[others[1]]],
        indices: [indices[others[0]].clone(), indices[others[1]].clone()],
    };
    let a = &case[at];
    // in v alone the roots are numbers (or families); else they must hold unconditionally
    let alone = !pair.names.iter().any(|w| mentions_var(a, w));
    let roots = if alone { solve_one(a, v, &indices[side])? } else { plain_roots(a, v)? };
    let mut points = Vec::new();
    for root in roots {
        let family = mentions_var(&root, &indices[side]);
        let mut rest = Vec::new();
        for (i, e) in case.iter().enumerate() {
            if i == at {
                continue;
            }
            if mentions_var(e, v) {
                if family {
                    return Err(CantTell::outside_scope("a family of roots inside another equation").into());
                }
                rest.push(simplify(&substitute(e, v, &root)?).expr);
            } else {
                rest.push(e.clone());
            }
        }
        for [first, second] in solve_reduced(&rest, &pair, methods)? {
            let values: BTreeMap<String, Expr> =
                [(pair.names[0].to_string(), first.clone()), (pair.names[1].to_string(), second.clone())]
                    .into_iter()
                    .collect();
            let own = if pair.names.iter().any(|w| mentions_var(&root, w)) {
                simplify(&substitute_all(&root, &values)?).expr
            } else {
                root.clone()
            };
            let mut point = [own.clone(), own.clone(), own];
            point[others[0]] = first;
            point[others[1]] = second;
            points.push(point);
            if points.len() > MAX_STATIONARY_POINTS {
                return Err(CantTell::too_costly("too many points to list").into());
            }
        }
    }
    Ok(points)
}

/// Any number of equations in two unknowns: a pair of each case solved, the others checked at
/// its points.
fn solve_reduced(equations: &[Expr], u: &Unknowns<'_>, methods: &mut Methods) -> Stopped<Vec<[Expr; 2]>> {
    let mut points: Vec<[Expr; 2]> = Vec::new();
    for case in cases(equations)? {
        if holds_nowhere(&case, &u.names, &u.indices[0]) {
            continue;
        }
        if case.len() < 2 {
            return Err(CantTell::outside_scope("fewer equations than unknowns: a curve of solutions").into());
        }
        let mut solved = None;
        let mut why = None;
        'pairs: for i in 0..case.len() {
            for j in i + 1..case.len() {
                match solve_pair(&case[i], &case[j], u) {
                    Ok((found, method)) => {
                        solved = Some((found, method, i, j));
                        break 'pairs;
                    }
                    Err(stop) => why = worse(why, stop),
                }
            }
        }
        let Some((found, method, i, j)) = solved else {
            return Err(why.unwrap_or_else(|| CantTell::outside_scope("no pair could be solved").into()));
        };
        match method {
            Method::Isolation => methods.isolation = true,
            Method::Resultants => methods.resultants = true,
        }
        'points: for point in found {
            for (k, e) in case.iter().enumerate() {
                if k != i && k != j && !holds_at(e, &point, u)? {
                    continue 'points;
                }
            }
            add_point(&mut points, point)?;
        }
        if points.len() > MAX_STATIONARY_POINTS {
            return Err(CantTell::too_costly("too many points to list").into());
        }
    }
    Ok(points)
}

/// Whether e = 0 at a point, or for a family at the whole numbers 0 up to `FAMILY_SAMPLES`
/// of each of its indices: the same answer at each, else can't tell.
fn holds_at(e: &Expr, point: &[Expr; 2], u: &Unknowns<'_>) -> Stopped<bool> {
    let values: BTreeMap<String, Expr> =
        [(u.names[0].to_string(), point[0].clone()), (u.names[1].to_string(), point[1].clone())]
            .into_iter()
            .collect();
    let mut tried = vec![substitute_all(e, &values)?];
    for index in &u.indices {
        if !point.iter().any(|p| mentions_var(p, index)) {
            continue;
        }
        let mut next = Vec::new();
        for t in &tried {
            for k in 0..FAMILY_SAMPLES {
                next.push(substitute(t, index, &Expr::int(k))?);
            }
        }
        tried = next;
    }
    let mut answer = None;
    for t in tried {
        // Two different failures, so two different reasons: a zero test nothing can
        // settle (§4.4), or samples of a family that disagree, which is only unbuilt.
        let Some(here) = is_zero_exactly(&t)? else {
            return Err(CantTell::cannot_decide_zero(&t).into());
        };
        if answer.is_some_and(|a| a != here) {
            return Err(
                CantTell::outside_scope("a family that holds at some of its whole numbers only").into()
            );
        }
        answer = Some(here);
    }
    Ok(answer == Some(true))
}

/// The roots of `e` in `v`, the other names parameters, when all of them are plain: none
/// conditional, none a family, no factor left unsolved.
fn plain_roots(e: &Expr, v: &str) -> Stopped<Vec<Expr>> {
    let solved = equation_solutions(e, &Expr::int(0), v)?;
    if solved.everything.is_some() || !solved.unsolved.is_empty() || !solved.families.is_empty() {
        return Err(CantTell::outside_scope("no plain roots").into());
    }
    if solved.roots.iter().any(|r| matches!(r, Expr::Guarded(..))) {
        return Err(CantTell::outside_scope("a root that holds under conditions").into());
    }
    Ok(solved.roots)
}
