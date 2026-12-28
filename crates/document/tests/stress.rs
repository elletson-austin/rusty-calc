//! Hostile documents (the editor's lines, E1): reading and editing must answer quickly and
//! never crash. Each case runs on a 1 MB stack (the app's main thread without the margin
//! its build script asks for) with a timeout.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "tests run cases on a small-stack thread with a timeout"
)]

use std::sync::mpsc;
use std::time::Duration;

use document::reading::{Item, Line, MAX_LINES, read};
use document::{Document, actions};

/// Run `work` on a 1 MB stack; fail if it takes more than `seconds`.
fn on_small_stack<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let _ = tx.send(work());
        })
        .expect("spawn a test thread");
    rx.recv_timeout(Duration::from_secs(seconds)).expect("finished in time (no hang, no crash)")
}

const RED: [f32; 3] = [1.0, 0.0, 0.0];

#[test]
fn the_most_lines_in_one_block_read_and_remove_quickly() {
    // one formula with every other line indented under it: finding each line's row is one
    // pass, not a search back from every line
    let mut lines = vec![Line::new(0, "z = x*y", RED)];
    lines.extend((1..MAX_LINES).map(|i| Line::new(1, if i % 2 == 0 { "plot" } else { "contour 5" }, RED)));
    let readings = on_small_stack(60, move || read(&lines));
    assert_eq!(readings.lines().len(), MAX_LINES);
    assert!(readings.lines().iter().skip(1).all(|r| matches!(r.item, Item::Plot(_))));
}

#[test]
fn past_the_limit_is_an_error_not_a_hang() {
    let lines: Vec<Line> =
        (0..MAX_LINES + 5).map(|i| Line::new(0, format!("a{} = 1", "b".repeat(i % 3)), RED)).collect();
    let readings = on_small_stack(60, move || read(&lines));
    assert!(matches!(&readings.lines()[MAX_LINES].item, Item::Error(m) if m.contains("at most")));
}

#[test]
fn hostile_line_text_never_panics() {
    let texts = [
        "    ",
        "#",
        "plot",
        "contour",
        "tangent",
        "tangent at",
        "tangent at (",
        "gradient normed normed",
        "lorenz lorenz lorenz",
        "lorenz rho 1e400",
        "lorenz steps -1",
        "plot plot plot",
        "z = = x",
        "contour every",
        "contour every every 5",
        "f(x) = f(x)",
        "(((((",
        "))))",
        "= =",
        "plot (1, 2, 3, 4)",
        "tangent z = x at (1, 2, 3)",
        "a = ",
        "every = 1",
        "x = x",
    ];
    on_small_stack(60, move || {
        for indent in 0..3 {
            let lines: Vec<Line> = texts.iter().map(|t| Line::new(indent, *t, RED)).collect();
            assert_eq!(read(&lines).lines().len(), texts.len());
        }
    });
}

#[test]
fn removing_a_row_with_a_huge_block_is_quick() {
    // built in one step: 2 000 single edits would each re-read every line
    let mut lines = vec![Line::new(0, "z = x*y", RED)];
    lines.extend((0..2_000).map(|_| Line::new(1, "contour", RED)));
    let doc = on_small_stack(60, move || Document::default().push_lines(lines).0);
    let row = doc.entries()[0].id;
    let removed = on_small_stack(60, move || actions::remove_line(&doc, row).doc);
    assert!(removed.entries().is_empty());
}

#[test]
fn a_line_of_many_field_operations_displays_on_a_small_stack() {
    // the display reads each line through mathcore's rewrite of field operations: one
    // `nabla` after another must not recurse once per word
    let body = vec!["nabla f"; 5_000].join(" + ");
    let lines = vec![Line::new(0, "f(x, y) = x*y", RED), Line::new(0, format!("g(x, y) = {body}"), RED)];
    let doc = on_small_stack(60, move || Document::default().push_lines(lines).0);
    let row = doc.entries()[1].id;
    assert!(doc.display_of(row).is_some());
}

// ---- files (E2) ----------------------------------------------------------------------------

