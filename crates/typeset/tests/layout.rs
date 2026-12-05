//! Layout with fixed metrics (every glyph 0.5 em wide, 0.7 above the baseline, 0.2 below):
//! boxes don't overlap, baselines line up, a fraction's bar spans its wider part, scripts
//! are smaller and shifted.

use std::collections::BTreeSet;

use mathcore::read_syntax;
use typeset::{Item, Layout, Metrics, Rule, from_syntax, layout};

const SIZE: f32 = 20.0;

fn laid(text: &str) -> Layout {
    let names: BTreeSet<String> = ["theta"].iter().map(|s| s.to_string()).collect();
    let syntax = read_syntax(text, &names, &BTreeSet::new()).expect("reads");
    layout(&from_syntax(&syntax, &BTreeSet::new()), SIZE, &Metrics::FIXED)
}

#[derive(Debug, Clone, Copy)]
struct BoxAt {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

fn glyph_boxes(l: &Layout) -> Vec<(char, BoxAt)> {
    l.items
        .iter()
        .filter_map(|item| match item {
            Item::Glyph(g) => {
                let (advance, ascent, descent) = (0.5 * g.size, 0.7 * g.size, 0.2 * g.size);
                Some((
                    g.ch,
                    BoxAt { left: g.x, top: g.y - ascent, right: g.x + advance, bottom: g.y + descent },
                ))
            }
            Item::Rule(_) | Item::Stroke(_) => None,
        })
        .collect()
}

fn rules(l: &Layout) -> Vec<Rule> {
    l.items.iter().filter_map(|i| if let Item::Rule(r) = i { Some(*r) } else { None }).collect()
}

fn overlap(a: BoxAt, b: BoxAt) -> bool {
    let eps = 1e-3;
    a.left < b.right - eps && b.left < a.right - eps && a.top < b.bottom - eps && b.top < a.bottom - eps
}

fn assert_no_overlap(text: &str) {
    let l = laid(text);
    let boxes = glyph_boxes(&l);
    for (i, (a, ba)) in boxes.iter().enumerate() {
        for (b, bb) in &boxes[i + 1..] {
            assert!(!overlap(*ba, *bb), "{text}: '{a}' {ba:?} overlaps '{b}' {bb:?}");
        }
        assert!(ba.left >= -1e-3 && ba.right <= l.width + 1e-3, "{text}: '{a}' outside the width");
        assert!(ba.top >= -1e-3 && ba.bottom <= l.height() + 1e-3, "{text}: '{a}' outside the height");
    }
}

#[test]
fn glyph_boxes_do_not_overlap_and_stay_inside() {
    for text in [
        "x + y",
        "a/b",
        "1/(1 + x^2)",
        "x^2 + y",
        "(a + b)^2 / (c - d)",
        "sqrt(x) + sqrt(1/(1+x))",
        "cbrt(x^2)",
        "sum(1/n^2, n, 1, x)",
        "product(n, n, 1, 5)",
        "integrate(x^2, x, 0, 1)",
        "integrate(sin(x), x)",
        "div(F)",
        "norm(F)",
        "taylor(e^x, x, 0, 3)",
        "{x < 0: -x, x}",
        "sin(x)^2 + cos(x)^2",
        "x^(a^(b^c))",
        "2x/3 - 1e20",
    ] {
        assert_no_overlap(text);
    }
}

#[test]
fn a_row_shares_one_baseline() {
    let l = laid("a + b*c - d");
    let baselines: BTreeSet<u32> = l
        .items
        .iter()
        .filter_map(|i| if let Item::Glyph(g) = i { Some(g.y.to_bits()) } else { None })
        .collect();
    assert_eq!(baselines.len(), 1);
    assert!((l.ascent - 0.7 * SIZE).abs() < 1e-3);
    assert!((l.descent - 0.2 * SIZE).abs() < 1e-3);
}

#[test]
fn a_fractions_bar_spans_its_wider_part() {
    let l = laid("a/(bcdefg)");
    let bar = rules(&l).into_iter().next().expect("a bar");
    let boxes = glyph_boxes(&l);
    let (left, right) =
        boxes.iter().fold((f32::MAX, f32::MIN), |(l, r), (_, b)| (l.min(b.left), r.max(b.right)));
    assert!(bar.x <= left + 1e-3 && bar.x + bar.width >= right - 1e-3, "{bar:?} vs {left}..{right}");
    // the numerator is centered over the bar and sits above it, the denominator below
    let a = boxes.iter().find(|(c, _)| *c == 'a').expect("a").1;
    assert!(a.bottom <= bar.y + 1e-3, "numerator above the bar");
    let b = boxes.iter().find(|(c, _)| *c == 'b').expect("b").1;
    assert!(b.top >= bar.y + bar.height - 1e-3, "denominator below the bar");
    assert!(((a.left + a.right) / 2.0 - (bar.x + bar.width / 2.0)).abs() < 1e-3, "centered");
}

#[test]
fn the_fraction_bar_sits_on_the_math_axis() {
    let l = laid("a/b");
    let bar = rules(&l)[0];
    let middle = bar.y + bar.height / 2.0;
    assert!(((l.ascent - middle) - 0.25 * SIZE).abs() < 1e-3, "axis is a quarter em above the baseline");
}

#[test]
fn scripts_are_smaller_and_shifted() {
    let l = laid("x^2");
    let glyphs: Vec<_> =
        l.items.iter().filter_map(|i| if let Item::Glyph(g) = i { Some(*g) } else { None }).collect();
    let (x, two) = (glyphs[0], glyphs[1]);
    assert!(two.size < x.size);
    assert!(two.y < x.y, "the superscript is raised (y grows down)");
    assert!(two.x >= x.x + 0.5 * x.size - 1e-3, "after the base");
    // a nested script is smaller again, but never below the floor
    let l = laid("x^(a^(b^(c^d)))");
    let sizes: Vec<f32> =
        l.items.iter().filter_map(|i| if let Item::Glyph(g) = i { Some(g.size) } else { None }).collect();
    assert!(sizes.windows(2).all(|w| w[1] <= w[0] + 1e-3));
    assert!(sizes.iter().all(|&s| s >= 0.45 * SIZE - 1e-3));
}

#[test]
fn a_subscript_goes_down_and_both_scripts_keep_apart() {
    use typeset::{AtomKind, Math};
    let base = Math::atom(AtomKind::Ident, "x");
    let both = Math::Script {
        base: Box::new(base),
        sup: Some(Box::new(Math::atom(AtomKind::Number, "2"))),
        sub: Some(Box::new(Math::atom(AtomKind::Ident, "i"))),
    };
    let l = layout(&both, SIZE, &Metrics::FIXED);
    let boxes = glyph_boxes(&l);
    assert_eq!(boxes.len(), 3);
    let (x, sup, sub) = (boxes[0].1, boxes[1].1, boxes[2].1);
    assert!(sup.bottom <= sub.top + 1e-3, "{sup:?} above {sub:?}");
    assert!(sub.bottom > x.bottom - 1e-3 && sup.top < x.top);
}

#[test]
fn big_operators_put_limits_above_and_below() {
    let l = laid("sum(n, n, 1, x)");
    let glyphs: Vec<_> =
        l.items.iter().filter_map(|i| if let Item::Glyph(g) = i { Some(*g) } else { None }).collect();
    let sigma = glyphs.iter().find(|g| g.ch == 'Σ').expect("sigma");
    let upper = glyphs.iter().find(|g| g.ch == 'x').expect("upper limit");
    let lower = glyphs.iter().find(|g| g.ch == '1').expect("lower limit");
    assert!(sigma.size > upper.size, "the operator is larger than its limits");
    assert!(upper.y < sigma.y - 0.2 * sigma.size && lower.y > sigma.y);
}

#[test]
fn brackets_grow_with_what_they_hold() {
    let small = laid("sin(x + 1)");
    let tall = laid("sin(1/(1+1/(1+1/x)))");
    let paren = |l: &Layout| {
        l.items
            .iter()
            .find_map(|i| if let Item::Glyph(g) = i { (g.ch == '(').then_some(g.size) } else { None })
            .expect("paren")
    };
    assert!(paren(&tall) > paren(&small) * 1.5);
    assert!(paren(&small) < 1.25 * SIZE, "one line high: about the font size");
}

#[test]
fn radicals_cover_their_radicand() {
    let l = laid("sqrt(x + 1)");
    let bar = rules(&l)[0];
    let boxes = glyph_boxes(&l);
    for (c, b) in &boxes {
        assert!(b.left >= bar.x - 1e-3 && b.right <= bar.x + bar.width + 1e-3, "'{c}' under the bar");
        assert!(b.top >= bar.y + bar.height - 1e-3, "'{c}' below the bar");
    }
}

#[test]
fn matrices_and_cases_line_up_in_columns() {
    use typeset::{AtomKind, Math};
    let cell = |t: &str| Math::atom(AtomKind::Number, t);
    let m = Math::Matrix(vec![vec![cell("1"), cell("22")], vec![cell("333"), cell("4")]]);
    let l = layout(&m, SIZE, &Metrics::FIXED);
    let digit = |c: char| -> Vec<_> {
        l.items
            .iter()
            .filter_map(|i| if let Item::Glyph(g) = i { (g.ch == c).then_some(*g) } else { None })
            .collect()
    };
    // the first cell of both rows is centered in a column as wide as '333'
    let (one, three) = (digit('1')[0], digit('3')[0]);
    assert!(one.x > three.x, "the narrower cell is centered");
    assert!(digit('3')[0].y > digit('1')[0].y, "the second row is below");
    let boxes = glyph_boxes(&l);
    for (i, (_, a)) in boxes.iter().enumerate() {
        for (_, b) in &boxes[i + 1..] {
            assert!(!overlap(*a, *b));
        }
    }
    assert_no_overlap("{x < 0: -x, x}");
}

#[test]
fn a_grid_is_a_matrix_in_square_brackets() {
    use typeset::{AtomKind, Math};
    let cell = |t: &str| Math::atom(AtomKind::Number, t);
    let rows = vec![vec![cell("1"), cell("2")], vec![cell("3"), cell("4")]];
    let chars = |m: &Math| -> String {
        let l = layout(m, SIZE, &Metrics::FIXED);
        l.items.iter().filter_map(|i| if let Item::Glyph(g) = i { Some(g.ch) } else { None }).collect()
    };
    let (round, square) = (chars(&Math::Matrix(rows.clone())), chars(&Math::Grid(rows)));
    assert!(round.contains('(') && !round.contains('['), "{round}");
    assert!(square.contains('[') && square.contains(']'), "{square}");
    assert!(square.contains('1') && square.contains('4'));
}

#[test]
fn layout_is_a_pure_function_of_its_inputs() {
    assert_eq!(laid("sum(1/n^2, n, 1, x)"), laid("sum(1/n^2, n, 1, x)"));
    let doubled = layout(
        &from_syntax(
            &read_syntax("a/b + sqrt(x)", &BTreeSet::new(), &BTreeSet::new()).unwrap(),
            &BTreeSet::new(),
        ),
        2.0 * SIZE,
        &Metrics::FIXED,
    );
    let single = laid("a/b + sqrt(x)");
    assert!((doubled.width - 2.0 * single.width).abs() < 1e-2, "everything scales with the size");
}
