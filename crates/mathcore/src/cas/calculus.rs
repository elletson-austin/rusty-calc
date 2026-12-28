//! Symbolic calculus on expression trees. Every function here is pure.

use std::collections::{BTreeMap, BTreeSet};

use crate::cas::simplify::simplify_keeping_holes;
use crate::lang::binding::{Binder, binder, rebound};
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, Rel, SumKind, Var, children, depth,
    free_vars, infinite_bound, size,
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
        // 0 except at a jump, where neither has a derivative: flat between whole numbers,
        // so the guard is that u is not one (D3). Duals said so from the start
        // (numeric/dual.rs gives NaN there); `Condition::NotInteger` is how `diff` says it.
        Func::Floor | Func::Ceil => Expr::guarded(num(0), vec![Condition::NotInteger(u())]),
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

// `derivative` and the rules below are the path every level of the recursion takes. In a
// debug build a frame holds every local and temporary of its function, whichever arm runs,
// so `derivative` only dispatches, and each rule is its own small function: it recurses
// into `derivative` directly (no closure: that was a second frame per level) and builds its
// result in out-of-line helpers. (One `match` doing everything took ~9 KB per level, and
// `hessdet` of the deepest sin(…) needed ~920 KB of the 1 MB stack; derivatives.md.)

fn derivative(expr: &Expr, var: &str) -> Result<Expr> {
    match expr {
        // a derivative is defined at most where the function is: d/dx (f {g}) = f′ {g}, the
        // conditions kept even when f doesn't depend on x (d/dx (1 {y ≠ 0}) is 0 {y ≠ 0})
        Expr::Guarded(f, conditions) => guarded_rule(f, conditions, var),
        // each piece differentiated, its condition kept: where nothing holds it has no value
        // either way, so the conditions count even when no piece depends on var (7d)
        Expr::Piecewise { pieces, otherwise } => piecewise_rule(pieces, otherwise.as_deref(), var),
        // anything that doesn't depend on var is a constant
        _ if !depends_on(expr, var) => Ok(num(0)),
        Expr::Num(_) | Expr::Const(_) => Ok(num(0)),
        Expr::Var(_) => Ok(num(1)), // it must be var itself, or depends_on would have said no
        Expr::Neg(f) => derivative(f, var).map(neg),
        Expr::Bin(op @ (BinOp::Add | BinOp::Sub), f, g) => sum_rule(*op, f, g, var),
        Expr::Bin(BinOp::Mul, f, g) => product_rule(f, g, var),
        Expr::Bin(BinOp::Div, f, g) => quotient_rule(f, g, var),
        Expr::Bin(BinOp::Pow, f, g) => power_rule(expr, f, g, var),
        Expr::Call(func, u) => chain_rule(*func, u, var),
        Expr::Call2(func, a, b) => two_argument_rule(expr, *func, a, b, var),
        Expr::Diff(_, _) => diff_of_diff(expr, var),
        Expr::Integrate { f, var: t, lo, hi } => diff_integral(f, t, lo, hi, var),
        Expr::RootSum { poly, var: z, body } => diff_root_sum(poly, z, body, var),
        Expr::Sum { kind, f, var: n, lo, hi } => diff_sum(*kind, f, n, lo, hi, var),
    }
}

/// d/dx of a piecewise function: each piece's value differentiated, the conditions kept. At
/// a boundary the one-sided derivative of the piece that holds there is what comes out (a
/// corner like `{x < 0: -x, x}` at 0 gives 1, where there is none: a known limit, as with
/// `abs`; analysis.md, 7d).
#[inline(never)]
fn piecewise_rule(pieces: &[(Condition, Expr)], otherwise: Option<&Expr>, var: &str) -> Result<Expr> {
    let mut derived = Vec::with_capacity(pieces.len());
    for (condition, value) in pieces {
        derived.push((condition.clone(), derivative(value, var)?));
    }
    let otherwise = otherwise.map(|value| derivative(value, var)).transpose()?.map(Box::new);
    Ok(Expr::Piecewise { pieces: derived, otherwise })
}

