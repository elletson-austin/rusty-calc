//! The pure actions, called directly on documents (ported from test_app.py).

use document::actions::{
    add_contour, add_plot, add_preset, auto_range, edit_plot, remove_plot, remove_preset, set_box_axis,
    set_contour_interval, set_range, set_scale, set_view, show, solve,
};
use document::{Document, Level, ObjectId, Outcome, Plane, Plot, PlotKind, Preset, ViewMode};
use mathcore::{Axis, parse_equation};

fn errors<T>(out: &Outcome<T>) -> Vec<&str> {
    out.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.as_str()).collect()
}

/// Add a plot that must succeed; the new document and the plot's id.
fn plotted(doc: &Document, text: &str) -> (Document, ObjectId) {
    let out = add_plot(doc, text, None);
    (out.doc, out.value.unwrap_or_else(|| panic!("couldn't plot {text}")))
}

fn contoured(doc: &Document, text: &str) -> (Document, ObjectId) {
    let out = add_contour(doc, text, None, None, None);
    (out.doc, out.value.unwrap_or_else(|| panic!("couldn't contour {text}")))
}

fn kinds(doc: &Document) -> Vec<&'static str> {
    doc.plots().map(|(_, p)| p.kind().name()).collect()
}

fn interval(doc: &Document, id: ObjectId) -> Option<f64> {
    match doc.plot(id).unwrap().kind() {
        PlotKind::Contour { interval, bold: None } => interval,
        other => panic!("not a contour: {other:?}"),
    }
}

#[test]
fn add_plot_picks_the_kind() {
    let (doc, id) = plotted(&Document::default(), "z = x*y");
    assert_eq!(doc.plots().map(|(i, _)| i).collect::<Vec<_>>(), [id]);
    assert_eq!(doc.plot(id).unwrap().kind(), PlotKind::Surface { colormap: false });
    let (doc, id) = plotted(&doc, "x^2");
    assert_eq!(doc.plot(id).unwrap().kind(), PlotKind::Curve);
}

#[test]
fn invalid_plot_reports_error_and_changes_nothing() {
    let doc = Document::default();
    let out = add_plot(&doc, "y = (", None);
    assert_eq!(out.value, None);
    assert_eq!(out.doc, doc);
    assert!(errors(&out)[0].starts_with("Can't plot 'y = ('"));
}

#[test]
fn duplicate_plot_is_ignored() {
    let (doc, _) = plotted(&Document::default(), "x^2");
    let out = add_plot(&doc, "x^2", None);
    assert_eq!(out.doc, doc);
    assert_eq!(out.messages[0].text, "'x^2' is already plotted as a curve.");
}

#[test]
fn plots_get_different_colors() {
    let (doc, a) = plotted(&Document::default(), "x");
    let (doc, b) = plotted(&doc, "x^2");
    assert_ne!(doc.plot(a).unwrap().color(), doc.plot(b).unwrap().color());
}

#[test]
fn colors_cycle_once_the_palette_is_used_up() {
    let mut doc = Document::default();
    for i in 1..=7 {
        doc = plotted(&doc, &format!("{i}x")).0;
    }
    let colors: Vec<_> = doc.plots().map(|(_, p)| p.color()).collect();
    assert_eq!(colors[6], colors[0]); // 6 colors, then back to the first
}

#[test]
fn edit_plot_replaces_it_and_keeps_id_position_and_color() {
    let (doc, first) = plotted(&Document::default(), "x");
    let (doc, id) = plotted(&doc, "x^2");
    let out = edit_plot(&doc, id, "x^3");
    assert_eq!(out.value, Some(id));
    assert_eq!(out.messages[0].text, "Changed x^2 → x^3");
    let order: Vec<_> = out.doc.plots().map(|(i, p)| (i, p.text().to_string())).collect();
    assert_eq!(order, [(first, "x".to_string()), (id, "x^3".to_string())]);
    assert_eq!(out.doc.plot(id).unwrap().color(), doc.plot(id).unwrap().color());
}

#[test]
fn bad_edit_keeps_the_old_plot() {
    let (doc, id) = plotted(&Document::default(), "x^2");
    let out = edit_plot(&doc, id, "x^");
    assert_eq!(out.value, None);
    assert_eq!(out.doc, doc);
}

