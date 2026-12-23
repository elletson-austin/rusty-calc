//! O8j: the gaps mutation testing found outside `layout`: the caps on what a conversion
//! walks and on what a display holds, `Math`'s two measures, and a few choices between
//! forms (a dot or a space in a product, how a name is set).

use std::collections::BTreeSet;

use mathcore::{BinOp, Condition, Expr, Func, Func2, MAX_DEPTH, Syntax, SyntaxCondition};
use typeset::{
    AccentKind, AtomKind, BigOpKind, Fence, MAX_ATOMS, MAX_MATH_DEPTH, Math, from_expr, from_syntax,
};

fn x() -> Expr {
    Expr::var("x")
}

fn too_big(e: &Expr) -> bool {
    from_expr(e, &BTreeSet::new()) == Math::TooBig
}

/// `wrap` puts its argument `levels` levels down. Around a chain of negations it is shown as
/// long as the leaf stays within `MAX_DEPTH`, and too big one level further. (A chain of the
/// wrap itself would not tell: some make three display levels a step, and `MAX_MATH_DEPTH`
/// cuts those off at the same place.)
fn capped_through<T>(
    levels: usize,
    leaf: T,
    neg: impl Fn(T) -> T,
    wrap: impl Fn(T) -> T,
    too_big: impl Fn(&T) -> bool,
) where
    T: Clone,
{
    let chain = (0..MAX_DEPTH - levels).fold(leaf, |e, _| neg(e));
    assert!(!too_big(&wrap(chain.clone())), "at the cap");
    assert!(too_big(&wrap(neg(chain))), "one past it");
}

#[test]
fn an_expression_is_cut_off_at_the_depth_cap_through_every_kind_of_child() {
    let one: &[fn(Expr) -> Expr] = &[
        Expr::negate,
        |e| Expr::call(Func::Sin, e),
        |e| Expr::Call2(Func2::Min, Box::new(e), Box::new(x())),
        |e| Expr::bin(BinOp::Add, e, x()),
        |e| Expr::bin(BinOp::Mul, x(), e),
        |e| Expr::bin(BinOp::Pow, x(), e),
        // `a + -b` is shown as `a − b`, which walks past the negation
        |e| Expr::bin(BinOp::Add, e, Expr::negate(x())),
        |e| Expr::bin(BinOp::Add, x(), Expr::negate(e)),
        |e| Expr::Guarded(Box::new(e), vec![Condition::NonZero(x())]),
        |e| Expr::Piecewise { pieces: Vec::new(), otherwise: Some(Box::new(e)) },
        |e| Expr::Piecewise { pieces: vec![(Condition::Defined(x()), e)], otherwise: None },
    ];
    for wrap in one {
        capped_through(1, x(), Expr::negate, wrap, too_big);
    }
    // a condition is a level of its own, between its node and what it says
    let two: &[fn(Expr) -> Expr] = &[
        |e| Expr::Guarded(Box::new(x()), vec![Condition::Defined(e)]),
        |e| Expr::Piecewise { pieces: vec![(Condition::Defined(e), x())], otherwise: None },
    ];
    for wrap in two {
        capped_through(2, x(), Expr::negate, wrap, too_big);
    }
}

fn name(n: &str) -> Syntax {
    Syntax::Name { name: n.to_string(), pos: 0 }
}

#[test]
fn what_was_written_is_cut_off_at_the_depth_cap_through_every_kind_of_child() {
    fn boxed(s: Syntax) -> Box<Syntax> {
        Box::new(s)
    }
    let one: &[fn(Syntax) -> Syntax] = &[
        |s| Syntax::Neg(Box::new(s)),
        |s| Syntax::Call { name: "sin".to_string(), args: vec![s], pos: 0 },
        |s| Syntax::UserCall { name: "f".to_string(), args: vec![s], pos: 0 },
        |s| Syntax::Factorial(Box::new(s)),
        |s| Syntax::Abs(Box::new(s)),
        |s| Syntax::Tuple(vec![s, name("x")]),
        |s| Syntax::Matrix(vec![vec![s]]),
        |s| Syntax::Entry { matrix: Box::new(s), row: 1, column: 1, pos: 0 },
        |s| Syntax::Guarded(Box::new(s), vec![SyntaxCondition::Integer(name("x"))]),
        |s| Syntax::Piecewise { pieces: Vec::new(), otherwise: Some(Box::new(s)) },
        |s| Syntax::Piecewise { pieces: vec![(SyntaxCondition::Integer(name("x")), s)], otherwise: None },
        |s| Syntax::bin(BinOp::Mul, s, name("x")),
        |s| Syntax::bin(BinOp::Mul, name("x"), s),
        |s| Syntax::bin(BinOp::Add, s, Syntax::Neg(boxed(name("x")))),
        |s| Syntax::bin(BinOp::Add, name("x"), Syntax::Neg(boxed(s))),
    ];
    let over = |s: &Syntax| from_syntax(s, &BTreeSet::new()) == Math::TooBig;
    for wrap in one {
        capped_through(1, name("x"), |s| Syntax::Neg(Box::new(s)), wrap, over);
    }
    let two: &[fn(Syntax) -> Syntax] = &[
        |s| Syntax::Guarded(Box::new(name("x")), vec![SyntaxCondition::Defined(s)]),
        |s| Syntax::Piecewise { pieces: vec![(SyntaxCondition::Defined(s), name("x"))], otherwise: None },
    ];
    for wrap in two {
        capped_through(2, name("x"), |s| Syntax::Neg(Box::new(s)), wrap, over);
    }
}

