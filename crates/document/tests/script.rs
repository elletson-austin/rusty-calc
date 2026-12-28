//! Saving and opening (Revision R, E2): a file is the editor's lines, then a settings section.
//! See docs/design/file-format.md, "E2 design".

use document::actions::{insert_line, set_color, set_line_text};
use document::commands::{self, FileCommand, file_command};
use document::reading::Item;
use document::script::{MAX_ERRORS, MAX_LINES, SETTINGS_MARKER};
use document::{
    Document, Level, Outcome, Plane, PlotKind, ViewMode, actions, color_from_hex, color_to_hex, load_script,
    rgb, to_script,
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

/// A document of editor lines (4 leading spaces = indented), typed as in the editor.
fn lines(texts: &[&str]) -> Document {
    texts.iter().fold(Document::default(), |doc, text| {
        let trimmed = text.trim_start_matches(' ');
        let indent = ((text.len() - trimmed.len()) / 4) as u8;
        insert_line(&doc, usize::MAX, indent, trimmed).doc
    })
}

fn errors<T>(out: &Outcome<T>) -> Vec<&str> {
    out.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.as_str()).collect()
}

fn infos<T>(out: &Outcome<T>) -> Vec<&str> {
    out.messages.iter().filter(|m| m.level == Level::Info).map(|m| m.text.as_str()).collect()
}

fn load(text: &str) -> Outcome<bool> {
    load_script(&Document::default(), text)
}

/// The lines as the file holds them: indent, text, and the style of lines that draw.
fn saved_lines(doc: &Document) -> Vec<String> {
    to_script(doc).lines().map(str::to_string).collect()
}

/// Save, then open: the same lines and view, without errors, and saving again writes the
/// very same file.
fn assert_round_trip(doc: &Document) {
    let script = to_script(doc);
    let out = load(&script);
    assert_eq!(errors(&out), Vec::<&str>::new(), "loading:\n{script}");
    assert!(out.value);
    assert_eq!(to_script(&out.doc), script, "saving again changed the file");
    let texts = |d: &Document| -> Vec<(u8, String)> {
        d.entries().iter().map(|e| (e.line.indent, e.line.text.clone())).collect()
    };
    assert_eq!(texts(&out.doc), texts(doc), "the lines changed. Script:\n{script}");
    assert!(out.doc.same_content(doc), "loading changed the document. Script:\n{script}");
}

const EXAMPLE: &str = "# The Calcutorium, format 1
a = 2
z = x^2 + a*y^2
    plot color #5c9efa
    contour 5 color #fa7361 hidden
# problem 3: the tangent at (1, 2)
    tangent at (1, 2) color #66d980
plot y = sin(x) color #fac74d

z = f(x, q)
# ---- settings ----
slider a 0 5 step 0.1
view xy
range x -5 5
range y -2.5 2.5
";

// ---- the example, both ways ------------------------------------------------------------

#[test]
fn the_example_file_opens() {
    let out = load(EXAMPLE);
    assert_eq!(errors(&out), Vec::<&str>::new());
    let doc = out.doc;
    let texts: Vec<(u8, &str)> =
        doc.entries().iter().map(|e| (e.line.indent, e.line.text.as_str())).collect();
    assert_eq!(
        texts,
        [
            (0, "a = 2"),
            (0, "z = x^2 + a*y^2"),
            (1, "plot"),
            (1, "contour 5"),
            (0, "# problem 3: the tangent at (1, 2)"),
            (1, "tangent at (1, 2)"),
            (0, "plot y = sin(x)"),
            (0, ""),
            (0, "z = f(x, q)"),
        ],
        "the style and the settings aren't lines"
    );
    let e = doc.entries();
    assert_eq!(e[2].line.color, rgb(0x5c, 0x9e, 0xfa));
    assert!(e[3].line.hidden && !e[2].line.hidden);
    assert_eq!(doc.plot(e[3].id).unwrap().kind(), PlotKind::Contour { interval: Some(5.0), bold: None });
    assert!(
        matches!(doc.reading_of(e[8].id).unwrap().item, Item::Error(_)),
        "a bad line opens as a bad line"
    );
    let slider = doc.definitions()[0].slider().unwrap();
    assert_eq!((slider.lo(), slider.hi(), slider.step()), (0.0, 5.0, 0.1));
    assert_eq!(doc.view().mode, ViewMode::Plane(Plane::Xy));
    assert_eq!(doc.view().range_of(Axis::X), Some((-5.0, 5.0)));
    assert_eq!(doc.view().range_of(Axis::Y), Some((-2.5, 2.5)));
}