#[test]
fn editing_a_curve_into_two_inputs_makes_a_surface() {
    let (doc, id) = plotted(&Document::default(), "x^2");
    let out = edit_plot(&doc, id, "x*y");
    assert_eq!(out.doc.plot(id).unwrap().kind(), PlotKind::Surface { colormap: false });
}

#[test]
fn add_contour_defaults_to_automatic_levels() {
    let (doc, id) = contoured(&Document::default(), "z = x^2 + y^2");
    assert_eq!(interval(&doc, id), None);
}

#[test]
fn set_contour_interval_changes_only_the_interval() {
    let (doc, id) = contoured(&Document::default(), "x*y");
    let out = set_contour_interval(&doc, id, Some(5.0));
    assert_eq!(out.messages[0].text, "Contours of x*y: every 5");
    assert_eq!(interval(&out.doc, id), Some(5.0));
    let out = set_contour_interval(&out.doc, id, None);
    assert_eq!(out.messages[0].text, "Contours of x*y: every auto");
    assert_eq!(interval(&out.doc, id), None);
}

#[test]
fn setting_the_same_interval_does_nothing() {
    let (doc, id) = contoured(&Document::default(), "x*y");
    let out = set_contour_interval(&doc, id, None);
    assert_eq!((out.doc, out.messages.len()), (doc, 0));
}

#[test]
fn contour_interval_must_be_positive() {
    for bad in [0.0, -1.0, f64::NAN] {
        let (doc, id) = contoured(&Document::default(), "x*y");
        let out = set_contour_interval(&doc, id, Some(bad));
        assert_eq!(out.value, None);
        assert!(errors(&out)[0].contains("positive"), "{bad}");
        assert_eq!(interval(&out.doc, id), None);
    }
}

#[test]
fn contour_again_changes_the_interval() {
    let (doc, _) = contoured(&Document::default(), "x*y");
    let out = add_contour(&doc, "x*y", Some(2.0), None, None);
    let intervals: Vec<_> = out.doc.plots().map(|(id, _)| interval(&out.doc, id)).collect();
    assert_eq!(intervals, [Some(2.0)]);
}

#[test]
fn contour_needs_two_inputs() {
    let out = add_contour(&Document::default(), "y = x^2", None, None, None);
    assert_eq!(out.value, None);
    assert!(errors(&out)[0].contains("needs 2"));
    assert_eq!(out.doc.plots().count(), 0);
}

#[test]
fn same_equation_as_surface_and_contour() {
    let (doc, _) = plotted(&Document::default(), "x*y");
    let (doc, _) = contoured(&doc, "x*y");
    assert_eq!(kinds(&doc), ["surface", "contour"]);
    let out = add_contour(&doc, "x*y", None, None, None); // but not the same kind twice
    assert_eq!(kinds(&out.doc), ["surface", "contour"]);
}

#[test]
fn editing_a_contour_keeps_it_a_contour() {
    let (doc, id) = contoured(&Document::default(), "x*y");
    let doc = edit_plot(&doc, id, "x^2 - y^2").doc;
    assert_eq!(kinds(&doc), ["contour"]);
    let out = edit_plot(&doc, id, "x^2"); // 1 input: not a valid contour
    assert_eq!(out.value, None);
    assert_eq!(kinds(&out.doc), ["contour"]);
}

#[test]
fn invalid_plot_cannot_be_constructed() {
    let eq = parse_equation("x^2").unwrap();
    let err = Plot::new(eq, [1.0, 1.0, 1.0], PlotKind::Surface { colormap: false }).unwrap_err();
    assert_eq!(err.message, "A surface needs 2 input variable(s); 'x^2' has 1");
}

#[test]
fn remove_plot_by_id() {
    let (doc, id) = plotted(&Document::default(), "x");
    let out = remove_plot(&doc, id);
    assert_eq!(out.messages[0].text, "Removed x (curve)");
    assert_eq!(out.doc.plots().count(), 0);
    // a stale id is an error message, not a crash
    assert!(!errors(&remove_plot(&out.doc, id)).is_empty());
}

#[test]
fn actions_leave_the_old_document_alone() {
    let (doc, id) = plotted(&Document::default(), "x");
    let before = doc.clone();
    let _ = edit_plot(&doc, id, "x^2");
    let _ = remove_plot(&doc, id);
    let _ = set_view(&doc, ViewMode::Plane(Plane::Xy));
    assert_eq!(doc, before);
}

