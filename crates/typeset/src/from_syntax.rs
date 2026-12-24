//! `Syntax` (what was written) → `Math`.

use std::collections::BTreeSet;

use mathcore::{BinOp, Syntax, SyntaxCondition};

use crate::build::{self, Cond, Ctx, Piece};
use crate::calls;
use crate::math::{AtomKind, Math};

/// What was written, as it would be written by hand. `vectors` are the names whose type is
/// a vector: each is shown with an arrow wherever it appears.
#[must_use]
pub fn from_syntax(syntax: &Syntax, vectors: &BTreeSet<String>) -> Math {
    let mut ctx = Ctx::new(vectors);
    let piece = convert(&mut ctx, syntax, 0, false);
    ctx.finish(piece)
}

fn convert(ctx: &mut Ctx, syntax: &Syntax, depth: usize, force: bool) -> Piece {
    if !ctx.visit(depth) {
        return Ctx::too_big();
    }
    match syntax {
        Syntax::Num(n) => build::number(n),
        Syntax::Const(c) => build::constant(c.name()),
        Syntax::Name { name, .. } => ctx.name(name, force),
        Syntax::Neg(inner) => build::neg(convert(ctx, inner, depth + 1, false)),
        Syntax::Bin(op, left, right) => binary(ctx, *op, left, right, depth),
        Syntax::Call { name, args, .. } => {
            let force = calls::takes_vectors(name);
            let args = args.iter().map(|a| convert(ctx, a, depth + 1, force)).collect();
            calls::call(name, args)
        }
        Syntax::UserCall { name, args, .. } => {
            let args = args.iter().map(|a| convert(ctx, a, depth + 1, false)).collect();
            let head = ctx.name(name, force).math;
            Piece::new(build::row_of(vec![head, build::arguments(args)]), build::ATOM)
        }
        Syntax::Factorial(inner) => build::factorial(convert(ctx, inner, depth + 1, false)),
        Syntax::Abs(inner) => build::abs(convert(ctx, inner, depth + 1, false)),
        // a point, `(2, 1)` (Step 9c)
        Syntax::Tuple(items) => {
            let items = items.iter().map(|i| convert(ctx, i, depth + 1, false).math).collect();
            Piece::new(Math::tuple(items), build::ATOM)
        }
        // a matrix, `[[1, 2], [3, 4]]`, in brackets; an entry `A[1, 2]` as A with 1,2 below
        Syntax::Matrix(rows) => {
            let rows = rows
                .iter()
                .map(|row| row.iter().map(|i| convert(ctx, i, depth + 1, false).math).collect())
                .collect();
            Piece::new(Math::Grid(rows), build::ATOM)
        }
        Syntax::Entry { matrix, row, column, .. } => {
            let base = convert(ctx, matrix, depth + 1, false).math;
            let at = Math::row(vec![
                Math::atom(AtomKind::Number, &row.to_string()),
                Math::atom(AtomKind::Punct, ","),
                Math::atom(AtomKind::Number, &column.to_string()),
            ]);
            Piece::new(Math::subscript(base, at), build::ATOM)
        }
        Syntax::Guarded(value, conditions) => {
            let value = convert(ctx, value, depth + 1, false);
            let conditions = conditions.iter().map(|c| condition(ctx, c, depth + 1)).collect();
            build::guarded(value, conditions)
        }
        Syntax::Piecewise { pieces, otherwise } => {
            let pieces = pieces
                .iter()
                .map(|(c, v)| (convert(ctx, v, depth + 1, false).math, condition(ctx, c, depth + 1)))
                .collect();
            let otherwise = otherwise.as_ref().map(|v| convert(ctx, v, depth + 1, false).math);
            build::cases(pieces, otherwise)
        }
    }
}

fn binary(ctx: &mut Ctx, op: BinOp, left: &Syntax, right: &Syntax, depth: usize) -> Piece {
    // `a + -b` is written `a − b`
    if let (BinOp::Add, Syntax::Neg(inner)) = (op, right) {
        let l = convert(ctx, left, depth + 1, false);
        let r = convert(ctx, inner, depth + 1, false);
        return build::sub(l, r);
    }
    let l = convert(ctx, left, depth + 1, false);
    let r = convert(ctx, right, depth + 1, false);
    match op {
        BinOp::Add => build::add(l, r),
        BinOp::Sub => build::sub(l, r),
        BinOp::Mul => build::mul(l, r),
        BinOp::Div => build::div(l, r),
        BinOp::Pow => build::pow(l, r),
    }
}

fn condition(ctx: &mut Ctx, condition: &SyntaxCondition, depth: usize) -> Math {
    let mut show = |s: &Syntax| convert(ctx, s, depth + 1, false).math;
    build::condition(match condition {
        SyntaxCondition::NotEqual(a, b) => Cond::NotEqual(show(a), show(b)),
        SyntaxCondition::Defined(e) => Cond::Defined(show(e)),
        SyntaxCondition::Integer(e) => Cond::Integer(show(e)),
        SyntaxCondition::NotInteger(e) => Cond::NotInteger(show(e)),
        SyntaxCondition::Compare { sides, ops } => {
            Cond::Compare(sides.iter().map(show).collect(), ops.clone())
        }
    })
}
