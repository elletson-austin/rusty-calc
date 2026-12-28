//! Reading the editor's lines (Revision R, E1): what each line means, read from all of them
//! at once by the pure `read`. See docs/design/editor.md, "E1 design".

use document::reading::{Item, Line, LineReading, read};
use document::{Color, PlotKind, rgb};

const RED: Color = [1.0, 0.0, 0.0];

/// Lines from texts: each 4 leading spaces is one indent level.
fn lines(texts: &[&str]) -> Vec<Line> {
    texts
        .iter()
        .map(|t| {
            let trimmed = t.trim_start_matches(' ');
            let indent = ((t.len() - trimmed.len()) / 4) as u8;
            Line::new(indent, trimmed, RED)
        })
        .collect()
}

fn read_texts(texts: &[&str]) -> Vec<LineReading> {
    read(&lines(texts)).lines().to_vec()
}

/// The kind of plot line `i` draws, or a panic saying what it is instead.
fn kind(readings: &[LineReading], i: usize) -> PlotKind {
    match &readings[i].item {
        Item::Plot(plot) => plot.kind(),
        other => panic!("line {} is {other:?}, not a plot", i + 1),
    }
}

fn plot_text(readings: &[LineReading], i: usize) -> String {
    match &readings[i].item {
        Item::Plot(plot) => plot.text().to_string(),
        other => panic!("line {} is {other:?}, not a plot", i + 1),
    }
}

fn error(readings: &[LineReading], i: usize) -> String {
    match &readings[i].item {
        Item::Error(message) => message.clone(),
        other => panic!("line {} is {other:?}, not an error", i + 1),
    }
}

fn warning(readings: &[LineReading], i: usize) -> String {
    readings[i].warning.clone().unwrap_or_else(|| panic!("line {} has no warning", i + 1))
}

// ---- what each line is ----------------------------------------------------------------

#[test]
fn each_kind_of_line() {
    let r = read_texts(&["", "# notes", "a = 2", "z = x^2 + y^2", "plot y = x", "lorenz rho 20"]);
    assert_eq!(r.len(), 6, "one reading per line");
    assert!(matches!(r[0].item, Item::Blank));
    assert!(matches!(r[1].item, Item::Comment));
    assert!(matches!(&r[2].item, Item::Definition(d) if d.name() == "a"));
    assert!(matches!(&r[3].item, Item::Function(text) if text == "z = x^2 + y^2"));
    assert_eq!(kind(&r, 4), PlotKind::Curve);
    // Lorenz is a preset now (5e5): typed in the command bar
    assert!(error(&r, 5).contains("command bar"), "{}", error(&r, 5));
    assert!(r.iter().all(|line| line.warning.is_none()));
}

#[test]
fn a_bare_formula_draws_nothing_and_its_indented_lines_draw_it() {
    let r = read_texts(&[
        "z = x^2 + y^2",
        "    plot",
        "    contour 5",
        "    contour every 2",
        "    contour",
        "    tangent at (1, 2)",
        "    gradient normed",
        "    gradient",
    ]);
    assert!(matches!(r[0].item, Item::Function(_)));
    assert_eq!(kind(&r, 1), PlotKind::Surface { colormap: false });
    assert_eq!(kind(&r, 2), PlotKind::Contour { interval: Some(5.0), bold: None });
    assert_eq!(kind(&r, 3), PlotKind::Contour { interval: Some(2.0), bold: None });
    assert_eq!(kind(&r, 4), PlotKind::Contour { interval: None, bold: None });
    assert_eq!(kind(&r, 5), PlotKind::Surface { colormap: false }); // a tangent plane (R3d3)
    assert_eq!(kind(&r, 6), PlotKind::Arrows { normed: true });
    assert_eq!(kind(&r, 7), PlotKind::Arrows { normed: false });
    // each is exactly the plot typing its long form makes
    assert_eq!(plot_text(&r, 2), "z = x^2 + y^2");
    assert_eq!(plot_text(&r, 5), "z = x^2 + y^2 at (1, 2)");
    assert!(r.iter().all(|line| line.warning.is_none()));
}

