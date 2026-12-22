//! The document as lines (Revision R, E1): the editor's line actions, and what the command
//! bar's and the plot list's actions do to lines with indented subplots.

use document::actions::{
    self, edit_plot, insert_line, move_point, move_tangent_point, remove_line, remove_plot, set_color,
    set_contour_interval, set_indent, set_line_text,
};
use document::reading::Item;
use document::{Document, Level, ObjectId, Outcome, PlotKind, commands, rgb};

/// A document made of these lines (4 leading spaces = indented), and their ids.
fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let indent = ((text.len() - trimmed.len()) / 4) as u8;
        let out = insert_line(&doc, usize::MAX, indent, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

fn texts(doc: &Document) -> Vec<String> {
    doc.entries().iter().map(|e| format!("{}{}", "    ".repeat(e.line.indent.into()), e.line.text)).collect()
}

fn errors<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().filter(|m| m.level == Level::Error).map(|m| m.text.clone()).collect()
}

fn messages<T>(outcome: &Outcome<T>) -> Vec<String> {
    outcome.messages.iter().map(|m| m.text.clone()).collect()
}

// ---- the editor's line actions ------------------------------------------------------------

#[test]
fn typing_is_never_refused_and_says_nothing() {
    let (d, ids) = doc(&["a = 2", "plot y = a*x"]);
    // deleting a's text breaks line 2: the edit still happens, line 2 shows the error
    let out = set_line_text(&d, ids[0], "");
    assert!(out.messages.is_empty());
    assert!(matches!(out.doc.reading_of(ids[1]).unwrap().item, Item::Error(_)));
    // and typing it back fixes it
    let fixed = set_line_text(&out.doc, ids[0], "a = 2");
    assert!(matches!(fixed.doc.reading_of(ids[1]).unwrap().item, Item::Plot(_)));
}

#[test]
fn ids_stay_with_their_lines() {
    let (d, ids) = doc(&["z = x*y", "    contour 5"]);
    let inserted = insert_line(&d, 0, 0, "a = 1");
    let d = inserted.doc;
    assert_eq!(texts(&d), ["a = 1", "z = x*y", "    contour 5"]);
    assert_eq!(d.line(ids[1]).unwrap().text, "contour 5", "the id still names the same line");
    assert!(!ids.contains(&inserted.value));
    let edited = set_line_text(&d, ids[0], "z = x - y").doc;
    assert_eq!(edited.plot(ids[1]).unwrap().text(), "z = x - y", "the contour follows its row");
}

#[test]
fn removing_a_row_takes_its_block() {
    let (d, ids) = doc(&["z = x*y", "    plot", "    # level curves", "    contour", "plot y = x"]);
    let out = remove_line(&d, ids[0]);
    assert_eq!(texts(&out.doc), ["plot y = x"], "an indented comment is part of the block too");
    // removing an indented line takes only that line
    let out = remove_line(&d, ids[3]);
    assert_eq!(texts(&out.doc).len(), 4);
}

#[test]
fn indenting_makes_a_line_a_subplot() {
    let (d, ids) = doc(&["z = x*y", "contour"]);
    assert!(matches!(d.reading_of(ids[1]).unwrap().item, Item::Error(_)), "unindented, it's a typo");
    let d = set_indent(&d, ids[1], 1).doc;
    assert_eq!(d.plot(ids[1]).unwrap().kind(), PlotKind::Contour { interval: None, bold: None });
    assert_eq!(set_indent(&d, ids[1], 5).doc.line(ids[1]).unwrap().indent, 2, "at most twice");
}

#[test]
fn a_lines_color_is_its_plots() {
    let (d, ids) = doc(&["plot y = x"]);
    let d = set_color(&d, ids[0], rgb(1, 2, 3)).doc;
    assert_eq!(d.plot(ids[0]).unwrap().color(), rgb(1, 2, 3));
}

#[test]
fn hiding_a_line_keeps_it_working() {
    let (d, ids) = doc(&["z = x*y", "    plot", "    contour"]);
    let d = actions::set_hidden(&d, ids[1], true).doc;
    let shown: Vec<ObjectId> = d.visible_plots().map(|(id, _)| id).collect();
    assert_eq!(shown, [ids[2]], "only the surface is hidden");
    assert!(d.plot(ids[1]).is_some(), "still read: it can be shown again as it was");
}

