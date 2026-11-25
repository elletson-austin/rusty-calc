//! Symbolic calculus on expression trees. Every function here is pure.

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::simplify::simplify_keeping_holes;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, children, depth, free_vars, size,
};
use crate::lang::number::Number;

// ---- tiny constructors, to keep the derivative table readable ----------------

fn num(value: i64) -> Expr {
    Expr::int(value)
}
fn add(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Add, a, b)
}
fn sub(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Sub, a, b)
}
fn mul(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Mul, a, b)
}
fn div(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Div, a, b)
}
fn pow(a: Expr, b: Expr) -> Expr {
    Expr::bin(BinOp::Pow, a, b)
}
fn call(func: Func, arg: Expr) -> Expr {
    Expr::call(func, arg)
}
fn neg(a: Expr) -> Expr {
    Expr::negate(a)
}

/// 2/√π·e^(−u²), the derivative of erf.
fn gaussian(u: Expr) -> Expr {
    div(mul(num(2), call(Func::Exp, neg(pow(u, num(2))))), call(Func::Sqrt, Expr::Const(Constant::Pi)))
}

/// d/du f(u) for each built-in function f. Adding a `Func` without a row here won't compile.
fn derivative_of(func: Func, u: &Expr) -> Expr {
    let u = || u.clone();
    let one = || num(1);
    let two = || num(2);
    match func {
        Func::Sin => call(Func::Cos, u()),
        Func::Cos => neg(call(Func::Sin, u())),
        Func::Tan => div(one(), pow(call(Func::Cos, u()), two())),
        Func::Asin => div(one(), call(Func::Sqrt, sub(one(), pow(u(), two())))),
        Func::Acos => neg(div(one(), call(Func::Sqrt, sub(one(), pow(u(), two()))))),
        Func::Atan => div(one(), add(one(), pow(u(), two()))),
        Func::Sinh => call(Func::Cosh, u()),
        Func::Cosh => call(Func::Sinh, u()),
        Func::Tanh => sub(one(), pow(call(Func::Tanh, u()), two())),
        Func::Asinh => div(one(), call(Func::Sqrt, add(pow(u(), two()), one()))),
        Func::Acosh => div(one(), call(Func::Sqrt, sub(pow(u(), two()), one()))),
        Func::Atanh => div(one(), sub(one(), pow(u(), two()))),
        Func::Sec => mul(call(Func::Sec, u()), call(Func::Tan, u())),
        Func::Csc => neg(mul(call(Func::Csc, u()), call(Func::Cot, u()))),
        Func::Cot => neg(pow(call(Func::Csc, u()), two())),
        // asec′ = 1/(|u|√(u²−1)), acsc′ = −1/(|u|√(u²−1)), acot′ = −1/(1+u²)
        Func::Asec => div(one(), mul(call(Func::Abs, u()), call(Func::Sqrt, sub(pow(u(), two()), one())))),
        Func::Acsc => {
            neg(div(one(), mul(call(Func::Abs, u()), call(Func::Sqrt, sub(pow(u(), two()), one())))))
        }
        Func::Acot => neg(div(one(), add(one(), pow(u(), two())))),
        Func::Sech => neg(mul(call(Func::Sech, u()), call(Func::Tanh, u()))),
        Func::Csch => neg(mul(call(Func::Csch, u()), call(Func::Coth, u()))),
        Func::Coth => neg(pow(call(Func::Csch, u()), two())),
        // asech′ = −1/(u√(1−u²)), acsch′ = −1/(|u|√(1+u²)), acoth′ = 1/(1−u²)
        Func::Asech => neg(div(one(), mul(u(), call(Func::Sqrt, sub(one(), pow(u(), two())))))),
        Func::Acsch => {
            neg(div(one(), mul(call(Func::Abs, u()), call(Func::Sqrt, add(one(), pow(u(), two()))))))
        }
        Func::Acoth => div(one(), sub(one(), pow(u(), two()))),
        Func::Exp => call(Func::Exp, u()),
        Func::Log | Func::Ln => div(one(), u()),
        Func::Sqrt => div(one(), mul(two(), call(Func::Sqrt, u()))),
        Func::Cbrt => div(one(), mul(num(3), pow(call(Func::Cbrt, u()), two()))),
        // no derivative at a kink (derivatives.md, decision 5): |u|′ = sign(u) and sign′ = 0,
        // except at u = 0, where neither has one
        Func::Abs => Expr::guarded(call(Func::Sign, u()), vec![Condition::NonZero(u())]),
        Func::Sign => Expr::guarded(num(0), vec![Condition::NonZero(u())]),
        // 0 except at a jump (a whole number), which no condition says yet: duals give NaN
        // there (numeric/dual.rs)
        Func::Floor | Func::Ceil => num(0),
        // Γ′ = Γ·ψ, (ln|Γ|)′ = ψ, ψ′ = ψ⁽¹⁾
        Func::Gamma => mul(call(Func::Gamma, u()), call(Func::Digamma, u())),
        Func::Lgamma => call(Func::Digamma, u()),
        Func::Digamma => Expr::call2(Func2::Polygamma, one(), u()),
        // u! = Γ(u + 1), so (u!)′ = u!·ψ(u + 1)
        Func::Factorial => mul(call(Func::Factorial, u()), call(Func::Digamma, add(u(), one()))),
        // erf′ = 2/√π·e^(−u²), and erfc = 1 − erf
        Func::Erf => gaussian(u()),
        Func::Erfc => neg(gaussian(u())),
    }
}