#[test]
fn the_shorthand_rows_draw_themselves() {
    let r = read_texts(&[
        "plot z = x^2",
        "contour z = x*y every 5",
        "tangent z = x^2 + y^2 at (1, 2)",
        "gradient z = x^2 + y^2 normed",
        "plot (cos(t), sin(t))",
        "plot (1, 2)",
    ]);
    assert_eq!(kind(&r, 0), PlotKind::Curve); // z = x^2 has one input: a curve in xz
    assert_eq!(kind(&r, 1), PlotKind::Contour { interval: Some(5.0), bold: None });
    assert_eq!(kind(&r, 2), PlotKind::Surface { colormap: false }); // a tangent plane (R3d3)
    assert_eq!(kind(&r, 3), PlotKind::Arrows { normed: true });
    assert_eq!(kind(&r, 4), PlotKind::Parametric);
    assert_eq!(kind(&r, 5), PlotKind::Point);
}

#[test]
fn a_plot_takes_its_lines_color() {
    let mut list = lines(&["z = x*y", "    contour"]);
    list[1].color = rgb(0x12, 0x34, 0x56);
    let r = read(&list).lines().to_vec();
    let Item::Plot(plot) = &r[1].item else { panic!() };
    assert_eq!(plot.color(), rgb(0x12, 0x34, 0x56));
}

// ---- subplots of shorthand rows ----------------------------------------------------------

#[test]
fn indented_lines_under_a_shorthand_row_use_its_formula() {
    let r = read_texts(&[
        "plot z = x^2 + y^2",
        "    contour 5",
        "tangent z = x*y at (3, 4)",
        "    tangent at (1, 2)",
        "    plot",
    ]);
    assert_eq!(plot_text(&r, 1), "z = x^2 + y^2");
    assert_eq!(plot_text(&r, 3), "z = x*y at (1, 2)", "the surface, not the row's tangent text");
    assert_eq!(kind(&r, 4), PlotKind::Surface { colormap: false });
    assert!(r.iter().all(|line| line.warning.is_none()));
}

#[test]
fn drawing_what_the_row_already_draws_is_a_warning() {
    let r = read_texts(&[
        "plot z = x^2 + y^2",
        "    plot",
        "contour z = x*y every 5",
        "    contour 2",
        "    contour 5",
    ]);
    assert_eq!(kind(&r, 1), PlotKind::Surface { colormap: false }, "still drawn");
    assert_eq!(warning(&r, 1), "line 1 already draws this");
    assert_eq!(r[3].warning, None, "a different contour is a second plot");
    assert_eq!(warning(&r, 4), "line 3 already draws this");
}

// ---- an indented line with its own formula ------------------------------------------------

#[test]
fn repeating_the_rows_formula_is_a_warning() {
    // the same formula, written differently: matched by meaning
    let r = read_texts(&["z = x^2 + y^2", "    contour z = x^2+y^2 every 5"]);
    assert_eq!(kind(&r, 1), PlotKind::Contour { interval: Some(5.0), bold: None });
    assert_eq!(warning(&r, 1), "repeats line 1's formula; `contour every 5` says the same");
}

#[test]
fn a_different_formula_is_drawn_with_a_warning() {
    let r = read_texts(&["z = x^2 + y^2", "    contour z = x*y", "    plot z = x - y"]);
    assert_eq!(plot_text(&r, 1), "z = x*y");
    assert_eq!(warning(&r, 1), "plots its own formula, not line 1's, so it won't follow edits to line 1");
    assert_eq!(plot_text(&r, 2), "z = x - y");
    assert!(r[2].warning.is_some());
}

// ---- errors -------------------------------------------------------------------------------

#[test]
fn an_indented_line_needs_a_plot_above_it() {
    let r =
        read_texts(&["    plot", "a = 2", "    contour", "z = x +", "    plot", "z = x*y", "        plot"]);
    assert_eq!(error(&r, 0), "an indented line belongs under a formula");
    assert_eq!(error(&r, 2), "an indented line belongs under a formula (line 2 is a definition)");
    assert_eq!(error(&r, 4), "line 4 has an error");
    assert_eq!(error(&r, 6), document::reading::NESTED_USAGE);
    let r = read_texts(&["z = x*y", "            plot"]);
    assert_eq!(error(&r, 1), "a line can be indented at most twice");
}

#[test]
fn blank_lines_and_comments_dont_end_a_block() {
    let r = read_texts(&["z = x*y", "", "# level curves:", "    contour"]);
    assert_eq!(plot_text(&r, 3), "z = x*y");
}

