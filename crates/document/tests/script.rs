//! Saving and opening: `to_script` and `load_script`.

use document::commands::{self, FileCommand, file_command};
use document::script::{MAX_ERRORS, MAX_LINES};
use document::{
    Document, Level, LorenzAttractor, Outcome, Plane, PlotKind, SceneObject, ViewMode, color_from_hex,
    color_to_hex, load_script, rgb, to_script,
};
use mathcore::Axis;
use proptest::prelude::*;

/// Run typed commands from an empty document; each must succeed.
fn build(lines: &[&str]) -> Document {
    lines.iter().fold(Document::default(), |doc, line| {
        let out = commands::run(&doc, line);
        assert_eq!(errors(&out), Vec::<&str>::new(), "while running '{line}'");
        out.doc
    })
}

fn errors<T>(out: &Outcome<T>) -> Vec<&str> {
    out.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.as_str()).collect()
}

fn load(text: &str) -> Outcome<bool> {
    load_script(&Document::default(), text)
}

/// Save, then open: the same document (ids aside), without errors.
fn assert_round_trip(doc: &Document) {
    let script = to_script(doc);
    let out = load(&script);
    assert_eq!(errors(&out), Vec::<&str>::new(), "loading:\n{script}");
    assert!(out.value);
    assert!(
        out.doc.same_content(doc),
        "loading changed the document. Script:\n{script}\n{:#?}\n{doc:#?}",
        out.doc
    );
    assert_eq!(to_script(&out.doc), script, "saving again changed the file");
}

const EXAMPLE: &str = "# The Calcutorium, format 1
plot z = sin(x)*cos(y) color #5c9efa
contour z = sin(x)*cos(y) every 0.5 color #fa7361
add lorenz
set lorenz rho 20
view xy
range x -5 5
range y -2.5 2.5
";

#[test]
fn the_example_file_loads() {
    let out = load(EXAMPLE);
    assert_eq!(errors(&out), Vec::<&str>::new());
    let doc = out.doc;
    let objects: Vec<&SceneObject> = doc.entries().iter().map(|e| &e.object).collect();
    let [SceneObject::Plot(surface), SceneObject::Plot(contour), SceneObject::Lorenz(lorenz)] = objects[..]
    else {
        panic!("expected a surface, a contour and the Lorenz attractor: {objects:#?}");
    };
    assert_eq!((surface.text(), surface.kind()), ("z = sin(x)*cos(y)", PlotKind::Surface));
    assert_eq!(surface.color(), rgb(0x5c, 0x9e, 0xfa));
    assert_eq!(contour.kind(), PlotKind::Contour { interval: Some(0.5) });
    assert_eq!(contour.color(), rgb(0xfa, 0x73, 0x61));
    assert_eq!(*lorenz, LorenzAttractor { rho: 20.0, ..LorenzAttractor::default() });
    assert_eq!(doc.view().mode, ViewMode::Plane(Plane::Xy));
    assert_eq!(doc.view().range_of(Axis::X), Some((-5.0, 5.0)));
    assert_eq!(doc.view().range_of(Axis::Y), Some((-2.5, 2.5)));
}

#[test]
fn saving_writes_the_example_file() {
    assert_eq!(to_script(&load(EXAMPLE).doc), EXAMPLE);
}

#[test]
fn an_empty_document_is_just_the_header_and_view() {
    assert_eq!(to_script(&Document::default()), "# The Calcutorium, format 1\nview 3d\n");
}

#[test]
fn round_trips() {
    for lines in [
        &[][..],
        &["y = x^2", "x = y^2", "z = 3", "y = 3"],
        &["plot z = x*y color #000000", "contour z = x*y", "contour x^2 + y^2 every 0.1 color #FFFFFF"],
        &["contour z = x*y every 1e-7", "contour x*y*2 every 123456789.125"],
        &["show diff(x^2, x)", "y = integrate(t^2, t, 0, x)"],
        &["add lorenz"],
        &[
            "add lorenz",
            "set lorenz sigma 1.5 beta 0.1 dt 0.0001 steps 7 num_points 12 seed 9007199254740992",
        ],
        &["x^2", "add lorenz", "x^3", "remove x^2"],
        &["view xz"],
        &["view yz", "range z -1e30 1e30", "range y 0.1 0.30000000000000004"],
        &["view xy", "range x -5 5", "view 3d"], // ranges kept while in 3D
        &["view xy", "range x -5 5", "view xz"], // a range for an axis not in this plane
        &["x^2", "clear"],
    ] {
        assert_round_trip(&build(lines));
    }
    for mode in ["3d", "xy", "xz", "yz"] {
        assert_round_trip(&build(&[&format!("view {mode}")]));
    }
}

