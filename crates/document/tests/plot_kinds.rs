//! `Plot` itself (src/plot.rs): kind names and costs, what each constructor refuses, and how
//! `with_kind`, `with_text`, `with_restriction` and `label` treat every source of a plot.

use document::reading::{Item, Line, read};
use document::{CONTOUR_SAMPLES, CURVE_SAMPLES, FIELD_SAMPLES, Plot, PlotKind, SURFACE_SAMPLES};
use mathcore::{Definitions, parse_equation, parse_hessdet_with, parse_tangent_with};

const RED: [f32; 3] = [1.0, 0.0, 0.0];

/// Every plot the lines draw, in order, with the definitions they were read against.
fn plots(texts: &[&str]) -> (Vec<Plot>, Definitions) {
    let lines: Vec<Line> = texts
        .iter()
        .map(|t| {
            let trimmed = t.trim_start_matches(' ');
            Line::new(((t.len() - trimmed.len()) / 4) as u8, trimmed, RED)
        })
        .collect();
    let reading = read(&lines);
    let found = reading
        .lines()
        .iter()
        .filter_map(|r| if let Item::Plot(plot) = &r.item { Some(Plot::clone(plot)) } else { None })
        .collect();
    (found, reading.resolved().clone())
}

fn one(texts: &[&str]) -> (Plot, Definitions) {
    let (mut found, defs) = plots(texts);
    assert_eq!(found.len(), 1, "{texts:?}");
    (found.remove(0), defs)
}

fn err<T>(result: Result<T, mathcore::MathError>) -> String {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.message,
    }
}

#[test]
fn kind_names_match_the_list_and_costs_follow_the_samples() {
    let kinds = [
        PlotKind::Curve,
        PlotKind::Surface { colormap: false },
        PlotKind::Contour { interval: None, bold: None },
        PlotKind::Parametric,
        PlotKind::Point,
        PlotKind::Critical,
        PlotKind::Extrema,
        PlotKind::Solution,
        PlotKind::Arrows { normed: false },
        PlotKind::Slopes,
        PlotKind::Particles,
        PlotKind::Arrow,
        PlotKind::Grid,
        PlotKind::Morph,
        PlotKind::Eigen,
        PlotKind::Equilibria,
        PlotKind::Eigenvectors,
        PlotKind::Separatrices,
        PlotKind::Roots,
    ];
    let names: Vec<&str> = kinds.iter().map(PlotKind::name).collect();
    assert_eq!(names, PlotKind::NAMES);
    // a plot's names: its kind's, or its operation's (R3d)
    assert_eq!(Plot::NAMES[..PlotKind::NAMES.len()], PlotKind::NAMES);
    assert_eq!(Plot::NAMES[PlotKind::NAMES.len()..], ["hessdet", "gradient", "tangent"]);
    assert_eq!(PlotKind::Curve.points(), 2 * CURVE_SAMPLES - 1);
    assert_eq!(PlotKind::Parametric.points(), 2 * CURVE_SAMPLES - 1);
    assert_eq!(PlotKind::Surface { colormap: true }.points(), SURFACE_SAMPLES * SURFACE_SAMPLES);
    assert_eq!(PlotKind::Contour { interval: None, bold: None }.points(), CONTOUR_SAMPLES * CONTOUR_SAMPLES);
    assert_eq!(PlotKind::Slopes.points(), FIELD_SAMPLES * FIELD_SAMPLES);
    assert_eq!(PlotKind::Arrows { normed: true }.points(), FIELD_SAMPLES * FIELD_SAMPLES);
    for flat in [PlotKind::Point, PlotKind::Arrow, PlotKind::Grid, PlotKind::Morph, PlotKind::Eigen] {
        assert_eq!(flat.points(), 1, "{}", flat.name());
    }
    // stepped on the GPU, or checked by its own search
    assert_eq!(PlotKind::Particles.points(), 0);
    assert_eq!(PlotKind::Critical.points(), 0);
    assert_eq!(PlotKind::Extrema.points(), 0);
    assert_eq!(PlotKind::Equilibria.points(), 0);
    assert_eq!(PlotKind::Eigenvectors.points(), 0);
    assert_eq!(PlotKind::Separatrices.points(), 0);
    assert_eq!(PlotKind::Roots.points(), 0);
    assert!(PlotKind::Solution.points() > 0);
}