#[test]
fn an_indented_line_says_how_to_draw() {
    let r = read_texts(&["z = x*y", "    z = x", "    shade"]);
    let expected = "an indented line draws its formula: plot [colormap], contour [every n], tangent at (a, b), \
                    gradient [normed], hessdet [every n], critical points, extrema on g = c, from (a, b), arrows [normed] [density n] [phase], slopes [phase], particles [n] [speed] [trails], dot, arrow [from Q], morph s, eigen, equilibria, dots";
    assert_eq!(error(&r, 1), expected);
    assert_eq!(error(&r, 2), expected);
}

#[test]
fn a_parametric_curve_or_point_can_only_be_plotted() {
    let r = read_texts(&["(cos(t), sin(t))", "    plot", "    contour", "(1, 2)", "    plot"]);
    assert!(matches!(r[0].item, Item::Function(_)));
    assert_eq!(kind(&r, 1), PlotKind::Parametric);
    assert_eq!(error(&r, 2), "contour draws a function ℝ² → ℝ; line 1 is ℝ → ℝ². It draws as: plot");
    assert_eq!(kind(&r, 4), PlotKind::Point);
}

#[test]
fn a_bad_line_doesnt_stop_the_others() {
    let r = read_texts(&["plot y = x", "z = x^2 +", "plot y = 2*x", "contour y = x"]);
    assert_eq!(kind(&r, 0), PlotKind::Curve);
    assert!(matches!(r[1].item, Item::Error(_)));
    assert_eq!(kind(&r, 2), PlotKind::Curve);
    assert!(
        error(&r, 3).starts_with("contour draws a function ℝ² → ℝ; 'y = x' is ℝ → ℝ"),
        "{}",
        error(&r, 3)
    );
}

#[test]
fn commands_belong_in_the_command_bar() {
    let r = read_texts(&["view xy", "range x 0 1", "remove a", "add lorenz", "show 1 + 1"]);
    assert_eq!(error(&r, 0), "'view' is a command: type it in the command bar");
    assert_eq!(error(&r, 1), "'range' is a command: type it in the command bar");
    assert_eq!(error(&r, 2), "'remove' is a command: type it in the command bar");
    assert_eq!(error(&r, 3), document::reading::PRESET_HINT);
    assert_eq!(error(&r, 4), "'show' is a command: type it in the command bar");
}

// ---- definitions --------------------------------------------------------------------------

#[test]
fn definitions_work_in_any_order() {
    let r = read_texts(&["plot y = a*x + f(x)", "f(x) = b*x", "b = a + 1", "a = 2"]);
    assert_eq!(kind(&r, 0), PlotKind::Curve);
    let Item::Plot(plot) = &r[0].item else { panic!() };
    assert_eq!(plot.equation().unwrap().eval(&[1.0]), 2.0 + 3.0);
}

#[test]
fn a_broken_definition_is_named_where_its_used() {
    let r = read_texts(&["a = 1/", "plot y = a*x", "b = a + 1", "z = x*b", "    contour"]);
    assert!(matches!(r[0].item, Item::Error(_)));
    assert_eq!(error(&r, 1), "uses a, which has an error on line 1");
    assert_eq!(error(&r, 2), "uses a, which has an error on line 1");
    assert_eq!(error(&r, 3), "uses b, which has an error on line 3");
    assert_eq!(error(&r, 4), "line 4 has an error");
}

#[test]
fn duplicate_and_circular_definitions() {
    let r = read_texts(&["a = 1", "a = 2", "p = q", "q = p", "plot y = a*x"]);
    assert_eq!(error(&r, 1), "a is already defined on line 1");
    assert_eq!(error(&r, 2), "Circular definition: p → q → p");
    assert_eq!(error(&r, 3), "Circular definition: q → p → q");
    let Item::Plot(plot) = &r[4].item else { panic!("{:?}", r[4].item) };
    assert_eq!(plot.equation().unwrap().eval(&[3.0]), 3.0, "the first a counts");
}

#[test]
fn a_definition_with_a_command_word_is_an_error() {
    let r = read_texts(&["every = 2"]);
    assert_eq!(error(&r, 0), "'every' is a command word, so it can't be defined.");
}

