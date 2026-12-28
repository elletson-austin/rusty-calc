//! A map row and its run in the editor and in a file (docs/design/maps.md, Z1).

use document::reading::{Item, Line, read};
use document::{Document, PlotKind, Session, actions, load_script, to_script};

const RED: [f32; 3] = [1.0, 0.0, 0.0];

/// The lines, four leading spaces meaning indented.
fn lines(texts: &[&str]) -> Vec<Line> {
    texts.iter().map(|t| Line::new(u8::from(t.starts_with("    ")), t.trim(), RED)).collect()
}

fn typed(texts: &[&str]) -> Document {
    texts.iter().fold(Document::default(), |doc, text| {
        let trimmed = text.trim_start_matches(' ');
        actions::insert_line(&doc, usize::MAX, u8::from(trimmed.len() < text.len()), trimmed).doc
    })
}

/// Each line's ⚠, or its warning, or its kind.
fn said(texts: &[&str]) -> Vec<String> {
    read(&lines(texts))
        .lines()
        .iter()
        .map(|r| match (&r.item, &r.warning) {
            (Item::Error(message), _) => format!("error: {message}"),
            (_, Some(warning)) => format!("warning: {warning}"),
            (Item::Plot(plot), None) => format!("{} {}", plot.kind().name(), plot.label()),
            (Item::Function(_), None) => format!("row : {}", r.ty.as_ref().expect("a type")),
            (other, None) => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_map_and_its_run_read() {
    assert_eq!(
        said(&["x -> cos(x)", "    from 1 steps 30"]),
        ["row : ℝ → ℝ", "solution x -> cos(x) from 1 steps 30"]
    );
    // `<=` is no definition's `=`, and the name is the row's
    let read = said(&["x -> r*x*(1 - x) {0 <= x <= 1}", "    from 0.2 steps 100", "r = 3.2"]);
    assert_eq!(read[0], "row : ℝ → ℝ");
    assert_eq!(read[1], "solution x -> r*x*(1 - x) {0 <= x <= 1} from 0.2 steps 100");
}

#[test]
fn a_line_of_the_wrong_kind_says_so() {
    assert_eq!(
        said(&["x -> x", "    step 0.1", "    from 1 step 0.1", "    plot", "    from (1, 0)"])[2..],
        [
            "error: a map's step has no size: steps n".to_string(),
            "error: plot doesn't draw a map: under it, from x0 steps n".to_string(),
            "error: a map's run is written from x0 steps n: where it starts, and how many times at most"
                .to_string(),
        ]
    );
    assert_eq!(
        said(&["x' = y, y' = -x", "    from 1 steps 30"])[1],
        "error: steps n belongs under a map (x -> f(x)); a system's solution has step h and for t from a to b"
    );
    assert_eq!(
        said(&["x -> x", "    from 1 steps 3 colormap"])[1],
        "error: one start has no picture to color"
    );
    assert_eq!(
        said(&["x -> x {x > 0}", "    from -1 steps 3"])[1],
        "warning: the map's condition doesn't hold at the start, so it takes no step"
    );
    assert_eq!(
        said(&["x -> x", "    from 1 steps 3 {x > 0}"])[1],
        "error: a run has its condition on the map's row: x -> f(x) {…}; it can't be restricted"
    );
}

#[test]
fn a_slider_moves_the_run() {
    let doc = typed(&["r = 2", "x -> r*x", "    from 1 steps 3"]);
    let last = |doc: &Document| {
        let plot = doc.plots().next().expect("a plot").1;
        *plot.orbit_of().expect("a run").orbit().last().expect("values")
    };
    assert_eq!(last(&doc), 8.0);
    let changed = actions::set_line_text(&doc, doc.entries()[0].id, "r = 3").doc;
    assert_eq!(last(&changed), 27.0);
}

#[test]
fn plus_offers_a_run_from_where_the_braces_hold() {
    let offered = |row: &str| {
        let doc = typed(&[row]);
        let id = doc.entries()[0].id;
        let shown = [(-10.0, 10.0); 3];
        assert!(actions::subplot_choices(&doc, id).contains(&actions::Subplot::From), "{row}");
        let added = actions::add_subplot(&doc, id, actions::Subplot::From, shown);
        let line = added.value.expect("a line");
        added.doc.line(line).expect("it's there").text.clone()
    };
    assert_eq!(offered("x -> cos(x)"), "from 0.5 steps 30");
    assert_eq!(offered("x -> x/2 {x >= 1}"), "from 1 steps 30");
    let doc = typed(&["x -> cos(x)"]);
    assert_eq!(actions::subplot_choices(&doc, doc.entries()[0].id), [actions::Subplot::From]);
}

#[test]
fn a_map_round_trips_through_a_file() {
    let doc = typed(&["x -> r*x*(1 - x) {0 <= x <= 1}", "    from 0.2 steps 100", "r = 3.2"]);
    assert_eq!(doc.plots().map(|(_, p)| p.kind()).collect::<Vec<_>>(), [PlotKind::Orbit]);
    let saved = to_script(&doc);
    let opened = load_script(&Document::default(), &saved).doc;
    assert_eq!(to_script(&opened), saved);
    let texts = |d: &Document| d.entries().iter().map(|e| e.line.text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&opened), texts(&doc));
    assert_eq!(opened.plots().count(), 1);
}

#[test]
fn the_command_bar_sends_a_map_to_the_editor() {
    let out = document::commands::run(&Document::default(), "x -> cos(x)");
    assert!(out.messages.iter().any(|m| m.text.contains("goes in the editor")), "{:?}", out.messages);
}

const DIAGRAM: [&str; 3] = ["r = grid(2.5, 4, 800)", "x -> r*x*(1 - x)", "    from 0.5 steps 1000 skip 500"];

#[test]
fn a_map_over_a_real_grid_reads_as_a_diagram() {
    let said = said(&DIAGRAM);
    assert_eq!(said[1..], ["row : ℝ → ℝ", "solution x -> r*x*(1 - x) from 0.5 steps 1000 skip 500"]);
    // and saves to a file and reads back
    let doc = typed(&DIAGRAM);
    let script = to_script(&doc);
    let loaded = load_script(&Document::default(), &script).doc;
    assert_eq!(to_script(&loaded), script);
    assert_eq!(loaded.plots().count(), 1);
}

#[test]
fn a_diagram_too_slow_or_too_big_says_so() {
    let line = |grid: &str, rule: &str, from: &str| said(&[grid, rule, from]).remove(2);
    assert_eq!(
        line("r = grid(2.5, 4, 3000)", "x -> r*x*(1 - x) {0 <= x <= 1}", "    from 0.5 steps 1000 skip 900"),
        "error: this run is too slow to draw: about 36 million evaluations (the limit is 20 million). Try fewer points or steps."
    );
    assert_eq!(
        line("r = grid(2.5, 4, 800)", "x -> r*x", "    from 0.5 steps 10000"),
        "error: 800 points × 10000 steps is 8000000 steps (the most is 4000000): fewer points or steps"
    );
}

#[test]
fn the_plus_offers_a_diagram_under_a_map_over_a_real_grid() {
    let doc = typed(&DIAGRAM[..2]);
    let row = doc.entries()[1].id;
    let added = actions::add_subplot(&doc, row, actions::Subplot::From, [(-10.0, 10.0); 3]);
    let id = added.value.expect("a line");
    assert_eq!(added.doc.line(id).expect("it").text, "from 0.5 steps 1000 skip 500");
}

const COLORED: [&str; 3] = ["c = grid(-2 - 2i, 2 + 2i, 400)", "w = c^2 + 1", "    plot colormap"];

#[test]
fn a_value_over_a_grid_is_colored_by_its_line() {
    assert_eq!(said(&COLORED)[2], "coloring w = c^2 + 1 plot colormap");
    let doc = typed(&COLORED);
    let script = to_script(&doc);
    let loaded = load_script(&Document::default(), &script).doc;
    assert_eq!(to_script(&loaded), script);
    assert_eq!(loaded.plots().count(), 1);
    // other styles say what draws it
    assert_eq!(
        said(&[COLORED[0], COLORED[1], "    contour"])[2],
        "error: w is a value at each of c's points: it draws as plot colormap, not contour"
    );
    // a value the GPU can't run keeps its line, with a warning
    let said = said(&[COLORED[0], "w = erf(c)", "    plot colormap"]);
    assert!(said[2].starts_with("warning: no picture: "), "{}", said[2]);
    // a real grid gives no value to color
    let real = self::said(&["r = grid(0, 1, 5)", "w = r^2", "    plot colormap"]);
    assert_eq!(real[1], "error: r is 5 points, not a number (at position 0)");
}

#[test]
fn the_plus_offers_colormap_for_a_value_over_a_grid() {
    let doc = typed(&COLORED[..2]);
    let row = doc.entries()[1].id;
    assert_eq!(actions::subplot_choices(&doc, row), [actions::Subplot::Plot]);
    let added = actions::add_subplot(&doc, row, actions::Subplot::Plot, [(-10.0, 10.0); 3]);
    let id = added.value.expect("a line");
    assert_eq!(added.doc.line(id).expect("it").text, "plot colormap");
}

/// The button on a grid's row: the view's ranges into its corners, the count kept, and one
/// undo takes it back.
#[test]
fn a_grids_corners_can_be_set_to_the_view() {
    let shown = [(-1.2345, 0.5), (-0.25, 1.0), (-10.0, 10.0)];
    let fit = |line: &str| {
        let doc = typed(&[line]);
        let id = doc.entries()[0].id;
        let out = actions::grid_to_view(&doc, id, shown);
        out.doc.line(id).expect("it").text.clone()
    };
    assert_eq!(fit("c = grid(-2 - 2i, 2 + 2i, 400)"), "c = grid(-1.23 - 0.25i, 0.5 + i, 400)");
    assert_eq!(fit("r = grid(2.5, 4, 800)"), "r = grid(-1.23, 0.5, 800)");
    // a line that is no grid is left as it is
    assert_eq!(fit("a = 2"), "a = 2");
    let mut session = Session::default();
    session.apply(|doc| actions::insert_line(doc, usize::MAX, 0, "c = grid(-2 - 2i, 2 + 2i, 50)"));
    let id = session.doc().entries()[0].id;
    session.apply(|doc| actions::grid_to_view(doc, id, shown));
    assert_eq!(session.doc().line(id).unwrap().text, "c = grid(-1.23 - 0.25i, 0.5 + i, 50)");
    session.run_command("undo");
    assert_eq!(session.doc().line(id).unwrap().text, "c = grid(-2 - 2i, 2 + 2i, 50)");
    // in the xz view there's no plane for them
    let mut session = Session::default();
    session.apply(|doc| actions::insert_line(doc, usize::MAX, 0, "c = grid(-2 - 2i, 2 + 2i, 50)"));
    session.run_command("view xz");
    let id = session.doc().entries()[0].id;
    assert_eq!(actions::grid_to_view(session.doc(), id, shown).doc, *session.doc());
}