// ---- the Lorenz preset (Step 5e5, decision 9) -------------------------------------------

/// Each line as the file holds it: indent, then text.
fn texts(doc: &Document) -> Vec<String> {
    doc.entries().iter().map(|e| format!("{}{}", "    ".repeat(e.line.indent.into()), e.line.text)).collect()
}

#[test]
fn the_lorenz_preset_writes_its_lines_and_fits_the_box() {
    let (doc, _) = plotted(&set_view(&Document::default(), ViewMode::Plane(Plane::Xy)).doc, "y = x");
    let out = add_preset(&doc, Preset::Lorenz);
    assert_eq!(out.messages[0].text, "Added the Lorenz attractor.");
    assert_eq!(
        texts(&out.doc),
        [
            "plot y = x",
            "sigma = 10",
            "rho = 28",
            "b = 2.667",
            "x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z",
            "    particles 100000 step 0.005",
        ]
    );
    // the constants have sliders; the system's particles read
    let sliders: Vec<String> = out
        .doc
        .definitions()
        .iter()
        .filter(|d| d.slider_range.is_some())
        .map(|d| d.definition.name().to_string())
        .collect();
    assert_eq!(sliders, ["sigma", "rho", "b"]);
    let (_, particles) =
        out.doc.plots().find(|(_, p)| p.kind() == PlotKind::Particles).expect("its particles");
    assert_eq!(particles.particles_of().unwrap().options.count, 100_000);
    // the 3D view, with the box fitted to the attractor
    assert_eq!(out.doc.view().mode, ViewMode::ThreeD);
    assert_eq!(out.doc.view().bounds(), [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)]);
}

#[test]
fn the_lorenz_preset_once_and_out_again() {
    let doc = add_preset(&Document::default(), Preset::Lorenz).doc;
    let again = add_preset(&doc, Preset::Lorenz);
    assert_eq!(again.messages[0].text, "The Lorenz attractor is already running.");
    assert_eq!(again.doc, doc);
    // removing it takes its lines, not others, and leaves the view
    let (doc, _) = plotted(&doc, "z = x*y");
    let out = remove_preset(&doc, Preset::Lorenz);
    assert_eq!(out.messages[0].text, "Removed the Lorenz attractor.");
    assert_eq!(texts(&out.doc), ["plot z = x*y"]);
    assert_eq!(out.doc.view(), doc.view());
    assert_eq!(remove_preset(&out.doc, Preset::Lorenz).messages[0].text, "No Lorenz attractor in the scene.");
}

#[test]
fn the_lorenz_preset_wont_redefine_a_name() {
    let doc = document::actions::define(&Document::default(), "rho = 3").doc;
    let out = add_preset(&doc, Preset::Lorenz);
    assert_eq!(
        errors(&out),
        ["The Lorenz attractor defines sigma, rho, b; rho already defined. Rename or remove it first."]
    );
    assert_eq!(out.doc, doc);
}

#[test]
fn the_lorenz_system_is_a_typed_system() {
    // Step 5e (decision 4): Lorenz is stepped by the same code as every typed system
    let doc = add_preset(&Document::default(), Preset::Lorenz).doc;
    let (_, plot) = doc.plots().next().unwrap();
    let system = plot.particles_of().unwrap().flow.system();
    assert_eq!(system.state(), ["x", "y", "z"]);
    // its first Euler step from (1, 1, 1) with dt = 0.01, by hand, at ρ = 28
    let mut state = [1.0, 1.0, 1.0];
    system.step_all(mathcore::Method::Euler, 0.0, &mut state, 0.01);
    let beta = 2.667;
    let expected = [1.0, 1.0 + 0.01 * (1.0 * (28.0 - 1.0) - 1.0), 1.0 + 0.01 * (1.0 - beta)];
    for (got, want) in state.iter().zip(expected) {
        assert!((got - want).abs() < 1e-12, "{state:?}");
    }
}

#[test]
fn ranges_in_3d_set_the_box() {
    let doc = Document::default();
    assert_eq!(doc.view().bounds(), [(-10.0, 10.0); 3], "the default box");
    let out = set_range(&doc, Axis::Z, 0.0, 200.0);
    assert_eq!(errors(&out), Vec::<&str>::new());
    assert_eq!(out.doc.view().bounds(), [(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)]);
    assert_eq!(out.doc.view().mode, ViewMode::ThreeD, "still 3D");
    assert_eq!(auto_range(&out.doc).doc.view().bounds(), [(-10.0, 10.0); 3]);
}

