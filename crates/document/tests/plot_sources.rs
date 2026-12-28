//! What the plot constructors for fields, vectors, points and matrices refuse, and the
//! subplot menu's words (src/plot/systems.rs, shaped_plot.rs, matrix_plot.rs, subplots.rs).

use document::actions::Subplot;
use document::reading::{Item, Line, read};
use document::{MatrixView, Plot, PlotKind};
use mathcore::{Definitions, parse_ode_with, plane_field, vector_field};

const RED: [f32; 3] = [1.0, 0.0, 0.0];

/// The definitions of lines like `A = [[1, 2], [3, 4]]`.
fn defs_of(texts: &[&str]) -> Definitions {
    let lines: Vec<Line> = texts.iter().map(|t| Line::new(0, *t, RED)).collect();
    read(&lines).resolved().clone()
}

fn err<T>(result: Result<T, mathcore::MathError>) -> String {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.message,
    }
}

#[test]
fn a_fields_plot_is_arrows_or_slopes_only() {
    let defs = Definitions::default();
    let system = parse_ode_with("x' = y, y' = -x", &defs).expect("parses");
    let field = || plane_field(&system, false).expect("a field");
    let message = err(Plot::field(field(), RED, PlotKind::Curve));
    assert_eq!(message, "'x' = y, y' = -x' is a differential equation's field; it can't be drawn as a curve");
    let slopes = Plot::field(field(), RED, PlotKind::Slopes).expect("fits");
    assert_eq!(slopes.kind(), PlotKind::Slopes);
    assert!(slopes.field_of().is_some() && slopes.vector_of().is_none() && slopes.particles_of().is_none());
}

#[test]
fn vector_arrows_check_their_density() {
    let defs = defs_of(&["F(x, y) = (-y, x)"]);
    let field = || vector_field("F", &defs).expect("a field");
    for bad in [0, 1, 10_000] {
        let message = err(Plot::vector_arrows(field(), false, Some(bad), RED));
        assert!(message.starts_with("density is a whole number from "), "{bad}: {message}");
    }
    let plot = Plot::vector_arrows(field(), true, Some(8), RED).expect("fits");
    assert_eq!(plot.vector_of().map(|v| v.density), Some(Some(8)));
    assert_eq!(plot.kind(), PlotKind::Arrows { normed: true });
}

#[test]
fn a_named_point_must_exist_and_be_drawn_as_a_dot_or_arrow() {
    let defs = defs_of(&["P = (1, 2)", "v = (3, 4)", "u = vector(3, 4)", "a = 2"]);
    let message = err(Plot::shaped("P", PlotKind::Point, Some("v"), &defs, RED));
    assert_eq!(message, "only an arrow has a from");
    let message = err(Plot::shaped("Q", PlotKind::Point, None, &defs, RED));
    assert!(message.starts_with("Q isn't a point or a vector: define it first"), "{message}");
    let message = err(Plot::shaped("a", PlotKind::Point, None, &defs, RED));
    assert!(message.contains("a isn't a point or a vector"), "{message}");
    let message = err(Plot::shaped("P", PlotKind::Surface { colormap: false }, None, &defs, RED));
    assert!(message.contains("it can be drawn as a dot or an arrow"), "{message}");
    // an arrow from a point sits at that point; a dot drops the from
    let arrow = Plot::shaped("v", PlotKind::Arrow, Some("P"), &defs, RED).expect("fits");
    assert_eq!(arrow.shaped_of().map(|d| d.tail()), Some([1.0, 2.0, 0.0]));
    assert_eq!(arrow.shaped_of().map(|d| d.tip()), Some([3.0, 4.0, 0.0]), "a point is the arrow's tip");
    // a vector is added to its tail
    let moved = Plot::shaped("u", PlotKind::Arrow, Some("P"), &defs, RED).expect("fits");
    assert_eq!(moved.shaped_of().map(|d| d.tip()), Some([4.0, 6.0, 0.0]));
    assert_eq!(arrow.position(), None, "an arrow isn't a dot");
    let dot = arrow.with_kind(PlotKind::Point).expect("fits");
    assert_eq!(dot.position(), Some([3.0, 4.0, 0.0]));
    assert_eq!(dot.dot_position(), dot.position());
    assert!(dot.shaped_of().is_some_and(|d| d.from.is_none()), "a dot has no from");
}

#[test]
fn a_vector_dot_is_at_its_tip_and_cannot_be_dragged() {
    let defs = defs_of(&["v = vector(3, 4)"]);
    let dot = Plot::shaped("v", PlotKind::Point, None, &defs, RED).expect("fits");
    assert_eq!(dot.position(), None);
    assert_eq!(dot.dot_position(), Some([3.0, 4.0, 0.0]));
}