#[test]
fn an_equation_is_refused_by_the_kinds_made_from_other_things() {
    let eq = || parse_equation("z = x*y").expect("parses");
    let message = err(Plot::new(eq(), RED, PlotKind::Parametric));
    assert!(message.contains("A parametric curve is a list like (cos(t), sin(t))"), "{message}");
    // the input count is checked against the kind
    let message = err(Plot::new(eq(), RED, PlotKind::Curve));
    assert!(message.contains("A curve needs 0 or 1 input variable(s)"), "{message}");
    // a gradient is ∇f's arrows (R3d2), of a graph over two inputs
    let message = err(Plot::gradient(parse_equation("y = x").expect("parses"), false, RED));
    assert!(message.contains("A gradient needs 2 input variable(s)"), "{message}");
    let message = err(Plot::new(eq(), RED, PlotKind::Arrows { normed: false }));
    assert!(message.contains("gradient z = x*y draws"), "{message}");
    // a point is a list with no t
    let defs = Definitions::default();
    let curve = mathcore::parse_parametric_with("(cos(t), sin(t))", &defs).expect("parses");
    let message = err(Plot::point(curve, RED));
    assert!(message.contains("depends on t: it's a curve, not a point"), "{message}");
}

#[test]
fn from_text_and_graph_choose_by_what_was_typed() {
    let defs = Definitions::default();
    let kind = |text: &str| Plot::from_text(text, &defs, RED).expect("plots").kind();
    assert_eq!(kind("(cos(t), sin(t))"), PlotKind::Parametric);
    assert_eq!(kind("(1, 2, 3)"), PlotKind::Point);
    assert_eq!(kind("y = x^2"), PlotKind::Curve);
    assert_eq!(kind("z = x*y"), PlotKind::Surface { colormap: false });
    let curve = Plot::from_text("(cos(t), sin(t))", &defs, RED).expect("plots");
    assert!(curve.parametric_curve().is_some());
    assert!(curve.equation().is_none() && curve.tangent_plane().is_none() && curve.hessdet_of().is_none());
    assert_eq!(curve.position(), None);
}