/// A balanced sum of `leaves` fractions x/x: 3 nodes and 2 atoms a fraction, so more nodes
/// than atoms.
fn fractions(leaves: usize) -> Expr {
    if leaves == 1 {
        Expr::bin(BinOp::Div, x(), x())
    } else {
        Expr::bin(BinOp::Add, fractions(leaves / 2), fractions(leaves - leaves / 2))
    }
}

#[test]
fn the_walk_stops_at_the_node_cap() {
    // n fractions are 4n − 1 nodes and 3n − 1 atoms
    assert_eq!(MAX_ATOMS % 4, 0);
    // 1250 fractions are 4999 nodes; one negation more is the cap
    let exactly = Expr::negate(fractions(MAX_ATOMS / 4));
    assert!(!too_big(&exactly), "{MAX_ATOMS} nodes are shown");
    assert!(too_big(&Expr::negate(exactly)), "one more is too many");
    // many more nodes than the cap while the atoms stay under it
    let many = fractions(1500);
    assert!(too_big(&many), "{} nodes", 4 * 1500 - 1);
}

fn atom(t: &str) -> Math {
    Math::atom(AtomKind::Ident, t)
}

/// A row of `n` atoms.
fn atoms(n: usize) -> Math {
    Math::Row((0..n).map(|_| atom("x")).collect())
}

#[test]
fn atoms_are_counted_in_every_kind_of_display() {
    let two = || Box::new(atoms(2));
    let three = || Box::new(atoms(3));
    let count = |m: Math| m.atom_count();
    assert_eq!(count(atom("x")), 1);
    assert_eq!(count(Math::Space), 1);
    assert_eq!(count(Math::TooBig), 1);
    assert_eq!(count(atoms(7)), 7);
    assert_eq!(count(Math::Frac(two(), three())), 5);
    assert_eq!(count(Math::Script { base: two(), sup: Some(three()), sub: Some(Box::new(atoms(4))) }), 9);
    assert_eq!(count(Math::Script { base: two(), sup: None, sub: None }), 2);
    assert_eq!(count(Math::Root { index: Some(three()), radicand: two() }), 6);
    assert_eq!(count(Math::BigOp { kind: BigOpKind::Sum, lower: two(), upper: three() }), 6);
    assert_eq!(count(Math::Cases(vec![(atoms(2), atoms(3)), (atoms(4), atoms(5))])), 15);
    assert_eq!(count(Math::Matrix(vec![vec![atoms(2), atoms(3)], vec![atoms(4)]])), 10);
    assert_eq!(count(Math::Grid(vec![vec![atoms(2), atoms(3)]])), 6);
    assert_eq!(count(Math::accent(AccentKind::Hat, atoms(3))), 4);
    assert_eq!(count(Math::fenced(Fence::Bar, atoms(3))), 4);
}

#[test]
fn depth_is_counted_up_to_the_limit_and_no_further() {
    assert_eq!(atom("x").depth_up_to(10), 1);
    assert_eq!(Math::Space.depth_up_to(10), 1);
    let mut nested = atom("x");
    for depth in 2..=6 {
        nested = Math::fenced(Fence::Paren, nested);
        assert_eq!(nested.depth_up_to(10), depth);
    }
    // six deep, counted with a limit of 3: "more than 3"
    assert_eq!(nested.depth_up_to(3), 4);
    assert_eq!(nested.depth_up_to(6), 6);
    assert_eq!(nested.depth_up_to(0), 1);
    let deep = || Box::new(Math::fenced(Fence::Paren, atom("x")));
    let flat = || Box::new(atom("x"));
    for math in [
        Math::Row(vec![atom("x"), *deep()]),
        Math::Frac(flat(), deep()),
        Math::Script { base: flat(), sup: None, sub: Some(deep()) },
        Math::Root { index: Some(deep()), radicand: flat() },
        Math::BigOp { kind: BigOpKind::Sum, lower: flat(), upper: deep() },
        Math::Cases(vec![(atom("x"), *deep())]),
        Math::Grid(vec![vec![atom("x"), *deep()]]),
        Math::Accent(AccentKind::Arrow, deep()),
    ] {
        assert_eq!(math.depth_up_to(10), 3, "{math:?}");
    }
}

