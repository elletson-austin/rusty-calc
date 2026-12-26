//! `Expr` (a result, worked out) → `Math`.

use std::collections::BTreeSet;

use mathcore::{BinOp, Condition, Expr, Func};

use crate::build::{self, Cond, Ctx, Piece};
use crate::calls;
use crate::math::Math;

/// A worked-out expression as it would be written by hand; `vectors` as in `from_syntax`.
#[must_use]
pub fn from_expr(expr: &Expr, vectors: &BTreeSet<String>) -> Math {
    let mut ctx = Ctx::new(vectors);
    let piece = convert(&mut ctx, expr, 0);
    ctx.finish(piece)
}

/// One condition as `from_expr` writes it beside a value: `a ≠ 0`.
#[must_use]
pub fn from_condition(holds: &Condition, vectors: &BTreeSet<String>) -> Math {
    let mut ctx = Ctx::new(vectors);
    let math = condition(&mut ctx, holds, 0);
    ctx.finish(Piece::new(math, 0))
}

fn convert(ctx: &mut Ctx, expr: &Expr, depth: usize) -> Piece {
    if !ctx.visit(depth) {
        return Ctx::too_big();
    }
    match expr {
        Expr::Num(n) => build::number(n),
        Expr::Const(c) => build::constant(c.name()),
        Expr::Var(name) => ctx.name(name.as_str(), false),
        Expr::Neg(inner) => build::neg(go(ctx, inner, depth)),
        Expr::Bin(op, left, right) => binary(ctx, *op, left, right, depth),
        // an exact number in a logarithm is its fraction, as it prints: ln(3/2), not ln(1.5)
        Expr::Call(func, arg) => {
            let shown = go(ctx, arg, depth);
            let fraction = match &**arg {
                Expr::Num(n) if matches!(func, Func::Ln | Func::Log) => n.fraction_text(),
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
                | Expr::Guarded(..) => None,
            };
            calls::call(func.name(), vec![fraction.map_or(shown, |t| build::written(&t))])
        }
        Expr::Call2(func, a, b) => {
            let args = vec![go(ctx, a, depth), go(ctx, b, depth)];
            calls::call(func.name(), args)
        }
        Expr::Diff(f, var) => {
            let mut args = vec![go(ctx, f, depth)];
            args.extend(var.iter().map(|v| ctx.name(v.as_str(), false)));
            calls::call("diff", args)
        }
        Expr::Integrate { f, var, lo, hi } => {
            let args = vec![
                go(ctx, f, depth),
                ctx.name(var.as_str(), false),
                go(ctx, lo, depth),
                go(ctx, hi, depth),
            ];
            calls::call("integrate", args)
        }
        Expr::RootSum { poly, var, body } => {
            let args = vec![go(ctx, poly, depth), ctx.name(var.as_str(), false), go(ctx, body, depth)];
            calls::call("rootsum", args)
        }
        Expr::Sum { kind, f, var, lo, hi } => {
            let args = vec![
                go(ctx, f, depth),
                ctx.name(var.as_str(), false),
                go(ctx, lo, depth),
                go(ctx, hi, depth),
            ];
            calls::call(kind.name(), args)
        }
        Expr::Piecewise { pieces, otherwise } => {
            let pieces =
                pieces.iter().map(|(c, v)| (go(ctx, v, depth).math, condition(ctx, c, depth + 1))).collect();
            let otherwise = otherwise.as_ref().map(|v| convert(ctx, v, depth + 1).math);
            build::cases(pieces, otherwise)
        }
        Expr::Guarded(value, conditions) => {
            let value = go(ctx, value, depth);
            let conditions = conditions.iter().map(|c| condition(ctx, c, depth + 1)).collect();
            build::guarded(value, conditions)
        }
    }
}

fn go(ctx: &mut Ctx, expr: &Expr, depth: usize) -> Piece {
    convert(ctx, expr, depth + 1)
}

fn binary(ctx: &mut Ctx, op: BinOp, left: &Expr, right: &Expr, depth: usize) -> Piece {
    if let (BinOp::Add, Expr::Neg(inner)) = (op, right) {
        let l = convert(ctx, left, depth + 1);
        let r = convert(ctx, inner, depth + 1);
        return build::sub(l, r);
    }
    let l = convert(ctx, left, depth + 1);
    // an exact exponent that isn't whole is its fraction, as it prints: x^(1/4), not x^0.25
    let fraction = match right {
        Expr::Num(n) if op == BinOp::Pow => n.fraction_text(),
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
        | Expr::Guarded(..) => None,
    };
    let r = match fraction {
        Some(text) => build::written(&text),
        None => convert(ctx, right, depth + 1),
    };
    match op {
        BinOp::Add => build::add(l, r),
        BinOp::Sub => build::sub(l, r),
        BinOp::Mul => build::mul(l, r),
        BinOp::Div => build::div(l, r),
        BinOp::Pow => build::pow(l, r),
    }
}

fn condition(ctx: &mut Ctx, condition: &Condition, depth: usize) -> Math {
    let mut show = |e: &Expr| convert(ctx, e, depth + 1).math;
    build::condition(match condition {
        Condition::NonZero(e) => Cond::NotEqual(show(e), Math::atom(crate::math::AtomKind::Number, "0")),
        Condition::Defined(e) => Cond::Defined(show(e)),
        Condition::Integer(e) => Cond::Integer(show(e)),
        Condition::NotInteger(e) => Cond::NotInteger(show(e)),
        Condition::Compare { sides, ops } => Cond::Compare(sides.iter().map(show).collect(), ops.clone()),
    })
}
