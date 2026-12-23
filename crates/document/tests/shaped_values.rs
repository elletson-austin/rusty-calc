//! Step 9c: points and vectors in the document (docs/design/vectors-matrices.md): a name holds
//! one, `dot` and `arrow [from Q]` lines draw it, a named point drags (R2), `show` prints it,
//! the display column writes it.

use document::actions::{Subplot, add_subplot, insert_line, move_point, slide, subplot_choices};
use document::display::{Display, Worked, Written};
use document::reading::{Item, Line, LineReading, read};
use document::vector_rows::show;
use document::{Document, ObjectId, PlotKind, commands};

fn readings(texts: &[&str]) -> Vec<LineReading> {
    let lines: Vec<Line> = texts
        .iter()
        .map(|t| {
            let trimmed = t.trim_start_matches(' ');
            Line::new(((t.len() - trimmed.len()) / 4) as u8, trimmed, [1.0, 0.0, 0.0])
        })
        .collect();
    read(&lines).lines().to_vec()
}

fn doc(texts: &[&str]) -> (Document, Vec<ObjectId>) {
    texts.iter().fold((Document::default(), Vec::new()), |(doc, mut ids), text| {
        let trimmed = text.trim_start_matches(' ');
        let out = insert_line(&doc, usize::MAX, ((text.len() - trimmed.len()) / 4) as u8, trimmed);
        ids.push(out.value);
        (out.doc, ids)
    })
}

fn plot_of(r: &LineReading) -> &document::Plot {
    match &r.item {
        Item::Plot(plot) => plot,
        other => panic!("not a plot: {other:?}"),
    }
}

#[test]
fn a_definition_holds_a_point_or_a_vector() {
    let r = readings(&["P = (2, 1)", "v = vector(2, 1)", "w = 2*ihat + jhat", "Q = P + v"]);
    for (i, item) in r.iter().enumerate() {
        assert!(matches!(item.item, Item::Definition(_)), "line {}: {:?}", i + 1, item.item);
    }
}

#[test]
fn a_bad_value_is_an_error_on_its_line_and_its_users() {
    let r = readings(&["P = (1, 2, 3, 4)", "Q = P + ihat", "R = (1, 2) * (3, 4)", "S = [1, 2, 3]"]);
    assert!(matches!(&r[0].item, Item::Error(m) if m.contains("2 or 3 coordinates")), "{:?}", r[0].item);
    assert!(matches!(&r[1].item, Item::Error(m) if m.contains("error")), "{:?}", r[1].item);
    assert!(matches!(&r[2].item, Item::Error(m) if m.contains("dot")), "{:?}", r[2].item);
    assert!(matches!(&r[3].item, Item::Error(m) if m.contains("[[1, 2, 3]]")), "{:?}", r[3].item);
}

#[test]
fn dot_and_arrow_lines_draw_a_named_value() {
    let r = readings(&[
        "P = (2, 1)",
        "    dot",
        "    arrow",
        "v = vector(1, 2)",
        "    arrow from P",
        "    dot",
        "    plot",
        "Q = (3, 3)",
        "    plot",
    ]);
    let dot = plot_of(&r[1]);
    assert_eq!((dot.kind(), dot.position(), dot.text()), (PlotKind::Point, Some([2.0, 1.0, 0.0]), "P"));
    let arrow = plot_of(&r[2]);
    assert_eq!(arrow.kind(), PlotKind::Arrow);
    let draw = arrow.shaped_of().unwrap();
    assert_eq!((draw.tail(), draw.tip()), ([0.0; 3], [2.0, 1.0, 0.0]));
    // a vector from P: its tip is P + v
    let from = plot_of(&r[4]).shaped_of().unwrap();
    assert_eq!((from.tail(), from.tip()), ([2.0, 1.0, 0.0], [3.0, 3.0, 0.0]));
    assert_eq!(plot_of(&r[4]).label(), "arrow v from P");
    // a vector's dot is at its tip and can't be dragged
    let vector_dot = plot_of(&r[5]);
    assert_eq!((vector_dot.dot_position(), vector_dot.position()), (Some([1.0, 2.0, 0.0]), None));
    // a plain `plot` is the default: a vector draws as an arrow, a point as a dot
    assert_eq!(plot_of(&r[6]).kind(), PlotKind::Arrow);
    assert_eq!(plot_of(&r[8]).kind(), PlotKind::Point);
}

