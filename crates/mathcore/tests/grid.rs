//! `c = grid(a, b, n)` and maps over complex numbers (docs/design/maps.md).

use mathcore::{
    Complex, Definition, Definitions, Ending, PointGrid, Run, parse_definition, parse_map_with,
    parse_run_with, parse_with,
};
use proptest::prelude::*;

fn resolve(lines: &[&str]) -> (Definitions, Vec<Option<String>>) {
    let defs: Vec<Definition> = lines.iter().map(|l| parse_definition(l).expect("a definition")).collect();
    let (defs, problems) = Definitions::resolve_each(&defs);
    (defs, problems.into_iter().map(|p| p.map(|p| p.to_string())).collect())
}

fn grid(line: &str) -> PointGrid {
    let (defs, problems) = resolve(&[line]);
    assert_eq!(problems, [None], "{line}");
    defs.grid("c").expect("a grid").clone()
}

fn refused(line: &str) -> String {
    resolve(&[line]).1.remove(0).expect("refused")
}

fn run(lines: &[&str], row: &str, from: &str) -> Result<Run, String> {
    let (defs, problems) = resolve(lines);
    assert!(problems.iter().all(Option::is_none), "{problems:?}");
    let map = parse_map_with(row, &defs).map_err(|e| e.to_string())?;
    parse_run_with(&map, from, &defs).map_err(|e| e.to_string())
}

#[test]
fn a_grid_is_two_corners_and_the_counts() {
    let real = grid("c = grid(0, 1, 5)");
    assert_eq!((real.across(), real.up(), real.is_complex()), (5, 1, false));
    assert_eq!(real.caption(), "5 points in ℝ");
    assert_eq!(real.point(3, 0), [0.75, 0.0]);
    // the corners in any order, and as many up as make the cells square
    let set = grid("c = grid(1 + 1.5i, -2 - 1.5i, 600)");
    assert_eq!((set.lo(), set.hi()), ([-2.0, -1.5], [1.0, 1.5]));
    assert_eq!(set.caption(), "600 × 600 points in ℂ");
    // no width: n up; no height: one row
    assert_eq!((grid("c = grid(i, 3i, 5)").across(), grid("c = grid(i, 3i, 5)").up()), (1, 5));
    assert_eq!(grid("c = grid(i, 1 + i, 5)").up(), 1);
}

#[test]
fn a_grids_corners_read_the_constants() {
    let (defs, problems) = resolve(&["c = grid(m - w, m + w, 3)", "w = 1 + i", "m = -0.5"]);
    assert_eq!(problems, [None, None, None]);
    let grid = defs.grid("c").expect("a grid");
    assert_eq!((grid.lo(), grid.hi()), ([-1.5, -1.0], [0.5, 1.0]));
}

#[test]
fn what_a_grid_refuses() {
    assert_eq!(
        refused("c = grid(0, 1)"),
        "a grid is written c = grid(a, b, n): two corners, and how many points across"
    );
    assert_eq!(refused("c = grid(0, 1, 1)"), "a grid has a whole number of points, 2 or more, not 1");
    assert_eq!(refused("c = grid(0, 1, 2.5)"), "a grid has a whole number of points, 2 or more, not 2.5");
    assert_eq!(refused("c = grid(i, i, 5)"), "a grid's two corners are different points");
    assert_eq!(
        refused("c = grid(0, 1 + i, 1001)"),
        "a grid has at most 1000000 points, and this one has 1002001"
    );
    assert!(refused("c = grid(0, 10^300*i, 10^9)").starts_with("a grid has at most 1000000 points"));
    let whole = "grid(a, b, n) is a whole definition of its own: c = grid(a, b, n)";
    assert_eq!(refused("c = 2grid(0, 1, 3)"), whole);
    assert_eq!(refused("c = grid(0, 1, 3) + 1"), whole);
    assert_eq!(refused("f(u) = grid(0, u, 3)"), whole);
    // where a number is needed
    let (defs, _) = resolve(&["c = grid(-2 - 1.5i, 1 + 1.5i, 600)"]);
    let message = parse_with("c*x", &defs).expect_err("not a number").to_string();
    assert!(message.starts_with("c is 360000 points, not a number"), "{message}");
}

