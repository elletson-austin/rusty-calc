//! Calls, shown as the notation they stand for: `sqrt(x)` a radical, `div(F)` ∇·F⃗,
//! `sum(f, n, a, b)` Σ with limits, `taylor(f, x, a, n)` Tₙ[f](a). Both conversions send
//! every call here, with its arguments already built.

use mathcore::Func;

use crate::build::{ADD, ATOM, FRAC, MUL, Piece, arguments, row_of, symbol, wrapped};
use crate::math::{AccentKind, AtomKind, BigOpKind, Fence, Math};

/// Whether the arguments of a call to `name` are vectors (so a bare name there gets an
/// arrow without anyone marking it: decision 5).
pub(crate) fn takes_vectors(name: &str) -> bool {
    matches!(name, "div" | "curl" | "dot" | "cross" | "norm")
}

fn upright(text: &str) -> Math {
    Math::atom(AtomKind::Upright, text)
}

fn ident(text: &str) -> Math {
    Math::atom(AtomKind::Ident, text)
}

/// A function's name as written: `asin` is arcsin, `gamma` is Γ.
fn function_word(name: &str) -> Math {
    match name {
        "gamma" => upright("Γ"),
        "lgamma" => upright("lnΓ"),
        "digamma" | "polygamma" => upright("ψ"),
        "beta" => upright("B"),
        "besselJ" => upright("J"),
        other => match other.strip_prefix('a') {
            Some(rest) if Func::from_name(rest).is_some() => upright(&format!("arc{rest}")),
            Some(_) | None => upright(other),
        },
    }
}

/// `args` in parentheses after a name; one plain argument (`x`, `2`, `π`) goes without, as
/// in `sin x`.
fn applied(word: Math, args: Vec<Piece>, bare_ok: bool) -> Piece {
    let plain = args.len() == 1
        && bare_ok
        && args.first().is_some_and(|a| matches!(a.math, Math::Atom(_) | Math::Accent(..)));
    if plain {
        // `sin t`, and `sin(t)` for when something follows it (see `Piece::closed`)
        let [arg] = <[Piece; 1]>::try_from(args).expect("one argument");
        let closed = row_of(vec![word.clone(), Math::tuple(vec![arg.math.clone()])]);
        let bare = row_of(vec![word, Math::Space, arg.math]);
        return Piece { closed: Some(Box::new(closed)), ..Piece::new(bare, ATOM) };
    }
    Piece::new(row_of(vec![word, arguments(args)]), ATOM)
}

