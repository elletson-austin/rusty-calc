//! Evaluating `rootsum(p, z, f)` (I3c2, I3i; docs/design/cas/i3-risch.md, decision 6): Σ f(α)
//! over the complex roots α of p, found once when compiling (`roots`). The body is lowered
//! to a small complex tree, evaluated once per root with `Complex<S>` (so with dual numbers
//! too), and the real parts added up.
//!
//! What a body may hold: numbers, the root z, inputs, + − × ÷, whole powers, ln of a
//! polynomial in z and *generators*, and **atoms**: any part with no z in it that holds a
//! function (`ln x`, `eˣ`, `atan x`, the tower's symbols, I3i). An atom is compiled as an
//! ordinary expression and evaluated once per point, before the sum over the roots.
//!
//! **The log is continuous on ℝ.** ln S(α, x) with the principal log would jump wherever
//! S(α, x) crosses the negative reals, and so would the plot. Two cases are handled so that
//! it doesn't:
//!
//! 1. *One generator w* (S a polynomial in z and one atom or input w, as ln(w − α), with
//!    w = x, ln x, eˣ, atan x, … and numbers in z for the other coefficients). S(α, ·)'s
//!    roots rₖ are found when compiling, and
//!
//! ```text
//! ln S(α, w) = ln(lead) + Σₖ ln(w − rₖ),   ln(w − r) = ln|w − r| + i·arg(w − r)
//! arg(w − r) = atan((w − a)/b) − sign(b)·π/2   for r = a + ib, b ≠ 0
//! ```
//!
//!    which is continuous in w (a branch of arg, differing from the principal one by a
//!    constant), so continuous in x where w is. A real root (b = 0) adds ln|w − r| and a
//!    constant arg (0): where it's not constant, w = r, the sum has a log singularity anyway.
//!
//! 2. *Several generators* (ln(ln x − α·x): a polynomial in x and ln x at once): there is no
//!    closed form for the roots, so the principal log is used, and only when it is provably
//!    continuous: for each α, S(α, ·)'s imaginary part is a single monomial b·m(x) (every
//!    other coefficient real), where m's factors are x, ln x, atan x or eˣ, whose zeros are
//!    known (0, 1, 0, none), and at each zero of m inside the atoms' domain Re S > 0, so the
//!    curve S(α, x) never meets the negative reals.
//!
//! 3. *Several generators, not shown continuous* (ln(ln x − α·(x + atan x))): the argument of
//!    S(α, x) is followed along the line from base points (`unwind.rs`). It needs one input,
//!    and atoms the evaluator can bound on an interval (+ − × ÷, powers, ln, exp, atan, sqrt,
//!    abs); otherwise it's an error when compiling, saying why the branch can't be told.

mod unwind;

use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, PI};

use crate::cas::calculus::{diff, substitute};
use crate::cas::canon::Canon;
use crate::cas::poly::Poly;
use crate::cas::simplify::simplify;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, Constant, Expr, Func, Var, children, free_vars};
use crate::numeric::complex::Complex;
use crate::numeric::roots::{MAX_ROOTS_DEGREE, roots};
use crate::numeric::scalar::Scalar;

pub(crate) use unwind::Range;
use unwind::{Boxed, Stopped, Table, Work, bounded};

/// A root sum, compiled: the roots, the atoms, and the body to evaluate at each root.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RootSumNode {
    roots: Vec<Complex<f64>>,
    /// The atoms, each a part of the body with no z that holds a function. `compile.rs`
    /// compiles them (this file can't import it: it imports this one) and hands their values
    /// to `eval_root_sum`.
    atoms: Vec<Expr>,
    body: CNode,
}

impl RootSumNode {
    /// The atoms' expressions, in the order `eval_root_sum` takes their values.
    pub(crate) fn atoms(&self) -> &[Expr] {
        &self.atoms
    }
    /// The most units of work all the paths of one root sum take when compiling: a unit is
    /// a node of an atom or a term of S, once over a step.
    const UNWIND_WORK: usize = 4_000_000;