/// ∂expr/∂var, simplified (as it was differentiated where simplifying would fill a hole:
/// `simplify_keeping_holes`).
pub fn diff(expr: &Expr, var: &str) -> Result<Expr> {
    let derivative = derivative(&expand_calculus(expr)?, var)?;
    // Checked before simplify walks it: see MAX_DEPTH and MAX_SIZE.
    if depth(&derivative) > MAX_DEPTH {
        return Err(MathError::new(format!(
            "The derivative is nested too deeply (more than {MAX_DEPTH} levels)"
        )));
    }
    if size(&derivative) > MAX_SIZE {
        return Err(MathError::new(format!(
            "The derivative got too big (more than {MAX_SIZE} terms): try fewer nested diff()s"
        )));
    }
    Ok(simplify_keeping_holes(derivative))
}

/// The Hessian determinant of `f` in `a` and `b`: f_aa·f_bb − f_ab², simplified (the
/// second derivative test's D). Both variables are given, never guessed; other variables
/// are constants. Fails for `a == b`, and where `diff` does (`min`, `max`, too deep).
pub fn hessian_det(f: &Expr, a: &str, b: &str) -> Result<Expr> {
    if a == b {
        return Err(MathError::new(format!("hessdet needs two different variables, not {a} twice")));
    }
    let (fa, fb) = (diff(f, a)?, diff(f, b)?);
    let (faa, fbb, fab) = (diff(&fa, a)?, diff(&fb, b)?, diff(&fa, b)?);
    let mul = |l: Expr, r: Expr| Expr::Bin(BinOp::Mul, Box::new(l), Box::new(r));
    let square = Expr::Bin(BinOp::Pow, Box::new(fab), Box::new(Expr::int(2)));
    let d = Expr::Bin(BinOp::Sub, Box::new(mul(faa, fbb)), Box::new(square));
    if depth(&d) > MAX_DEPTH || size(&d) > MAX_SIZE {
        return Err(MathError::new("The Hessian determinant got too big to work with"));
    }
    Ok(simplify_keeping_holes(d))
}