#[test]
fn with_kind_keeps_or_refuses_by_source() {
    let defs = Definitions::default();
    // a parametric curve: itself, or a point when it has no t; nothing else
    let curve = Plot::from_text("(cos(t), sin(t))", &defs, RED).expect("plots");
    assert_eq!(curve.with_kind(PlotKind::Parametric).expect("same").kind(), PlotKind::Parametric);
    let message = err(curve.with_kind(PlotKind::Point));
    assert!(message.contains("depends on t"), "{message}");
    let message = err(curve.with_kind(PlotKind::Curve));
    assert_eq!(message, "'(cos(t), sin(t))' is a parametric curve; it can't be drawn as a curve");
    let point = Plot::from_text("(1, 2)", &defs, RED).expect("plots");
    assert_eq!(point.with_kind(PlotKind::Point).expect("same").position(), Some([1.0, 2.0, 0.0]));

    // a tangent plane
    let tangent =
        Plot::tangent(parse_tangent_with("z = x*y at (1, 2)", &defs).expect("parses"), RED).expect("plots");
    // drawn as a surface (R3d3): the plane, its whole self, the function it draws
    assert_eq!(tangent.kind(), PlotKind::Surface { colormap: false });
    assert_eq!(tangent.with_kind(tangent.kind()).expect("same").text(), tangent.text());
    assert_eq!(tangent.function().map(|f| f.text.as_str()), Some("z = 2 + 2*(x - 1) + (y - 2)"));
    let message = err(tangent.with_kind(PlotKind::Curve));
    assert!(message.ends_with("is a tangent; it can't be drawn as a curve"), "{message}");
    assert!(tangent.tangent_plane().is_some());

    // a hessdet: new levels only (its D drawn as a contour, R3d)
    let hessdet =
        Plot::hessdet(parse_hessdet_with("z = x^3 - 3*x*y^2", &defs).expect("parses"), RED, None, None)
            .expect("plots");
    let every2 = hessdet.with_kind(PlotKind::Contour { interval: Some(2.0), bold: Some(0.0) }).expect("fits");
    assert_eq!(every2.kind(), PlotKind::Contour { interval: Some(2.0), bold: Some(0.0) });
    assert_eq!((every2.name(), every2.label().as_str()), ("hessdet", "hessdet z = x^3 - 3*x*y^2"));
    let message = err(hessdet.with_kind(PlotKind::Surface { colormap: false }));
    assert!(message.ends_with("is a hessdet; it can't be drawn as a surface"), "{message}");
    let message = err(hessdet.with_kind(PlotKind::Contour { interval: Some(-1.0), bold: None }));
    assert!(message.contains("The contour interval must be positive"), "{message}");

    // an equation: any kind it fits; the contour interval is checked
    let curve = Plot::from_text("y = x^2", &defs, RED).expect("plots");
    assert_eq!(curve.with_kind(PlotKind::Curve).expect("same").kind(), PlotKind::Curve);
    let message = err(curve.with_kind(PlotKind::Contour { interval: None, bold: None }));
    assert!(message.contains("A contour needs 2 input variable(s)"), "{message}");
    let surface = Plot::from_text("z = x*y", &defs, RED).expect("plots");
    let message = err(surface.with_kind(PlotKind::Contour { interval: Some(0.0), bold: None }));
    assert!(message.contains("must be positive"), "{message}");
    let message = err(surface.with_kind(PlotKind::Contour { interval: Some(f64::NAN), bold: None }));
    assert!(message.contains("must be positive"), "{message}");
}

#[test]
fn with_kind_on_systems_vectors_matrices_and_particles() {
    // a solution: itself only
    let (solution, _) = one(&["x' = y, y' = -x", "    from (1, 0)"]);
    assert_eq!(solution.kind(), PlotKind::Solution);
    assert_eq!(solution.with_kind(PlotKind::Solution).expect("same").kind(), PlotKind::Solution);
    let message = err(solution.with_kind(PlotKind::Slopes));
    assert!(message.ends_with("is a differential equation; it can't be drawn as a slopes"), "{message}");
    assert!(solution.solution_of().is_some());

    // a field: arrows or slopes, not a curve
    let (field, _) = one(&["x' = y, y' = -x", "    arrows"]);
    assert_eq!(field.with_kind(PlotKind::Slopes).expect("fits").kind(), PlotKind::Slopes);
    assert_eq!(
        field.with_kind(PlotKind::Arrows { normed: true }).expect("fits").label(),
        "x' = y, y' = -x arrows normed"
    );
    assert!(field.with_kind(PlotKind::Curve).is_err());

    // a vector field's arrows
    let (arrows, _) = one(&["F(x, y) = (-y, x)", "    arrows"]);
    let normed = arrows.with_kind(PlotKind::Arrows { normed: true }).expect("fits");
    assert_eq!(normed.kind(), PlotKind::Arrows { normed: true });
    let message = err(arrows.with_kind(PlotKind::Slopes));
    assert_eq!(message, "F is a vector field; it can only be drawn as arrows");
    assert_eq!(arrows.text(), "F");

    // particles: themselves only
    let (particles, _) = one(&["x' = y, y' = -x", "    particles 100"]);
    assert_eq!(particles.with_kind(PlotKind::Particles).expect("same"), particles);
    let message = err(particles.with_kind(PlotKind::Arrows { normed: false }));
    assert!(message.ends_with("they can't be drawn as a arrows"), "{message}");
    assert!(message.contains("differential equation's particles"), "{message}");

    // a matrix: the same kind only
    let (grid, _) = one(&["A = [[2, 1], [1, 3]]", "    plot"]);
    assert!(grid.matrix_of().is_some() && grid.shaped_of().is_none());
    assert_eq!(grid.with_kind(PlotKind::Grid).expect("same"), grid);
    let message = err(grid.with_kind(PlotKind::Eigen));
    assert_eq!(message, "A is a matrix; it can't be drawn as a eigen");

    // a named point: a dot or an arrow, and not a curve
    let (dot, _) = one(&["P = (1, 2)", "    dot"]);
    assert_eq!(dot.kind(), PlotKind::Point);
    assert_eq!(dot.with_kind(PlotKind::Arrow).expect("fits").kind(), PlotKind::Arrow);
    assert!(dot.with_kind(PlotKind::Curve).is_err());
    assert!(dot.shaped_of().is_some());
}