    /// Follows the argument of each ln that needs it (module doc, 3). `bounds(i, slot, x)`
    /// is atom i with the input in `slot` over the range x, and `sizes[i]` its nodes. An
    /// error where no path starts, or the work runs out.
    pub(crate) fn unwind(
        &mut self,
        sizes: &[usize],
        bounds: &dyn Fn(usize, usize, Range) -> Range,
    ) -> Result<()> {
        unwind_node(&mut self.body, sizes, bounds, &mut Work(Self::UNWIND_WORK))
    }
}

fn unwind_node(
    node: &mut CNode,
    sizes: &[usize],
    bounds: &dyn Fn(usize, usize, Range) -> Range,
    work: &mut Work,
) -> Result<()> {
    match node {
        CNode::Const(_) | CNode::Root | CNode::Slot(_) | CNode::Atom(_) => Ok(()),
        CNode::Neg(a) | CNode::Pow(a, _) => unwind_node(a, sizes, bounds, work),
        CNode::Bin(_, a, b) => {
            unwind_node(a, sizes, bounds, work)?;
            unwind_node(b, sizes, bounds, work)
        }
        CNode::Ln(at) => {
            for ln in at {
                match ln {
                    LnAt::Constant(_) | LnAt::One { .. } | LnAt::Many { .. } => {}
                    LnAt::Unwound { atoms, terms, slot, table } => {
                        let s = |a: f64, b: f64| {
                            let x = Range::between(a, b);
                            let values: Vec<Range> = atoms.iter().map(|&i| bounds(i, *slot, x)).collect();
                            Boxed::sum(terms.iter().map(|(e, c)| (*c, product(e, |w| values[w]))))
                        };
                        let cost = terms.len() + atoms.iter().map(|&i| sizes[i]).sum::<usize>();
                        *table = Table::build(&s, cost, work).map_err(|stopped| {
                            MathError::new(match stopped {
                                Stopped::Nowhere => {
                                    "rootsum can't be evaluated: can't tell the branch of its ln (its argument is 0, too near 0 or can't be bounded wherever a path would start)"
                                }
                                Stopped::TooCostly => {
                                    "rootsum can't be evaluated: can't tell the branch of its ln, following its argument is too costly"
                                }
                            })
                        })?;
                    }
                }
            }
            Ok(())
        }
    }
}

/// Π wᵢ^eᵢ, `value(i)` the i-th generator of the ln.
fn product<S: Scalar>(exponents: &[usize], value: impl Fn(usize) -> S) -> S {
    let mut product = S::constant(1.0);
    for (i, &e) in exponents.iter().enumerate() {
        for _ in 0..e {
            product = product * value(i);
        }
    }
    product
}

/// S(α, x), from the generators' values.
fn polynomial<S: Scalar>(which: &[usize], terms: &[(Vec<usize>, Complex<f64>)], atoms: &[S]) -> Complex<S> {
    let mut value = Complex::real(S::constant(0.0));
    for (exponents, c) in terms {
        let product = product(exponents, |i| atoms[which[i]]);
        value = value + Complex::new(S::constant(c.re) * product, S::constant(c.im) * product);
    }
    value
}

/// The body, lowered: like `Node`, complex-valued.
#[derive(Debug, Clone, PartialEq)]
enum CNode {
    Const(Complex<f64>),
    /// The root being summed over.
    Root,
    /// An input (or an integration variable), real.
    Slot(usize),
    /// An atom's value, real.
    Atom(usize),
    Neg(Box<CNode>),
    /// + − × ÷ (never `Pow`).
    Bin(BinOp, Box<CNode>, Box<CNode>),
    /// A whole power.
    Pow(Box<CNode>, i64),
    /// ln of a polynomial in z and generators, one entry per root.
    Ln(Vec<LnAt>),
}