#[test]
fn saving_writes_the_example_file_back_exactly() {
    assert_eq!(to_script(&load(EXAMPLE).doc), EXAMPLE);
}

#[test]
fn an_empty_document_is_the_header_and_the_view() {
    assert_eq!(
        to_script(&Document::default()),
        format!("# The Calcutorium, format 1\n{SETTINGS_MARKER}\nview 3d\n")
    );
}

#[test]
fn the_line_with_an_error_says_so_on_opening() {
    let out = load("plot y = (\nplot y = x\nz = f(x, q)\n");
    assert_eq!(errors(&out), Vec::<&str>::new(), "a bad line isn't refused");
    assert_eq!(infos(&out), ["2 lines have errors: 1, 3."]);
    let out = load("# The Calcutorium, format 1\nplot y = (\n");
    assert_eq!(infos(&out), ["1 line has an error: 2."], "numbered as in the file, header included");
}

// ---- writing ---------------------------------------------------------------------------

#[test]
fn every_kind_of_line_round_trips() {
    for texts in [
        &[][..],
        &[
            "a = 2",
            "f(x, y) = x*y + a",
            "z = f(x, y)",
            "    plot",
            "    contour every 0.5",
            "    tangent at (1, a)",
        ],
        &["# notes", "", "    # an indented comment", "    ", "plot y = x^2", "contour z = x*y every 2"],
        &["(cos(t), sin(t)) for t from 0 to 2*pi", "    plot", "(1, 2)", "    plot"],
        &["gradient z = x*y normed", "tangent y = x^2 at 1"],
        &["plot y = (", "    contour z = x*y", "view xy", "a = 1/", "        plot"], // errors, kept
        &["plot y = x  ", "  trailing and leading spaces in the text"],
        &["critical(x^2 + y^2 + z^2)", "extrema(x + y + z, x^2 + y^2 + z^2 = 1)", "critical(x)"],
    ] {
        assert_round_trip(&lines(texts));
    }
}

#[test]
fn colors_and_hidden_are_written_on_lines_that_draw() {
    let d = lines(&["a = 2", "z = x*y", "    plot", "plot y = a*x", "# note"]);
    let ids: Vec<_> = d.entries().iter().map(|e| e.id).collect();
    let d = set_color(&d, ids[2], rgb(0x12, 0x34, 0x56)).doc;
    let d = actions::set_hidden(&d, ids[3], true).doc;
    let saved = saved_lines(&d);
    assert_eq!(saved[1], "a = 2", "a definition has no dot");
    assert_eq!(saved[2], "z = x*y", "a formula row has no dot");
    assert_eq!(saved[3], "    plot color #123456");
    assert!(saved[4].starts_with("plot y = a*x color #") && saved[4].ends_with(" hidden"), "{}", saved[4]);
    assert_eq!(saved[5], "# note");
    assert_round_trip(&d);
}

#[test]
fn a_hidden_plot_whose_line_has_an_error_keeps_its_style() {
    let d = lines(&["a = 2", "plot y = a*x"]);
    let ids: Vec<_> = d.entries().iter().map(|e| e.id).collect();
    let d = actions::set_hidden(&d, ids[1], true).doc;
    let d = set_line_text(&d, ids[0], "").doc; // now line 2 has an error
    let reopened = load(&to_script(&d)).doc;
    assert!(reopened.entries()[1].line.hidden);
    assert_round_trip(&d);
}