// ---- the command bar writes lines ---------------------------------------------------------

#[test]
fn commands_append_shorthand_lines() {
    let lines = [
        "a = 2",
        "y = a*x",
        "contour z = x*y every 2",
        "tangent z = x*y at (1, 2)",
        "gradient z = x*y",
        "add lorenz",
    ];
    let d = lines.iter().fold(Document::default(), |d, line| commands::run(&d, line).doc);
    assert_eq!(
        texts(&d),
        [
            "a = 2",
            "plot y = a*x",
            "contour z = x*y every 2",
            "tangent z = x*y at (1, 2) {-3 <= x <= 5}{-2 <= y <= 6}", // its guards (R3d3)
            "gradient z = x*y",
            // the Lorenz preset (5e5): its lines
            "sigma = 10",
            "rho = 28",
            "b = 2.667",
            "x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z",
            "    particles 100000 step 0.005",
        ]
    );
}

#[test]
fn the_command_bar_still_refuses_what_would_break() {
    let (d, _) = doc(&["a = 2", "plot y = a*x"]);
    let out = commands::run(&d, "remove a");
    assert_eq!(errors(&out), ["Can't remove a: used by y = a*x"]);
    assert_eq!(out.doc, d);
}

#[test]
fn the_command_bar_isnt_blocked_by_a_broken_line() {
    // line 1 is mid-edit; defining b from the bar still works
    let (d, _) = doc(&["a = 1/"]);
    let out = commands::run(&d, "b = 3");
    assert_eq!(errors(&out), Vec::<String>::new());
    assert!(out.doc.definition_named("b").is_some());
}

// ---- actions on indented lines -------------------------------------------------------------

#[test]
fn changing_a_contours_interval_rewrites_its_line() {
    let (d, ids) = doc(&["z = x*y", "    contour 5", "contour z = x - y"]);
    let d = set_contour_interval(&d, ids[1], Some(2.0)).doc;
    let d = set_contour_interval(&d, ids[2], Some(3.0)).doc;
    assert_eq!(texts(&d), ["z = x*y", "    contour every 2", "contour z = x - y every 3"]);
}

#[test]
fn dragging_an_indented_tangent_moves_its_own_line() {
    let (d, ids) = doc(&["z = x^2 + y^2", "    plot", "    tangent at (1, 2)"]);
    let out = move_tangent_point(&d, ids[2], &[3.0, -1.0]);
    assert_eq!(errors(&out), Vec::<String>::new());
    assert_eq!(texts(&out.doc), ["z = x^2 + y^2", "    plot", "    tangent at (3, -1)"]);
}

#[test]
fn dragging_a_plotted_point_moves_its_row() {
    let (d, ids) = doc(&["(1, 2)", "    plot"]);
    let out = move_point(&d, ids[1], [4.0, 5.0, 0.0]);
    assert_eq!(errors(&out), Vec::<String>::new());
    assert_eq!(texts(&out.doc), ["(4, 5)", "    plot"]);
}

#[test]
fn editing_an_indented_plot_edits_its_row_so_the_block_follows() {
    let (d, ids) = doc(&["z = x*y", "    plot", "    contour"]);
    let out = edit_plot(&d, ids[1], "z = x + y");
    assert_eq!(messages(&out), ["Changed z = x*y → z = x + y"]);
    assert_eq!(texts(&out.doc), ["z = x + y", "    plot", "    contour"]);
    assert_eq!(out.doc.plot(ids[2]).unwrap().text(), "z = x + y");
    // a bad formula is refused, naming what's wrong with it
    let out = edit_plot(&d, ids[1], "z = x +");
    assert_eq!(errors(&out).len(), 1);
    assert_eq!(out.doc, d);
}

#[test]
fn removing_a_shorthand_row_says_what_went_with_it() {
    let (d, ids) = doc(&["plot z = x*y", "    contour 5"]);
    let out = remove_plot(&d, ids[0]);
    assert_eq!(messages(&out), ["Removed z = x*y (surface), with contour z = x*y"]);
    assert!(out.doc.entries().is_empty());
}