/// d/dx Σ f(n, x) = Σ ∂f/∂x: the bounds are whole numbers taken from a and b, so a bound that
/// moves with x makes steps, not a slope (the jumps are where ⌊b⌋ jumps). For a product,
/// (∏f)′ = ∏f · Σ f′/f, undefined where a term is 0 (a known limit: the true derivative
/// exists there). `n` isn't x (a bound variable isn't free), or only the bounds depend on it.
#[inline(never)]
fn diff_sum(kind: SumKind, f: &Expr, n: &Var, lo: &Expr, hi: &Expr, var: &str) -> Result<Expr> {
    if n == var {
        return Ok(num(0));
    }
    let df = derivative(f, var)?;
    let over = |body: Expr| Expr::Sum {
        kind: SumKind::Sum,
        f: Box::new(body),
        var: n.clone(),
        lo: Box::new(lo.clone()),
        hi: Box::new(hi.clone()),
    };
    Ok(match kind {
        SumKind::Sum => over(df),
        SumKind::Product => {
            let whole = Expr::Sum {
                kind,
                f: Box::new(f.clone()),
                var: n.clone(),
                lo: Box::new(lo.clone()),
                hi: Box::new(hi.clone()),
            };
            mul(whole, over(div(df, f.clone())))
        }
    })
}

/// d/dx Σ f(α, x) over the roots α of p = Σ ∂f/∂x(α, x): p has no x in it, so its roots
/// don't move (I3c2). z ≠ x here: a bound z isn't free, so `derivative` answered 0. When p
/// does hold x, its roots move with x, and `diff_moving_root_sum` gives the implicit
/// function theorem's answer instead of refusing (D6).
#[inline(never)]
fn diff_root_sum(poly: &Expr, z: &Var, body: &Expr, var: &str) -> Result<Expr> {
    if depends_on(poly, var) {
        return diff_moving_root_sum(poly, z, body, var);
    }
    let body = derivative(body, var)?;
    Ok(Expr::RootSum { poly: Box::new(poly.clone()), var: z.clone(), body: Box::new(body) })
}

/// d/dx Σ_{p(z)=0} f(z, x) when p's coefficients hold x, so each root is really z(x) (D6,
/// derivatives.md: "the symbolic gaps"). By the implicit function theorem — the same one
/// `implicitdiff` uses (`derivatives/implicit.rs`) — differentiating p(z(x), x) = 0 gives
/// p_z·z′ + p_x = 0, so z′ = −p_x/p_z, and the chain rule turns d/dx f(z(x), x) into
/// f_x + f_z·z′ = f_x − f_z·p_x/p_z at each root: again a sum over the same p, since the set
/// of roots hasn't changed, only how each one moves.
///
/// The formula needs p_z ≠ 0 at the root (a simple root): where p has a repeated root the
/// implicit function theorem doesn't apply, and guessing an answer there would be exactly
/// the "opinion in the math" decision 4 forbids. p has *some* repeated root exactly where p
/// and p_z share one, i.e. where `resultant(p, p_z, z)` is 0 (critical-points.md): that
/// expression has no z left in it, so — unlike p_z ≠ 0 itself, a condition on the bound root
/// — it can guard the sum as a whole instead of each term, the same way `implicitdiff`
/// carries F_y ≠ 0 (C2c′), not assumed away. (A per-term `z ≠ 0`-style guard inside the body
/// would make the root sum opaque to `Canon` — `holds_a_guard`, I3c2 — so nothing in it would
/// simplify; this guard, free of z, keeps the sum simplifiable.)
#[inline(never)]
fn diff_moving_root_sum(poly: &Expr, z: &Var, body: &Expr, var: &str) -> Result<Expr> {
    let (px, pz) = (derivative(poly, var)?, derivative(poly, z.as_str())?);
    let (fx, fz) = (derivative(body, var)?, derivative(body, z.as_str())?);
    // Whether p has no repeated root in z, everywhere: res(p, p_z, z) ≠ 0. The resultant
    // itself has a work limit (Sylvester matrix rows = the two degrees added, MAX_SYLVESTER);
    // past it, the honest answer is that the check couldn't be done, about the root sum, not
    // about a matrix.
    let not_repeated = crate::cas::resultant::resultant(poly, &pz, z.as_str()).map_err(|e| {
        MathError::new(format!(
            "can't differentiate a root sum in {var}: whether its polynomial has a repeated \
             root in {z} couldn't be checked ({e})"
        ))
    })?;
    // Decided false (no x left to make it otherwise): p has a repeated root in z for every
    // value of var, so the theorem never applies here, not "can't tell" (C4k: a guard
    // decided false is resolved, not printed).
    if crate::cas::simplify::decided(&Condition::NonZero(not_repeated.clone())) == Some(false) {
        return Err(MathError::new(format!(
            "can't differentiate a root sum in {var}: its polynomial has a repeated root in \
             {z} for every {var} (the implicit function theorem needs a simple root)"
        )));
    }
    let rate = neg(div(px, pz));
    let new_body = add(fx, mul(fz, rate));
    let sum = Expr::RootSum { poly: Box::new(poly.clone()), var: z.clone(), body: Box::new(new_body) };
    Ok(Expr::guarded(sum, vec![Condition::NonZero(not_repeated)]))
}