fn derivative(expr: &Expr, var: &str) -> Result<Expr> {
    // a derivative is defined at most where the function is: d/dx (f {g}) = f′ {g}, the
    // conditions kept even when f doesn't depend on x (d/dx (1 {y ≠ 0}) is 0 {y ≠ 0})
    if let Expr::Guarded(f, conditions) = expr {
        return Ok(Expr::guarded(derivative(f, var)?, conditions.clone()));
    }
    // Anything that doesn't depend on var is a constant.
    if !free_vars(expr).contains(var) {
        return Ok(num(0));
    }
    let d = |e: &Expr| derivative(e, var);
    Ok(match expr {
        Expr::Num(_) | Expr::Const(_) => num(0),
        Expr::Var(_) => num(1), // it must be var itself, or free_vars would have caught it
        Expr::Neg(f) => neg(d(f)?),
        Expr::Bin(op @ (BinOp::Add | BinOp::Sub), f, g) => Expr::bin(*op, d(f)?, d(g)?),
        // product rule
        Expr::Bin(BinOp::Mul, f, g) => add(mul(d(f)?, Expr::clone(g)), mul(Expr::clone(f), d(g)?)),
        // quotient rule
        Expr::Bin(BinOp::Div, f, g) => {
            div(sub(mul(d(f)?, Expr::clone(g)), mul(Expr::clone(f), d(g)?)), pow(Expr::clone(g), num(2)))
        }
        // f^0 is 1 everywhere, so its derivative is 0 everywhere: the power rule's
        // 0·f^(−1)·f′ would be undefined where f = 0
        Expr::Bin(BinOp::Pow, _, g) if matches!(&**g, Expr::Num(n) if n.is_int(0)) => num(0),
        // power rule: n f^(n-1) f', with n − 1 worked out when n is a number (f^(1 − 1)
        // differentiated again would be 0·f^(1 − 1 − 1)·f′: a hole where f = 0)
        Expr::Bin(BinOp::Pow, f, g) if !free_vars(g).contains(var) => {
            let lower = match &**g {
                Expr::Num(n) => Number::fold(BinOp::Sub, *n, Number::int(1)).map(Expr::Num),
                _ => None,
            };
            let lower = lower.unwrap_or_else(|| sub(Expr::clone(g), num(1)));
            mul(mul(Expr::clone(g), pow(Expr::clone(f), lower)), d(f)?)
        }
        // general: (f^g)' = f^g (g' ln f + g f'/f)
        Expr::Bin(BinOp::Pow, f, g) => mul(
            expr.clone(),
            add(mul(d(g)?, call(Func::Ln, Expr::clone(f))), mul(Expr::clone(g), div(d(f)?, Expr::clone(f)))),
        ),
        // chain rule
        Expr::Call(func, u) => mul(derivative_of(*func, u), d(u)?),
        // ψ⁽ⁿ⁾′ = ψ⁽ⁿ⁺¹⁾, chain rule on x; the order n must not depend on var
        Expr::Call2(Func2::Polygamma, n, x) if !free_vars(n).contains(var) => {
            let next = Expr::call2(Func2::Polygamma, add(Expr::clone(n), num(1)), Expr::clone(x));
            mul(next, d(x)?)
        }
        // `return`, not `?`: in a debug build each `?` here adds a Result to every level of
        // this recursion, and one more overflowed the 1 MB stack in tests/stress.rs
        Expr::Call2(Func2::Beta, a, b) => return diff_beta(expr, a, b, var),
        Expr::Call2(Func2::BesselJ, n, x) => return diff_bessel_j(n, x, var),
        Expr::Call2(func @ (Func2::Min | Func2::Max | Func2::Polygamma), _, _) => {
            return Err(cant_differentiate(*func, var));
        }
        Expr::Diff(_, _) => d(&expand_calculus(expr)?)?,
        Expr::Integrate { f, var: t, lo, hi } => diff_integral(f, t, lo, hi, var)?,
        Expr::Guarded(..) => unreachable!("handled above"),
    })
}

/// d/dvar B(a, b), where `beta` is the call itself: ∂B/∂a = B·(ψ(a) − ψ(a + b)), and the
/// same in b. Only an argument that depends on var gets a term: (ψ(a) − ψ(a + b))·0 would
/// leave a needless {digamma(a) defined}. Its own function, not an arm of `derivative`, so
/// its locals don't widen every level of that recursion (the 1 MB stack in tests/stress.rs).
fn diff_beta(beta: &Expr, a: &Expr, b: &Expr, var: &str) -> Result<Expr> {
    let psi_sum = || call(Func::Digamma, add(a.clone(), b.clone()));
    let mut terms = Vec::new();
    for arg in [a, b] {
        if free_vars(arg).contains(var) {
            terms.push(mul(sub(call(Func::Digamma, arg.clone()), psi_sum()), derivative(arg, var)?));
        }
    }
    let chain = terms.into_iter().reduce(add).expect("beta depends on var, so one argument does");
    Ok(mul(beta.clone(), chain))
}

fn cant_differentiate(func: Func2, var: &str) -> MathError {
    MathError::new(format!("Can't differentiate {}() with respect to {var}", func.name()))
}