#[test]
fn with_text_rereads_the_text_for_each_kind() {
    let defs = Definitions::default();
    // a contour stays a contour, so it needs two inputs
    let (contour, _) = one(&["z = x*y", "    contour"]);
    let moved = contour.with_text("z = x + y", &defs).expect("fits");
    assert_eq!((moved.kind(), moved.text()), (contour.kind(), "z = x + y"));
    assert!(contour.with_text("y = x", &defs).is_err());
    // a gradient and a critical search too
    let (gradient, _) = one(&["z = x*y", "    gradient"]);
    assert_eq!(gradient.with_text("z = x^2 + y", &defs).expect("fits").label(), "gradient z = x^2 + y");
    // a curve becomes a surface by what is typed
    let curve = Plot::from_text("y = x", &defs, RED).expect("plots");
    assert_eq!(
        curve.with_text("z = x*y", &defs).expect("fits").kind(),
        PlotKind::Surface { colormap: false }
    );
    // a tangent plane stays one
    let tangent =
        Plot::tangent(parse_tangent_with("z = x*y at (1, 2)", &defs).expect("parses"), RED).expect("plots");
    let moved = tangent.with_text("z = x^2 + y at (0, 1)", &defs).expect("fits");
    assert_eq!(moved.kind(), PlotKind::Surface { colormap: false });
    assert_eq!(moved.name(), "tangent");
    assert_eq!(moved.label(), "tangent z = x^2 + y at (0, 1)");
    assert!(tangent.with_text("z = x*y", &defs).is_err(), "no point");
    // a hessdet keeps its levels, and stays a hessdet
    let hessdet = Plot::hessdet(
        parse_hessdet_with("z = x^3 - 3*x*y^2", &defs).expect("parses"),
        RED,
        Some(3.0),
        Some(0.0),
    )
    .expect("plots");
    let moved = hessdet.with_text("z = x^2 + y^2", &defs).expect("fits");
    assert_eq!(moved.kind(), PlotKind::Contour { interval: Some(3.0), bold: Some(0.0) });
    assert!(moved.hessdet_of().is_some());
    // a critical plot
    let (critical, _) = one(&["z = x^2 + y^2", "    critical points"]);
    assert_eq!(critical.with_text("z = x^2 - y^2", &defs).expect("fits").kind(), PlotKind::Critical);
}