/// Whether `expr` changes with `var`. Out of line: `free_vars` builds a set.
#[inline(never)]
fn depends_on(expr: &Expr, var: &str) -> bool {
    free_vars(expr).contains(var)
}

#[inline(never)]
fn guarded_rule(f: &Expr, conditions: &[Condition], var: &str) -> Result<Expr> {
    let df = derivative(f, var)?;
    Ok(Expr::guarded(df, conditions.to_vec()))
}

/// (f ± g)′ = f′ ± g′
#[inline(never)]
fn sum_rule(op: BinOp, f: &Expr, g: &Expr, var: &str) -> Result<Expr> {
    let df = derivative(f, var)?;
    let dg = derivative(g, var)?;
    Ok(Expr::bin(op, df, dg))
}

/// (fg)′ = f′g + fg′
#[inline(never)]
fn product_rule(f: &Expr, g: &Expr, var: &str) -> Result<Expr> {
    let df = derivative(f, var)?;
    let dg = derivative(g, var)?;
    Ok(product(f, g, df, dg))
}

#[inline(never)]
fn product(f: &Expr, g: &Expr, df: Expr, dg: Expr) -> Expr {
    add(mul(df, g.clone()), mul(f.clone(), dg))
}

/// (f/g)′ = (f′g − fg′)/g²
#[inline(never)]
fn quotient_rule(f: &Expr, g: &Expr, var: &str) -> Result<Expr> {
    let df = derivative(f, var)?;
    let dg = derivative(g, var)?;
    Ok(quotient(f, g, df, dg))
}

#[inline(never)]
fn quotient(f: &Expr, g: &Expr, df: Expr, dg: Expr) -> Expr {
    div(sub(mul(df, g.clone()), mul(f.clone(), dg)), pow(g.clone(), num(2)))
}

/// Powers: f^0 is 1 everywhere, so its derivative is 0 everywhere (the power rule's
/// 0·f^(−1)·f′ would be undefined where f = 0); n f^(n−1) f′ when the exponent doesn't
/// depend on var; otherwise (f^g)′ = f^g (g′ ln f + g f′/f).
#[inline(never)]
fn power_rule(expr: &Expr, f: &Expr, g: &Expr, var: &str) -> Result<Expr> {
    if matches!(g, Expr::Num(n) if n.is_int(0)) {
        return Ok(num(0));
    }
    if !depends_on(g, var) {
        let df = derivative(f, var)?;
        return Ok(power(f, g, df));
    }
    // g′ first, as the formula reads (and as errors were always found)
    let dg = derivative(g, var)?;
    let df = derivative(f, var)?;
    Ok(general_power(expr, f, g, df, dg))
}

/// n f^(n−1) f′, with n − 1 worked out when n is a number (f^(1 − 1) differentiated again
/// would be 0·f^(1 − 1 − 1)·f′: a hole where f = 0).
#[inline(never)]
fn power(f: &Expr, g: &Expr, df: Expr) -> Expr {
    let lower = match g {
        Expr::Num(n) => Number::fold(BinOp::Sub, n, &Number::int(1)).map(Expr::Num),
        Expr::Const(_)
        | Expr::Var(_)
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
    };
    let lower = lower.unwrap_or_else(|| sub(g.clone(), num(1)));
    mul(mul(g.clone(), pow(f.clone(), lower)), df)
}