#[test]
fn arrow_from_a_written_point_and_its_mistakes() {
    let r =
        readings(&["P = (2, 1)", "    arrow from (1, 1)", "    arrow from 3", "    arrow from", "    dot 2"]);
    let from = plot_of(&r[1]).shaped_of().unwrap();
    assert_eq!(from.tail(), [1.0, 1.0, 0.0]);
    assert!(matches!(&r[2].item, Item::Error(m) if m.contains("point")), "{:?}", r[2].item);
    assert!(matches!(&r[3].item, Item::Error(m) if m.contains("Usage")), "{:?}", r[3].item);
    assert!(matches!(&r[4].item, Item::Error(m) if m.contains("Usage")), "{:?}", r[4].item);
}

#[test]
fn the_wrong_line_under_a_value_or_the_wrong_value_under_a_line() {
    let r = readings(&["P = (2, 1)", "    contour", "    arrows", "z = x^2", "    dot", "    plot"]);
    assert!(
        matches!(&r[1].item, Item::Error(m) if m.ends_with("P is ℝ² (line 1). It draws as: dot, arrow [from Q]")),
        "{:?}",
        r[1].item
    );
    assert!(
        matches!(&r[2].item, Item::Error(m) if m.ends_with("P is ℝ² (line 1). It draws as: dot, arrow [from Q]")),
        "{:?}",
        r[2].item
    );
    assert!(
        matches!(&r[4].item, Item::Error(m) if m.contains("draws a point or a vector")),
        "{:?}",
        r[4].item
    );
}

#[test]
fn a_drawing_follows_the_definition_and_its_constants() {
    let (d, ids) = doc(&["a = 1", "P = (a, 2)", "    dot", "Q = P + vector(1, 1)", "    dot"]);
    assert_eq!(d.plot(ids[2]).unwrap().position(), Some([1.0, 2.0, 0.0]));
    assert_eq!(d.plot(ids[4]).unwrap().position(), Some([2.0, 3.0, 0.0]));
    let slid = slide(&d, ids[0], 4.0).doc;
    assert_eq!(slid.plot(ids[2]).unwrap().position(), Some([4.0, 2.0, 0.0]));
    assert_eq!(slid.plot(ids[4]).unwrap().position(), Some([5.0, 3.0, 0.0]));
}

#[test]
fn the_plus_menu_offers_dot_and_arrow_under_a_point() {
    let (d, ids) = doc(&["P = (2, 1)", "f(x) = x^2", "F(x, y) = (x, y)"]);
    let choices = subplot_choices(&d, ids[0]);
    assert!(choices.contains(&Subplot::Dot) && choices.contains(&Subplot::Arrow), "{choices:?}");
    assert!(!choices.contains(&Subplot::Contour) && !choices.contains(&Subplot::Arrows), "{choices:?}");
    let added = add_subplot(&d, ids[0], Subplot::Arrow, [document::DEFAULT_RANGE; 3]);
    let id = added.value.expect("an arrow line");
    assert_eq!(added.doc.line(id).unwrap().text, "arrow");
    assert_eq!(added.doc.plot(id).unwrap().kind(), PlotKind::Arrow);
    // a function's menu has neither
    let choices = subplot_choices(&d, ids[1]);
    assert!(!choices.contains(&Subplot::Dot) && !choices.contains(&Subplot::Arrow), "{choices:?}");
    let choices = subplot_choices(&d, ids[2]);
    assert!(!choices.contains(&Subplot::Dot) && choices.contains(&Subplot::Arrows), "{choices:?}");
}

#[test]
fn dragging_a_named_point_rewrites_its_definition() {
    let (d, ids) = doc(&["P = (2, 1)", "    dot", "Q = P + ihat", "    dot"]);
    let moved = move_point(&d, ids[1], [3.5, -1.0, 0.0]);
    assert!(moved.messages.iter().all(|m| m.level != document::Level::Error), "{:?}", moved.messages);
    assert_eq!(moved.doc.line(ids[0]).unwrap().text, "P = (3.5, -1)");
    assert_eq!(moved.doc.plot(ids[1]).unwrap().position(), Some([3.5, -1.0, 0.0]));
    // everything at P follows
    assert_eq!(moved.doc.plot(ids[3]).unwrap().dot_position(), Some([4.5, -1.0, 0.0]));
    // a point defined from others can't be dragged, and nothing changes
    let refused = move_point(&d, ids[3], [0.0, 0.0, 0.0]);
    assert!(refused.messages.iter().any(|m| m.level == document::Level::Error), "{:?}", refused.messages);
    assert_eq!(refused.doc.line(ids[2]).unwrap().text, "Q = P + ihat");
}