// ---- presets ------------------------------------------------------------------------------

#[test]
fn a_preset_is_typed_in_the_command_bar() {
    // Step 5e5: lorenz writes lines; as a line itself it says where it goes
    let r = read_texts(&["lorenz", "lorenz rho 20", "preset lorenz"]);
    for i in 0..3 {
        assert_eq!(error(&r, i), document::reading::PRESET_HINT);
    }
}

// ---- any lines at all ---------------------------------------------------------------------

use proptest::prelude::*;

/// Pieces of lines, good and bad, that refer to each other.
const PIECES: [&str; 24] = [
    "",
    "# note",
    "a = 2",
    "a = 1/",
    "b = a + 1",
    "f(x, y) = x*y + b",
    "f(x) = x",
    "z = x^2 + y^2",
    "z = f(x, y)",
    "y = a*x",
    "(cos(t), sin(t))",
    "(a, 1)",
    "plot",
    "contour 5",
    "contour every 0",
    "tangent at (1, 2)",
    "gradient normed",
    "plot z = x*y",
    "contour z = x*y every 2",
    "tangent y = x^2 at 1",
    "lorenz rho 20",
    "view xy",
    "z = x +",
    "shade",
];

proptest! {
    /// Whatever the lines, reading them never panics and gives one reading per line; a
    /// plot always has its line's color.
    #[test]
    fn any_lines_read_one_to_one(picks in prop::collection::vec((0usize..PIECES.len(), 0u8..3), 0..12)) {
        let list: Vec<Line> = picks.iter().map(|&(p, indent)| Line::new(indent, PIECES[p], RED)).collect();
        let reading = read(&list);
        prop_assert_eq!(reading.lines().len(), list.len());
        for line in reading.lines() {
            if let Item::Plot(plot) = &line.item {
                prop_assert_eq!(plot.color(), RED);
            }
        }
    }
}

#[test]
fn a_line_indented_twice_doesnt_take_over_the_block() {
    let r = read_texts(&["z = x*y", "        plot", "    contour"]);
    assert!(matches!(r[1].item, Item::Error(_)));
    assert_eq!(plot_text(&r, 2), "z = x*y", "the contour still belongs to line 1");
}

#[test]
fn a_system_is_drawn_by_its_from_lines() {
    // Step 5b: a system row draws nothing; each `from` line under it is a solution
    let r = read_texts(&[
        "x' = y, y' = -x",
        "    from (1, 0)",
        "    from (0, 2) for t from 0 to 5 method euler step 0.1",
        "y' = x - y",
        "    from (0, 1)",
        "y'' = -y",
        "    from (0, 0, 1)",
    ]);
    assert!(matches!(r[0].item, Item::Function(_)), "{:?}", r[0].item);
    for i in [1, 2, 4, 6] {
        assert_eq!(kind(&r, i), PlotKind::Solution, "line {}", i + 1);
    }
    assert_eq!(plot_text(&r, 1), "x' = y, y' = -x");
    let Item::Plot(plot) = &r[2].item else { panic!("line 3 draws") };
    assert_eq!(plot.label(), "x' = y, y' = -x from (0, 2) for t from 0 to 5 method euler step 0.1");
}

#[test]
fn systems_and_from_lines_say_whats_wrong() {
    let r = read_texts(&[
        "x' = y*q, y' = t",
        "x' = y, y' = -x",
        "    plot",
        "    from (1, 2, 3)",
        "    from",
        "z = x*y",
        "    from (1, 2)",
    ]);
    // two variables besides the state: which is the time? (R3e, decision 7)
    assert!(error(&r, 0).contains("q and t are on the right"), "{}", error(&r, 0));
    // a plain plot is the type's default: a system's arrows (R3c)
    assert_eq!(kind(&r, 2), PlotKind::Arrows { normed: false });
    assert!(error(&r, 3).contains("2 numbers"), "{}", error(&r, 3));
    assert!(error(&r, 4).contains("from (a, b)"), "{}", error(&r, 4));
    assert!(
        error(&r, 6).starts_with("from draws a field ℝⁿ → ℝⁿ or a system; line 6 is ℝ² → ℝ."),
        "{}",
        error(&r, 6)
    );
}