/// ln S(α, ·) for one root α.
#[derive(Debug, Clone, PartialEq)]
enum LnAt {
    /// S(α) is a number.
    Constant(Complex<f64>),
    /// S(α, w) = lead·Π(w − rₖ), w the atom `atom`.
    One { atom: usize, ln_lead: Complex<f64>, roots: Vec<Complex<f64>> },
    /// S(α, ·) = Σ c·Πᵢ wᵢ^eᵢ, with the principal log (shown continuous when compiling).
    Many { atoms: Vec<usize>, terms: Vec<(Vec<usize>, Complex<f64>)> },
    /// The same S, with its argument followed along the input in `slot` (module doc, 3):
    /// `table` is filled by `RootSumNode::unwind`, once the atoms are compiled.
    Unwound { atoms: Vec<usize>, terms: Vec<(Vec<usize>, Complex<f64>)>, slot: usize, table: Table },
}

/// Below this, a root's imaginary part counts as 0 (relative to its size).
const REAL_ENOUGH: f64 = 1e-13;

/// The most distinct functions one ln may hold beside z.
const MAX_GENERATORS: usize = 3;

/// `rootsum(poly, z, body)` compiled, with `scope[i]` the variable in slot i. An error
/// saying why when p isn't a square-free polynomial with exact coefficients of degree at
/// most `MAX_ROOTS_DEGREE`, its roots aren't found, or the body holds something it can't
/// evaluate.
///
/// `value_at(g, input, x)` is the function `g` of the input named `input` at x (`compile.rs`
/// compiles and evaluates it), which the branch check needs.
pub(crate) fn lower_root_sum(
    poly: &Expr,
    z: &Var,
    body: &Expr,
    scope: &[String],
    value_at: &dyn Fn(&Expr, &str, f64) -> Result<f64>,
) -> Result<RootSumNode> {
    let refuse = |why: &str| MathError::new(format!("rootsum can't be evaluated: {why}"));
    let var = Canon::of(&Expr::Var(z.clone())).ok_or_else(|| refuse("its variable"))?;
    let p = crate::cas::canon::expand(poly)
        .ok()
        .and_then(|e| Canon::of(&e))
        .and_then(|c| Poly::of(&c, &var))
        .ok_or_else(|| {
            refuse("the first argument must be a polynomial in its variable, with exact coefficients")
        })?;
    let degree = p.degree().filter(|&d| d > 0).ok_or_else(|| refuse("its polynomial has no roots"))?;
    if degree > MAX_ROOTS_DEGREE {
        return Err(refuse(&format!("its polynomial is of degree above {MAX_ROOTS_DEGREE}")));
    }
    if p.gcd(&p.derivative().ok_or_else(|| refuse("too big"))?).and_then(|g| g.degree()) != Some(0) {
        return Err(refuse("its polynomial has a repeated root"));
    }
    let coefficients: Vec<Complex<f64>> = p.coeffs().iter().map(|c| Complex::new(c.to_f64(), 0.0)).collect();
    let found = roots(&coefficients).ok_or_else(|| refuse("its polynomial's roots weren't found"))?;
    let mut lowering = Lowering { z: z.as_str(), scope, at: &found, atoms: Vec::new(), value_at };
    let body = lowering.lower(body)?;
    let atoms = lowering.atoms;
    Ok(RootSumNode { roots: found, atoms, body })
}

/// What lowering a body keeps track of.
struct Lowering<'a> {
    z: &'a str,
    scope: &'a [String],
    at: &'a [Complex<f64>],
    atoms: Vec<Expr>,
    value_at: &'a dyn Fn(&Expr, &str, f64) -> Result<f64>,
}