#[test]
fn the_settings_are_sliders_then_the_view() {
    let d = build(&["k = 2", "slider k 0 5", "range z 0 200", "view xy", "range x -5 5", "view 3d"]);
    let script = to_script(&d);
    assert!(
        script.ends_with(&format!(
            "{SETTINGS_MARKER}\nslider k 0 5 step 0.05\nview 3d\nrange z 0 200\nview xy\nrange x -5 5\nview 3d\n"
        )),
        "{script}"
    );
    assert_round_trip(&d);
}

#[test]
fn only_stretching_is_written_because_equal_scales_are_the_default() {
    assert!(!to_script(&build(&["range equal"])).contains("range equal"));
    let stretched = build(&["range stretch"]);
    assert!(to_script(&stretched).ends_with(&format!("{SETTINGS_MARKER}\nview 3d\nrange stretch\n")));
    assert!(stretched.view().stretched());
    assert_round_trip(&stretched);
    // a file written before the setting existed opens with equal scales
    assert!(!load("x^2\n").doc.view().stretched());
}

#[test]
fn typed_commands_round_trip() {
    for typed in [
        &["y = x^2", "x = y^2", "z = 3", "y = 3"][..],
        &["plot z = x*y color #000000", "contour z = x*y", "contour x^2 + y^2 every 0.1 color #FFFFFF"],
        &["contour z = x*y every 1e-7", "contour x*y*2 every 123456789.125"],
        &["show diff(x^2, x)", "y = integrate(t^2, t, 0, x)"],
        &["add lorenz"],
        &["x^2", "add lorenz", "x^3", "remove x^2"],
        &["view yz", "range z -1e30 1e30", "range y 0.1 0.30000000000000004"],
        &["view xy", "range x -5 5", "view 3d"], // ranges kept while in 3D
        &["view xy", "range x -5 5", "view xz"], // a range for an axis not in this plane
        &["range y -20 20", "scale y 2", "scale z 0.125", "view xy"], // scales hold in any view
        &["view xy", "range stretch", "range x -1 1"],
        &["range stretch", "range equal", "range stretch"],
        &["types off"],
        &["types off", "types on", "types off", "view xy"],
        &["x^2", "hide x^2", "clear"],
        &["y = x color #123456", "x^2"],
    ] {
        assert_round_trip(&build(typed));
    }
    for mode in ["3d", "xy", "xz", "yz"] {
        assert_round_trip(&build(&[&format!("view {mode}")]));
    }
}

// ---- opening ---------------------------------------------------------------------------

#[test]
fn indentation_is_leading_whitespace() {
    let out = load("z = x*y\n  contour\n\tplot\n        plot\n");
    let indents: Vec<u8> = out.doc.entries().iter().map(|e| e.line.indent).collect();
    assert_eq!(indents, [0, 1, 1, 2], "2 spaces and a tab are one level; 8 spaces are two");
    let e = out.doc.entries();
    assert!(out.doc.plot(e[1].id).is_some() && out.doc.plot(e[2].id).is_some());
    assert!(matches!(out.doc.reading_of(e[3].id).unwrap().item, Item::Error(_)));
}

#[test]
fn the_style_comes_off_the_end_in_either_order() {
    let out =
        load("plot y = x hidden color #ff8800\nplot y = 2x color #00FF00 hidden\nplot y = 3x color red\n");
    let e = out.doc.entries();
    assert_eq!(
        (e[0].line.text.as_str(), e[0].line.hidden, color_to_hex(e[0].line.color)),
        ("plot y = x", true, "#ff8800".into())
    );
    assert_eq!(
        (e[1].line.text.as_str(), e[1].line.hidden, color_to_hex(e[1].line.color)),
        ("plot y = 2x", true, "#00ff00".into())
    );
    assert_eq!(e[2].line.text, "plot y = 3x color red", "not a color: left in the text, where it's an error");
}

#[test]
fn comments_keep_their_words() {
    let out = load("# hidden color #123456\n");
    assert_eq!(out.doc.entries()[0].line.text, "# hidden color #123456");
}

#[test]
fn hidden_is_a_reserved_word() {
    let out = commands::run(&Document::default(), "hidden = 2");
    assert_eq!(errors(&out), ["'hidden' is a command word, so it can't be defined."]);
}