#[test]
fn the_longest_file_opens_and_saves_quickly() {
    use document::{load_script, to_script};
    let mut text = String::from("z = x*y\n");
    for i in 1..MAX_LINES - 3 {
        text.push_str(if i % 2 == 0 {
            "    plot color #5c9efa\n"
        } else {
            "    contour 5 color #fa7361 hidden\n"
        });
    }
    text.push_str("# ---- settings ----\nview xy\n");
    let (lines, script) = on_small_stack(60, move || {
        let out = load_script(&Document::default(), &text);
        (out.doc.entries().len(), to_script(&out.doc))
    });
    assert_eq!(lines, MAX_LINES - 3);
    assert!(script.ends_with("# ---- settings ----\nview xy\n"));
}

#[test]
fn hostile_style_suffixes_never_panic() {
    use document::load_script;
    let lines = [
        " hidden",
        "hidden",
        "plot y = x hidden hidden hidden",
        "plot y = x color",
        "plot y = x color #",
        "plot y = x color #12345",
        "plot y = x color #1234567 hidden",
        "plot y = x color #é23456",
        "plot y = x  color #123456  hidden",
        "\t\t\t\tplot",
        "                                        plot",
        "color #123456",
        "# ---- settings ----",
        "# ---- settings ----",
        "range",
        "slider",
        "view",
    ];
    let text = lines.join("\n");
    let out = on_small_stack(60, move || load_script(&Document::default(), &text));
    assert!(out.value);
}

#[test]
fn hostile_vector_fields_and_arrows_answer_quickly() {
    // Step 9a: huge densities, deep and repeated components, and a field built from itself
    let deep = format!("{}x{}", "(".repeat(150), ")".repeat(150));
    let many_components = vec!["F(1, 2, 3).x"; 400].join(" + ");
    let lines = vec![
        "F(x, y, z) = (x, y, z)".to_string(),
        "    arrows density 4294967295".to_string(),
        "    arrows density 99999999999999999999".to_string(),
        "    arrows density 20".to_string(),
        format!("D(x, y) = ({deep}, y)"),
        "    arrows".to_string(),
        "C(x, y) = (C(x, y).x, y)".to_string(),
        "    arrows".to_string(),
        format!("M(x, y) = ({many_components}, y)"),
        "    arrows normed density 2".to_string(),
        "N(x, y) = (N(1, 2).y.x, ).x)".to_string(),
        "    arrows".to_string(),
    ];
    let lines: Vec<Line> =
        lines.iter().map(|t| Line::new(u8::from(t.starts_with(' ')), t.trim(), RED)).collect();
    let readings = on_small_stack(60, move || read(&lines));
    assert!(matches!(readings.lines()[3].item, Item::Plot(_)), "density 20 is the most");
    assert!(matches!(&readings.lines()[1].item, Item::Error(m) if m.contains("from 2 to 20")));
    assert!(matches!(&readings.lines()[2].item, Item::Error(_)));
}

#[test]
fn hostile_unanswered_integrals_and_flat_searches_answer_on_a_small_stack() {
    // round 26: many refused integrals in one row, a deep one, an unclosed one, and a flat
    // surface whose critical points are looked for from every seed
    let many = ["integrate(e^(x^2), x)"; 20].join(" + ");
    let deep = format!("integrate({}e^(x^2){}, x)", "(".repeat(150), ")".repeat(150));
    let lines = [
        many,
        deep,
        "integrate(".repeat(400),
        format!("g(u) = integrate(e^(u^2), u) + {}", ["g(u)"; 200].join(" + ")),
        "z = (x - y)^2 + 0*sin(sin(sin(sin(sin(x*y)))))".to_string(),
        "    critical points".to_string(),
        "solve(floor(x) + floor(sin(1000x)) = 2, x)".to_string(),
    ];
    let lines: Vec<Line> =
        lines.iter().map(|t| Line::new(u8::from(t.starts_with(' ')), t.trim(), RED)).collect();
    let readings = on_small_stack(60, move || read(&lines));
    assert!(matches!(readings.lines()[0].item, Item::Unanswered(_)));
}