impl Lowering<'_> {
    fn lower(&mut self, e: &Expr) -> Result<CNode> {
        if self.is_atom(e) {
            return Ok(CNode::Atom(self.atom(e)?));
        }
        if let Expr::Var(name) = e {
            return Ok(if name == self.z { CNode::Root } else { CNode::Slot(self.slot(name.as_str())) });
        }
        let mut go = |e: &Expr| self.lower(e).map(Box::new);
        Ok(match e {
            Expr::Num(n) => CNode::Const(Complex::new(n.to_f64(), 0.0)),
            // a root sum's value is real; i in its body is refused like anywhere in a plot
            Expr::Const(c) => CNode::Const(Complex::new(c.real_value()?, 0.0)),
            Expr::Var(_) => unreachable!("handled above"),
            Expr::Neg(a) => CNode::Neg(go(a)?),
            Expr::Bin(BinOp::Pow, a, k) => match whole(k) {
                Some(k) => CNode::Pow(go(a)?, k),
                None => return Err(cannot("a power that isn't a whole number of something with z")),
            },
            Expr::Bin(op, a, b) => CNode::Bin(*op, go(a)?, go(b)?),
            Expr::Call(Func::Ln | Func::Log, arg) => self.lower_ln(arg)?,
            Expr::Call(f, _) => return Err(cannot(&format!("{} of something with z", f.name()))),
            Expr::Call2(f, ..) => return Err(cannot(&format!("{} of something with z", f.name()))),
            Expr::Diff(..) => unreachable!("compile() expanded every diff()"),
            Expr::Integrate { .. } => return Err(cannot("integrate")),
            Expr::RootSum { .. } => return Err(cannot("rootsum")),
            Expr::Sum { kind, .. } => return Err(cannot(kind.name())),
            Expr::Piecewise { .. } => return Err(cannot("a piecewise function")),
            Expr::Guarded(..) => return Err(cannot("conditions")),
        })
    }

    fn slot(&self, name: &str) -> usize {
        self.scope
            .iter()
            .rposition(|v| v.as_str() == name)
            .expect("compile() checked every free variable is an input")
    }

    /// No z in it, and more than + − × ÷ and whole powers of numbers and inputs.
    fn is_atom(&self, e: &Expr) -> bool {
        !free_vars(e).contains(self.z) && !is_plain(e)
    }

    /// The index of the atom `e`, adding it if it's new.
    fn atom(&mut self, e: &Expr) -> Result<usize> {
        if let Some(i) = self.atoms.iter().position(|x| x == e) {
            return Ok(i);
        }
        self.atoms.push(e.clone());
        Ok(self.atoms.len() - 1)
    }

    /// ln of `arg`: a polynomial in z and generators (inputs, atoms). Each generator is
    /// replaced by a fresh variable; the coefficients in those, each an expression in z, are
    /// Taylor coefficients at 0 (exact: a polynomial's are), evaluated at every root α.
    #[inline(never)]
    fn lower_ln(&mut self, arg: &Expr) -> Result<CNode> {
        let mut generators: Vec<Expr> = Vec::new();
        self.find_generators(arg, &mut generators)?;
        if generators.len() > MAX_GENERATORS {
            return Err(cannot("ln of more than three different functions"));
        }
        let taken = free_vars(arg);
        let names: Vec<String> = ["wa", "wb", "wc"]
            .iter()
            .filter(|n| !taken.contains(**n) && **n != self.z)
            .map(ToString::to_string)
            .collect();
        let mut renamed = arg.clone();
        // the biggest first: x inside ln x must stay until ln x is replaced
        let mut order: Vec<usize> = (0..generators.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(generators[i].to_string().len()));
        for i in order {
            renamed = replace(&renamed, &generators[i], &Expr::var(&names[i]));
        }
        let mut leaves = Vec::new();
        monomials(&renamed, &names[..generators.len()], &mut Vec::new(), &mut leaves)?;
        let atoms: Vec<usize> = generators.iter().map(|g| self.atom(g)).collect::<Result<_>>()?;
        // each coefficient, a function of z alone, lowered and evaluated at every root
        let mut lowered = Vec::with_capacity(leaves.len());
        for (exponents, c) in &leaves {
            let before = self.atoms.len();
            let node = self.lower(c)?;
            if self.atoms.len() != before {
                return Err(cannot("ln of a polynomial with a function in a coefficient of z"));
            }
            lowered.push((exponents.clone(), node));
        }
        let mut per_root = Vec::with_capacity(self.at.len());
        for j in 0..self.at.len() {
            let terms: Vec<(Vec<usize>, Complex<f64>)> = lowered
                .iter()
                .map(|(e, c)| (e.clone(), eval_c::<f64>(c, j, self.at, &[], &[])))
                .filter(|(_, c)| c.abs() != 0.0)
                .collect();
            per_root.push(self.ln_at(&generators, &atoms, terms)?);
        }
        Ok(CNode::Ln(per_root))
    }

    /// The generators of `e`: its inputs and atoms, each once (not z). An error for a
    /// function of something with z.
    fn find_generators(&self, e: &Expr, out: &mut Vec<Expr>) -> Result<()> {
        if free_vars(e).contains(self.z) {
            return match e {
                Expr::Neg(a) => self.find_generators(a, out),
                Expr::Bin(BinOp::Pow, a, k) if whole(k).is_some() => self.find_generators(a, out),
                Expr::Bin(BinOp::Pow, ..) => {
                    Err(cannot("a power that isn't a whole number of something with z"))
                }
                Expr::Bin(_, a, b) => {
                    self.find_generators(a, out)?;
                    self.find_generators(b, out)
                }
                Expr::Var(_) => Ok(()),
                Expr::Num(_)
                | Expr::Const(_)
                | Expr::Call(..)
                | Expr::Call2(..)
                | Expr::Diff(..)
                | Expr::Integrate { .. }
                | Expr::RootSum { .. }
                | Expr::Sum { .. }
                | Expr::Piecewise { .. }
                | Expr::Guarded(..) => Err(cannot("ln of a function of something with z")),
            };
        }
        if matches!(e, Expr::Num(_) | Expr::Const(_)) {
            return Ok(());
        }
        let generator = |e: &Expr| matches!(e, Expr::Var(_)) || !is_plain(e);
        if generator(e) {
            if !out.contains(e) {
                out.push(e.clone());
            }
            return Ok(());
        }
        for child in children(e) {
            self.find_generators(child, out)?;
        }
        Ok(())
    }

    /// ln S(α, ·) for one root, from its terms (exponents of the generators, coefficient).
    fn ln_at(
        &self,
        generators: &[Expr],
        atoms: &[usize],
        terms: Vec<(Vec<usize>, Complex<f64>)>,
    ) -> Result<LnAt> {
        match generators.len() {
            0 => {
                let c = terms.first().map(|t| t.1).ok_or_else(|| cannot("ln of 0"))?;
                Ok(LnAt::Constant(c.ln()))
            }
            1 => {
                let degree = terms.iter().map(|t| t.0[0]).max().ok_or_else(|| cannot("ln of 0"))?;
                let mut values = vec![Complex::new(0.0, 0.0); degree + 1];
                for (e, c) in &terms {
                    values[e[0]] = *c;
                }
                let size = values.iter().map(|c| c.abs()).fold(0.0, f64::max);
                while values.last().is_some_and(|c| c.abs() <= 1e-14 * size) {
                    values.pop();
                }
                let lead = *values.last().ok_or_else(|| cannot("ln of 0"))?;
                let roots =
                    roots(&values).ok_or_else(|| cannot("an ln whose polynomial's roots weren't found"))?;
                Ok(LnAt::One { atom: atoms[0], ln_lead: lead.ln(), roots })
            }
            2.. => Ok(self.several(generators, atoms, terms)?),
        }
    }

    /// S in several generators: the principal log where it's shown continuous, else its
    /// argument followed along their one input, when the path can bound them; else why the
    /// principal log can't be trusted.
    fn several(
        &self,
        generators: &[Expr],
        atoms: &[usize],
        terms: Vec<(Vec<usize>, Complex<f64>)>,
    ) -> Result<LnAt> {
        let atoms = atoms.to_vec();
        let Err(unshown) = self.show_continuous(generators, &terms) else {
            return Ok(LnAt::Many { atoms, terms });
        };
        let inputs: BTreeSet<String> = generators.iter().flat_map(free_vars).collect();
        let (Some(input), 1) = (inputs.first(), inputs.len()) else { return Err(unshown) };
        if !generators.iter().all(boundable) {
            return Err(unshown);
        }
        let slot = self.slot(input);
        Ok(LnAt::Unwound { atoms, terms, slot, table: Table::default() })
    }

    /// Checks that S(α, ·) = Σ c·Πwᵢ^eᵢ never meets the negative reals (module doc, 2).
    fn show_continuous(&self, generators: &[Expr], terms: &[(Vec<usize>, Complex<f64>)]) -> Result<()> {
        let undecided = |why: &str| {
            MathError::new(format!(
                "rootsum can't be evaluated: the branch of its ln can't be shown continuous ({why})"
            ))
        };
        let size = terms.iter().map(|t| t.1.abs()).fold(0.0, f64::max);
        let imaginary: Vec<&(Vec<usize>, Complex<f64>)> =
            terms.iter().filter(|t| t.1.im.abs() > 1e-12 * size).collect();
        let [(exponents, _)] = imaginary.as_slice() else {
            return if imaginary.is_empty() {
                Ok(())
            } else {
                Err(undecided("its imaginary part has several terms"))
            };
        };
        // Im S = b·m(x), m the product of the generators with a power: where it's 0
        let mut zeros = Vec::new();
        for (g, _) in generators.iter().zip(exponents).filter(|(_, e)| **e > 0) {
            zeros.push(known_zero(g).ok_or_else(|| undecided("a factor whose zeros aren't known"))?);
        }
        if zeros.is_empty() {
            return Ok(()); // Im S is a nonzero constant
        }
        let inputs: Vec<String> = generators.iter().flat_map(free_vars).collect();
        let mut distinct = inputs.clone();
        distinct.sort();
        distinct.dedup();
        let [input] = distinct.as_slice() else {
            return Err(undecided("several inputs"));
        };
        let positive = generators.iter().any(|g| matches!(g, Expr::Call(Func::Ln, _)));
        for zero in zeros.into_iter().flatten() {
            if positive && zero <= 0.0 {
                continue; // outside the domain of ln x
            }
            let mut value = Complex::new(0.0, 0.0);
            for (exponents, c) in terms {
                let mut product = 1.0;
                for (g, &e) in generators.iter().zip(exponents) {
                    product *= (self.value_at)(g, input, zero)?.powi(i32::try_from(e).unwrap_or(i32::MAX));
                }
                value = value + Complex::new(c.re * product, c.im * product);
            }
            if value.re.is_nan() || value.im.is_nan() {
                continue; // outside the domain
            }
            if value.re <= 1e-9 * size {
                return Err(undecided("it reaches 0 or the negative reals"));
            }
        }
        Ok(())
    }
}