#[test]
fn lines_without_a_color_get_palette_colors() {
    let out = load("plot y = x\nplot y = 2x\n");
    let colors: Vec<String> = out.doc.entries().iter().map(|e| color_to_hex(e.line.color)).collect();
    assert_eq!(colors, ["#5c9efa", "#fa7361"]);
}

#[test]
fn the_last_settings_marker_counts() {
    let text = format!("{SETTINGS_MARKER}\nplot y = x\n{SETTINGS_MARKER}\nview xz\n");
    let out = load(&text);
    let texts: Vec<&str> = out.doc.entries().iter().map(|e| e.line.text.as_str()).collect();
    assert_eq!(texts, [SETTINGS_MARKER, "plot y = x"], "an earlier marker is just a comment");
    assert_eq!(out.doc.view().mode, ViewMode::Plane(Plane::Xz));
}

#[test]
fn only_settings_go_in_the_settings_section() {
    let out =
        load(&format!("{SETTINGS_MARKER}\n\n# a note\nplot y = x\nview nowhere\nslider q 0 1\nrange auto\n"));
    assert_eq!(
        errors(&out),
        [
            "line 4: only view, range, scale, slider and types settings go after the settings line",
            "line 5: Unknown view 'nowhere'. Use 3d, xy, xz, or yz.",
            "line 6: Nothing is named q. Define it first: q = 1",
        ]
    );
    assert!(out.doc.entries().is_empty());
}

#[test]
fn a_file_without_a_marker_is_all_lines() {
    // files saved before E2: their settings open as lines with errors, to fix by hand
    let out = load("plot y = x color #5c9efa\nview xy\nadd lorenz\n");
    assert_eq!(out.doc.entries().len(), 3);
    assert_eq!(infos(&out), ["2 lines have errors: 2, 3."]);
}

#[test]
fn opening_starts_from_a_blank_document_and_keeps_ids_unique() {
    let doc = build(&["x^2", "x^3", "view xy", "range x 0 1"]);
    let out = load_script(&doc, "plot y = x\n");
    assert_eq!(out.doc.plots().count(), 1);
    assert_eq!(out.doc.view().mode, ViewMode::ThreeD, "the old view is gone too");
    let old_ids: Vec<_> = doc.entries().iter().map(|e| e.id).collect();
    assert!(out.doc.entries().iter().all(|e| !old_ids.contains(&e.id)));
}

#[test]
fn a_header_is_optional_and_windows_line_endings_work() {
    let out = load("\u{feff}plot y = x\r\n    contour\r\n# ---- settings ----\r\nview xz\r\n");
    assert_eq!(errors(&out), Vec::<&str>::new());
    assert_eq!(out.doc.entries()[1].line.text, "contour");
    assert_eq!(out.doc.view().mode, ViewMode::Plane(Plane::Xz));
}

#[test]
fn a_newer_format_refuses_to_open() {
    let doc = build(&["x^2"]);
    let out = load_script(&doc, "# The Calcutorium, format 2\nplot y = x\n");
    assert_eq!(errors(&out), ["This file was saved by a newer version (format 2)."]);
    assert!(!out.value);
    assert_eq!(out.doc, doc);
}

#[test]
fn settings_errors_are_capped() {
    let out = load(&format!("{SETTINGS_MARKER}\n{}", "view nowhere\n".repeat(50)));
    let errors = errors(&out);
    assert_eq!(errors.len(), MAX_ERRORS + 1);
    assert_eq!(errors[MAX_ERRORS], format!("… and {} more errors.", 50 - MAX_ERRORS));
}