#[test]
fn scales_draw_the_box_and_reset_with_it() {
    let doc = set_range(&Document::default(), Axis::Y, -20.0, 20.0).doc;
    let out = set_scale(&doc, Axis::Y, 2.0);
    assert_eq!(errors(&out), Vec::<&str>::new());
    assert_eq!(out.doc.view().scales(), [1.0, 2.0, 1.0]);
    assert_eq!(out.doc.view().bounds(), doc.view().bounds(), "drawing only: the walls stay");
    // scales hold in the 2D views too (they don't use them), and Reset Box clears them
    let flat = set_view(&out.doc, ViewMode::Plane(Plane::Xy)).doc;
    assert_eq!(auto_range(&flat).doc.view().scales(), [1.0, 2.0, 1.0]);
    let reset = auto_range(&out.doc).doc;
    assert_eq!(reset.view().scales(), [1.0; 3]);
    assert_eq!(reset.view().bounds(), [(-10.0, 10.0); 3]);
    // a scale alone is something to reset
    let scaled = set_scale(&Document::default(), Axis::X, 0.5).doc;
    assert_eq!(auto_range(&scaled).doc.view().scales(), [1.0; 3]);
    // scale 1 is the default: setting it removes the setting
    assert_eq!(set_scale(&out.doc, Axis::Y, 1.0).doc.view().box_scales().count(), 0);
}

#[test]
fn the_view_tabs_row_sets_walls_and_scale_together() {
    let doc = Document::default();
    let out = set_box_axis(&doc, Axis::Y, (-20.0, 20.0), 2.0);
    assert_eq!(errors(&out), Vec::<&str>::new());
    assert_eq!(out.doc.view().bounds()[1], (-20.0, 20.0));
    assert_eq!(out.doc.view().scales(), [1.0, 2.0, 1.0]);
    // nothing new: no change, no message
    let again = set_box_axis(&out.doc, Axis::Y, (-20.0, 20.0), 2.0);
    assert_eq!((again.doc, again.messages.len()), (out.doc.clone(), 0));
    // a bad scale refuses the walls too
    let bad = set_box_axis(&doc, Axis::Y, (-5.0, 5.0), 0.0);
    assert_eq!(errors(&bad).len(), 1);
    assert_eq!(bad.doc, doc);
    // from a 2D view it still sets the box, and the view stays
    let flat = set_view(&doc, ViewMode::Plane(Plane::Xy)).doc;
    let out = set_box_axis(&flat, Axis::Z, (0.0, 50.0), 2.5);
    assert_eq!(out.doc.view().bounds()[2], (0.0, 50.0));
    assert_eq!(out.doc.view().mode, ViewMode::Plane(Plane::Xy));
    assert_eq!(out.doc.view().range_of(Axis::Z), None, "the 2D ranges are untouched");
}

#[test]
fn bad_scales_are_refused() {
    let doc = Document::default();
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-7, 1e7] {
        let out = set_scale(&doc, Axis::X, scale);
        assert_eq!(out.doc, doc, "{scale}");
        assert_eq!(errors(&out).len(), 1, "{scale}");
    }
}

#[test]
fn view_and_ranges() {
    let doc = Document::default();
    let doc = set_view(&doc, ViewMode::Plane(Plane::Xy)).doc;
    let doc = set_range(&doc, Axis::X, -1.0, 1.0).doc;
    let doc = set_range(&doc, Axis::Y, 0.0, 5.0).doc;
    assert_eq!(doc.view().fixed_ranges(), Some(((-1.0, 1.0), (0.0, 5.0))));
    let doc = auto_range(&doc).doc;
    assert_eq!(doc.view().fixed_ranges(), None);
}

#[test]
fn bad_ranges_are_refused() {
    let doc = set_view(&Document::default(), ViewMode::Plane(Plane::Xy)).doc;
    for (lo, hi) in [(1.0, 1.0), (2.0, 1.0), (f64::NAN, 1.0), (0.0, f64::INFINITY)] {
        let out = set_range(&doc, Axis::X, lo, hi);
        assert_eq!(out.doc, doc, "[{lo}, {hi}]");
        assert_eq!(errors(&out).len(), 1);
    }
}