#[test]
fn systems_use_definitions() {
    let r = read_texts(&["k = 2", "x' = y, y' = -k*x", "    from (1, 0)"]);
    assert_eq!(kind(&r, 2), PlotKind::Solution);
    // a system's state can't be a defined name
    let r = read_texts(&["u = 2", "u' = v, v' = -u", "    from (1, 0)"]);
    assert!(error(&r, 1).contains("defined"), "{}", error(&r, 1));
}

#[test]
fn a_systems_field_is_drawn_by_arrows_and_slopes() {
    // Step 5c
    let r = read_texts(&[
        "x' = y, y' = -x",
        "    arrows",
        "    arrows normed",
        "    slopes",
        "y' = x - y",
        "    slopes",
    ]);
    assert_eq!(kind(&r, 1), PlotKind::Arrows { normed: false });
    assert_eq!(kind(&r, 2), PlotKind::Arrows { normed: true });
    assert_eq!(kind(&r, 3), PlotKind::Slopes);
    assert_eq!(kind(&r, 5), PlotKind::Slopes);
    assert_eq!(plot_text(&r, 3), "x' = y, y' = -x");
    let Item::Plot(plot) = &r[2].item else { panic!("line 3 draws") };
    assert_eq!(plot.label(), "x' = y, y' = -x arrows normed");
}

#[test]
fn fields_say_whats_wrong() {
    let r = read_texts(&[
        "x' = y, y' = -x + t",
        "    arrows",
        "y'' = -y",
        "    slopes",
        "z = x*y",
        "    arrows",
        "x' = y, y' = -x",
        "    arrows long",
        "    slopes {x > 0}",
    ]);
    assert!(error(&r, 1).contains("changes with time"), "{}", error(&r, 1));
    assert!(error(&r, 3).contains("second-order"), "{}", error(&r, 3));
    assert!(error(&r, 5).starts_with("arrows draws a field ℝⁿ → ℝⁿ or a system; line 5 is ℝ² → ℝ."));
    assert!(error(&r, 7).contains("Usage: arrows [normed]"), "{}", error(&r, 7));
    assert!(error(&r, 8).contains("can't be restricted"), "{}", error(&r, 8));
}

#[test]
fn phase_draws_a_second_order_equation_in_its_phase_plane() {
    // Step 5d: `phase` at the end of a from, arrows or slopes line
    let r = read_texts(&[
        "y'' = -y - 0.5*y'",
        "    from (0, 2, 0)",
        "    from (0, 2, 0) phase",
        "    arrows normed phase",
        "    slopes PHASE",
        "    arrows phase normed",
    ]);
    for (i, line) in r.iter().enumerate().skip(1) {
        assert!(matches!(line.item, Item::Plot(_)), "line {}: {:?}", i + 1, line.item);
    }
    let Item::Plot(plot) = &r[2].item else { panic!() };
    assert!(plot.solution_of().unwrap().is_phase());
    assert_eq!(plot.label(), "y'' = -y - 0.5*y' from (0, 2, 0) phase");
    let Item::Plot(plot) = &r[3].item else { panic!() };
    assert_eq!(plot.label(), "y'' = -y - 0.5*y' arrows normed phase");
    assert_eq!(kind(&r, 4), PlotKind::Slopes);
}

#[test]
fn phase_says_whats_wrong() {
    let r = read_texts(&[
        "x' = y, y' = -x",
        "    arrows phase",
        "    from (1, 0) phase",
        "y'' = -y + cos(x)",
        "    slopes phase",
        "y'' = -y",
        "    arrows",
        "    slopes phase phase",
    ]);
    assert!(error(&r, 1).contains("second-order"), "{}", error(&r, 1));
    assert!(error(&r, 2).contains("second-order"), "{}", error(&r, 2));
    assert!(error(&r, 4).contains("uses x"), "{}", error(&r, 4));
    assert!(error(&r, 6).contains("arrows phase"), "{}", error(&r, 6));
    assert!(error(&r, 7).contains("Usage: slopes [phase]"), "{}", error(&r, 7));
}

// ---- particles (Step 5e3) ---------------------------------------------------------------

fn particles_of(readings: &[LineReading], i: usize) -> document::Particles {
    match &readings[i].item {
        Item::Plot(plot) => {
            plot.particles_of().unwrap_or_else(|| panic!("line {} isn't particles", i + 1)).clone()
        }
        other => panic!("line {} is {other:?}, not a plot", i + 1),
    }
}