#[test]
fn many_lines_with_errors_are_counted() {
    let out = load(&"plot y = (\n".repeat(15));
    assert_eq!(infos(&out), ["15 lines have errors: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, …"]);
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
            ("#00ff00".to_string(), PlotKind::Contour { interval: Some(2.0), bold: None }),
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

// ---- properties: anything typed, or edited in the editor, survives a save and open --------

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
        prop::sample::select(vec!["3d", "xy", "xz", "yz"]).prop_map(|v| format!("view {v}")),
        (prop::sample::select(vec!["x", "y", "z"]), number(), number())
            .prop_map(|(axis, lo, hi)| format!("range {axis} {lo} {hi}")),
        Just("range auto".to_string()),
        prop::sample::select(vec!["range equal", "range stretch"]).prop_map(str::to_string),
        prop::sample::select(vec!["types on", "types off"]).prop_map(str::to_string),
        (prop::sample::select(vec!["x", "y", "z"]), number())
            .prop_map(|(axis, s)| format!("scale {axis} {s}")),
        // definitions, which plots above use
        number().prop_map(|k| format!("k = {k}")),
        (number(), prop::sample::select(vec!["k", "1"])).prop_map(|(c, k)| format!("m(s) = s*{k} + {c}")),
        number().prop_map(|r| format!("rho = {r} + k")),
        prop::sample::select(vec!["k", "m", "rho"]).prop_map(|name| format!("remove {name}")),
        (number(), number(), prop::option::of(number())).prop_map(|(lo, hi, step)| format!(
            "slider k {lo} {hi}{}",
            step.map(|s| format!(" step {s}")).unwrap_or_default()
        )),
        // a complex constant and its two sliders
        (number(), number()).prop_map(|(a, b)| format!("c = {a} + {b}i")),
        ([number(), number()], [number(), number()], prop::option::of(number())).prop_map(
            |([a, b], [c, d], step)| format!(
                "slider c {a} {b} {c} {d}{}",
                step.map(|s| format!(" step {s}")).unwrap_or_default()
            )
        ),
    ]
}

/// Pieces of editor lines, good and bad, that refer to each other.
const PIECES: [&str; 68] = [
    "p = grid(-2 - 1.5i, 1 + 1.5i, 9)",
    "z -> z^2 + p {|z| <= 2}",
    "z -> z^2 + c {|z| <= 2}",
    "from 0 steps 9 colormap",
    "c = -0.8 + 0.156i",
    "c = 0 + 1i",
    "d = c^2",
    "y = c*x",
    "",
    "# note",
    "a = 2",
    "a = 1/",
    "z = x*y + a",
    "(a, 1)",
    "plot",
    "contour 5",
    "tangent at (1, 2)",
    "plot y = a*x",
    "contour z = x*y every 2",
    "view xy",
    "z = x +",
    "f(x) = x^2",
    "plot y = f(x)",
    "hessdet every 3",
    "hessdet bold 0",
    "contour bold -1 every 2",
    "contour z = x*y every 2 bold 1",
    "hessdet z = x^3 - x*y^2",
    "plot {0 <= x <= 1}{y > a}",
    "contour z = x*y every 2 {x^2 + y^2 <= 4}",
    "x' = y, y' = -a*x",
    "from (1, 0) for t from 0 to 5 method euler step 0.1",
    "y'' = -y",
    "arrows normed",
    "slopes",
    "from (0, 2, 0) phase",
    "arrows normed phase",
    "particles 500 speed trails 8 method rk2 step 0.02 seed 3",
    "particles phase",
    "F(x, y, z) = (x, y*a, 2)",
    "G(x, y) = (-y, x)",
    "arrows normed density 5",
    "arrows density 3",
    "critical points",
    "dots",
    "dots {x > 0}",
    "Critical Points",
    "critical points z = x*y",
    "P = (2, a)",
    "v = vector(P)",
    "w = 2*ihat + jhat + P.x*khat",
    "solve(sin(x) = 1/2, x)",
    "solve(x + y = 3, x - y = a, x, y)",
    "solve(cos(x) = x, x, -5, 5)",
    "dot",
    "arrow",
    "arrow from (1, a)",
    "A = [[2, 1], [1, 3]]",
    "morph t",
    "eigen",
    "extrema on x^2 + y^2 = 1",
    "extrema on y = x^2",
    "extrema on x^2 + y^2 = 1 z = x*y",
    "equilibria",
    "Equilibria",
    "x' = y, y' = x - x^3 - 0.2y",
    "eigenvectors",
    "separatrices",
];