// ---- any edits at all ---------------------------------------------------------------------

use proptest::prelude::*;

const PIECES: [&str; 14] = [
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
    "lorenz rho 20",
    "view xy",
    "z = x +",
];

#[derive(Debug, Clone)]
enum Edit {
    Insert(usize, u8, usize),
    SetText(usize, usize),
    Remove(usize),
    Indent(usize, u8),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (0usize..8, 0u8..3, 0..PIECES.len()).prop_map(|(at, indent, p)| Edit::Insert(at, indent, p)),
        (0usize..8, 0..PIECES.len()).prop_map(|(line, p)| Edit::SetText(line, p)),
        (0usize..8).prop_map(Edit::Remove),
        (0usize..8, 0u8..3).prop_map(|(line, indent)| Edit::Indent(line, indent)),
    ]
}

proptest! {
    /// Whatever the edits, nothing panics, every line has exactly one reading, and ids are
    /// never repeated.
    #[test]
    fn any_edits_keep_lines_and_readings_one_to_one(edits in prop::collection::vec(edit(), 0..16)) {
        let mut d = Document::default();
        for edit in edits {
            let id_at = |d: &Document, i: usize| d.entries().get(i).map(|e| e.id);
            d = match edit {
                Edit::Insert(at, indent, p) => insert_line(&d, at, indent, PIECES[p]).doc,
                Edit::SetText(i, p) => match id_at(&d, i) { Some(id) => set_line_text(&d, id, PIECES[p]).doc, None => d },
                Edit::Remove(i) => match id_at(&d, i) { Some(id) => remove_line(&d, id).doc, None => d },
                Edit::Indent(i, indent) => match id_at(&d, i) { Some(id) => set_indent(&d, id, indent).doc, None => d },
            };
            for entry in d.entries() {
                prop_assert!(d.reading_of(entry.id).is_some());
            }
            let mut ids: Vec<ObjectId> = d.entries().iter().map(|e| e.id).collect();
            ids.sort();
            ids.dedup();
            prop_assert_eq!(ids.len(), d.entries().len());
        }
    }
}

#[test]
fn pushing_many_lines_at_once_reads_them_like_one_by_one() {
    use document::reading::Line;
    let texts = ["a = 2", "z = x*y + a", "    contour 5"];
    let (one_by_one, ids) = doc(&texts);
    let lines: Vec<Line> = one_by_one.entries().iter().map(|e| e.line.clone()).collect();
    let (at_once, new_ids) = Document::default().push_lines(lines);
    assert_eq!(at_once, one_by_one);
    assert_eq!(new_ids, ids);
}

// ---- the editor's keys: split, join, paste (E3) --------------------------------------------

#[test]
fn enter_splits_a_line_at_the_cursor() {
    use document::actions::split_line;
    let (d, ids) = doc(&["z = x*y", "    contour 5"]);
    let out = split_line(&d, ids[1], 7);
    assert!(out.messages.is_empty());
    assert_eq!(texts(&out.doc), ["z = x*y", "    contour", "     5"], "the new line keeps the indent");
    assert_eq!(
        texts(&split_line(&d, ids[0], 7).doc),
        ["z = x*y", "", "    contour 5"],
        "at the end: an empty line"
    );
    assert_eq!(texts(&split_line(&d, ids[0], 99).doc)[1], "", "past the end is the end");
    // the cursor counts characters, not bytes
    let (d, ids) = doc(&["y = x → 1"]);
    assert_eq!(texts(&split_line(&d, ids[0], 7).doc), ["y = x →", " 1"]);
}

#[test]
fn backspace_at_the_start_joins_a_line_onto_the_one_above() {
    use document::actions::join_with_previous;
    let (d, ids) = doc(&["z = x*y", "plot y = x", "    contour"]);
    let out = join_with_previous(&d, ids[1]);
    assert_eq!(out.value, Some((ids[0], 7)), "the cursor goes where the lines met");
    assert_eq!(texts(&out.doc), ["z = x*yplot y = x", "    contour"], "only that line goes, not its block");
    assert_eq!(join_with_previous(&d, ids[0]).value, None, "the first line has nothing above");
}

