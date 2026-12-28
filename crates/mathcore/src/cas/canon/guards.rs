//! Combining canonical parts back into a form, and the guards (Pieces) an expression implies.

use super::*;
use crate::cas::identities;

/// The canonical form of one node, from its children's (in `children`'s order). Out of
/// `walk`'s frame, which every level of a tree takes.
#[inline(never)]
pub(super) fn combine(expr: &Expr, parts: Vec<Canon>, integers: &Integers) -> Option<Canon> {
    if let Some(shape) = Shape::of(expr) {
        return settle(atom(Atom::Analysis(shape, parts)));
    }
    let mut parts = parts.into_iter();
    let mut next = || Box::new(parts.next().expect("a canonical form for each child"));
    settle(match expr {
        Expr::Num(n) => number(n.clone()),
        Expr::Const(c) => atom(Atom::Const(*c)),
        Expr::Var(name) => atom(Atom::Var(name.clone())),
        Expr::Neg(_) => scale(*next(), &Number::int(-1))?,
        Expr::Bin(op, ..) => {
            let (a, b) = (*next(), *next());
            match op {
                BinOp::Add => add(a, b)?,
                BinOp::Sub => add(a, scale(b, &Number::int(-1))?)?,
                BinOp::Mul => multiply(a, b)?,
                BinOp::Div => multiply(a, power(b, number(Number::int(-1)))?)?,
                BinOp::Pow => match parity(&a, &b, integers) {
                    Some(sign) => sign,
                    None => power(a, b)?,
                },
            }
        }
        Expr::Call(f, _) => {
            let arg = next();
            match shifted(*f, &arg, integers) {
                Some(Shift { sign, value }) => multiply(sign, value)?,
                None => call(*f, arg),
            }
        }
        Expr::Call2(f, ..) => {
            let (a, b) = (next(), next());
            // min and max of two exact numbers are one of them; anything else is an atom
            let exact_pair = match (a.as_number(), b.as_number()) {
                (Some(x), Some(y)) if x.is_exact() && y.is_exact() => Some((x, y)),
                (Some(_) | None, _) => None,
            };
            match (f, exact_pair) {
                (Func2::Min, Some((x, y))) => {
                    if x <= y {
                        *a
                    } else {
                        *b
                    }
                }
                (Func2::Max, Some((x, y))) => {
                    if y <= x {
                        *a
                    } else {
                        *b
                    }
                }
                (Func2::Min | Func2::Max, None) | (Func2::Polygamma | Func2::Beta | Func2::BesselJ, _) => {
                    atom(Atom::Call2(*f, a, b))
                }
            }
        }
        Expr::Diff(_, var) => atom(Atom::Diff(next(), var.clone())),
        Expr::Integrate { var, .. } => {
            atom(Atom::Integrate { f: next(), var: var.clone(), lo: next(), hi: next() })
        }
        Expr::RootSum { var, .. } => atom(Atom::RootSum { poly: next(), var: var.clone(), body: next() }),
        Expr::Sum { .. } | Expr::Piecewise { .. } => unreachable!("made into an atom above"),
        // the value; its conditions are pieces that must hold (`note`), which is how
        // `simplify` gives them back as guards
        Expr::Guarded(..) => *next(),
    })
}

/// Adds the pieces of one node that must be defined, from its children's canonical forms.
#[inline(never)]
pub(super) fn note(expr: &Expr, parts: &[Canon], pieces: &mut BTreeSet<Piece>, integers: &Integers) {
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
            // bᵘ for b known positive is defined (and positive) for every real u, so no
            // piece is needed: unlike a negative or symbolic base (x^(1/3) needs x ≥ 0),
            // there's no domain question at all (e^x·e^(-x) is 1, no guard; I's gap 1).
            None if known_positive(&parts[0]) => {}
            // (eˣ)^(1/3) comes down to e^(x/3), with no domain question either
            None if power_of_a_positive_power(&parts[0], &parts[1]).is_some() => {}
            None => note_power(&parts[0], &parts[1], pieces),
        },
        // sin(atan(u)) is written out: what its root and tan's denominator need
        Expr::Call(f, _) if note_of_inverse(*f, &parts[0], pieces) => {}
        Expr::Call(f, _) if f.is_total() => {}
        // √(e²) is e: nothing to ask (`power_of_a_positive_power`)
        Expr::Call(f, _) if root_comes_down(*f, &parts[0]) => {}
        // tan(x + π·n) is tan(x): defined where that is (C4c)
        Expr::Call(f, _) => match shifted(*f, &parts[0], integers) {
            Some(Shift { value, .. }) if value.as_number().is_some() => {}
            Some(Shift { value, .. }) => {
                pieces.insert(Piece::Defined(value));
            }
            None => {
                // √(w³) needs what √w needs, so that's what is noted: the two sides of
                // √(w³) = w√w then ask the same
                let arg = match power_under_root(&parts[0]) {
                    Some((base, m)) if *f == Func::Sqrt && m % 2 == 1 => Box::new(base),
                    Some(_) | None => child(0),
                };
                pieces.insert(alone(Atom::Call(*f, arg)));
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
        // defined where every term, or the chosen piece, is: noted whole
        Expr::Sum { .. } | Expr::Piecewise { .. } => {
            if let Some(shape) = Shape::of(expr) {
                pieces.insert(alone(Atom::Analysis(shape, parts.to_vec())));
            }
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
                    Condition::NotInteger(_) => {
                        pieces.insert(Piece::NotInteger(mine[0].clone()));
                    }
                }
            }
        }
    }
}

