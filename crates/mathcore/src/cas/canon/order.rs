//! The order products print in (C2e): split out of canon.rs (O8b).

use std::cmp::Ordering;

use super::Product;

impl Ord for Product {
    fn cmp(&self, other: &Product) -> Ordering {
        // one atom to the first power each, the shape of every nest of calls: the atoms'
        // order, without walking the maps
        if self.0.len() == 1
            && other.0.len() == 1
            && let (Some((x, &1)), Some((y, &1))) = (self.0.first_key_value(), other.0.first_key_value())
        {
            return x.cmp(y);
        }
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