#[inline(never)]
fn general_power(expr: &Expr, f: &Expr, g: &Expr, df: Expr, dg: Expr) -> Expr {
    mul(expr.clone(), add(mul(dg, call(Func::Ln, f.clone())), mul(g.clone(), div(df, f.clone()))))
}

/// f(u)′ = f′(u)·u′
#[inline(never)]
fn chain_rule(func: Func, u: &Expr, var: &str) -> Result<Expr> {
    let du = derivative(u, var)?;
    Ok(chained(func, u, du))
}

#[inline(never)]
fn chained(func: Func, u: &Expr, du: Expr) -> Expr {
    mul(derivative_of(func, u), du)
}

#[inline(never)]
fn two_argument_rule(expr: &Expr, func: Func2, a: &Expr, b: &Expr, var: &str) -> Result<Expr> {
    match func {
        // ψ⁽ⁿ⁾′ = ψ⁽ⁿ⁺¹⁾, chain rule on x; the order n must not depend on var
        Func2::Polygamma if !depends_on(a, var) => {
            let dx = derivative(b, var)?;
            Ok(mul(Expr::call2(Func2::Polygamma, add(a.clone(), num(1)), b.clone()), dx))
        }
        Func2::Beta => diff_beta(expr, a, b, var),
        Func2::BesselJ => diff_bessel_j(a, b, var),
        Func2::Min | Func2::Max => diff_min_max(func, a, b, var),
        Func2::Polygamma => Err(cant_differentiate(func, var)),
    }
}

/// d/dvar of min(a, b) or max(a, b) (D4): whichever side is taken, differentiated, as a
/// piecewise on which side that is. Where the two are equal there is no derivative — a
/// kink (decision 5) — so no piece covers it and there is no `otherwise`, which is how a
/// piecewise says "no value here". The dual path has said the same from the start
/// (`numeric/dual.rs`: NaN where the sides are equal); this is `diff` saying it, so a
/// formula and a value at a point agree, and min/max are no longer the one place where
/// only one path has an answer.
///
/// ```text
/// diff(min(x, x^2), x)   {x < x^2: 1, x^2 < x: 2*x}
/// diff(max(x, 1), x)     {1 < x: 1, x < 1: 0}
/// ```
#[inline(never)]
fn diff_min_max(func: Func2, a: &Expr, b: &Expr, var: &str) -> Result<Expr> {
    let (first, second) = match func {
        // min takes a where a < b; max takes a where b < a
        Func2::Min => (a, b),
        Func2::Max => (b, a),
        Func2::Polygamma | Func2::Beta | Func2::BesselJ => {
            return Err(cant_differentiate(func, var));
        }
    };
    let (da, db) = (derivative(a, var)?, derivative(b, var)?);
    // Where both sides change alike there is a derivative even at a tie, since whichever
    // side is taken has the same rate (min(x + 1, x + 1), and min(x, x + 1) too): no
    // piecewise, and no hole. The dual path makes the same exception.
    if da == db {
        return Ok(da);
    }
    let less = |left: &Expr, right: &Expr| Condition::Compare {
        sides: vec![left.clone(), right.clone()],
        ops: vec![Rel::Less],
    };
    Ok(Expr::Piecewise {
        pieces: vec![(less(first, second), da), (less(second, first), db)],
        otherwise: None,
    })
}

/// d/dvar of a `diff(…)` inside: worked out first, then differentiated.
#[inline(never)]
fn diff_of_diff(expr: &Expr, var: &str) -> Result<Expr> {
    let inner = expand_calculus(expr)?;
    derivative(&inner, var)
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
            Expr::Num(value) => Number::fold(op, value, &Number::int(1)).map(Expr::Num),
            Expr::Const(_)
            | Expr::Var(_)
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
        .unwrap_or_else(|| Expr::bin(op, n.clone(), num(1)))
    };
    let outer = match n {
        Expr::Num(value) if value.is_int(0) => neg(j(num(1))),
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
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => div(sub(j(shifted(BinOp::Sub)), j(shifted(BinOp::Add))), num(2)),
    };
    Ok(mul(outer, derivative(x, var)?))
}