#[test]
fn dragging_a_point_written_with_a_constant_slides_it() {
    let (d, ids) = doc(&["a = 1", "P = (a, 2)", "    dot"]);
    let moved = move_point(&d, ids[2], [3.0, 5.0, 0.0]);
    assert_eq!(moved.doc.line(ids[0]).unwrap().text, "a = 3");
    assert_eq!(moved.doc.line(ids[1]).unwrap().text, "P = (a, 5)");
}

#[test]
fn a_vectors_dot_is_not_draggable() {
    let (d, ids) = doc(&["v = vector(2, 1)", "    dot"]);
    let moved = move_point(&d, ids[1], [3.0, 3.0, 0.0]);
    assert!(moved.messages.iter().any(|m| m.level == document::Level::Error), "{:?}", moved.messages);
}

#[test]
fn show_prints_a_point_as_a_tuple_and_a_vector_as_vector() {
    let (d, _) = doc(&["P = (2, 1)", "v = vector(1, 3)", "a = 2"]);
    assert_eq!(show(&d, "P + v").value.as_deref(), Some("(3, 4)"));
    assert_eq!(show(&d, "2*v").value.as_deref(), Some("vector(2, 6)"));
    assert_eq!(show(&d, "vector(P) - v").value.as_deref(), Some("vector(1, -2)"));
    assert_eq!(show(&d, "ihat + 2*khat").value.as_deref(), Some("vector(1, 0, 2)"));
    assert_eq!(show(&d, "dot(v, v)").value.as_deref(), Some("10"));
    assert_eq!(show(&d, "norm(P)").value.as_deref(), Some("2.236067977"));
    assert_eq!(show(&d, "P.x + P.y").value.as_deref(), Some("3"));
    assert_eq!(show(&d, "cross(ihat, jhat)").value.as_deref(), Some("vector(0, 0, 1)"));
    assert_eq!(show(&d, "a*P").value.as_deref(), Some("(4, 2)"));
    assert!(show(&d, "P + 1").value.is_none());
}

#[test]
fn a_bare_row_of_a_value_draws_nothing() {
    let r = readings(&["P = (2, 1)", "P + vector(1, 1)", "plot (1, 2)"]);
    assert!(matches!(r[1].item, Item::Function(_)), "{:?}", r[1].item);
    // a written point is still the point plot it always was
    assert_eq!(plot_of(&r[2]).kind(), PlotKind::Point);
}

fn shown(texts: &[&str], row: usize) -> document::display::Shown {
    let (d, ids) = doc(texts);
    match d.display_of(ids[row]) {
        Some(Display::Shown(shown)) => shown.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_display_writes_a_vector_as_a_column_and_a_point_as_a_tuple() {
    let point = shown(&["P = (2, 1)"], 0);
    assert!(matches!(&point.written[1], Written::Tuple(parts) if parts.len() == 2), "{:?}", point.written);
    assert_eq!(point.result, None);
    assert!(point.vectors.is_empty());

    let vector = shown(&["v = vector(2, 1)"], 0);
    assert!(matches!(&vector.written[1], Written::Column(parts) if parts.len() == 2), "{:?}", vector.written);
    assert!(vector.vectors.contains("v"), "a vector is written v⃗");

    // worked out: the value follows as a result
    let sum = shown(&["P = (2, 1)", "v = vector(2, 1)", "Q = P + v", "w = 2*ihat + jhat"], 2);
    assert!(matches!(&sum.result, Some(Worked::Tuple(parts)) if parts.len() == 2), "{:?}", sum.result);
    let hats = shown(&["w = 2*ihat + jhat"], 0);
    assert!(matches!(&hats.result, Some(Worked::Column(parts)) if parts.len() == 2), "{:?}", hats.result);
    assert!(hats.vectors.contains("w"));
}

/// `plot P + v` and `plot w` with w named draw the value; an arrow's legend label says where
/// it starts.
#[test]
fn a_point_plus_a_vector_plots_and_an_arrow_says_where_from() {
    let r = readings(&[
        "P = (1, 2)",
        "v = vector(1, 1)",
        "w = P + v",
        "    plot",
        "    arrow from (0, 1)",
        "v + v",
        "    arrow from w",
    ]);
    assert_eq!((plot_of(&r[3]).kind(), plot_of(&r[3]).label().as_str()), (PlotKind::Point, "w"));
    assert_eq!(plot_of(&r[4]).label(), "arrow w from (0, 1)");
    assert_eq!(plot_of(&r[6]).label(), "arrow v + v from w");
    let mut doc = Document::default();
    for line in ["P = (1, 2)", "v = vector(1, 1)"] {
        doc = commands::run(&doc, line).doc;
    }
    let message = commands::run(&doc, "plot P + v").messages.pop().map(|m| m.text);
    assert_eq!(message.as_deref(), Some("Plotted P + v (point)"));
}