/// Only + − × ÷, whole powers, numbers and inputs.
fn is_plain(e: &Expr) -> bool {
    match e {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => true,
        Expr::Neg(a) => is_plain(a),
        Expr::Bin(BinOp::Pow, a, k) => whole(k).is_some() && is_plain(a),
        Expr::Bin(_, a, b) => is_plain(a) && is_plain(b),
        Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    }
}

/// Whether the evaluator on ranges bounds `g`: + − × ÷, powers, and the functions
/// `unwind.rs` knows.
fn boundable(g: &Expr) -> bool {
    let own = match g {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) | Expr::Neg(_) | Expr::Bin(..) => true,
        Expr::Call(f, _) => bounded(*f),
        Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    };
    own && children(g).into_iter().all(boundable)
}

/// Where the generator `g` is 0: `Some(Some(x))` at x, `Some(None)` nowhere, `None` unknown.
fn known_zero(g: &Expr) -> Option<Option<f64>> {
    match g {
        Expr::Var(_) => Some(Some(0.0)),
        Expr::Call(Func::Ln, a) if matches!(**a, Expr::Var(_)) => Some(Some(1.0)),
        Expr::Call(Func::Atan, a) if matches!(**a, Expr::Var(_)) => Some(Some(0.0)),
        Expr::Call(Func::Exp, _) => Some(None),
        Expr::Bin(BinOp::Pow, base, _) if matches!(**base, Expr::Const(Constant::E)) => Some(None),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// `e` with each `from` replaced by `to`.
fn replace(e: &Expr, from: &Expr, to: &Expr) -> Expr {
    if e == from {
        return to.clone();
    }
    let parts: Vec<Expr> = children(e).into_iter().map(|c| replace(c, from, to)).collect();
    e.with_children(parts)
}

/// The coefficients of `e` as a polynomial in the variables `names`, each a monomial's
/// exponents and its coefficient (an expression in the rest).
fn monomials(
    e: &Expr,
    names: &[String],
    exponents: &mut Vec<usize>,
    out: &mut Vec<(Vec<usize>, Expr)>,
) -> Result<()> {
    let Some((name, rest)) = names.split_first() else {
        out.push((exponents.clone(), e.clone()));
        return Ok(());
    };
    for (k, c) in taylor_coefficients(e, name)?.into_iter().enumerate() {
        exponents.push(k);
        monomials(&c, rest, exponents, out)?;
        exponents.pop();
        if out.len() > MAX_ROOTS_DEGREE * MAX_ROOTS_DEGREE {
            return Err(cannot("ln of a polynomial that's too big"));
        }
    }
    Ok(())
}

fn cannot(what: &str) -> MathError {
    MathError::new(format!(
        "rootsum can't be evaluated: its body may hold only + − × ÷, whole powers, ln of a polynomial and functions of inputs alone, not {what}"
    ))
}

/// A whole number (at most 64 in size, as a power).
fn whole(k: &Expr) -> Option<i64> {
    let Expr::Num(n) = k else { return None };
    let k = n.exact_integer()?.to_i64()?;
    (k.abs() <= 64).then_some(k)
}

/// The coefficients c₀, c₁, … of `e` as a polynomial in x: cₖ = (∂ᵏe/∂xᵏ at 0)/k!, until a
/// derivative is 0. An error past degree `MAX_ROOTS_DEGREE` (then it isn't a polynomial in
/// x, or is too big).
fn taylor_coefficients(e: &Expr, x: &str) -> Result<Vec<Expr>> {
    let mut coefficients = Vec::new();
    let mut d = e.clone();
    let mut factorial = 1i64;
    for k in 0..=MAX_ROOTS_DEGREE + 1 {
        let simplified = simplify(&d).expr;
        if matches!(&simplified, Expr::Num(n) if n.is_int(0)) {
            return Ok(coefficients);
        }
        if k > MAX_ROOTS_DEGREE {
            break;
        }
        let at_zero = substitute(&simplified, x, &Expr::int(0))?;
        coefficients.push(Expr::bin(BinOp::Div, at_zero, Expr::int(factorial)));
        factorial = factorial.saturating_mul(i64::try_from(k).unwrap_or(i64::MAX) + 1);
        d = diff(&simplified, x)?;
    }
    Err(cannot("ln of something that isn't a polynomial in its variable"))
}

/// Σ Re f(α) over the roots, `atoms` the values of the node's atoms at this point.
pub(crate) fn eval_root_sum<S: Scalar>(node: &RootSumNode, slots: &[S], atoms: &[S]) -> S {
    let mut sum = S::constant(0.0);
    for j in 0..node.roots.len() {
        sum = sum + eval_c(&node.body, j, &node.roots, slots, atoms).re;
    }
    sum
}

/// The body at root j.
fn eval_c<S: Scalar>(node: &CNode, j: usize, roots: &[Complex<f64>], slots: &[S], atoms: &[S]) -> Complex<S> {
    let go = |n: &CNode| eval_c(n, j, roots, slots, atoms);
    match node {
        CNode::Const(c) => Complex::constant(*c),
        CNode::Root => Complex::constant(roots[j]),
        CNode::Slot(i) => Complex::real(slots[*i]),
        CNode::Atom(i) => Complex::real(atoms[*i]),
        CNode::Neg(a) => -go(a),
        CNode::Bin(op, a, b) => {
            let (a, b) = (go(a), go(b));
            match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
                BinOp::Pow => unreachable!("lowered to CNode::Pow"),
            }
        }
        CNode::Pow(a, k) => go(a).powi(*k),
        CNode::Ln(at) => match &at[j] {
            LnAt::Constant(c) => Complex::constant(*c),
            LnAt::One { atom, ln_lead, roots } => continuous_ln(*ln_lead, roots, atoms[*atom]),
            LnAt::Many { atoms: which, terms } => principal_ln(polynomial(which, terms, atoms)),
            LnAt::Unwound { atoms: which, terms, slot, table } => {
                unwound_ln(table, slots[*slot], polynomial(which, terms, atoms))
            }
        },
    }
}

/// ln S(α, w) on the continuous branch (see the module's doc, 1).
fn continuous_ln<S: Scalar>(ln_lead: Complex<f64>, roots: &[Complex<f64>], w: S) -> Complex<S> {
    let mut value = Complex::constant(ln_lead);
    for r in roots {
        let dx = w - S::constant(r.re);
        let b = r.im;
        let modulus = S::apply(Func::Ln, dx * dx + S::constant(b * b)) / S::constant(2.0);
        let arg = if b.abs() <= REAL_ENOUGH * (1.0 + r.re.abs()) {
            S::constant(0.0)
        } else {
            S::apply(Func::Atan, dx / S::constant(b)) - S::constant(b.signum() * FRAC_PI_2)
        };
        value = value + Complex::new(modulus, arg);
    }
    value
}

/// ln of `s` = S(x) on the branch `table` followed (module doc, 3): undefined where no path
/// reached x. The argument is the knot's, turned by the principal Arg of S against its
/// direction there, which carries the derivative.
fn unwound_ln<S: Scalar>(table: &Table, x: S, s: Complex<S>) -> Complex<S> {
    let Some(knot) = table.knot(x.value()) else {
        return Complex::new(S::undefined(), S::undefined());
    };
    let against = Complex::constant(Complex::new(knot.direction.re, -knot.direction.im));
    let modulus = principal_ln(s).re;
    Complex::new(modulus, S::constant(knot.theta) + principal_ln(s * against).im)
}

/// The principal logarithm, with derivatives: ln|g| + i·arg g, arg by the half angle
/// (2·atan(im/(|g| + re)), and π − 2·atan(im/(|g| − re)) on the left, so no division by 0
/// but at g = 0).
fn principal_ln<S: Scalar>(g: Complex<S>) -> Complex<S> {
    let squared = g.re * g.re + g.im * g.im;
    let modulus = S::apply(Func::Ln, squared) / S::constant(2.0);
    let r = S::apply(Func::Sqrt, squared);
    let arg = if g.re.value() >= 0.0 {
        S::constant(2.0) * S::apply(Func::Atan, g.im / (r + g.re))
    } else {
        let turn = if g.im.value() < 0.0 { -PI } else { PI };
        S::constant(turn) - S::constant(2.0) * S::apply(Func::Atan, g.im / (r - g.re))
    };
    Complex::new(modulus, arg)
}

/// Nodes visited per evaluation (not the atoms': `compile.rs` adds those): the body once per root, each ln once per
/// root in its generator.
pub(crate) fn root_sum_cost(node: &RootSumNode) -> f64 {
    node.roots.len() as f64 * c_cost(&node.body)
}

fn c_cost(node: &CNode) -> f64 {
    match node {
        CNode::Const(_) | CNode::Root | CNode::Slot(_) | CNode::Atom(_) => 1.0,
        CNode::Neg(a) | CNode::Pow(a, _) => 1.0 + c_cost(a),
        CNode::Bin(_, a, b) => 1.0 + c_cost(a) + c_cost(b),
        CNode::Ln(at) => {
            1.0 + at
                .iter()
                .map(|a| match a {
                    LnAt::Constant(_) => 0,
                    LnAt::One { roots, .. } => roots.len(),
                    LnAt::Many { terms, .. } => terms.len() * 2,
                    LnAt::Unwound { terms, .. } => terms.len() * 2 + 8,
                })
                .max()
                .unwrap_or(0) as f64
                * 4.0
        }
    }
}