#[test]
fn colors_are_kept_exactly() {
    let doc = build(&["y = x color #123456", "x^2"]);
    let colors: Vec<String> = doc.plots().map(|(_, p)| color_to_hex(p.color())).collect();
    assert_eq!(colors, ["#123456", "#5c9efa"]); // a typed color doesn't use up a palette color
    assert_round_trip(&doc);
}

#[test]
fn the_box_and_2d_ranges_are_each_written_from_their_view() {
    let script = to_script(&build(&["range z 0 200"]));
    assert!(script.ends_with("view 3d\nrange z 0 200\n"), "{script}");
    let doc = build(&["range z 0 200", "view xy", "range x -5 5", "view 3d"]);
    let script = to_script(&doc);
    assert!(script.ends_with("view 3d\nrange z 0 200\nview xy\nrange x -5 5\nview 3d\n"), "{script}");
    assert_round_trip(&doc);
}

#[test]
fn only_changed_lorenz_parameters_are_written() {
    assert!(!to_script(&build(&["add lorenz"])).contains("set"));
    assert!(to_script(&build(&["add lorenz", "set lorenz steps 9"])).contains("\nset lorenz steps 9\n"));
}

#[test]
fn loading_starts_from_a_blank_document_and_keeps_ids_unique() {
    let doc = build(&["x^2", "x^3", "view xy", "range x 0 1"]);
    let out = load_script(&doc, "y = x\n");
    assert_eq!(out.doc.plots().count(), 1);
    assert_eq!(out.doc.view().mode, ViewMode::ThreeD); // the old view is gone too
    let old_ids: Vec<_> = doc.plots().map(|(id, _)| id).collect();
    assert!(out.doc.plots().all(|(id, _)| !old_ids.contains(&id)));
}

#[test]
fn bad_lines_are_reported_with_their_line_and_the_rest_still_load() {
    let out = load("# a comment\n\nplot y = (\n  x^2  \nview nowhere\nset lorenz rho 1\n");
    let errors = errors(&out);
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].starts_with("line 3: Can't plot 'y = ('"), "{}", errors[0]);
    assert_eq!(errors[1], "line 5: Unknown view 'nowhere'. Use 3d, xy, xz, or yz.");
    assert_eq!(out.doc.plots().map(|(_, p)| p.text()).collect::<Vec<_>>(), ["x^2"]);
    assert!(out.value);
}

#[test]
fn plotted_messages_are_not_repeated_when_loading() {
    assert!(load("x^2\nview xy\n").messages.is_empty());
}

#[test]
fn a_header_is_optional_and_windows_line_endings_work() {
    let out = load("\u{feff}y = x\r\nview xz\r\n");
    assert_eq!(errors(&out), Vec::<&str>::new());
    assert_eq!(out.doc.plots().count(), 1);
    assert_eq!(out.doc.view().mode, ViewMode::Plane(Plane::Xz));
}

#[test]
fn a_newer_format_refuses_to_load() {
    let doc = build(&["x^2"]);
    let out = load_script(&doc, "# The Calcutorium, format 2\ny = x\n");
    assert_eq!(errors(&out), ["This file was saved by a newer version (format 2)."]);
    assert!(!out.value);
    assert_eq!(out.doc, doc);
}

#[test]
fn file_and_history_commands_cant_run_from_a_file() {
    let out = load("save x.calc\nopen y.calc\nnew\nundo\nredo\n");
    assert_eq!(
        errors(&out),
        [
            "line 1: 'save' only works in the command bar.",
            "line 2: 'open' only works in the command bar.",
            "line 3: 'new' only works in the command bar.",
            "line 4: 'undo' only works in the command bar.",
            "line 5: 'redo' only works in the command bar.",
        ]
    );
}

#[test]
fn errors_are_capped() {
    let out = load(&"y = (\n".repeat(50));
    let errors = errors(&out);
    assert_eq!(errors.len(), MAX_ERRORS + 1);
    assert_eq!(errors[MAX_ERRORS], format!("… and {} more errors.", 50 - MAX_ERRORS));
}

#[test]
fn very_long_files_are_refused() {
    let out = load(&"# nothing\n".repeat(MAX_LINES + 1));
    assert!(!out.value);
    assert!(errors(&out)[0].starts_with("This file is too long"));
}

// ---- the commands files use -----------------------------------------------------------