/// Map rows (maps.md): the longest runs, hundreds of them, deep and costly rules, and arrows
/// everywhere.
#[test]
fn hostile_maps_answer_on_a_small_stack() {
    let nested = format!("x -> {}x{}", "sin(".repeat(400), ")".repeat(400));
    let mut lines = vec![
        Line::new(0, nested, RED),
        Line::new(1, "from 1 steps 10000", RED),
        Line::new(0, format!("x -> {}x", "-".repeat(3000)), RED),
        Line::new(0, format!("x {} x", "->".repeat(1000)), RED),
        Line::new(0, "x -> x {x > 0}".to_string() + &"{x > 0}".repeat(500), RED),
        Line::new(
            0,
            "x -> integrate(integrate(integrate(sin(sin(t+u+v+x)), t, 0, 1), u, 0, 1), v, 0, 1)",
            RED,
        ),
        Line::new(1, "from 1 steps 10000", RED),
        Line::new(0, "x -> x + sum(1/n, n, 1, 100000)", RED),
        Line::new(1, "from 1 steps 10000", RED),
        Line::new(0, "x -> x + 1", RED),
        Line::new(1, "from 1 steps 1e400", RED),
        Line::new(1, "from steps steps steps", RED),
        Line::new(1, format!("from {} steps 2", "(".repeat(2000)), RED),
    ];
    lines.extend((0..200).map(|_| Line::new(1, "from 0.5 steps 10000", RED)));
    let readings = on_small_stack(60, move || read(&lines));
    let errors = |i: usize| matches!(&readings.lines()[i].item, Item::Error(_));
    assert!(errors(6), "a rule this slow can't run 10000 times");
    assert!(errors(8));
    assert!(errors(10) && errors(11) && errors(12));
    assert!(matches!(&readings.lines()[13].item, Item::Plot(_)));
}

/// Grids and maps over them: huge and malformed grids, many pictures, deep complex rules and
/// orbits, and names of points where numbers go.
#[test]
fn hostile_grids_and_pictures_answer_on_a_small_stack() {
    let deep = format!("z -> {}z + c{} {{|z| <= 2}}", "exp(".repeat(300), ")".repeat(300));
    let mut lines = vec![
        Line::new(0, "c = grid(-2 - 1.5i, 1 + 1.5i, 1000)", RED),
        Line::new(0, "d = grid(0, i, 10^300)", RED),
        Line::new(0, "e = grid(-10^308, 10^308*i, 2)", RED),
        Line::new(0, format!("g = grid({}1{}, 2i, 5)", "(".repeat(2000), ")".repeat(2000)), RED),
        Line::new(0, format!("h = grid({})", "1, ".repeat(3000)), RED),
        Line::new(0, format!("k = {}0, 1, 3{}", "grid(".repeat(500), ")".repeat(500)), RED),
        Line::new(0, "y = c^c + c", RED),
        Line::new(0, deep, RED),
        Line::new(1, "from 0 steps 10000 colormap", RED),
        Line::new(0, "z -> z^2 + c {|z| <= 2}", RED),
    ];
    lines.extend((0..200).map(|_| Line::new(1, "from 0 steps 10000 colormap", RED)));
    lines.push(Line::new(0, format!("z -> i*z {}", "{|z| <= 2}".repeat(400)), RED));
    lines.extend((0..100).map(|_| Line::new(1, "from i steps 10000", RED)));
    let readings = on_small_stack(60, move || read(&lines));
    let errors = |i: usize| matches!(&readings.lines()[i].item, Item::Error(_));
    assert!((1..=6).all(errors));
    assert!(matches!(&readings.lines()[10].item, Item::Plot(_)));
}