/// d/dvar Jₙ(x) = (J₍ₙ₋₁₎(x) − J₍ₙ₊₁₎(x))/2 · x′, and J₀′ = −J₁ (the textbook form, since
/// J₋₁ = −J₁). The order n must not depend on var. Its own function, like `diff_beta`.
fn diff_bessel_j(n: &Expr, x: &Expr, var: &str) -> Result<Expr> {
    if free_vars(n).contains(var) {
        return Err(cant_differentiate(Func2::BesselJ, var));
    }
    let j = |order: Expr| Expr::call2(Func2::BesselJ, order, x.clone());
    // n ± 1, worked out when n is a number: besselJ(3, x), not besselJ(2 + 1, x)
    let shifted = |op: BinOp| {
        match n {
            Expr::Num(value) => Number::fold(op, *value, Number::int(1)).map(Expr::Num),
            _ => None,
        }
        .unwrap_or_else(|| Expr::bin(op, n.clone(), num(1)))
    };
    let outer = match n {
        Expr::Num(value) if value.is_int(0) => neg(j(num(1))),
        _ => div(sub(j(shifted(BinOp::Sub)), j(shifted(BinOp::Add))), num(2)),
    };
    Ok(mul(outer, derivative(x, var)?))
}

/// Fundamental theorem of calculus: d/dx ∫_a^b f(t) dt = f(b) b' − f(a) a'.
fn diff_integral(f: &Expr, t: &str, a: &Expr, b: &Expr, var: &str) -> Result<Expr> {
    let mut integrand_vars = free_vars(f);
    integrand_vars.remove(t);
    if integrand_vars.contains(var) {
        return Err(MathError::new(format!(
            "Can't differentiate an integral whose integrand depends on {var}"
        )));
    }
    Ok(sub(mul(substitute(f, t, b)?, derivative(b, var)?), mul(substitute(f, t, a)?, derivative(a, var)?)))
}

/// Replace every `diff(f, x)` in the tree with the actual derivative.
///
/// `integrate(...)` is left in place: it's evaluated numerically when compiled.
pub fn expand_calculus(expr: &Expr) -> Result<Expr> {
    Ok(match expr {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => expr.clone(),
        Expr::Neg(f) => neg(expand_calculus(f)?),
        Expr::Bin(op, f, g) => Expr::bin(*op, expand_calculus(f)?, expand_calculus(g)?),
        Expr::Call(func, f) => call(*func, expand_calculus(f)?),
        Expr::Call2(func, f, g) => Expr::call2(*func, expand_calculus(f)?, expand_calculus(g)?),
        Expr::Diff(f, Some(x)) => diff(f, x)?,
        Expr::Diff(f, None) => {
            let vars = free_vars(f);
            match vars.first() {
                Some(only) if vars.len() == 1 => diff(f, only)?,
                _ => {
                    let names = if vars.is_empty() {
                        "none".to_string()
                    } else {
                        vars.into_iter().collect::<Vec<_>>().join(", ")
                    };
                    return Err(MathError::new(format!(
                        "diff() needs a variable when the expression has variables {names}: write diff(f, x)"
                    )));
                }
            }
        }
        Expr::Integrate { f, var, lo, hi } => Expr::Integrate {
            f: Box::new(expand_calculus(f)?),
            var: var.clone(),
            lo: Box::new(expand_calculus(lo)?),
            hi: Box::new(expand_calculus(hi)?),
        },
        Expr::Guarded(..) => each_child(expr, expand_calculus)?,
    })
}

/// The same node with `f` applied to each child (for a guarded node: its value and every
/// expression in its conditions).
fn each_child(expr: &Expr, mut f: impl FnMut(&Expr) -> Result<Expr>) -> Result<Expr> {
    let parts = children(expr).into_iter().map(&mut f).collect::<Result<Vec<Expr>>>()?;
    Ok(expr.with_children(parts))
}

