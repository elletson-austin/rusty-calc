//! O8j: the layout's exact numbers. `layout_numbers.txt` holds every glyph, rule and stroke
//! of a set of displays, at 20 points, with metrics in which every character has its own
//! size (so a width taken for a height, or one child's for another's, shows). A change to
//! the layout on purpose is a change to that file.

use std::fmt::Write;

use typeset::{
    AccentKind, AtomKind, BigOpKind, Face, Fence, GlyphSize, Item, Layout, MAX_ATOMS, MAX_MATH_DEPTH, Math,
    Metrics, layout,
};

/// Advance, ascent and descent by the character's code, all different.
const UNEVEN: Metrics = Metrics {
    glyph: |ch, face| {
        let code = u32::from(ch) as u16;
        let italic = if face == Face::Italic { 0.01 } else { 0.0 };
        GlyphSize {
            advance: 0.3 + f32::from(code % 7) * 0.05 + italic,
            ascent: 0.55 + f32::from(code % 5) * 0.06,
            descent: 0.08 + f32::from(code % 3) * 0.07,
        }
    },
};

const SIZE: f32 = 20.0;

fn a(t: &str) -> Math {
    Math::atom(AtomKind::Ident, t)
}

fn row(parts: &[&str]) -> Math {
    Math::Row(parts.iter().map(|p| a(p)).collect())
}

fn none() -> Math {
    Math::Row(Vec::new())
}

fn big(kind: BigOpKind, lower: Math, upper: Math) -> Math {
    Math::BigOp { kind, lower: Box::new(lower), upper: Box::new(upper) }
}

fn root(index: Option<Math>, radicand: Math) -> Math {
    Math::Root { index: index.map(Box::new), radicand: Box::new(radicand) }
}

fn script(base: Math, sup: Option<Math>, sub: Option<Math>) -> Math {
    Math::Script { base: Box::new(base), sup: sup.map(Box::new), sub: sub.map(Box::new) }
}

/// A fraction of fractions, `levels` deep: as tall as is wanted.
fn tower(levels: usize) -> Math {
    (0..levels).fold(a("t"), |m, _| Math::frac(m, a("u")))
}

fn displays() -> Vec<(&'static str, Math)> {
    let half = || Math::frac(a("a"), a("b"));
    let kinds = [
        AtomKind::Ident,
        AtomKind::Upright,
        AtomKind::Number,
        AtomKind::Operator,
        AtomKind::Relation,
        AtomKind::Punct,
        AtomKind::Symbol,
    ];
    vec![
        ("atoms", Math::Row(kinds.iter().map(|&k| Math::atom(k, "gh")).collect())),
        ("space", Math::Row(vec![a("a"), Math::Space, a("b")])),
        ("fraction", Math::frac(row(&["a", "b", "c"]), a("d"))),
        ("empty fraction", Math::frac(none(), none())),
        ("superscript", script(a("x"), Some(a("2")), None)),
        ("subscript", script(a("x"), None, Some(a("i")))),
        ("both scripts", script(a("x"), Some(a("2")), Some(a("i")))),
        ("tall scripts", script(a("x"), Some(half()), Some(half()))),
        ("deep superscript", script(a("x"), Some(tower(3)), None)),
        ("scripts on a tall base", script(tower(2), Some(row(&["a", "b"])), Some(a("c")))),
        ("square root", root(None, row(&["x", "y"]))),
        ("root of a fraction", root(None, half())),
        ("cube root", root(Some(a("3")), a("x"))),
        ("wide root index", root(Some(row(&["a", "b", "c", "d"])), half())),
        ("sum", big(BigOpKind::Sum, row(&["n", "o", "p"]), a("x"))),
        ("product with a wide upper limit", big(BigOpKind::Product, a("n"), row(&["a", "b", "c", "d"]))),
        ("sum without limits", big(BigOpKind::Sum, none(), none())),
        ("sum with only a lower limit", big(BigOpKind::Sum, a("n"), none())),
        ("sum with only an upper limit", big(BigOpKind::Sum, none(), a("n"))),
        ("integral", big(BigOpKind::Integral, a("0"), half())),
        ("integral without limits", big(BigOpKind::Integral, none(), none())),
        ("integral with only a lower limit", big(BigOpKind::Integral, a("0"), none())),
        ("integral with only an upper limit", big(BigOpKind::Integral, none(), a("1"))),
        ("cases", Math::Cases(vec![(a("a"), row(&["x", "y"])), (half(), a("z")), (a("b"), a("w"))])),
        (
            "matrix",
            Math::Matrix(vec![
                vec![a("a"), half(), row(&["b", "c"])],
                vec![row(&["d", "e", "f"]), a("g")],
                vec![a("h"), a("i"), a("j")],
            ]),
        ),
        ("grid", Math::Grid(vec![vec![a("a"), a("b")], vec![a("c"), a("d")]])),
        ("matrix past the largest parentheses", Math::Matrix((0..12).map(|_| vec![a("m")]).collect())),
        ("empty matrix", Math::Matrix(Vec::new())),
        ("parentheses", Math::fenced(Fence::Paren, a("x"))),
        ("bars round a fraction", Math::fenced(Fence::Bar, half())),
        ("brackets round a subscript", Math::fenced(Fence::Bracket, script(a("x"), None, Some(half())))),
        ("brackets round a superscript", Math::fenced(Fence::Bracket, script(a("x"), Some(half()), None))),
        ("brackets past the largest", Math::fenced(Fence::Paren, tower(12))),
        ("arrow", Math::accent(AccentKind::Arrow, a("F"))),
        ("arrow over more", Math::accent(AccentKind::Arrow, row(&["a", "b", "c"]))),
        ("hat", Math::accent(AccentKind::Hat, a("i"))),
        ("hat over a fraction", Math::accent(AccentKind::Hat, half())),
        ("too big", Math::TooBig),
        ("a row after a fraction", Math::Row(vec![half(), a("y"), root(None, a("z"))])),
    ]
}