/// Fundamental theorem of calculus: d/dx ∫_a^b f(t) dt = f(b) b' − f(a) a'.
fn diff_integral(f: &Expr, t: &Var, a: &Expr, b: &Expr, var: &str) -> Result<Expr> {
    let mut integrand_vars = free_vars(f);
    integrand_vars.remove(t.as_str());
    if integrand_vars.contains(var) {
        return Err(MathError::new(format!(
            "Can't differentiate an integral whose integrand depends on {var}"
        )));
    }
    Ok(sub(at_bound(f, t, b, var)?, at_bound(f, t, a, var)?))
}

/// f(bound)·bound′; nothing for an infinite bound, where f is never put.
fn at_bound(f: &Expr, t: &Var, bound: &Expr, var: &str) -> Result<Expr> {
    if infinite_bound(bound).is_some() {
        return Ok(Expr::int(0));
    }
    Ok(mul(substitute(f, t.as_str(), bound)?, derivative(bound, var)?))
}

/// Replace every `diff(f, x)` in the tree with the actual derivative.
///
/// `integrate(...)` is left in place: it's evaluated numerically when compiled.
///
/// Every level of the tree passes through here, so it only dispatches, as `derivative`
/// does (its one `match` with a `?` in each arm was the deepest frame left once
/// `derivative` was split up).
pub fn expand_calculus(expr: &Expr) -> Result<Expr> {
    match expr {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => Ok(expr.clone()),
        Expr::Neg(f) => expand_calculus(f).map(neg),
        Expr::Bin(op, f, g) => expand_bin(*op, f, g),
        Expr::Call(func, f) => expand_call(*func, f),
        Expr::Call2(func, f, g) => expand_call2(*func, f, g),
        Expr::Diff(f, Some(x)) => diff(f, x.as_str()),
        Expr::Diff(f, None) => diff_in_its_variable(f),
        Expr::Integrate { f, var, lo, hi } => expand_integral(f, var, lo, hi),
        Expr::RootSum { .. } | Expr::Sum { .. } | Expr::Piecewise { .. } | Expr::Guarded(..) => {
            each_child(expr, expand_calculus)
        }
    }
}

#[inline(never)]
fn expand_bin(op: BinOp, f: &Expr, g: &Expr) -> Result<Expr> {
    let f = expand_calculus(f)?;
    let g = expand_calculus(g)?;
    Ok(Expr::bin(op, f, g))
}

#[inline(never)]
fn expand_call(func: Func, f: &Expr) -> Result<Expr> {
    let f = expand_calculus(f)?;
    Ok(call(func, f))
}

#[inline(never)]
fn expand_call2(func: Func2, f: &Expr, g: &Expr) -> Result<Expr> {
    let f = expand_calculus(f)?;
    let g = expand_calculus(g)?;
    Ok(Expr::call2(func, f, g))
}

#[inline(never)]
fn expand_integral(f: &Expr, var: &Var, lo: &Expr, hi: &Expr) -> Result<Expr> {
    let f = expand_calculus(f)?;
    let lo = expand_calculus(lo)?;
    let hi = expand_calculus(hi)?;
    Ok(Expr::Integrate { f: Box::new(f), var: var.clone(), lo: Box::new(lo), hi: Box::new(hi) })
}

/// `diff(f)` with no variable written: f's one variable, or an error naming them.
#[inline(never)]
fn diff_in_its_variable(f: &Expr) -> Result<Expr> {
    let vars = free_vars(f);
    match vars.first() {
        Some(only) if vars.len() == 1 => diff(f, only),
        _ => {
            let names = if vars.is_empty() {
                "none".to_string()
            } else {
                vars.into_iter().collect::<Vec<_>>().join(", ")
            };
            Err(MathError::new(format!(
                "diff() needs a variable when the expression has variables {names}: write diff(f, x)"
            )))
        }
    }
}