#[test]
fn known_complex_orbits() {
    let at = |c: f64| run(&[&format!("c = {c}")], "z -> z^2 + c {|z| <= 2}", "0 steps 50").expect("a run");
    // 0 stays at 0, -1 has period 2, 1 leaves at 3
    assert_eq!(at(0.0).ending(), Ending::GoesOn(50));
    assert!(at(0.0).orbit().iter().all(|&x| x == 0.0));
    let two = at(-1.0).orbit();
    assert_eq!((two[1], two[2], two[49], two[50]), (-1.0, 0.0, -1.0, 0.0));
    assert_eq!(at(1.0).ending(), Ending::Left(3));
    // a complex constant or start makes dots in the plane
    let turn = run(&[], "z -> i*z", "1 steps 4").expect("a run");
    assert_eq!(turn.dots(), [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0], [1.0, 0.0]]);
    let from_i = run(&[], "z -> z^2", "i steps 2").expect("a run");
    assert_eq!(from_i.dots(), [[0.0, 1.0], [-1.0, 0.0], [1.0, 0.0]]);
    // the branch cut: the upper side
    let root = run(&[], "z -> sqrt(z) + i", "-4 steps 1").expect("a run");
    assert_eq!(root.dots()[1], [0.0, 3.0]);
}

#[test]
fn what_a_row_over_points_refuses() {
    let c = "c = grid(-2 - 1.5i, 1 + 1.5i, 60)";
    let d = "d = grid(-1 - i, 1 + i, 60)";
    let r = "r = grid(2, 4, 8)";
    let error = |row: &str, from: &str| run(&[c, d, r], row, from).expect_err(from);
    let row = "z -> z^2 + c {|z| <= 2}";
    let which = "which points go together? a map's row takes one grid";
    assert_eq!(error("z -> z^2 + c + d", "0 steps 5 colormap"), which);
    assert_eq!(error(row, "d steps 5 colormap"), which);
    assert!(error(row, "0 steps 5").starts_with("c is 60 × 60 points in ℂ: add colormap"));
    assert!(error("z -> z^2 + c", "0 steps 5 colormap").starts_with("colormap colors each point"));
    assert_eq!(error("z -> z^2", "0 steps 5 colormap"), "one start has no picture to color");
    assert_eq!(
        error("x -> r*x*(1 - x) {|x| <= 2}", "0.5 steps 5 colormap"),
        "colormap colors a picture, over points in ℂ; over r's real points a run draws dots (r, x): leave colormap out"
    );
    assert_eq!(error("z -> z^2 + c {z <= 2}", "0 steps 5 colormap"), "ℂ has no order: use |z|");
    assert_eq!(error("z -> z^2 + i {z <= 2}", "0 steps 5"), "ℂ has no order: use |z|");
    assert_eq!(error("z -> z^2 {z < 2}", "i steps 5"), "ℂ has no order: use |z|");
    assert!(run(&[c], "c -> c^2 {|c| < 2}", "c steps 5 colormap").is_err());
    // the same grid in the rule and as the start is one set of points
    assert!(run(&[c], row, "c steps 5 colormap").is_ok());
}

#[test]
fn a_pictures_constants_are_names_in_its_text() {
    let grid = "p = grid(-1 - i, 1 + i, 9)";
    let picture = |c: &str| {
        let run = run(&[c, grid, "a = 2", "f(w) = w^a + c"], "z -> f(z) {|z| <= 2}", "p steps 5 colormap")
            .expect("a run");
        run.picture().expect("a picture").shader().expect("the GPU has it").clone()
    };
    let (first, second) = (picture("c = -0.8 + 0.156i"), picture("c = 0.3 - 0.5i"));
    assert_eq!(first.wgsl, second.wgsl);
    assert_eq!(first.constants, [[2.0, 0.0], [-0.8, 0.156]]);
    assert_eq!(second.constants, [[2.0, 0.0], [0.3, -0.5]]);
}