#[test]
fn pasting_several_lines_makes_lines() {
    use document::actions::paste;
    let (d, ids) = doc(&["plot y = x", "a = 2"]);
    // pasted into the middle of line 1: what was after the cursor ends up after the paste
    let out = paste(&d, ids[0], 5, "z = x*y\r\n    contour 5\n\tplot");
    assert_eq!(texts(&out.doc), ["plot z = x*y", "    contour 5", "    ploty = x", "a = 2"]);
    let (caret_line, column) = out.value.unwrap();
    assert_eq!(out.doc.line(caret_line).unwrap().text, "ploty = x");
    assert_eq!(column, 4, "the cursor is at the end of what was pasted");
    // one line pasted: just text
    let out = paste(&d, ids[1], 0, "b");
    assert_eq!(texts(&out.doc)[1], "ba = 2");
}

#[test]
fn pasting_one_line_puts_the_cursor_after_it() {
    use document::actions::paste;
    let (d, ids) = doc(&["a = 2"]);
    let out = paste(&d, ids[0], 4, "1 +");
    assert_eq!(texts(&out.doc), ["a = 1 +2"]);
    assert_eq!(out.value, Some((ids[0], 7)));
}

/// A line split into several keeps its id for the first; the others get new ids, and the
/// next line added gets one past them (never reused).
#[test]
fn split_lines_get_fresh_ids() {
    use document::actions::paste;
    let (d, ids) = doc(&["a = 2", "b = 3"]);
    let out = paste(&d, ids[0], 5, "\nc = 4\nd = 5");
    let all: Vec<ObjectId> = out.doc.entries().iter().map(|e| e.id).collect();
    assert_eq!(all.len(), 4);
    assert_eq!(all[0], ids[0]);
    assert_eq!(all[3], ids[1]);
    let after = insert_line(&out.doc, usize::MAX, 0, "e = 6");
    let mut every: Vec<ObjectId> = after.doc.entries().iter().map(|e| e.id).collect();
    every.sort();
    every.dedup();
    assert_eq!(every.len(), 5, "{every:?}");
    assert!(ids.iter().all(|id| *id < after.value), "new ids come after the old");
    assert!(all.iter().all(|id| *id < after.value), "and after the split's");
}

#[test]
fn an_indented_line_belongs_to_the_row_above_it() {
    let (d, ids) = doc(&["z = x*y", "    plot", "y = x", "", "    plot"]);
    assert_eq!(d.row_of(ids[1]), Some(ids[0]));
    assert_eq!(d.row_of(ids[4]), Some(ids[2]), "a blank line doesn't end a block");
    assert_eq!(d.block(ids[2]), [ids[4]]);
}

/// A tangent dragged to where its surface has none is refused with the line's own error.
#[test]
fn a_tangent_dragged_off_its_surface_says_why() {
    let (d, ids) = doc(&["z = sqrt(x) + y", "    tangent at (1, 2)"]);
    let out = move_tangent_point(&d, ids[1], &[-1.0, 2.0]);
    let errors = errors(&out);
    assert_eq!(errors.len(), 1);
    assert_ne!(errors[0], "That plot no longer exists.");
    assert_eq!(out.doc, d);
}

/// A restricted plot that doesn't read is refused with the line's own error.
#[test]
fn a_restricted_plot_that_doesnt_read_says_why() {
    let out = commands::run(&Document::default(), "plot y = q*x {0 <= x <= 2}");
    let errors = errors(&out);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].starts_with("Can't plot 'plot y = q*x {0 <= x <= 2}': "), "{}", errors[0]);
}

/// A curve's tangent point is written as typed: `at 2` stays bare, `at (2)` keeps its
/// parentheses.
#[test]
fn editing_a_curves_tangent_keeps_how_its_point_is_written() {
    let (d, ids) = doc(&["y = x^2", "    tangent at 1"]);
    let out = edit_plot(&d, ids[1], "y = x^3 at 2");
    assert_eq!(errors(&out), Vec::<String>::new());
    assert_eq!(texts(&out.doc), ["y = x^3", "    tangent at 2"]);
    let out = edit_plot(&d, ids[1], "y = x^3 at (2)");
    assert_eq!(texts(&out.doc), ["y = x^3", "    tangent at (2)"]);
}