#[test]
fn with_text_on_systems_keeps_their_start_and_options() {
    let defs = Definitions::default();
    let (solution, _) = one(&["x' = y, y' = -x", "    from (1, 0)"]);
    let again = solution.with_text("x' = -y, y' = x", &defs).expect("fits");
    assert_eq!(again.kind(), PlotKind::Solution);
    assert_eq!(again.text(), "x' = -y, y' = x");
    assert_eq!(again.solution_of().map(|s| s.text.clone()), solution.solution_of().map(|s| s.text.clone()));
    assert!(solution.with_text("not a system", &defs).is_err());

    let (field, _) = one(&["x' = y, y' = -x", "    arrows"]);
    let again = field.with_text("x' = -y, y' = x", &defs).expect("fits");
    assert_eq!(again.kind(), PlotKind::Arrows { normed: false });
    let (slopes, _) = one(&["y' = x - y", "    slopes"]);
    assert_eq!(slopes.with_text("y' = x", &defs).expect("fits").kind(), PlotKind::Slopes);

    let (particles, _) = one(&["x' = y, y' = -x", "    particles 100"]);
    let again = particles.with_text("x' = -y, y' = x", &defs).expect("fits");
    assert_eq!(again.particles_of().map(|p| p.options), particles.particles_of().map(|p| p.options));
    assert_eq!(again.particles_of().map(|p| p.options.count), Some(100));
}

#[test]
fn with_text_on_vectors_points_and_matrices_rereads_the_name() {
    let (arrows, defs) = plots_with_defs(&["F(x, y) = (-y, x)", "G(x, y) = (y, x)", "    arrows"]);
    let again = arrows.with_text("F", &defs).expect("fits");
    assert_eq!((again.kind(), again.text()), (PlotKind::Arrows { normed: false }, "F"));
    assert!(arrows.with_text("nope", &defs).is_err());

    let (dot, defs) = plots_with_defs(&["P = (1, 2)", "Q = (3, 4)", "    dot"]);
    assert_eq!(dot.with_text(" P ", &defs).expect("fits").text(), "P");
    let (arrow, defs) = plots_with_defs(&["P = (1, 2)", "v = (3, 4)", "    arrow from P"]);
    assert_eq!(arrow.kind(), PlotKind::Arrow);
    assert_eq!(arrow.with_text("v", &defs).expect("fits").label(), "arrow v from P");

    let (grid, defs) = plots_with_defs(&["A = [[2, 1], [1, 3]]", "B = [[1, 0], [0, 2]]", "    plot"]);
    assert_eq!(grid.with_text("B", &defs).expect("fits").text(), "B");
    let (morph, defs) =
        plots_with_defs(&["s = 0.5", "A = [[2, 1], [1, 3]]", "B = [[1, 0], [0, 2]]", "    morph s"]);
    assert_eq!(morph.with_text("B", &defs).expect("fits").label(), "morph B");
    let (eigen, _) = plots_with_defs(&["A = [[2, 1], [1, 3]]", "    eigen"]);
    assert_eq!(eigen.label(), "eigen A");
}

/// The last plot the lines draw, and the definitions.
fn plots_with_defs(texts: &[&str]) -> (Plot, Definitions) {
    let (mut found, defs) = plots(texts);
    (found.pop().expect("a plot"), defs)
}