#[test]
fn particles_flow_under_any_system() {
    let r = read_texts(&[
        "x' = y, y' = -x",
        "    particles",
        "    particles 20000 speed trails",
        "    particles TRAILS 32 method euler step 0.02 seed 3",
        "x' = y, y' = z, z' = -x",
        "    particles 500",
        "y' = x - y",
        "    particles speed",
        "y'' = -sin(y)",
        "    particles phase",
        "a = 2",
        "x' = a*y, y' = -x + t",
        "    particles",
    ]);
    for i in [1, 2, 3, 5, 7, 9, 12] {
        assert_eq!(kind(&r, i), PlotKind::Particles, "line {}", i + 1);
    }
    let plain = particles_of(&r, 1);
    assert_eq!(plain.options, document::ParticleOptions::default());
    assert_eq!((plain.options.count, plain.options.trails), (10_000, 0));
    assert_eq!(plain.options.method, mathcore::Method::Rk4);
    let looks = particles_of(&r, 2).options;
    assert_eq!((looks.count, looks.speed, looks.trails), (20_000, true, 16));
    let moves = particles_of(&r, 3).options;
    assert_eq!((moves.trails, moves.method, moves.step, moves.seed), (32, mathcore::Method::Euler, 0.02, 3));
    assert_eq!(particles_of(&r, 5).flow.dimension(), 3);
    assert!(particles_of(&r, 9).flow.is_phase());
    let Item::Plot(plot) = &r[2].item else { panic!() };
    assert_eq!(plot.label(), "x' = y, y' = -x particles 20000 speed trails");
}

#[test]
fn particles_say_whats_wrong() {
    let r = read_texts(&[
        "x' = y, y' = -x",
        "    particles 2000000",
        "    particles trails 1",
        "    particles trails 65",
        "    particles 1000000 trails 16",
        "    particles speed speed",
        "    particles step 0",
        "    particles method leapfrog",
        "    particles {x > 0}",
        "y'' = -y",
        "    particles",
        "y' = gamma(y)",
        "    particles",
        "z = x*y",
        "    particles",
    ]);
    assert!(error(&r, 1).contains("1000000"), "{}", error(&r, 1));
    assert!(error(&r, 2).contains("2 to 64"), "{}", error(&r, 2));
    assert!(error(&r, 3).contains("2 to 64"), "{}", error(&r, 3));
    assert!(error(&r, 4).contains("trail positions"), "{}", error(&r, 4));
    assert!(error(&r, 5).contains("Usage: particles"), "{}", error(&r, 5));
    assert!(error(&r, 6).contains("step"), "{}", error(&r, 6));
    assert!(error(&r, 7).contains("leapfrog"), "{}", error(&r, 7));
    assert!(error(&r, 8).contains("can't be restricted"), "{}", error(&r, 8));
    assert!(error(&r, 10).contains("particles phase"), "{}", error(&r, 10));
    assert!(error(&r, 12).contains("gamma"), "{}", error(&r, 12));
    assert!(error(&r, 14).starts_with("particles draws a field ℝⁿ → ℝⁿ or a system; line 14 is ℝ² → ℝ."));
}

/// Where a parse error is, in the row's own text (characters), however the line is written.
#[test]
fn a_parse_error_knows_its_position_in_the_row() {
    let at = |text: &str| read_texts(&[text])[0].error_at;
    assert_eq!(at("y = 2 + * 3"), Some(8), "the `*` of `y = 2 + * 3`");
    assert_eq!(at("2 + * 3"), Some(4));
    assert_eq!(at("plot y = 2 + * 3"), Some(13));
    assert_eq!(at("y = 2 + 3"), None, "no error, no position");
    // the message blames a definition on another line: nothing to underline here
    let r = read_texts(&["a = 1 +", "y = a"]);
    assert_eq!(r[1].error_at, None);
}