fn written(name: &str, l: &Layout) -> String {
    let mut out = format!("# {name}: {:.3} wide, {:.3} up, {:.3} down\n", l.width, l.ascent, l.descent);
    for item in &l.items {
        match item {
            Item::Glyph(g) => writeln!(out, "{} {:.3} at {:.3} {:.3}", g.ch, g.size, g.x, g.y),
            Item::Rule(r) => writeln!(out, "rule {:.3} {:.3}, {:.3} by {:.3}", r.x, r.y, r.width, r.height),
            Item::Stroke(s) => writeln!(
                out,
                "stroke {:.3} {:.3} to {:.3} {:.3}, {:.3}",
                s.from.0, s.from.1, s.to.0, s.to.1, s.thickness
            ),
        }
        .expect("writes to a string");
    }
    out
}

#[test]
fn every_display_is_laid_out_to_the_same_numbers() {
    let got: String = displays().iter().map(|(name, m)| written(name, &layout(m, SIZE, &UNEVEN))).collect();
    let expected = include_str!("layout_numbers.txt").replace('\r', "");
    let line = got.lines().zip(expected.lines()).position(|(g, e)| g != e);
    let at = line.map(|n| (n + 1, got.lines().nth(n), expected.lines().nth(n)));
    assert_eq!(at, None, "(line, got, expected)");
    assert_eq!(got.len(), expected.len());
}

#[test]
fn a_height_is_ascent_and_descent_together() {
    let l = layout(&Math::frac(a("a"), a("b")), SIZE, &UNEVEN);
    assert!((l.height() - (l.ascent + l.descent)).abs() < 1e-6);
}

#[test]
fn a_size_that_is_no_size_is_one_point() {
    let one = layout(&a("x"), 1.0, &UNEVEN);
    for size in [0.0, -2.0, f32::NAN, f32::INFINITY] {
        assert_eq!(layout(&a("x"), size, &UNEVEN), one, "{size}");
    }
}

/// The caps are on what is too much, not on what is exactly as much as is allowed.
#[test]
fn a_display_at_the_caps_is_laid_out_and_one_past_them_is_not() {
    let message = layout(&Math::TooBig, SIZE, &UNEVEN);
    let wide = |n: usize| Math::Row((0..n).map(|_| a("x")).collect());
    assert_eq!(layout(&wide(MAX_ATOMS), SIZE, &UNEVEN).items.len(), MAX_ATOMS);
    assert_eq!(layout(&wide(MAX_ATOMS + 1), SIZE, &UNEVEN), message);
    let nest = |levels: usize| (1..levels).fold(a("x"), |m, _| Math::Row(vec![m]));
    assert_eq!(layout(&nest(MAX_MATH_DEPTH), SIZE, &UNEVEN).items.len(), 1);
    assert_eq!(layout(&nest(MAX_MATH_DEPTH + 1), SIZE, &UNEVEN), message);
}