#[test]
fn color_suffix() {
    let doc = build(&["plot y = x color #FF8800", "contour x*y every 2 color #00ff00", "x^2 color #0000ff"]);
    let plots: Vec<(String, PlotKind)> =
        doc.plots().map(|(_, p)| (color_to_hex(p.color()), p.kind())).collect();
    assert_eq!(
        plots,
        [
            ("#ff8800".to_string(), PlotKind::Curve),
            ("#00ff00".to_string(), PlotKind::Contour { interval: Some(2.0) }),
            ("#0000ff".to_string(), PlotKind::Curve),
        ]
    );
    let out = commands::run(&Document::default(), "plot y = x color red");
    assert_eq!(errors(&out), ["'red' isn't a color. Use #rrggbb, like color #5c9efa."]);
}

#[test]
fn hex_colors() {
    assert_eq!(color_from_hex("#5c9efa"), Some(rgb(0x5c, 0x9e, 0xfa)));
    assert_eq!(color_from_hex("#5C9EFA"), Some(rgb(0x5c, 0x9e, 0xfa)));
    for bad in ["5c9efa", "#5c9ef", "#5c9efa0", "#5c9efg", "#+c9efa", "#", "", "#é9efa"] {
        assert_eq!(color_from_hex(bad), None, "{bad}");
    }
    assert_eq!(color_to_hex([1.0, 0.0, 0.5]), "#ff0080");
    assert_eq!(color_to_hex([2.0, -1.0, f32::NAN]), "#ff0000"); // clamped; NaN becomes 0
}

#[test]
fn set_command() {
    let doc = build(&["add lorenz", "SET Lorenz rho 20 sigma 5"]);
    let (_, lorenz) = doc.lorenz().unwrap();
    assert_eq!((lorenz.rho, lorenz.sigma), (20.0, 5.0));
    let usage = "Usage: set lorenz <param> <value> [<param> <value> …]";
    for (line, error) in [
        ("set", usage),
        ("set lorenz", usage),
        ("set lorenz rho", usage),
        ("set pendulum rho 1", usage),
        ("set lorenz rho twenty", "'twenty' isn't a number."),
        ("set lorenz rho inf", "rho must be a finite number."),
        ("set lorenz rho nan", "rho must be a finite number."),
        ("set lorenz mass 1", "Unknown parameter(s): mass"),
        ("set lorenz steps 1.5", "steps must be a whole number ≥ 0, not 1.5"),
    ] {
        assert_eq!(errors(&commands::run(&doc, line)), [error], "{line}");
    }
}

#[test]
fn file_commands_are_recognized() {
    assert_eq!(file_command("new"), Some(Ok(FileCommand::New)));
    assert_eq!(file_command("New"), Some(Ok(FileCommand::New)));
    assert_eq!(file_command("new x"), Some(Err("Usage: new")));
    assert_eq!(file_command("save"), Some(Ok(FileCommand::Save(None))));
    assert_eq!(
        file_command("save  Homework/HW 3 "),
        Some(Ok(FileCommand::Save(Some("Homework/HW 3".into()))))
    );
    assert_eq!(
        file_command("open \"C:\\My Files\\a.calc\""),
        Some(Ok(FileCommand::Open("C:\\My Files\\a.calc".into())))
    );
    assert_eq!(file_command("open"), Some(Err("Usage: open <path>")));
    assert_eq!(file_command("plot x^2"), None);
    assert_eq!(file_command("saved = 3"), None);
}

// ---- property test: any document typing can make survives a save and open -----------

fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        (-20i32..20).prop_map(f64::from),
        -1e6f64..1e6,
        prop::sample::select(vec![0.1, 1e-7, 1e-20, 1e20, 1e30, 2.0 / 3.0, -0.0]),
    ]
}

fn equation() -> impl Strategy<Value = String> {
    (
        prop::sample::select(vec![
            "y = {a}*x^2",
            "x = {a}*y",
            "z = sin({a}*x)",
            "{a}*x",
            "z = {a}*x*y",
            "x^2 + {a}*y^2",
            "y = {a}",
            "z = integrate(t*{a}, t, 0, x)",
            "(cos(t), {a}*sin(t))",
            "(t, t^2, {a}*t) for t from -1 to 2",
            "(cos(t), sin(t)) for t from 0 to {a}",
        ]),
        prop_oneof![
            (-5i32..5).prop_map(|a| a.to_string()),
            // defined names (see `command`): the plot fails while they aren't defined
            prop::sample::select(vec!["k".to_string(), "m(2)".to_string(), "rho".to_string()]),
        ],
    )
        .prop_map(|(template, a)| template.replace("{a}", &a))
}