#[test]
fn a_function_the_gpu_lacks_is_the_pictures_to_say() {
    let run = run(&["p = grid(-1 - i, 1 + i, 9)"], "z -> gamma(z) {|z| <= 2}", "p steps 5 colormap")
        .expect("the CPU reads it");
    let why = run.picture().expect("a picture").shader().expect_err("not on the GPU").to_string();
    assert!(why.contains("gamma"), "{why}");
}

proptest! {
    /// A grid's points are inside its rectangle, evenly apart, its corners among them; a real
    /// one is linspace.
    #[test]
    fn a_grids_points_fill_its_rectangle(
        a in -100.0..100.0f64,
        b in -100.0..100.0f64,
        n in 2u32..40,
        height in 0.0..3.0f64,
    ) {
        prop_assume!((a - b).abs() > 1e-3);
        let real = grid(&format!("c = grid({a:.6}, {b:.6}, {n})"));
        let (a, b): (f64, f64) = (format!("{a:.6}").parse().unwrap(), format!("{b:.6}").parse().unwrap());
        let (lo, hi) = (a.min(b), a.max(b));
        for i in 0..n {
            let want = lo + (hi - lo) * f64::from(i) / f64::from(n - 1);
            prop_assert!((real.point(i, 0)[0] - want).abs() < 1e-9);
        }
        let h = (height * (hi - lo) * 1e6).round() / 1e6;
        let plane = grid(&format!("c = grid({a:.6} + 0i, {b:.6} + {h:.6}*i, {n})"));
        let last = plane.point(plane.across() - 1, plane.up() - 1);
        prop_assert!((plane.point(0, 0)[0] - lo).abs() < 1e-9 && plane.point(0, 0)[1].abs() < 1e-9);
        prop_assert!((last[0] - hi).abs() < 1e-9);
        prop_assert!(plane.up() == 1 || (last[1] - h).abs() < 1e-9);
        // the cells are as square as a whole count of rows allows
        let [dx, dy] = plane.spacing();
        if plane.up() > 2 {
            prop_assert!((dy / dx - 1.0).abs() <= 0.5 / f64::from(plane.up() - 2), "{dx} {dy}");
        }
        // each point's cell is its own
        prop_assert_eq!(plane.cell(plane.point(n - 1, 0)), Some((n - 1, 0)));
    }

    /// A count of k means the braces held at z₀ … z_(k−1) and not at z_k, over complex
    /// numbers, for dots and for a picture's point.
    #[test]
    fn a_complex_count_is_how_long_the_condition_held(
        re in -2.0..1.0f64,
        im in -1.5..1.5f64,
        steps in 1usize..60,
    ) {
        let c = Complex { re: (re * 1e6).round() / 1e6, im: (im * 1e6).round() / 1e6 };
        let row = "z -> z^2 + c {|z| <= 2}";
        let line = format!("c = {} + {}*i", c.re, c.im);
        let dots = run(&[&line], row, &format!("0i steps {steps}")).expect("a run");
        let (mut z, mut want) = ([0.0f64, 0.0], Ending::GoesOn(steps));
        for k in 0..=steps {
            if z[0].hypot(z[1]) > 2.0 {
                want = Ending::Left(k);
                break;
            }
            z = [z[0] * z[0] - z[1] * z[1] + c.re, 2.0 * z[0] * z[1] + c.im];
        }
        prop_assert_eq!(dots.ending(), want);
        let grid = "c = grid(-2 - 1.5i, 1 + 1.5i, 61)";
        let picture = run(&[grid], row, &format!("0 steps {steps} colormap")).expect("a run");
        prop_assert_eq!(picture.picture().expect("a picture").ending_at([c.re, c.im]), want);
    }
}