#[test]
fn view_messages() {
    let out = set_view(&Document::default(), ViewMode::Plane(Plane::Xz));
    assert_eq!(out.doc.view().mode, ViewMode::Plane(Plane::Xz));
    assert_eq!(out.messages[0].text, "Switched to 2D view (XZ plane).");
    let again = set_view(&out.doc, ViewMode::Plane(Plane::Xz)); // already there: nothing
    assert!(again.messages.is_empty());
}

#[test]
fn show_works_out_calculus() {
    let out = show(&Document::default(), "diff(x^2*y, x)");
    assert_eq!(out.value.as_deref(), Some("2*x*y"));
    assert_eq!(out.messages[0].text, "diff(x^2*y, x) = 2*x*y");
}

#[test]
fn show_evaluates_when_no_variables_are_left() {
    let doc = Document::default();
    assert_eq!(show(&doc, "integrate(t^2, t, 0, 3)").value.as_deref(), Some("9"));
    assert_eq!(show(&doc, "diff(x^3, x)").value.as_deref(), Some("3*x^2"));
    assert_eq!(show(&doc, "sin(pi/6)").value.as_deref(), Some("0.5"));
}

/// C4b: an exact complex number is shown as a + b·i (nothing evaluates i until Step 8),
/// and a plot with i in it says why it can't be drawn.
#[test]
fn show_prints_complex_numbers_exactly() {
    let doc = Document::default();
    let shown = |text: &str| show(&doc, text).value;
    assert_eq!(shown("(1 + 2i)*(3 - i)").as_deref(), Some("5 + 5*i"));
    assert_eq!(shown("i^2").as_deref(), Some("-1"));
    assert_eq!(shown("1/(1 + i)").as_deref(), Some("0.5 - i/2"));
    let out = add_plot(&doc, "y = i*x", None);
    assert_eq!(out.value, None);
    assert!(errors(&out)[0].contains("imaginary unit"), "{:?}", errors(&out));
}

/// C4c: `{n in Z}` reads in `show` (either spelling) and on a plot, and Canon uses it.
#[test]
fn whole_number_guards_read() {
    let doc = Document::default();
    let shown = |text: &str| show(&doc, text).value;
    assert_eq!(shown("cos(pi*n) {n in Z}").as_deref(), Some("(-1)^n {n in Z}"));
    assert_eq!(shown("sin(x + 2*pi*n) {n ∈ ℤ}").as_deref(), Some("sin(x) {n in Z}"));
    // on a drawing line it's a restriction: a value only at whole x (a plot of a variable
    // that's only in a guard, like n above, waits for families: C4d)
    let out = add_plot(&doc, "y = cos(pi*x) {x in Z}", None);
    assert!(errors(&out).is_empty(), "{:?}", errors(&out));
}

/// `show` prints what it's asked for (C2 decision 12): a whole `factor(…)` or `expand(…)`
/// keeps its form, though `simplify` would otherwise take the smaller one.
#[test]
fn show_keeps_the_form_asked_for() {
    let doc = Document::default();
    let shown = |text: &str| show(&doc, text).value.unwrap();
    assert_eq!(shown("factor(x^2 - 1)"), "(x - 1)*(x + 1)");
    assert_eq!(shown("  factor(2*x^3 - 2*x) "), "2*x*(x - 1)*(x + 1)");
    assert_eq!(shown("expand((x + 1)^2)"), "x^2 + 2*x + 1");
    assert_eq!(shown("apart(1/(x^2 - 1))"), "1/(2*(x - 1)) - 1/(2*(x + 1))");
    // anything else: the smaller form (C2 decision 6)
    assert_eq!(shown("(x - 1)*(x + 1)"), "x^2 - 1");
    assert_eq!(shown("factor(x^2 - 1) + 1"), "x^2");
    assert_eq!(shown("factor(x^2 - 1)*expand(y)"), "x^2*y - y");
    // and what cancelled is a guard either way
    assert_eq!(shown("factor(x^3/x - x)"), "x*(x - 1) {x ≠ 0}");
}

#[test]
fn show_reports_math_errors() {
    let out = show(&Document::default(), "diff(x*y)");
    assert_eq!(out.value, None);
    assert!(errors(&out)[0].contains("needs a variable"));
}