#[test]
fn restrictions_are_refused_where_they_make_no_sense() {
    let defs = Definitions::default();
    let restriction = || mathcore::parse_restrictions("{x >= 0}", &Definitions::default()).expect("parses");
    let refused = |plot: &Plot| err(plot.with_restriction(restriction()));
    let curve = Plot::from_text("(cos(t), sin(t))", &defs, RED).expect("plots");
    assert_eq!(
        refused(&curve),
        "a parametric curve has its t range (for t from a to b); it can't be restricted"
    );
    assert_eq!(curve.restriction_vars(), None);
    let (solution, _) = one(&["x' = y, y' = -x", "    from (1, 0)"]);
    assert_eq!(refused(&solution), "a solution has its range (for t from a to b); it can't be restricted");
    let (field, _) = one(&["x' = y, y' = -x", "    arrows"]);
    assert_eq!(refused(&field), "a field fills the view; it can't be restricted");
    let (slopes, _) = one(&["y' = x - y", "    slopes"]);
    assert_eq!(refused(&slopes), "a field fills the view; it can't be restricted");
    let (particles, _) = one(&["x' = y, y' = -x", "    particles 100"]);
    assert_eq!(refused(&particles), "particles fill the box; it can't be restricted");
    let (grid, _) = one(&["A = [[2, 1], [1, 3]]", "    plot"]);
    assert_eq!(refused(&grid), "a matrix moves the whole plane; it can't be restricted");
    let (dot, _) = one(&["P = (1, 2)", "    dot"]);
    assert_eq!(refused(&dot), "a point is one point; it can't be restricted");
    // a surface, a tangent (its plane's, R3d3) and a hessdet are restricted by their own
    // variables, the output last
    let tangent =
        Plot::tangent(parse_tangent_with("z = x*y at (1, 2)", &defs).expect("parses"), RED).expect("plots");
    assert_eq!(tangent.restriction_vars(), Some(vec!["x", "y", "z"]));
    assert!(tangent.with_restriction(restriction()).is_ok());
    let surface = Plot::from_text("z = x*y", &defs, RED).expect("plots");
    assert_eq!(surface.restriction_vars(), Some(vec!["x", "y", "z"]));
    let hessdet =
        Plot::hessdet(parse_hessdet_with("z = x^3 - 3*x*y^2", &defs).expect("parses"), RED, None, None)
            .expect("plots");
    assert_eq!(hessdet.restriction_vars(), Some(vec!["x", "y", "z"]));
    let restricted = surface.with_restriction(restriction()).expect("fits");
    assert_eq!(restricted.restriction(), &restriction());
    assert!(
        surface
            .with_restriction(
                mathcore::parse_restrictions("{w >= 0}", &Definitions::default()).expect("parses")
            )
            .is_err()
    );
}

#[test]
fn labels_name_each_kind_as_its_line_is_written() {
    let label = |texts: &[&str]| plots_with_defs(texts).0.label();
    assert_eq!(label(&["z = x*y", "    contour"]), "contour z = x*y");
    assert_eq!(label(&["z = x*y", "    tangent at (1, 2)"]), "tangent z = x*y at (1, 2)");
    assert_eq!(label(&["z = x*y", "    critical points"]), "critical z = x*y");
    assert_eq!(label(&["z = x*y", "    hessdet"]), "hessdet z = x*y");
    assert_eq!(label(&["x' = y, y' = -x", "    from (1, 0)"]), "x' = y, y' = -x from (1, 0)");
    assert_eq!(label(&["y' = x - y", "    slopes"]), "y' = x - y slopes");
    assert_eq!(label(&["x' = y, y' = -x", "    particles 100"]), "x' = y, y' = -x particles 100");
    assert_eq!(label(&["P = (1, 2)", "    arrow"]), "arrow P");
    assert_eq!(label(&["A = [[2, 1], [1, 3]]", "    plot"]), "grid A");
}

#[test]
fn a_solution_counts_its_most_steps_each_way() {
    assert_eq!(PlotKind::Solution.points(), 2 * mathcore::MAX_STEPS);
}

/// A constrained extremum is drawn only as itself.
#[test]
fn extrema_are_drawn_only_as_extrema() {
    let (extrema, _) = one(&["z = x*y", "    extrema on x^2 + y^2 = 2"]);
    assert_eq!(extrema.kind(), PlotKind::Extrema);
    assert_eq!(extrema.with_kind(PlotKind::Extrema).expect("same").kind(), PlotKind::Extrema);
    let message = err(extrema.with_kind(PlotKind::Critical));
    assert!(message.ends_with("is a constrained extremum; it can't be drawn as a critical"), "{message}");
}

#[test]
fn a_bold_level_is_a_number() {
    let (surface, _) = one(&["contour z = x*y"]);
    let message = err(surface.with_kind(PlotKind::Contour { interval: None, bold: Some(f64::NAN) }));
    assert_eq!(message, "The bold level must be a number, not nan");
    assert!(surface.with_kind(PlotKind::Contour { interval: None, bold: Some(0.0) }).is_ok());
}