#[test]
fn a_matrix_must_exist_be_square_and_have_its_line() {
    let defs = defs_of(&[
        "A = [[1, 2], [3, 4]]",
        "R = [[1, 2, 3], [4, 5, 6]]",
        "T = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]",
        "s = 0.5",
        "w = (1, 2)",
        "B = [[a, 0], [0, 1]]",
    ]);
    let matrix =
        |name: &str, kind: PlotKind, slider: Option<&str>| Plot::matrix(name, kind, slider, &defs, RED);
    let message = err(matrix("Z", PlotKind::Grid, None));
    assert!(message.starts_with("Z isn't a matrix: define it first"), "{message}");
    let message = err(matrix("w", PlotKind::Grid, None));
    assert!(message.contains("w isn't a matrix"), "{message}");
    let message = err(matrix("R", PlotKind::Grid, None));
    assert!(message.contains("a matrix is drawn as a transformation"), "{message}");
    assert_eq!(err(matrix("A", PlotKind::Morph, None)), "morph needs its constant: morph s");
    let message = err(matrix("A", PlotKind::Morph, Some("q")));
    assert!(message.starts_with("q isn't a constant with a number in it"), "{message}");
    let message = err(matrix("A", PlotKind::Curve, None));
    assert_eq!(message, "A is a matrix: draw it with plot, morph s or eigen");
    assert!(matrix("B", PlotKind::Grid, None).is_err(), "entries that aren't numbers");

    // a 2x2 matrix moves the plane; morph at s = 0.5 is halfway to the identity
    let grid = matrix("A", PlotKind::Grid, None).expect("fits");
    let draw = grid.matrix_of().expect("a matrix");
    assert!(draw.is_plane() && draw.note.is_none());
    assert_eq!(draw.moved_by(), Some([[1.0, 2.0], [3.0, 4.0]]));
    let morph = matrix("A", PlotKind::Morph, Some("s")).expect("fits");
    let draw = morph.matrix_of().expect("a matrix");
    assert!(matches!(&draw.view, MatrixView::Morph { slider, t } if slider == "s" && *t == 0.5));
    assert_eq!(draw.moved_by(), Some([[1.0, 1.0], [1.5, 2.5]]));
    let eigen = matrix("A", PlotKind::Eigen, None).expect("fits");
    assert_eq!(eigen.matrix_of().and_then(|d| d.moved_by()), None, "eigen lines move nothing");

    // 3x3 isn't drawn yet: it says so, and moves nothing in the plane
    let space = matrix("T", PlotKind::Grid, None).expect("fits");
    let draw = space.matrix_of().expect("a matrix");
    assert!(!draw.is_plane());
    assert_eq!(draw.moved_by(), None);
    assert!(draw.note.as_deref().is_some_and(|n| n.starts_with("T is 3×3")), "{:?}", draw.note);
    let space_eigen = matrix("T", PlotKind::Eigen, None).expect("fits");
    assert!(
        matches!(&space_eigen.matrix_of().expect("a matrix").view, MatrixView::Eigen { lines } if lines.is_empty())
    );
}

#[test]
fn the_subplot_menu_words_are_the_names_of_the_lines() {
    let names: Vec<&str> = Subplot::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(
        names,
        [
            "plot",
            "contour",
            "gradient",
            "tangent",
            "hessdet",
            "critical points",
            "extrema",
            "from",
            "arrows",
            "slopes",
            "particles",
            "dot",
            "arrow",
            "morph",
            "eigen",
            "equilibria",
            "eigenvectors",
            "separatrices",
            "dots"
        ]
    );
}

#[test]
fn reading_a_plot_item_gives_the_same_plot() {
    // `Item::Plot` holds the plot a line draws; a line that isn't one holds none
    let lines = [Line::new(0, "plot y = x^2", RED), Line::new(0, "a = 2", RED)];
    let reading = read(&lines);
    let items: Vec<bool> = reading.lines().iter().map(|r| matches!(r.item, Item::Plot(_))).collect();
    assert_eq!(items, [true, false]);
}

#[test]
fn an_arrow_from_something_that_isnt_a_point_is_refused() {
    let defs = defs_of(&["v = vector(3, 4)"]);
    let message = err(Plot::shaped("v", PlotKind::Arrow, Some("(ln(0), 1)"), &defs, RED));
    assert!(message.starts_with("arrow from needs a point"), "{message}");
}