#[test]
fn the_box_and_2d_ranges_are_separate() {
    // zooming a 2D view in on a detail doesn't shrink the 3D box, and the other way round
    let doc = set_range(&Document::default(), Axis::Z, 0.0, 200.0).doc;
    let doc = set_view(&doc, ViewMode::Plane(Plane::Xy)).doc;
    let doc = set_range(&doc, Axis::X, -1.0, 1.0).doc;
    assert_eq!(doc.view().bounds(), [(-10.0, 10.0), (-10.0, 10.0), (0.0, 200.0)], "x is a 2D range");
    assert_eq!(doc.view().range_of(Axis::Z), None, "z is the box's");
    // `range auto` clears the ranges of the view it's typed in
    let doc = auto_range(&doc).doc;
    assert_eq!(doc.view().range_of(Axis::X), None);
    assert_eq!(doc.view().bounds()[2], (0.0, 200.0), "the box keeps its walls");
}

#[test]
fn solve_prints_the_roots() {
    // C4: a printed answer; the document doesn't change
    let doc = Document::default();
    let out = solve(&doc, "solve(x^2 = 2, x)");
    assert_eq!(out.value.as_deref(), Some("x = -sqrt(2) or x = sqrt(2)"));
    assert_eq!(out.messages[0].text, "solve(x^2 = 2, x): x = -sqrt(2) or x = sqrt(2)");
    assert_eq!(out.doc, doc);
    // 7c: where the exact methods give up, the view's x range is searched, approximately
    let out = solve(&doc, "solve(cos(x) = x, x)");
    assert_eq!(out.value.as_deref(), Some("roots found in -10 ≤ x ≤ 10, approximate: x ≈ 0.7390851332"));
    let narrow = set_range(&set_view(&doc, ViewMode::Plane(Plane::Xy)).doc, Axis::X, 1.0, 3.0).doc;
    assert_eq!(
        solve(&narrow, "solve(cos(x) = x, x)").value.as_deref(),
        Some("no roots found in 1 ≤ x ≤ 3, approximate")
    );
    // a range in the call wins over the view's
    assert_eq!(
        solve(&narrow, "solve(cos(x) = x, x, -1, 1)").value.as_deref(),
        Some("roots found in -1 ≤ x ≤ 1, approximate: x ≈ 0.7390851332")
    );
    // C4d: undone step by step, families in a whole number n
    let out = solve(&doc, "solve(sin(x) = 1/2, x)");
    assert_eq!(out.value.as_deref(), Some("x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}"));
    // C4b: the non-real roots are noted (decision 6)
    let out = solve(&doc, "solve(x^2 + 1 = 0, x)");
    assert_eq!(out.value.as_deref(), Some("no real solutions; in ℂ: x = -i or x = i"));
    // C4e: linear systems, the free unknowns as parameters
    let out = document::commands::run(&doc, "solve(x + y = 3, x - y = 1, x, y)");
    assert_eq!(out.messages[0].text, "solve(x + y = 3, x - y = 1, x, y): x = 2, y = 1");
    let out = solve(&doc, "solve(x + y = 1, 2x + 2y = 2, x, y)");
    assert_eq!(out.value.as_deref(), Some("x = 1 - y; y free"));
    let out = solve(&doc, "solve(x + y = 1, x + y = 2, x, y)");
    assert_eq!(out.value.as_deref(), Some("no solutions"));
    // C4i: the special values of the parameters follow the answer, on the same line
    let out = solve(&doc, "solve(a*x^2 + x = 0, x)");
    assert_eq!(out.value.as_deref(), Some("x = 0 or x = -1/a {a ≠ 0}; for a = 0: x = 0"));
    let out = solve(&doc, "solve(a*x + y = 1, x - y = 2, x, y)");
    assert_eq!(
        out.value.as_deref(),
        Some("x = 3/(a + 1), y = (-2*a + 1)/(a + 1) {a + 1 ≠ 0}; for a = -1: no solutions")
    );
}