/// The same node with `f` applied to each child (for a guarded node: its value and every
/// expression in its conditions).
fn each_child(expr: &Expr, mut f: impl FnMut(&Expr) -> Result<Expr>) -> Result<Expr> {
    let parts = children(expr).into_iter().map(&mut f).collect::<Result<Vec<Expr>>>()?;
    Ok(expr.with_children(parts))
}

/// Replace every free occurrence of `var` with `value`: `substitute_all` of the one name.
pub fn substitute(expr: &Expr, var: &str, value: &Expr) -> Result<Expr> {
    substitute_all(expr, &BTreeMap::from([(var.to_string(), value.clone())]))
}

/// `substitute_all` into a node that binds a variable (lang/binding.rs says where). The
/// parts it binds don't see an outer variable of its name; it's renamed first when a value
/// put in there would be captured by it. The renaming goes in with the values, all at once,
/// so a value for the new name never touches it. Out of `substitute_all`'s frame.
#[inline(never)]
fn substitute_bound(expr: &Expr, values: &BTreeMap<String, Expr>) -> Result<Expr> {
    let Binder { var, inside, outside } = binder(expr).expect("called on a binder");
    let mut inner = values.clone();
    inner.remove(var.as_str()); // bound: an outer variable of this name is a different one
    let used: BTreeSet<String> = inside.iter().flat_map(|part| free_vars(part)).collect();
    let captured =
        inner.iter().any(|(name, value)| used.contains(name) && free_vars(value).contains(var.as_str()));
    let var = if captured {
        let mut taken = used;
        for part in &inside {
            bound_vars(part, &mut taken);
        }
        for value in inner.values() {
            taken.extend(free_vars(value));
        }
        let fresh = fresh_name(&taken)?;
        inner.insert(var.as_str().to_string(), Expr::Var(fresh.clone()));
        fresh
    } else {
        var.clone()
    };
    let mut parts = Vec::new();
    for part in inside {
        parts.push(substitute_all(part, &inner)?);
    }
    for part in outside {
        parts.push(substitute_all(part, values)?);
    }
    Ok(rebound(expr, var, parts))
}

/// Replace every free occurrence of each name in `values` with its value, all at once:
/// with x → y and y → x, `x - y` becomes `y - x`.
///
/// A bound variable (an integral's, a sum's, a root sum's) is renamed when a value would be
/// captured by it: with x → t, `integrate(x*t, t, 0, 1)` becomes `integrate(t*u, u, 0, 1)`,
/// not `∫ t*t dt`.
///
/// `diff(f, x)` can't be substituted into before it's worked out (∂/∂x of f at x = 3
/// isn't ∂/∂x of f(3)), so those are expanded first, which can fail.
pub fn substitute_all(expr: &Expr, values: &BTreeMap<String, Expr>) -> Result<Expr> {
    let sub_in = |e: &Expr| substitute_all(e, values);
    Ok(match expr {
        Expr::Num(_) | Expr::Const(_) => expr.clone(),
        Expr::Var(name) => values.get(name.as_str()).cloned().unwrap_or_else(|| expr.clone()),
        Expr::Diff(_, _) if free_vars(expr).iter().all(|v| !values.contains_key(v)) => expr.clone(),
        Expr::Diff(_, _) => sub_in(&expand_calculus(expr)?)?,
        Expr::Integrate { .. } | Expr::Sum { .. } | Expr::RootSum { .. } => substitute_bound(expr, values)?,
        Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => each_child(expr, sub_in)?,
    })
}

/// Adds the variables bound anywhere in `expr`.
fn bound_vars(expr: &Expr, names: &mut BTreeSet<String>) {
    if let Some(binder) = binder(expr) {
        names.insert(binder.var.as_str().to_string());
    }
    for part in children(expr) {
        bound_vars(part, names);
    }
}

/// A one-letter variable name not in `taken` (and not `e` or `i`, which read as the
/// constants).
pub(crate) fn fresh_name(taken: &BTreeSet<String>) -> Result<Var> {
    "uvwsrqponmlkjhgfdcbaUVWSRQPONMLKJIHGFDCBA"
        .chars()
        .map(|c| c.to_string())
        .find(|name| !taken.contains(name))
        .map(|name| Var::literal(&name))
        .ok_or_else(|| MathError::new("Too many variables to rename an integral's variable"))
}