proptest! {
    #[test]
    fn any_typed_document_round_trips(typed in prop::collection::vec(command(), 0..25)) {
        // some commands fail (a range in 3D, a duplicate plot): that's fine, the document
        // is whatever typing them made
        let doc = typed.iter().fold(Document::default(), |doc, line| commands::run(&doc, line).doc);
        assert_round_trip(&doc);
    }

    #[test]
    fn any_edited_document_round_trips(
        edits in prop::collection::vec((0..PIECES.len(), 0u8..3, any::<bool>(), any::<[u8; 3]>()), 0..14)
    ) {
        let mut doc = Document::default();
        for (piece, indent, hidden, [r, g, b]) in edits {
            let out = insert_line(&doc, usize::MAX, indent, PIECES[piece]);
            let id = out.value;
            doc = set_color(&out.doc, id, rgb(r, g, b)).doc;
            if hidden && doc.plot(id).is_some() {
                doc = actions::set_hidden(&doc, id, true).doc;
            }
        }
        assert_round_trip(&doc);
    }
}

#[test]
fn an_old_lorenz_line_opens_as_the_preset() {
    // before Step 5e5 Lorenz was one line with its settings; now it's a preset's lines
    let out = load(
        "lorenz rho 20 beta 2.5 dt 0.002 steps 4 num_points 2000 seed 3\nz = x*y\n# ---- settings ----\nview xy\n",
    );
    assert_eq!(errors(&out), Vec::<&str>::new());
    let texts: Vec<String> = out
        .doc
        .entries()
        .iter()
        .map(|e| format!("{}{}", "    ".repeat(e.line.indent.into()), e.line.text))
        .collect();
    assert_eq!(
        texts,
        [
            "sigma = 10",
            "rho = 20",
            "b = 2.5",
            document::LORENZ_SYSTEM,
            "    particles 2000 step 0.008 seed 3",
            "z = x*y",
        ]
    );
    // its view is the file's, not the preset's
    assert_eq!(out.doc.view().mode, ViewMode::Plane(Plane::Xy));
    // and an indented `lorenz` stays a line with an error
    let out = load("z = x*y\n    lorenz\n");
    assert_eq!(out.doc.entries().len(), 2);
}

#[test]
fn only_hidden_types_are_written_because_shown_is_the_default() {
    // R3h, decision 8: `types on | off`, saved in the settings section
    assert!(!to_script(&build(&["types on"])).contains("types"));
    let hidden = build(&["types off"]);
    assert!(to_script(&hidden).ends_with(&format!("{SETTINGS_MARKER}\nview 3d\ntypes off\n")));
    assert!(!hidden.view().types_shown());
    assert_round_trip(&hidden);
    // a file written before the setting existed shows them
    assert!(load("x^2\n").doc.view().types_shown());
}

#[test]
fn a_file_at_the_line_limit_opens() {
    let out = load(&"# nothing\n".repeat(MAX_LINES));
    assert!(out.value, "{:?}", errors(&out));
}

#[test]
fn exactly_ten_lines_with_errors_are_all_listed() {
    let out = load(&"plot y = (\n".repeat(10));
    assert_eq!(infos(&out), ["10 lines have errors: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10."]);
}

/// Same content: the same plots in order (hidden alike), definitions and view, whatever
/// the ids. A difference in any one of them is a different document.
#[test]
fn same_content_compares_plots_definitions_and_view() {
    let a = build(&["a = 2", "b = 1", "y = a*x", "remove b"]);
    let b = build(&["b = 1", "a = 2", "y = a*x", "remove b"]);
    assert!(a.same_content(&b), "ids aside");
    let c = build(&["a = 2", "c = 1", "y = a*x"]);
    assert!(c.same_content(&build(&["c = 1", "a = 2", "y = a*x"])), "definitions in any order");
    assert!(!a.same_content(&build(&["a = 3", "y = a*x"])), "a definition differs");
    assert!(!a.same_content(&build(&["a = 2", "y = a*x + 1"])), "a plot differs");
    assert!(!a.same_content(&build(&["a = 2", "y = a*x", "view xy"])), "the view differs");
}