/// Each line's type (R3a): definitions and formula rows have one; drawing lines, errors
/// and answers don't.
#[test]
fn rows_and_definitions_are_typed() {
    let readings = read_texts(&[
        "a = 2",
        "f(x, y) = x*y + a",
        "z = x^2 + y^2",
        "    contour",
        "(cos(t), sin(t))",
        "P = (1, 2)",
        "x' = y, y' = -x",
        "    arrows",
        "b = 1 +",
        "# a note",
    ]);
    let types: Vec<Option<String>> =
        readings.iter().map(|r| r.ty.as_ref().map(ToString::to_string)).collect();
    let expected = [
        Some("ℝ"),
        Some("ℝ² → ℝ"),
        Some("ℝ² → ℝ"),
        None,
        Some("ℝ → ℝ²"),
        Some("ℝ²"),
        Some("ℝ² → ℝ²"),
        None,
        None,
        None,
    ];
    assert_eq!(types, expected.map(|t| t.map(str::to_string)));
}

/// Every word a drawing line reads is a command's word or a line word, so the editor colors
/// it as a keyword (`critical points` once had `points` colored as π·n·t·s). Placeholders
/// (one letter: `n`, `a`, `Q`) aren't words of the language.
#[test]
fn every_word_of_a_drawing_line_is_known() {
    use document::actions::RESERVED_NAMES;
    use document::reading::{INDENTED_USAGE, LINE_WORDS};
    let usage = INDENTED_USAGE.split_once(':').expect("a usage line").1;
    let particles = document::PARTICLES_USAGE.split_once(':').expect("a usage line").1;
    for text in [usage, particles] {
        for word in text.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() > 1) {
            assert!(
                RESERVED_NAMES.contains(&word) || LINE_WORDS.contains(&word),
                "{word} is read on a drawing line: add it to LINE_WORDS"
            );
        }
    }
}

#[test]
fn a_named_field_draws_as_a_system() {
    // R3e (decision 7): a field takes from, slopes and particles, as a system does; the
    // gradient's flow lines come free
    let r = read_texts(&[
        "F(x, y) = (y, -x)",
        "    from (1, 0)",
        "    slopes",
        "    particles",
        "f(x, y) = x^2 + y^2",
        "g = grad(f)",
        "    from (1, 1) for t from 0 to 1",
        "y' = x*t*y",
    ]);
    assert_eq!(kind(&r, 1), PlotKind::Solution);
    assert_eq!(kind(&r, 2), PlotKind::Slopes);
    assert_eq!(kind(&r, 3), PlotKind::Particles);
    assert_eq!(kind(&r, 6), PlotKind::Solution);
    // two variables besides the state: the time is one, the other a constant
    assert!(error(&r, 7).contains("t and x are on the right"), "{}", error(&r, 7));
}

#[test]
fn a_sum_with_moving_bounds_says_why_it_is_too_slow_to_draw() {
    // a moving bound counts as the most terms a sum may have (100000) at every point
    let r = read_texts(&["y = sum(1/n, n, 1, x)", "(t, sum(1, n, 1, t))", "y = x^2"]);
    for i in 0..2 {
        let message = error(&r, i);
        assert!(message.contains("too slow to draw"), "{message}");
        assert!(message.contains("counts as 100000 terms at every point"), "{message}");
    }
    assert!(!matches!(r[2].item, Item::Error(_)), "{:?}", r[2].item);
    // another reason for being too slow is not blamed on a sum
    let r = read_texts(&["y = integrate(integrate(integrate(sin(x*t), t, 0, 1), t, 0, 1), t, 0, 1)"]);
    if let Item::Error(message) = &r[0].item {
        assert!(!message.contains("terms"), "{message}");
    }
    // a constant bound is refused with the count, as before
    let r = read_texts(&["y = x*sum(1, n, 1, 200000)"]);
    assert_eq!(error(&r, 0), "sum(…) from 1 to 200000 has 200000 terms; the most is 100000");
}