#[test]
fn steps_prints_each_step_then_the_answer() {
    let doc = Document::default();
    let out = document::commands::run(&doc, "steps integrate(1/(1 + x^2)^2, x)");
    let lines: Vec<&str> = out.messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], "1. reduction formula for 1/Qⁿ");
    assert_eq!(lines[1], "∫ 1/(1 + x^2)^2 dx = (atan(x) + x/(x^2 + 1))/2");
    assert_eq!(out.doc, doc);
    // several steps, and one variable named for itself
    let out = document::commands::run(&doc, "steps integrate(x*e^x)");
    assert!(out.messages[0].text.starts_with("1. by parts with u = x"), "{:?}", out.messages);
    assert_eq!(out.messages.last().unwrap().text, "∫ x*e^x dx = x*e^x - e^x");
    // what isn't an antiderivative request, and what isn't found, are errors
    for bad in [
        "steps",
        "steps x^2",
        "steps integrate(x^2, x, 0, 1)",
        "steps integrate(x^2, x) + 1",
        "steps integrate()",
        "steps integrate(sin(x)/x, x)",
    ] {
        let out = document::commands::run(&doc, bad);
        assert!(!errors(&out).is_empty(), "{bad}: {:?}", out.messages);
    }
}

#[test]
fn solve_is_a_command_with_definitions() {
    let doc = document::commands::run(&Document::default(), "f(t) = t^2 - 3t + 2").doc;
    let out = document::commands::run(&doc, "solve(f(x) = 0, x)");
    assert_eq!(out.messages[0].text, "solve(f(x) = 0, x): x = 1 or x = 2");
    assert_eq!(out.doc, doc, "solving defines nothing");
    // any case, like every command word
    let out = document::commands::run(&doc, "Solve(x - 1, x)");
    assert_eq!(out.messages[0].level, Level::Info, "{:?}", out.messages);
}

#[test]
fn a_system_typed_in_the_command_bar_points_at_the_editor() {
    let out = document::commands::run(&Document::default(), "x' = y, y' = -x");
    assert!(errors(&out).iter().any(|e| e.contains("editor")), "{:?}", out.messages);
}

/// "Back to automatic ranges" only when there are ranges to drop: in 2D the 2D ranges, in
/// 3D the box's walls or scales.
#[test]
fn auto_range_without_ranges_changes_nothing() {
    let doc = Document::default();
    let out = auto_range(&doc);
    assert!(out.messages.is_empty(), "{:?}", out.messages);
    let scaled_flat = set_view(&set_scale(&doc, Axis::X, 2.0).doc, ViewMode::Plane(Plane::Xy)).doc;
    let out = auto_range(&scaled_flat);
    assert!(out.messages.is_empty(), "a 2D view doesn't use the box's scales: {:?}", out.messages);
    let ranged_flat = set_range(&set_view(&doc, ViewMode::Plane(Plane::Xy)).doc, Axis::X, 0.0, 1.0).doc;
    assert_eq!(auto_range(&ranged_flat).messages.len(), 1);
}

#[test]
fn ranges_must_be_finite_within_reach_and_wide_enough() {
    let doc = Document::default();
    let refused = |lo: f64, hi: f64| {
        let out = set_range(&doc, Axis::X, lo, hi);
        assert_eq!(out.doc, doc, "[{lo}, {hi}]");
        errors(&out).first().map(|e| e.to_string()).unwrap_or_default()
    };
    for (lo, hi) in [(f64::NAN, 1.0), (0.0, f64::NAN), (f64::NEG_INFINITY, 1.0), (0.0, f64::INFINITY)] {
        assert_eq!(refused(lo, hi), "Ranges must be finite numbers.", "[{lo}, {hi}]");
    }
    assert!(refused(0.0, 2e30).starts_with("That range is too wide"));
    assert!(refused(-2e30, 0.0).starts_with("That range is too wide"));
    // narrower than a millionth of the larger end (or of 1) blurs in 32-bit floats
    assert!(refused(1e6, 1e6 + 0.5).starts_with("That range is too narrow to draw"));
    assert!(refused(0.0, 1e-7).starts_with("That range is too narrow to draw"));
    assert_eq!(errors(&set_range(&doc, Axis::X, 0.0, 1e-6)), Vec::<&str>::new(), "exactly the narrowest");
    assert_eq!(errors(&set_range(&doc, Axis::X, 1e6, 1e6 + 2.0)), Vec::<&str>::new());
}

#[test]
fn a_refused_box_row_leaves_a_2d_view_as_it_was() {
    let flat = set_view(&Document::default(), ViewMode::Plane(Plane::Xy)).doc;
    let bad = set_box_axis(&flat, Axis::Z, (5.0, 1.0), 1.0);
    assert_eq!(errors(&bad).len(), 1);
    assert_eq!(bad.doc, flat);
}