/// Whether f(arg) is trig of inverse trig that `call` writes out, noting what the root it's
/// written with and tan's denominator need. The root's condition is noted although the input
/// didn't write it: a condition on the result can, and reading that back must find the same.
#[inline(never)]
fn note_of_inverse(f: Func, arg: &Canon, pieces: &mut BTreeSet<Piece>) -> bool {
    let Some(found) = of_inverse(f, arg) else { return false };
    if let Some(root) = found.root {
        pieces.insert(Piece::Defined(root));
    }
    if let Some(below) = found.below {
        nonzero(&below, pieces);
    }
    true
}

/// Whether f is a root that `power_of_a_positive_power` takes off `arg`.
#[inline(never)]
fn root_comes_down(f: Func, arg: &Canon) -> bool {
    root_order(f).is_some_and(|r| power_of_a_positive_power(arg, &number(Number::Exact(r))).is_some())
}

/// The piece a power that isn't whole needs: base^exponent defined. `(w^m)^(1/2)` and
/// `(w^m)^(1/3)`, which `identities` take w out of as they do of `sqrt(w^m)` and
/// `cbrt(w^m)`, need what w^(1/2) and w^(1/3) need for an odd m; a cube root of an even
/// power needs nothing, w^m being never negative.
#[inline(never)]
fn note_power(base: &Canon, exponent: &Canon, pieces: &mut BTreeSet<Piece>) {
    let order = exponent
        .exact_number()
        .and_then(|q| [2, 3].into_iter().find(|&n| Rational::new(1, n) == Some(q.clone())));
    let base = match order.and_then(|n| Some((n, power_under_root(base)?))) {
        Some((_, (w, m))) if m % 2 == 1 => w,
        Some((3, _)) => return,
        Some(_) | None => base.clone(),
    };
    // u^(-1/2) is 1/sqrt(u): noted as that is, so the two ask the same
    if half_power(exponent) == Some(-1) {
        let root = call(Func::Sqrt, Box::new(base));
        nonzero(&root, pieces);
        pieces.insert(Piece::Defined(root));
        return;
    }
    if let Some(p) = power(base, exponent.clone()) {
        pieces.insert(Piece::Defined(p));
    }
}

/// w and m, when `s` prints as w^m for an m of 3 or more, with no i in w: what `identities`
/// takes out of a root. The one-atom check keeps the printing for where it can matter.
#[inline(never)]
fn power_under_root(s: &Canon) -> Option<(Canon, i64)> {
    let [(product, _)] = s.terms.iter().collect::<Vec<_>>()[..] else { return None };
    let [(_, &m)] = product.0.iter().collect::<Vec<_>>()[..] else { return None };
    if !is_zero(&s.constant) || m < 3 {
        return None;
    }
    let printed = s.to_expr()?;
    let (w, _) = identities::whole_power(&printed)?;
    if identities::has_i(w) {
        return None;
    }
    Some((Canon::of(w)?, m))
}

/// Notes that `s` must not be 0: each of its factors (a sum that is one factor is noted
/// as itself, with its leading coefficient taken out, since that doesn't change where it's
/// 0). A number is noted too; `simplify` drops the ones that aren't 0.
pub(super) fn nonzero(s: &Canon, pieces: &mut BTreeSet<Piece>) {
    let (c, product) = into_factor(s.clone());
    if product.0.is_empty() {
        pieces.insert(Piece::NonZero(number(c)));
    }
    for a in product.0.into_keys() {
        pieces.insert(Piece::NonZero(match a {
            Atom::Group(sum) => *sum,
            Atom::Parity(_) => continue, // ±1 (C4c)
            // ∛u ≠ 0 where u ≠ 0
            Atom::Call(Func::Cbrt, u) => {
                nonzero(&u, pieces);
                continue;
            }
            // bᵘ ≠ 0 for any real u when b is known positive (the fact
            // `merge_positive_power_bases` folds bᵘ·bᵛ on), and eᵘ ≠ 0 for any u: no guard
            // is needed, unlike for a base whose sign isn't known (found by I's gap 1:
            // dividing by eˣ left a vacuous `{e^x ≠ 0}` once combining made the eˣ it came
            // from vanish).
            Atom::Pow(base, _) if known_positive(&base) => continue,
            Atom::Call(Func::Exp, _) => continue,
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