fn command() -> impl Strategy<Value = String> {
    let color =
        prop::option::of(any::<[u8; 3]>().prop_map(|[r, g, b]| format!(" color #{r:02x}{g:02x}{b:02x}")));
    let lorenz = (
        prop::sample::select(LorenzAttractor::PARAMS.to_vec()),
        prop_oneof![number(), (0u32..100).prop_map(f64::from)],
    );
    prop_oneof![
        (equation(), color.clone()).prop_map(|(eq, color)| format!("plot {eq}{}", color.unwrap_or_default())),
        (equation(), prop::option::of(number()), color).prop_map(|(eq, every, color)| format!(
            "contour {eq}{}{}",
            every.map(|e| format!(" every {e}")).unwrap_or_default(),
            color.unwrap_or_default()
        )),
        equation().prop_map(|eq| format!("remove {eq}")),
        // tangent planes: the surfaces among the equations; k is defined below
        (equation(), prop::sample::select(vec!["1, 2", "k, 1", "-2, k*2"]))
            .prop_map(|(surface, point)| format!("tangent {surface} at ({point})")),
        Just("clear".to_string()),
        equation().prop_map(|eq| format!("gradient {eq}")),
        equation().prop_map(|eq| format!("gradient {eq} normed")),
        equation().prop_map(|eq| format!("hide {eq}")),
        equation().prop_map(|eq| format!("unhide {eq}")),
        Just("add lorenz".to_string()),
        Just("remove lorenz".to_string()),
        lorenz.prop_map(|(name, value)| format!("set lorenz {name} {value}")),
        prop::sample::select(vec!["3d", "xy", "xz", "yz"]).prop_map(|v| format!("view {v}")),
        (prop::sample::select(vec!["x", "y", "z"]), number(), number())
            .prop_map(|(axis, lo, hi)| format!("range {axis} {lo} {hi}")),
        Just("range auto".to_string()),
        // definitions, which plots above use
        number().prop_map(|k| format!("k = {k}")),
        (number(), prop::sample::select(vec!["k", "1"])).prop_map(|(c, k)| format!("m(s) = s*{k} + {c}")),
        number().prop_map(|r| format!("rho = {r} + k")),
        prop::sample::select(vec!["k", "m", "rho"]).prop_map(|name| format!("remove {name}")),
        (number(), number(), prop::option::of(number())).prop_map(|(lo, hi, step)| format!(
            "slider k {lo} {hi}{}",
            step.map(|s| format!(" step {s}")).unwrap_or_default()
        )),
    ]
}

proptest! {
    #[test]
    fn any_typed_document_round_trips(lines in prop::collection::vec(command(), 0..25)) {
        // some commands fail (a range in 3D, a duplicate plot): that's fine, the document
        // is whatever typing them made
        let doc = lines.iter().fold(Document::default(), |doc, line| commands::run(&doc, line).doc);
        assert_round_trip(&doc);
    }
}

// ---- lines that saving won't write back -----------------------------------------------

fn infos(out: &Outcome<bool>) -> Vec<&str> {
    out.messages.iter().filter(|m| m.level == Level::Info).map(|m| m.text.as_str()).collect()
}

#[test]
fn opening_warns_about_lines_saving_will_drop() {
    let out = load("# The Calcutorium, format 1\n# problem 3b\nx^2\nshow diff(x^2, x)\ny = (\nHELP\n");
    assert_eq!(
        infos(&out),
        [
            "Saving rewrites this file from the scene, so its comments, show and help lines and lines with errors \
             won't be kept (lines 2, 4, 5, 6)."
        ]
    );
    assert_eq!(errors(&out).len(), 1); // the warning comes after the line errors
    assert_eq!(out.messages.last().unwrap().level, Level::Info);
}

#[test]
fn the_warning_names_only_the_kinds_present() {
    let out = load("# just a note\nx^2\n");
    assert_eq!(
        infos(&out),
        ["Saving rewrites this file from the scene, so its comments won't be kept (line 1)."]
    );
}

#[test]
fn a_file_saving_writes_back_unchanged_has_no_warning() {
    assert!(infos(&load(EXAMPLE)).is_empty()); // its header isn't a lost comment
}

#[test]
fn many_lost_lines_are_counted() {
    let out = load(&"# note\n".repeat(15));
    assert!(
        infos(&out)[0].ends_with("(lines 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, … 15 lines in all)."),
        "{:?}",
        infos(&out)
    );
}
