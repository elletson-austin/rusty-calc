//! The Mandelbrot preset and the rows over a grid (docs/design/maps.md).

use document::actions::{self, Subplot};
use document::reading::{Item, Line, read};
use document::{
    Document, MANDELBROT_MAP, Plane, PlotKind, Session, ViewMode, display, load_script, to_script,
};
use mathcore::Axis;

fn typed(session: &mut Session, text: &str) -> String {
    session.run_command(text);
    session.log().last().map_or_else(String::new, |message| message.text.clone())
}

fn lines(doc: &Document) -> Vec<(u8, String)> {
    doc.entries().iter().map(|e| (e.line.indent, e.line.text.clone())).collect()
}

#[test]
fn the_preset_writes_its_lines_and_looks_at_them() {
    let mut session = Session::default();
    assert!(typed(&mut session, "mandelbrot").contains("Added the Mandelbrot set."));
    assert_eq!(
        lines(session.doc()),
        [
            (0, "c = grid(-2 - 1.5i, 1 + 1.5i, 600)".to_string()),
            (0, MANDELBROT_MAP.to_string()),
            (1, "from 0 steps 200 colormap".to_string()),
        ]
    );
    let view = session.doc().view();
    assert_eq!(view.mode, ViewMode::Plane(Plane::Xy));
    assert!(!view.stretched());
    assert_eq!(view.bounds()[Axis::X.index()].0, -10.0, "the box is left alone");
    let shown = session.doc().plots().map(|(_, p)| p.kind()).collect::<Vec<_>>();
    assert_eq!(shown, [PlotKind::Orbit]);
    assert_eq!(
        session.doc().resolved().grid("c").map(|g| g.caption()).as_deref(),
        Some("600 × 600 points in ℂ")
    );
    let c = session.doc().entries()[0].id;
    assert_eq!(display::type_caption(session.doc(), c).as_deref(), Some("600 × 600 points in ℂ"));

    for again in ["preset mandelbrot", "add mandelbrot"] {
        assert!(typed(&mut session, again).contains("already in the scene"), "{again}");
    }
    assert_eq!(session.doc().entries().len(), 3);
    // saved and opened
    let opened = load_script(&Document::default(), &to_script(session.doc())).doc;
    assert_eq!(lines(&opened), lines(session.doc()));
    assert_eq!(opened.view(), session.doc().view());
    // removed, and one undo per step
    assert!(typed(&mut session, "remove mandelbrot").contains("Removed the Mandelbrot set."));
    assert!(session.doc().entries().is_empty());
    typed(&mut session, "undo");
    assert_eq!(session.doc().entries().len(), 3);
    typed(&mut session, "undo");
    assert!(session.doc().entries().is_empty());
    assert_eq!(session.doc().view().mode, ViewMode::ThreeD);
}

#[test]
fn the_preset_redefines_nothing_and_its_word_is_a_command() {
    let mut session = Session::default();
    typed(&mut session, "c = 2");
    let said = typed(&mut session, "mandelbrot");
    assert!(said.contains("defines c; it is already defined"), "{said}");
    assert_eq!(session.doc().entries().len(), 1);
    assert!(typed(&mut session, "mandelbrot = 3").contains("command word"));
    assert!(typed(&mut session, "grid = 3").contains("command word"));
    let red = [1.0, 0.0, 0.0];
    for text in ["mandelbrot", "add mandelbrot", "grid(0, 1, 3)"] {
        let read = read(&[Line::new(0, text, red)]);
        let Item::Error(message) = &read.lines()[0].item else { panic!("{text}") };
        assert!(
            message.contains("mandelbrot is a preset") || message.starts_with("name the points"),
            "{message}"
        );
    }
}

/// Each line's ⚠, warning, or kind.
fn said(texts: &[&str]) -> Vec<String> {
    let red = [1.0, 0.0, 0.0];
    let lines: Vec<Line> =
        texts.iter().map(|t| Line::new(u8::from(t.starts_with("    ")), t.trim(), red)).collect();
    read(&lines)
        .lines()
        .iter()
        .map(|r| match (&r.item, &r.warning) {
            (Item::Error(message), _) => format!("error: {message}"),
            (_, Some(warning)) => format!("warning: {warning}"),
            (Item::Plot(plot), None) => plot.kind().name().to_string(),
            (Item::Function(_), None) => r.ty.as_ref().expect("a type").to_string(),
            (_, None) => "ok".to_string(),
        })
        .collect()
}

#[test]
fn a_pictures_problems_are_on_its_line() {
    let row = "z -> z^2 + c {|z| <= 2}";
    let run = "    from 0 steps 20 colormap";
    assert_eq!(said(&["c = grid(-1 - i, 1 + i, 9)", row, run]), ["ok", "ℂ → ℂ", "solution"]);
    let fine = said(&["c = grid(1 + i, 1.000001 + 1.000001i, 600)", row, run]);
    assert_eq!(
        fine[2],
        "warning: no picture: the points are closer together than the GPU's numbers can tell apart"
    );
    let lacking = said(&["c = grid(-1 - i, 1 + i, 9)", "z -> erf(z) + c {|z| <= 2}", run]);
    assert!(lacking[2].starts_with("warning: no picture: ") && lacking[2].contains("erf"), "{lacking:?}");
    assert_eq!(
        said(&["c = grid(-1 - i, 1 + i, 9)", "y = c*x"])[1],
        "error: c is 81 points, not a number (at position 1)"
    );
}

/// The "+" menu's run for the map on the first line that is one.
fn offered(texts: &[&str]) -> Option<String> {
    let mut doc = Document::default();
    for text in texts {
        doc = actions::insert_line(&doc, usize::MAX, 0, text).doc;
    }
    let row = doc.entries().iter().find(|e| e.line.text.contains("->")).expect("a map").id;
    let added = actions::add_subplot(&doc, row, Subplot::From, doc.view().bounds());
    let id = added.value?;
    added.doc.line(id).map(|l| l.text.clone())
}

#[test]
fn the_plus_menu_offers_a_complex_maps_run() {
    let c = "c = grid(-2 - 1.5i, 1 + 1.5i, 9)";
    assert_eq!(offered(&[c, "z -> z^2 + c {|z| <= 2}"]).as_deref(), Some("from 0 steps 200 colormap"));
    assert_eq!(offered(&["z -> z^2 + i {|z| <= 2}"]).as_deref(), Some("from 0 steps 30"));
    assert_eq!(offered(&["x -> cos(x)"]).as_deref(), Some("from 0.5 steps 30"));
}
