//! Iterated maps (docs/design/maps.md, Z1): `->`, the map row, `from x0 steps n`.

use mathcore::{
    Definition, Definitions, Ending, Map, Run, Tok, is_map, parse_definition, parse_map_with, parse_run_with,
    tokenize,
};
use proptest::prelude::*;

fn defs(lines: &[&str]) -> Definitions {
    let defs: Vec<Definition> = lines.iter().map(|l| parse_definition(l).expect("a definition")).collect();
    Definitions::new(&defs).expect("they resolve")
}

fn map(text: &str) -> Map {
    parse_map_with(text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn run(row: &str, from: &str) -> Run {
    parse_run_with(&map(row), from, &Definitions::default()).unwrap_or_else(|e| panic!("{row}, {from}: {e}"))
}

#[test]
fn the_arrow_is_one_token_and_not_across_a_space() {
    let toks =
        |text: &str| -> Vec<Tok> { tokenize(text).expect("tokens").into_iter().map(|t| t.tok).collect() };
    assert!(toks("x->x").contains(&Tok::MapsTo));
    let apart = toks("x - > x");
    assert!(apart.contains(&Tok::Minus) && !apart.contains(&Tok::MapsTo));
    assert!(is_map("x -> cos(x)") && !is_map("x - > 1"));
}

#[test]
fn known_orbits() {
    // cos settles at the fixed point of cos x = x
    let cos = run("x -> cos(x)", "1 steps 60");
    let orbit = cos.orbit();
    assert_eq!((cos.count(), orbit.len()), (60, 61));
    assert_eq!(orbit[..3], [1.0, 1f64.cos(), 1f64.cos().cos()]);
    assert!((orbit[60] - 0.739_085).abs() < 1e-6);
    // 1, 2, …, 64 hold; 128 doesn't
    let double = run("x -> 2x {x < 100}", "1 steps 30");
    assert_eq!((double.count(), double.orbit().last()), (7, Some(&128.0)));
    // `<` is strict: it stops at the value itself
    assert_eq!(run("x -> 2x {x < 128}", "1 steps 30").count(), 7);
    assert_eq!(run("x -> 2x {x <= 128}", "1 steps 30").count(), 8);
    // the logistic map at 3.2 ends in a period of 2
    let logistic = run("x -> 3.2x*(1 - x) {0 <= x <= 1}", "0.2 steps 200").orbit();
    let n = logistic.len() - 1;
    assert!((logistic[n] - logistic[n - 2]).abs() < 1e-9 && (logistic[n] - logistic[n - 1]).abs() > 0.2);
    // a division by 0 ends the run: 1/(x - 1) from 2 is 1, and x₂ = f(1) isn't a number,
    // so it's the first that doesn't hold
    let pole = run("x -> 1/(x - 1)", "2 steps 10");
    assert_eq!((pole.ending(), pole.orbit()), (Ending::Left(2), vec![2.0, 1.0]));
    // the last value is tested too
    assert_eq!(run("x -> 2x {x < 8}", "1 steps 3").ending(), Ending::Left(3));
    assert_eq!(run("x -> 2x {x < 9}", "1 steps 3").ending(), Ending::GoesOn(3));
    // so does overflow
    assert!(run("x -> x^2", "10 steps 100").count() < 10);
    // the start is tested too
    let outside = run("x -> x {x > 5}", "1 steps 3");
    assert_eq!((outside.count(), outside.orbit()), (0, vec![1.0]));
}

#[test]
fn the_name_is_the_rows_and_the_rest_are_definitions() {
    let outside = defs(&["a = 7", "r = 3", "h(q) = q + 1", "f(q) = r*q"]);
    // a is 7 outside; here it's the variable
    let m = parse_map_with("a -> r*a {a < r}", &outside).expect("a map");
    assert_eq!((m.var(), m.next(2.0), m.holds(2.0), m.holds(3.0)), ("a", Some(6.0), true, false));
    // a function's name too
    let m = parse_map_with("h -> h + 1", &outside).expect("a map");
    assert_eq!(m.next(2.0), Some(3.0));
    assert_eq!(parse_map_with("t -> f(t)", &outside).expect("a map").next(2.0), Some(6.0));
    // a start and a step count from definitions
    let r = parse_run_with(&m, "r/6 steps 2r", &outside).expect("a run");
    assert_eq!((r.start().map(|z| z.re), r.steps()), (Some(0.5), 6));
    // a Greek name typed as a character
    assert_eq!(map("θ -> 2θ").var(), "theta");
}

#[test]
fn what_is_refused_says_why() {
    let none = Definitions::default();
    let row = |text: &str| parse_map_with(text, &none).expect_err(text).to_string();
    assert_eq!(row("-> x"), "a map is written x -> f(x), with conditions in braces after it if it can stop");
    assert_eq!(row("x ->"), "a map is written x -> f(x), with conditions in braces after it if it can stop");
    assert_eq!(row("x, y -> y, x"), "a map has one variable: x -> f(x)");
    assert_eq!(row("e -> 2e"), "'e' is a built-in name");
    assert_eq!(row("x -> x + y"), "Unknown variable(s): y");
    let line = |text: &str| parse_run_with(&map("x -> x"), text, &none).expect_err(text).to_string();
    assert_eq!(line("1 step 0.1"), "a map's step has no size: steps n");
    assert_eq!(line("1 steps 30 colormap"), "one start has no picture to color");
    assert_eq!(line("1 for t from 0 to 1"), "a map has no time: from x0 steps n");
    assert_eq!(line("1 steps 0"), "steps is a whole number from 1 to 10000, not 0");
    assert_eq!(line("1 steps 10001"), "steps is a whole number from 1 to 10000, not 10001");
    assert_eq!(line("1 steps 2.5"), "steps is a whole number from 1 to 10000, not 2.5");
    assert_eq!(
        line("steps 3"),
        "a map's run is written from x0 steps n: where it starts, and how many times at most"
    );
    assert_eq!(
        line("1"),
        "a map's run is written from x0 steps n: where it starts, and how many times at most"
    );
}

proptest! {
    /// A count of k means the condition held at x₀ … x_(k−1) and not at x_k (which may not
    /// exist), unless the run goes on past all its steps.
    #[test]
    fn the_count_is_how_long_the_condition_held(
        r in -5.0..5.0f64,
        x0 in -3.0..3.0f64,
        limit in 0.1..20.0f64,
        steps in 1usize..80,
    ) {
        let m = map(&format!("x -> x^2 + ({r}) {{x < {limit}}}"));
        let run = parse_run_with(&m, &format!("{x0} steps {steps}"), &Definitions::default()).expect("a run");
        let (orbit, k) = (run.orbit(), run.count());
        prop_assert!(k <= steps);
        for pair in orbit.windows(2) {
            prop_assert!(pair[0] < limit);
            prop_assert!((pair[1] - (pair[0] * pair[0] + r)).abs() <= 1e-12 * (1.0 + pair[1].abs()));
        }
        match run.ending() {
            Ending::GoesOn(n) => {
                prop_assert_eq!((n, orbit.len()), (steps, steps + 1));
                prop_assert!(orbit[n] < limit);
            }
            // x_k is there and fails, or there's no x_k
            Ending::Left(k) if orbit.len() == k + 1 => prop_assert!(orbit[k] >= limit),
            Ending::Left(k) => {
                prop_assert_eq!(orbit.len(), k);
                prop_assert!(m.next(orbit[k - 1]).is_none());
            }
        }
    }
}

// ---- skip, and a run at every point of a real grid ----

#[test]
fn skip_leaves_out_a_runs_first_steps() {
    let whole = run("x -> 2x", "1 steps 5").dots();
    let skipped = run("x -> 2x", "1 steps 5 skip 3");
    assert_eq!(skipped.dots(), whole[3..]);
    assert_eq!((skipped.skip(), skipped.steps(), skipped.count()), (3, 5, 5));
    // without skip, and skip 0, nothing changes
    assert_eq!(run("x -> 2x", "1 steps 5 skip 0").dots(), whole);
    // a complex run's too
    let turn = run("z -> i*z", "1 steps 4 skip 3");
    assert_eq!(turn.dots(), [[0.0, -1.0], [1.0, 0.0]]);
    // a run that ends before `skip` has no dots, and its last value is still known
    let short = run("x -> 2x {x < 4}", "1 steps 9 skip 5");
    assert_eq!((short.dots().len(), short.last().map(|(k, z)| (k, z.re))), (0, Some((2, 4.0))));
}

#[test]
fn skip_must_be_below_the_steps() {
    let line = |text: &str| {
        parse_run_with(&map("x -> x"), text, &Definitions::default()).expect_err(text).to_string()
    };
    assert_eq!(
        line("1 steps 5 skip 5"),
        "skip 5 leaves out the first 5 steps, and the run takes 5 at most: skip less than steps"
    );
    assert_eq!(line("1 steps 5 skip -1"), "skip is a whole number, 0 or more, not -1");
    assert_eq!(line("1 steps 5 skip 1.5"), "skip is a whole number, 0 or more, not 1.5");
    let usage = "a map's run is written from x0 steps n: where it starts, and how many times at most";
    assert_eq!(line("1 steps 5 skip"), usage);
    let z = defs(&["p = grid(-1 - 1i, 1 + 1i, 3)"]);
    let m = parse_map_with("z -> z^2 + p {|z| <= 2}", &z).expect("a map");
    let why = parse_run_with(&m, "0 steps 9 skip 2 colormap", &z).expect_err("a picture").to_string();
    assert_eq!(why, "a picture counts every step: no skip");
}

/// The diagram's dots, and how many runs ended early.
fn dots_of(run: &Run) -> (Vec<(f64, f64)>, usize) {
    let mut dots = Vec::new();
    let early = run.diagram().expect("a diagram").walk(|r, x| dots.push((r, x)));
    (dots, early)
}

#[test]
fn a_real_grid_runs_every_point() {
    let d = defs(&["r = grid(1.5, 3.2, 3)"]);
    let m = parse_map_with("x -> r*x*(1 - x) {0 <= x <= 1}", &d).expect("a map");
    assert!(!m.is_complex() && m.points() == Some("r"));
    // the grid's name is no number here
    assert_eq!((m.next(0.5), m.holds(0.5)), (None, false));
    let run = parse_run_with(&m, "0.5 steps 400 skip 398", &d).expect("a run");
    assert_eq!((run.is_complex(), run.dots().len(), run.picture().is_some()), (false, 0, false));
    let (dots, early) = dots_of(&run);
    assert_eq!((dots.len(), early), (9, 0));
    let at: Vec<f64> = dots.iter().map(|d| d.0).collect();
    assert_eq!(at, [1.5, 1.5, 1.5, 2.35, 2.35, 2.35, 3.2, 3.2, 3.2]);
    // fixed points 1 − 1/r, and at 3.2 a period of 2
    assert!((dots[0].1 - 1.0 / 3.0).abs() < 1e-12 && (dots[3].1 - (1.0 - 1.0 / 2.35)).abs() < 1e-12);
    assert!((dots[6].1 - dots[8].1).abs() < 1e-12 && (dots[6].1 - dots[7].1).abs() > 0.2);
}

#[test]
fn a_grid_as_the_start_is_a_diagram_too() {
    let d = defs(&["p = grid(1, 3, 3)"]);
    let m = parse_map_with("x -> 2x {x < 5}", &d).expect("a map");
    let run = parse_run_with(&m, "p steps 2", &d).expect("a run");
    let (dots, early) = dots_of(&run);
    assert_eq!(
        dots,
        [(1.0, 1.0), (1.0, 2.0), (1.0, 4.0), (2.0, 2.0), (2.0, 4.0), (2.0, 8.0), (3.0, 3.0), (3.0, 6.0)]
    );
    // 3 → 6 leaves at its first step; 2 → 8 was the last step anyway
    assert_eq!(early, 1);
}

#[test]
fn a_diagram_refuses_what_it_cant_draw() {
    let d = defs(&["r = grid(2.5, 4, 800)", "p = grid(0, 1, 5000)", "q = grid(0, 1, 100000)"]);
    let why = |row: &str, from: &str| {
        let m = parse_map_with(row, &d).expect(row);
        parse_run_with(&m, from, &d).expect_err(from).to_string()
    };
    assert_eq!(
        why("x -> r*x", "1 steps 10 colormap"),
        "colormap colors a picture, over points in ℂ; over r's real points a run draws dots (r, x): leave colormap out"
    );
    let real = "over r's real points a run draws real values: no i in the map or its start";
    assert_eq!(why("x -> r*x + i", "1 steps 10"), real);
    assert_eq!(why("x -> r*x", "i steps 10"), real);
    assert_eq!(
        why("r -> 2r", "r steps 10"),
        "r is the map's own variable and the points' name: name one otherwise"
    );
    assert_eq!(
        why("x -> p*x", "1 steps 1000"),
        "5000 points × 1000 steps is 5000000 steps (the most is 4000000): fewer points or steps"
    );
    assert_eq!(
        why("x -> q*x", "1 steps 30"),
        "that's 3100000 dots (the most is 1000000): skip more steps, or fewer points"
    );
}

// ---- a value at every point of a grid, to color (maps/coloring.rs) ----

fn coloring(lines: &[&str], name: &str) -> mathcore::Coloring {
    mathcore::coloring_of(name, &defs(lines)).expect("a value over a grid").expect("it colors")
}

#[test]
fn a_formula_of_a_grids_points_is_a_value_at_each() {
    let w = coloring(&["c = grid(-2 - 2i, 2 + 2i, 400)", "w = c^2 + 1"], "w");
    assert_eq!((w.points(), w.text(), w.grid().count()), ("c", "w = c^2 + 1", 160_000));
    assert_eq!(w.at([1.0, 1.0]), [1.0, 2.0]);
    assert_eq!(w.at([0.0, 1.0]), [0.0, 0.0]); // a zero
    // a pole has no finite value; far past f32 it's still a number here
    let pole = coloring(&["c = grid(-i, 1, 3)", "w = 1/c"], "w");
    assert!(!pole.at([0.0, 0.0])[0].is_finite());
    let big = coloring(&["c = grid(-i, 1, 3)", "w = exp(100c)"], "w");
    assert!(big.at([1.0, 0.0])[0] > 1e40);
    // built from another value, a function and constants
    let lines = ["a = 2", "f(q) = q^2", "c = grid(-i, 1, 3)", "u = f(c) + a", "w = u*i"];
    assert_eq!(coloring(&lines, "w").at([3.0, 0.0]), [0.0, 11.0]);
    // the GPU's text reads a constant from the buffer, so a slider builds no shader
    let w = coloring(&["a = 2", "c = grid(-i, 1, 3)", "w = a*c"], "w");
    assert_eq!(w.shader().expect("a shader").constants, [[2.0, 0.0]]);
    let other = coloring(&["a = 5", "c = grid(-i, 1, 3)", "w = a*c"], "w");
    assert_eq!(w.shader().unwrap().wgsl, other.shader().unwrap().wgsl);
    // one the GPU can't run says so, and still has its values here
    let lacking = coloring(&["c = grid(-i, 1, 3)", "w = erf(c)"], "w");
    assert!(lacking.shader().is_err() && lacking.at([1.0, 0.0])[0] > 0.8);
}

#[test]
fn what_is_no_value_over_a_grid() {
    let read = |lines: &[&str]| {
        let read: Vec<Definition> =
            lines.iter().map(|l| parse_definition(l).expect("a definition")).collect();
        Definitions::new(&read).map_err(|e| e.to_string())
    };
    // a real grid has no coloring: its name is still no number
    let why = read(&["r = grid(0, 1, 5)", "w = r^2"]).expect_err("refused");
    assert_eq!(why, "In w: r is 5 points, not a number (at position 0)");
    let why = read(&["c = grid(0, i, 5)", "d = grid(0, i, 7)", "w = c + d"]).expect_err("refused");
    assert_eq!(why, "In w: which points go together? a value's formula takes one grid");
    let why = read(&["c = grid(0, i, 5)", "w = c + x"]).expect_err("refused");
    assert_eq!(why, "In w: a value at c's points can't use variables (x)");
    // a number is no coloring
    assert!(mathcore::coloring_of("a", &defs(&["a = 2", "c = grid(0, i, 5)"])).is_none());
    assert!(mathcore::coloring_of("c", &defs(&["c = grid(0, i, 5)"])).is_none());
}

/// The dots of `x -> rule` over `grid`, its values as bits so that -0 and 0 differ.
fn diagram_bits(rule: &str, braces: &str, grid: &str, from: &str) -> (Vec<(u64, u64)>, usize) {
    let d = defs(&[grid]);
    let m = parse_map_with(&format!("x -> {rule} {braces}"), &d).unwrap_or_else(|e| panic!("{rule}: {e}"));
    let run = parse_run_with(&m, from, &d).unwrap_or_else(|e| panic!("{rule}, {from}: {e}"));
    let (dots, early) = dots_of(&run);
    (dots.iter().map(|d| (d.0.to_bits(), d.1.to_bits())).collect(), early)
}

/// Braces that always hold, which makes a diagram run its points one at a time: without them
/// its runs step sixteen together (`numeric/lanes.rs`), to the same dots.
/// The bound is the end of f64: a run reached -3.4e305 and went on.
const ALWAYS: &str = "{x > -1.79769*10^308}";

#[test]
fn runs_stepping_together_give_the_dots_of_runs_one_at_a_time() {
    for (rule, grid, from) in [
        ("r*x*(1 - x)", "r = grid(2.5, 4, 37)", "0.5 steps 200 skip 100"),
        // runs that leave for infinity at different steps, some before `skip`
        ("x^2 + r", "r = grid(-2.5, 1, 50)", "0 steps 40 skip 8"),
        ("x^2 + r", "r = grid(-2.5, 1, 16)", "0 steps 40"),
        // no next value at some points: a logarithm of a negative, a division by 0
        ("ln(x) + r", "r = grid(-1, 3, 33)", "2 steps 30"),
        ("r/(x - 1)", "r = grid(-2, 2, 17)", "r steps 20 skip 3"),
        ("min(r*sin(x), max(x, -1))^0.5 - r", "r = grid(0, 3, 20)", "1 steps 25"),
        ("sqrt(abs(x)) - r", "r = grid(0, 1, 2)", "1 steps 5 skip 4"),
    ] {
        let together = diagram_bits(rule, "", grid, from);
        assert!(!together.0.is_empty(), "{rule}");
        assert_eq!(together, diagram_bits(rule, ALWAYS, grid, from), "{rule} over {grid}, {from}");
    }
}

/// A rule in x and r: arithmetic, powers, one-argument functions (those with no value
/// somewhere among them) and the two-argument ones.
fn rule() -> impl Strategy<Value = String> {
    let leaf =
        prop_oneof![Just("x".to_string()), Just("r".to_string()), (-3i32..4).prop_map(|k| k.to_string())];
    leaf.prop_recursive(4, 24, 2, |inner| {
        let op = prop::sample::select(vec!["+", "-", "*", "/", "^"]);
        let f = prop::sample::select(vec!["sin", "exp", "ln", "sqrt", "abs", "floor", "sign", "gamma", "-"]);
        let g = prop::sample::select(vec!["min", "max", "beta"]);
        prop_oneof![
            (op, inner.clone(), inner.clone()).prop_map(|(op, a, b)| format!("({a}) {op} ({b})")),
            (f, inner.clone()).prop_map(|(f, a)| format!("{f}({a})")),
            (g, inner.clone(), inner).prop_map(|(g, a, b)| format!("{g}({a}, {b})")),
        ]
    })
}

proptest! {
    /// The runs of a diagram stepping together (`numeric/lanes.rs`) give the dots of the runs
    /// one at a time, to the bit, and as many end early.
    #[test]
    fn runs_together_are_runs_one_at_a_time(
        rule in rule(), points in 2u32..40, steps in 1usize..30, skip in 0usize..30,
    ) {
        let d = defs(&[&format!("r = grid(-2, 3, {points})")]);
        let from = format!("0.5 steps {steps} skip {}", skip % steps);
        // a rule that reads as no map (a number too big, a division by 0) has no runs
        let diagram = |braces: &str| {
            let m = parse_map_with(&format!("x -> {rule} {braces}"), &d).ok()?;
            let run = parse_run_with(&m, &from, &d).ok()?;
            run.diagram()?;
            let (dots, early) = dots_of(&run);
            Some((dots.iter().map(|d| (d.0.to_bits(), d.1.to_bits())).collect::<Vec<_>>(), early))
        };
        if let (Some(together), Some(alone)) = (diagram(""), diagram(ALWAYS)) {
            prop_assert_eq!(together, alone, "{}", rule);
        }
    }
}