/// Each drawing word with the wrong words after it says how that word is used, not the
/// general list, and a near miss (`tangent atlas`, `extrema onx`) isn't taken for the word.
#[test]
fn each_drawing_word_says_how_it_is_used() {
    let r = read_texts(&[
        "z = x*y",
        "    tangent",
        "    tangent atlas",
        "    tangent z = x^2",
        "    critical",
        "    critical spots",
        "    extrema onx^2 = 1",
        "    extrema on x",
        "add sigma",
    ]);
    assert_eq!(error(&r, 1), "Usage: tangent at (a, b)");
    assert_eq!(error(&r, 2), "Usage: tangent <surface> at (a, b)");
    assert_eq!(error(&r, 3), "Usage: tangent <surface> at (a, b)");
    for i in [4, 5] {
        assert_eq!(error(&r, i), "Usage: critical points, under a surface z = f(x, y)", "line {}", i + 1);
    }
    for i in [6, 7] {
        assert!(
            error(&r, i).starts_with("Usage: extrema on g(x, y) = c"),
            "line {}: {}",
            i + 1,
            error(&r, i)
        );
    }
    assert_eq!(error(&r, 8), "'add' is a command: type it in the command bar");

    let r = read_texts(&[
        "A = [[1, 2], [3, 4]]",
        "    morph",
        "    morph s t",
        "    morph s_1",
        "    eigen vectors",
        "P = (1, 2)",
        "    arrow fromage",
        "    arrow from",
    ]);
    assert!(error(&r, 1).starts_with("Usage: morph s"), "{}", error(&r, 1));
    assert!(error(&r, 2).starts_with("Usage: morph s"), "{}", error(&r, 2));
    // a name with an underscore is a morph line (whose name is then checked)
    assert!(!matches!(&r[3].item, Item::Error(m) if m.starts_with("Usage")), "{:?}", r[3].item);
    assert_eq!(error(&r, 4), "Usage: eigen, under a 2×2 matrix");
    for i in [6, 7] {
        assert!(error(&r, i).starts_with("Usage: arrow [from Q]"), "line {}: {}", i + 1, error(&r, i));
    }
}

/// An indented line with a formula of its own draws that formula; `gradient` with its own
/// formula is a gradient of it, not a normed gradient of the row's.
#[test]
fn an_indented_gradient_or_tangent_can_have_its_own_formula() {
    let r =
        read_texts(&["z = x*y", "    gradient z = x^2 + y", "    gradient NORMED", "    critical Points"]);
    assert_eq!(kind(&r, 1), PlotKind::Arrows { normed: false });
    assert_eq!(plot_text(&r, 1), "z = x^2 + y");
    assert_eq!(kind(&r, 2), PlotKind::Arrows { normed: true });
    assert_eq!(plot_text(&r, 2), "z = x*y");
    assert_eq!(kind(&r, 3), PlotKind::Critical);
}

/// A solution's cost is its steps × its method's stages × one evaluation of the rates:
/// 50000 steps of a 40-term sum draw by Euler (one stage) but not by RK4 (four).
#[test]
fn a_solutions_cost_counts_its_methods_stages() {
    let solution = |method: &str| {
        read_texts(&[
            "y' = sum(sin(n*y), n, 1, 40)",
            &format!("    from (0, 1) for t from 0 to 10 method {method} step 0.0002"),
        ])
    };
    assert_eq!(kind(&solution("euler"), 1), PlotKind::Solution);
    assert!(error(&solution("rk4"), 1).starts_with("this solution is too slow to draw: about 41 million"));
}

/// Arrows cost one evaluation of the field per grid point: a dense grid of a heavy field is
/// too slow, a sparse one draws.
#[test]
fn arrows_cost_counts_their_grid() {
    let field = "F(x, y, z) = (sum(sin(n*x), n, 1, 20000), y, z)";
    assert_eq!(
        error(&read_texts(&[field, "    arrows"]), 1),
        "F is too slow to draw as arrows: try a smaller density"
    );
    assert!(matches!(kind(&read_texts(&[field, "    arrows density 2"]), 1), PlotKind::Arrows { .. }));
}

#[test]
fn a_seed_takes_its_number_and_trails_may_fill_the_limit() {
    let r = read_texts(&[
        "x' = y, y' = -x",
        "    particles seed 3",
        "    particles 250000 trails 16",
        "    particles 250001 trails 16",
        "    particles fast",
    ]);
    let seeded = particles_of(&r, 1).options;
    assert_eq!((seeded.seed, seeded.count), (3, document::ParticleOptions::default().count));
    // 250000 × 16 is exactly the 4000000 trail positions allowed
    assert_eq!(particles_of(&r, 2).options.count, 250_000);
    assert!(error(&r, 3).contains("trail positions"), "{}", error(&r, 3));
    assert!(error(&r, 4).starts_with("Usage: particles"), "{}", error(&r, 4));
}