/// Maps over real grids (maps.md): runs and dots past the caps, hundreds of diagrams, deep
/// rules, and malformed skips.
#[test]
fn hostile_diagrams_answer_on_a_small_stack() {
    let deep = format!("x -> {}x*r{}", "sin(".repeat(300), ")".repeat(300));
    let mut lines = vec![
        Line::new(0, "r = grid(2.5, 4, 1000000)", RED),
        Line::new(0, "s = grid(2.5, 4, 800)", RED),
        Line::new(0, "x -> r*x*(1 - x)", RED),
        Line::new(1, "from 0.5 steps 10000", RED),
        Line::new(1, "from 0.5 steps 4 skip 3", RED),
        Line::new(1, "from r steps 1 skip 10^300", RED),
        Line::new(1, format!("from 0.5 steps 30 skip {}", "skip ".repeat(2000)), RED),
        Line::new(1, format!("from 0.5 steps 30 skip {}1", "-".repeat(3000)), RED),
        Line::new(0, deep, RED),
        Line::new(1, "from 0.5 steps 10000", RED),
        Line::new(0, "x -> s*x*(1 - x) {0 <= x <= 1}", RED),
    ];
    lines.extend((0..300).map(|_| Line::new(1, "from 0.5 steps 1000 skip 500", RED)));
    let readings = on_small_stack(60, move || read(&lines));
    let errors = |i: usize| matches!(&readings.lines()[i].item, Item::Error(_));
    assert!((3..=7).all(errors));
    assert!(errors(9), "too slow to draw");
    assert!(matches!(&readings.lines()[11].item, Item::Plot(_)));
}

/// Values over grids (maps.md): deep and long formulas of the points, chains of values built
/// from each other, and many colorings.
#[test]
fn hostile_colorings_answer_on_a_small_stack() {
    let mut lines = vec![
        Line::new(0, "c = grid(-2 - 2i, 2 + 2i, 1000)", RED),
        Line::new(0, format!("u = {}c{}", "sin(".repeat(300), ")".repeat(300)), RED),
        Line::new(1, "plot colormap", RED),
        Line::new(0, format!("v = {}c", "c*".repeat(3000)), RED),
        Line::new(1, "plot colormap", RED),
        Line::new(0, "a_b = c", RED),
        Line::new(0, "k = c^2", RED),
    ];
    // each value built from the one before, written out: bounded by depth and size
    let names: Vec<String> = ('d'..='s').map(|c| format!("z{c}")).collect();
    let mut before = "k".to_string();
    for name in &names {
        lines.push(Line::new(0, format!("{name} = {before}*{before} + c"), RED));
        lines.push(Line::new(1, "plot colormap", RED));
        before = name.clone();
    }
    lines.extend((0..200).flat_map(|_| [Line::new(0, "c^2 + 1", RED), Line::new(1, "plot colormap", RED)]));
    let readings = on_small_stack(60, move || read(&lines));
    assert_eq!(readings.lines().len(), 7 + 2 * names.len() + 400);
}

/// `dots` (display.md): huge ranges, tiny steps and families with too many members answer
/// quickly, at most 100 dots.
#[test]
fn hostile_dots_answer_on_a_small_stack() {
    let calls = [
        "sin(x) = 0, x",
        "sin(1000000000*x) = 0, x",
        "sin(x^2) = 0, x",
        "sin(1/x) = 0, x",
        "floor(sin(x)) = 0, x",
        "sin(x) = 0, x, 0, 1000000000",
        "cos(x) = x/1000, x",
    ];
    let lines: Vec<Line> = calls
        .iter()
        .flat_map(|c| [Line::new(0, format!("solve({c})"), RED), Line::new(1, "dots", RED)])
        .collect();
    on_small_stack(60, move || {
        let readings = read(&lines);
        let plots: Vec<_> = readings
            .lines()
            .iter()
            .filter_map(|r| if let Item::Plot(plot) = &r.item { Some(plot) } else { None })
            .collect();
        assert_eq!(plots.len(), lines.len() / 2);
        for plot in plots {
            for range in [(-1e300, 1e300), (1e15, 1e15 + 8.0), (-1e-300, 1e-300), (5.0, 5.0), (-15.0, 15.0)] {
                assert!(plot.dots_over(range).is_some_and(|dots| dots.at.len() <= 100));
            }
        }
    });
}