/// Replace every free occurrence of `var` with `value`.
///
/// `diff(f, x)` can't be substituted into before it's worked out (∂/∂x of f at x = 3
/// isn't ∂/∂x of f(3)), so those are expanded first, which can fail.
pub fn substitute(expr: &Expr, var: &str, value: &Expr) -> Result<Expr> {
    let sub_in = |e: &Expr| substitute(e, var, value);
    Ok(match expr {
        Expr::Num(_) | Expr::Const(_) => expr.clone(),
        Expr::Var(name) if name == var => value.clone(),
        Expr::Var(_) => expr.clone(),
        Expr::Neg(f) => neg(sub_in(f)?),
        Expr::Bin(op, f, g) => Expr::bin(*op, sub_in(f)?, sub_in(g)?),
        Expr::Call(func, f) => call(*func, sub_in(f)?),
        Expr::Call2(func, f, g) => Expr::call2(*func, sub_in(f)?, sub_in(g)?),
        Expr::Diff(_, _) if !free_vars(expr).contains(var) => expr.clone(),
        Expr::Diff(_, _) => sub_in(&expand_calculus(expr)?)?,
        Expr::Integrate { f, var: t, lo, hi } => Expr::Integrate {
            // t is bound inside the integrand: an outer t is a different variable
            f: Box::new(if t == var { Expr::clone(f) } else { sub_in(f)? }),
            var: t.clone(),
            lo: Box::new(sub_in(lo)?),
            hi: Box::new(sub_in(hi)?),
        },
        Expr::Guarded(..) => each_child(expr, sub_in)?,
    })
}

/// Replace every free occurrence of each name in `values` with its value, all at once:
/// with x → y and y → x, `x - y` becomes `y - x`.
///
/// An integral's bound variable is renamed when a value would be captured by it: with
/// x → t, `integrate(x*t, t, 0, 1)` becomes `integrate(t*u, u, 0, 1)`, not `∫ t*t dt`.
pub fn substitute_all(expr: &Expr, values: &BTreeMap<String, Expr>) -> Result<Expr> {
    let sub_in = |e: &Expr| substitute_all(e, values);
    Ok(match expr {
        Expr::Num(_) | Expr::Const(_) => expr.clone(),
        Expr::Var(name) => values.get(name).cloned().unwrap_or_else(|| expr.clone()),
        Expr::Neg(f) => neg(sub_in(f)?),
        Expr::Bin(op, f, g) => Expr::bin(*op, sub_in(f)?, sub_in(g)?),
        Expr::Call(func, f) => call(*func, sub_in(f)?),
        Expr::Call2(func, f, g) => Expr::call2(*func, sub_in(f)?, sub_in(g)?),
        Expr::Diff(_, _) if free_vars(expr).iter().all(|v| !values.contains_key(v)) => expr.clone(),
        Expr::Diff(_, _) => sub_in(&expand_calculus(expr)?)?,
        Expr::Integrate { f, var: t, lo, hi } => {
            let mut inner = values.clone();
            inner.remove(t); // t is bound inside the integrand: an outer t is a different variable
            let used = free_vars(f);
            let captured =
                inner.iter().any(|(name, value)| used.contains(name) && free_vars(value).contains(t));
            let (f, t) = if captured {
                let mut taken = used;
                bound_vars(f, &mut taken);
                for value in inner.values() {
                    taken.extend(free_vars(value));
                }
                let fresh = fresh_name(&taken)?;
                let renamed = substitute(f, t, &Expr::var(&fresh))?;
                (renamed, fresh)
            } else {
                (Expr::clone(f), t.clone())
            };
            Expr::Integrate {
                f: Box::new(substitute_all(&f, &inner)?),
                var: t,
                lo: Box::new(sub_in(lo)?),
                hi: Box::new(sub_in(hi)?),
            }
        }
        Expr::Guarded(..) => each_child(expr, sub_in)?,
    })
}

/// Adds the variables bound by integrals anywhere in `expr`.
fn bound_vars(expr: &Expr, names: &mut BTreeSet<String>) {
    match expr {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => {}
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => bound_vars(f, names),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => {
            bound_vars(a, names);
            bound_vars(b, names);
        }
        Expr::Integrate { f, var, lo, hi } => {
            names.insert(var.clone());
            for part in [f, lo, hi] {
                bound_vars(part, names);
            }
        }
        Expr::Guarded(..) => {
            for part in children(expr) {
                bound_vars(part, names);
            }
        }
    }
}

/// A one-letter variable name not in `taken` (and not `e`, which reads as the constant).
fn fresh_name(taken: &BTreeSet<String>) -> Result<String> {
    "uvwsrqponmlkjihgfdcbaUVWSRQPONMLKJIHGFDCBA"
        .chars()
        .map(String::from)
        .find(|name| !taken.contains(name))
        .ok_or_else(|| MathError::new("Too many variables to rename an integral's variable"))
}