/// Builds a call to `name` with `args`. `name` is a built-in's name (`Func::name`, an
/// operation's word), as the parser keeps it.
pub(crate) fn call(name: &str, args: Vec<Piece>) -> Piece {
    let count = args.len();
    let mut args = args.into_iter();
    let mut next = || args.next().expect("an argument for each one counted");
    match (name, count) {
        ("sqrt", 1) => Piece::new(Math::Root { index: None, radicand: Box::new(next().math) }, ATOM),
        ("cbrt", 1) => Piece::new(
            Math::Root {
                index: Some(Box::new(Math::atom(AtomKind::Number, "3"))),
                radicand: Box::new(next().math),
            },
            ATOM,
        ),
        ("abs", 1) => crate::build::abs(next()),
        ("exp", 1) => Piece::new(Math::superscript(upright("e"), next().math), crate::build::POW),
        ("vec", 1) => Piece::new(Math::accent(AccentKind::Arrow, next().math), ATOM),
        // `vector(P)`: an arrow over P; `vector(2, 1)`: the vector as a column (Step 9c)
        ("vector", 1) => Piece::new(Math::accent(AccentKind::Arrow, next().math), ATOM),
        ("vector", 2 | 3) => Piece::new(Math::column((0..count).map(|_| next().math).collect()), ATOM),
        ("div", 1) => nabla_then("·", next()),
        ("curl", 1) => nabla_then("×", next()),
        ("grad", 1) => nabla_then("", next()),
        ("norm", 1) => Piece::new(Math::fenced(Fence::DoubleBar, next().math), ATOM),
        ("dot", 2) => between("·", next(), next()),
        ("cross", 2) => between("×", next(), next()),
        ("taylor", 4) => taylor(next(), next(), next(), next()),
        ("diff", 1) => {
            let f = next();
            Piece::new(row_of(vec![wrapped(f, ATOM), symbol("′")]), ATOM)
        }
        ("diff", 2) => {
            let (f, var) = (next(), next());
            let d = Math::frac(upright("d"), row_of(vec![upright("d"), var.math]));
            Piece::new(row_of(vec![d, wrapped(f, MUL)]), MUL)
        }
        ("integrate", 2) => integral(next(), next(), None),
        ("integrate", 4) => {
            let (f, var, lo, hi) = (next(), next(), next(), next());
            integral(f, var, Some((lo, hi)))
        }
        ("sum" | "product", 4) => {
            let kind = if name == "sum" { BigOpKind::Sum } else { BigOpKind::Product };
            let (f, var, lo, hi) = (next(), next(), next(), next());
            let lower = row_of(vec![var.math, Math::atom(AtomKind::Relation, "="), lo.math]);
            let op = Math::BigOp { kind, lower: Box::new(lower), upper: Box::new(hi.math) };
            Piece::new(row_of(vec![op, wrapped(f, MUL)]), MUL)
        }
        ("rootsum", 3) => {
            let (poly, var, f) = (next(), next(), next());
            let lower = row_of(vec![
                poly.math,
                Math::fenced(Fence::Paren, var.math.clone()),
                Math::atom(AtomKind::Relation, "="),
                Math::atom(AtomKind::Number, "0"),
            ]);
            let op = Math::BigOp {
                kind: BigOpKind::Sum,
                lower: Box::new(lower),
                upper: Box::new(Math::Row(Vec::new())),
            };
            Piece::new(row_of(vec![op, wrapped(f, MUL)]), MUL)
        }
        ("besselJ", 2) => {
            let (order, x) = (next(), next());
            Piece::new(row_of(vec![Math::subscript(upright("J"), order.math), arguments(vec![x])]), ATOM)
        }
        ("polygamma", 2) => {
            let (order, x) = (next(), next());
            let order = Math::fenced(Fence::Paren, order.math);
            Piece::new(row_of(vec![Math::superscript(upright("ψ"), order), arguments(vec![x])]), ATOM)
        }
        _other => {
            let args: Vec<Piece> = (0..count).map(|_| next()).collect();
            applied(function_word(name), args, Func::from_name(name).is_some())
        }
    }
}

/// `∇` then a mark (`·`, `×` or none) and the operand, in parentheses unless it's a name.
fn nabla_then(mark: &str, operand: Piece) -> Piece {
    let body = if operand.prec >= ATOM { operand.math } else { Math::fenced(Fence::Paren, operand.math) };
    let mut parts = vec![symbol("∇")];
    if !mark.is_empty() {
        parts.push(symbol(mark));
    }
    parts.push(body);
    Piece::new(row_of(parts), MUL)
}

/// `F⃗·G⃗` and `F⃗×G⃗`.
fn between(mark: &str, left: Piece, right: Piece) -> Piece {
    Piece::new(row_of(vec![wrapped(left, FRAC), symbol(mark), wrapped(right, FRAC)]), MUL)
}

/// `Tₙ[f](a)`: the variable is dropped, as in the textbook.
fn taylor(f: Piece, _var: Piece, point: Piece, order: Piece) -> Piece {
    let t = Math::subscript(ident("T"), order.math);
    Piece::new(
        row_of(vec![t, Math::fenced(Fence::Bracket, f.math), Math::fenced(Fence::Paren, point.math)]),
        ATOM,
    )
}

/// `∫ f dx`, with limits when it has them.
fn integral(f: Piece, var: Piece, limits: Option<(Piece, Piece)>) -> Piece {
    let (lower, upper) = match limits {
        Some((lo, hi)) => (lo.math, hi.math),
        None => (Math::Row(Vec::new()), Math::Row(Vec::new())),
    };
    let op = Math::BigOp { kind: BigOpKind::Integral, lower: Box::new(lower), upper: Box::new(upper) };
    let d = row_of(vec![Math::Space, upright("d"), var.math]);
    Piece::new(row_of(vec![op, wrapped(f, ADD), d]), ADD)
}