#[test]
fn a_display_is_capped_past_its_depth_or_its_atoms_and_not_at_them() {
    assert_eq!(atoms(MAX_ATOMS).capped(), atoms(MAX_ATOMS));
    assert_eq!(atoms(MAX_ATOMS + 1).capped(), Math::TooBig);
    let nest = |levels: usize| (1..levels).fold(atom("x"), |m, _| Math::accent(AccentKind::Hat, m));
    assert_eq!(MAX_MATH_DEPTH, 3 * MAX_DEPTH);
    assert_eq!(nest(MAX_MATH_DEPTH).capped(), nest(MAX_MATH_DEPTH));
    assert_eq!(nest(MAX_MATH_DEPTH + 1).capped(), Math::TooBig);
}

/// The atoms' texts in order, `_` for a space, and `^(…)`, `_(…)`, `→(…)` for the rest met
/// here.
fn flat(m: &Math) -> String {
    match m {
        Math::Row(parts) => parts.iter().map(flat).collect(),
        Math::Atom(a) => a.text.clone(),
        Math::Space => "_".to_string(),
        Math::Script { base, sup, sub } => {
            let mut s = flat(base);
            if let Some(sub) = sub {
                s += &format!("_({})", flat(sub));
            }
            if let Some(sup) = sup {
                s += &format!("^({})", flat(sup));
            }
            s
        }
        Math::Fenced(f, b) => format!("{}{}{}", f.chars().0, flat(b), f.chars().1),
        Math::Accent(_, b) => format!("→({})", flat(b)),
        other => format!("{other:?}"),
    }
}

fn written(text: &str) -> String {
    let syntax = mathcore::read_syntax(text, &BTreeSet::new(), &BTreeSet::new()).expect("reads");
    flat(&from_syntax(&syntax, &BTreeSet::new()))
}

#[test]
fn a_product_takes_a_dot_a_space_or_nothing() {
    assert_eq!(written("2*3"), "2·3");
    assert_eq!(written("2*3^2"), "2·3^(2)");
    assert_eq!(written("2*x"), "2x");
    // a single upright letter is not a word
    assert_eq!(written("e*x"), "ex");
    assert_eq!(written("x*e"), "xe");
    // a call that stayed open keeps its space when it has to be closed
    assert_eq!(written("sin(t)*t"), "sin(t)_t");
    // the end of a power is its exponent, not the word at its start
    assert_eq!(written("sin(x)^2*y"), "sin(x)^(2)y");
}

#[test]
fn a_difference_brackets_only_what_it_must() {
    assert_eq!(written("a - b*c"), "a−bc");
    assert_eq!(written("a - b^2"), "a−b^(2)");
    assert_eq!(written("a - (b + c)"), "a−(b+c)");
    assert_eq!(written("a - -b"), "a−(−b)");
}

#[test]
fn only_an_inverse_function_is_called_arc() {
    assert_eq!(written("asin(x)"), "arcsin_x");
    let approx = Syntax::Call { name: "apart".to_string(), args: vec![name("x")], pos: 0 };
    assert_eq!(flat(&from_syntax(&approx, &BTreeSet::new())), "apart(x)");
}

#[test]
fn names_with_subscripts_and_hidden_coordinates() {
    let shown = |n: &str| flat(&from_syntax(&name(n), &BTreeSet::new()));
    assert_eq!(shown("a_1"), "a_(1)");
    assert_eq!(shown("Pˣ"), "P_(x)");
    assert_eq!(shown("Pʸ"), "P_(y)");
    assert_eq!(shown("Pᶻ"), "P_(z)");
    // with nothing on one side there is no subscript
    assert_eq!(shown("ˣ"), "ˣ");
    assert_eq!(shown("a_"), "a_");
    assert_eq!(shown("_a"), "_a");
}

#[test]
fn a_product_brackets_a_sum_on_its_right_and_not_a_product() {
    assert_eq!(written("2*(y + z)"), "2(y+z)");
    assert_eq!(written("x*(y*z)"), "xyz");
}

/// A difference that starts with a negated factor takes its parentheses after a sign.
#[test]
fn a_difference_after_a_sign_brackets_its_negated_first_factor() {
    assert_eq!(written("a + ((-x)*y - z)"), "a+(−x)y−z");
}

/// Only a logarithm's argument and a power's exponent are turned into fractions.
#[test]
fn other_exact_numbers_stay_decimals() {
    let e = |f: fn(Expr) -> Expr| {
        let half = mathcore::parse("1.5").expect("parses");
        flat(&from_expr(&f(half), &BTreeSet::new()))
    };
    assert_eq!(e(|n| Expr::call(Func::Sin, n)), "sin_1.5");
    assert_eq!(e(|n| Expr::bin(BinOp::Mul, x(), n)), "x·1.5");
}
