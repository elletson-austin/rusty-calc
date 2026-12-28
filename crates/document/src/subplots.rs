//! The ways a formula row can be drawn, as its "+" menu offers them (E4). Moved out of
//! actions.rs, which is over its length cap; `actions::subplot_choices` and `add_subplot`
//! decide which fit a row.

use crate::document::{Document, ObjectId, Slider, SliderRange};
use crate::format::tidy;
use crate::plot::Color;
use crate::reading::{Item, Line};
use mathcore::Definitions;

/// A way to draw a formula row, as its "+" menu offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subplot {
    Plot,
    Contour,
    Gradient,
    Tangent,
    Hessdet,
    /// Dots at the surface's critical points, labelled max, min or saddle
    /// (docs/design/critical-points.md).
    Critical,
    /// The curve g = c and dots at f's maxima and minima on it (docs/design/constrained-extrema.md);
    /// the line starts with a unit circle, which is edited.
    Extrema,
    /// A differential equation's solution from a point (Step 5).
    From,
    Arrows,
    Slopes,
    /// Its particles, moving (Step 5e3).
    Particles,
    /// A point or vector as a labelled dot (Step 9c).
    Dot,
    /// A point or vector as an arrow from the origin (Step 9c): `arrow from Q` is written by hand.
    Arrow,
    /// A 2×2 matrix's grid at (1 − s)I + sA (Step 9e). Its line, `morph s`, names a constant:
    /// `morph_line` writes it, and defines it (`s = 0.5`, a slider from 0 to 1) if need be.
    Morph,
    /// A 2×2 matrix's eigenvector lines (Step 9f).
    Eigen,
    /// A system's equilibria, each a dot labelled by its type (docs/design/equilibria.md).
    Equilibria,
    /// The eigenvector lines through each equilibrium: a line indented twice, under the
    /// row's `equilibria` line (docs/design/equilibria.md).
    Eigenvectors,
    /// Each saddle's separatrices: a line indented twice, under the row's `equilibria` line.
    Separatrices,
    /// A dot at each root of a solve row (docs/design/display.md).
    Dots,
}

impl Subplot {
    pub const ALL: [Subplot; 19] = [
        Subplot::Plot,
        Subplot::Contour,
        Subplot::Gradient,
        Subplot::Tangent,
        Subplot::Hessdet,
        Subplot::Critical,
        Subplot::Extrema,
        Subplot::From,
        Subplot::Arrows,
        Subplot::Slopes,
        Subplot::Particles,
        Subplot::Dot,
        Subplot::Arrow,
        Subplot::Morph,
        Subplot::Eigen,
        Subplot::Equilibria,
        Subplot::Eigenvectors,
        Subplot::Separatrices,
        Subplot::Dots,
    ];

    /// The menu's word for it, which is also how its line starts.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Subplot::Plot => "plot",
            Subplot::Contour => "contour",
            Subplot::Gradient => "gradient",
            Subplot::Tangent => "tangent",
            Subplot::Hessdet => "hessdet",
            Subplot::Critical => "critical points",
            Subplot::Extrema => "extrema",
            Subplot::From => "from",
            Subplot::Arrows => "arrows",
            Subplot::Slopes => "slopes",
            Subplot::Particles => "particles",
            Subplot::Dot => "dot",
            Subplot::Arrow => "arrow",
            Subplot::Morph => "morph",
            Subplot::Eigen => "eigen",
            Subplot::Equilibria => "equilibria",
            Subplot::Eigenvectors => "eigenvectors",
            Subplot::Separatrices => "separatrices",
            Subplot::Dots => "dots",
        }
    }

    /// `candidates` for the row `formula`: a complex map starts at 0, and over a grid draws
    /// its picture; a real map over a grid draws its diagram (maps.md).
    pub(crate) fn candidates_for(self, formula: &str, defs: &Definitions) -> &'static [&'static str] {
        // a value at each point of a grid: `w = c^2 + 1` is colored
        let name = formula.split_once('=').map(|(name, _)| name.trim());
        if self == Subplot::Plot && name.is_some_and(|name| defs.values_at(name).is_some()) {
            return &["plot colormap"];
        }
        let map = (self == Subplot::From && mathcore::is_map(formula))
            .then(|| mathcore::parse_map_with(formula, defs).ok())
            .flatten();
        let Some(map) = map else { return self.candidates() };
        if map.is_complex() {
            &["from 0 steps 200 colormap", "from 0 steps 30"]
        } else if map.points().is_some() {
            // the second is for a grid or a rule too big for the first
            &["from 0.5 steps 1000 skip 500", "from 0.5 steps 200 skip 150"]
        } else {
            self.candidates()
        }
    }

    /// The lines that would draw a row this way, tried in order: a tangent starts at the
    /// origin, or at 1 where the origin doesn't work (`ln(x)`); a plane's point has two
    /// coordinates, a line's one.
    pub(crate) fn candidates(self) -> &'static [&'static str] {
        match self {
            Subplot::Plot => &["plot"],
            Subplot::Contour => &["contour"],
            Subplot::Gradient => &["gradient"],
            // the "+" menu writes the bold level the test turns on (R3d, decision 5)
            Subplot::Hessdet => &["hessdet bold 0"],
            Subplot::Critical => &["critical points"],
            Subplot::Extrema => {
                &["extrema on x^2 + y^2 = 1", "extrema on y^2 + z^2 = 1", "extrema on x^2 + z^2 = 1"]
            }
            // y(0) = 1 for one equation, (0, 1) for a system; y(0) = 1, y'(0) = 0 for
            // second order; a 3-variable system starts at (0, 1, 0) too
            // under a map, a run from the first start where its braces hold (maps.md)
            Subplot::From => &[
                "from (0, 1)",
                "from (0, 1, 0)",
                "from 0.5 steps 30",
                "from 1 steps 30",
                "from 0 steps 30",
                "from -0.5 steps 30",
                "from 2 steps 30",
                "from -2 steps 30",
                "from 10 steps 30",
            ],
            // a second-order equation's field is in its phase plane (5d)
            Subplot::Arrows => &["arrows", "arrows phase"],
            Subplot::Slopes => &["slopes", "slopes phase"],
            Subplot::Particles => &["particles", "particles phase"],
            Subplot::Dot => &["dot"],
            Subplot::Arrow => &["arrow"],
            // `morph s` is written by `morph_line`, which names its constant
            Subplot::Morph => &[],
            Subplot::Eigen => &["eigen"],
            Subplot::Equilibria => &["equilibria"],
            Subplot::Eigenvectors => &["eigenvectors"],
            Subplot::Separatrices => &["separatrices"],
            Subplot::Dots => &["dots"],
            Subplot::Tangent => &["tangent at (0, 0)", "tangent at 0", "tangent at (1, 1)", "tangent at 1"],
        }
    }
}

/// The constants a `morph` line written by "+" may name, in order: the first that isn't defined
/// and that no line uses (not `t`: it is a variable, which can't be defined).
const MORPH_NAMES: [&str; 3] = ["s", "m", "u"];

/// Whether `word` is in `text` as a whole name (`t` in `cos(t)`, not in `tan`).
fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == word)
}

/// The document with a `morph s` line at `index`, drawing the matrix row above it, and the
/// constant it names defined after it (`s = 0.5`, a slider from 0 to 1: the morph's own
/// slider, found in the Interactive panel like any other). `None` if no name is free or the
/// line doesn't read as a plot.
pub(crate) fn morph_line(doc: &Document, index: usize, color: Color) -> Option<(Document, ObjectId)> {
    let name = MORPH_NAMES.into_iter().find(|name| {
        doc.definition_named(name).is_none() && !doc.entries().iter().any(|e| has_word(&e.line.text, name))
    })?;
    let (with_line, id) = doc.insert_line(index, Line::new(1, format!("morph {name}"), color));
    let mut constant = Line::new(0, format!("{name} = 0.5"), color);
    constant.slider = Slider::new(0.0, 1.0, Some(0.01)).ok().map(SliderRange::Real);
    let (both, _) = with_line.insert_line(index + 1, constant);
    let reading = both.reading_of(id)?;
    (matches!(reading.item, Item::Plot(_)) && reading.warning.is_none()).then_some((both, id))
}

/// Whether a line of `block` already draws the row `way`, for the two ways that a row is
/// drawn once: `plot` and `dots`.
pub(crate) fn drawn_below(doc: &Document, block: &[ObjectId], way: Subplot) -> bool {
    use crate::reading::{Shape, Style, shape_of};
    block.iter().filter_map(|&id| doc.line(id)).map(shape_of).any(|shape| {
        way == Subplot::Plot && matches!(shape, Shape::Indented { style: Style::Plot { .. }, own: None })
            || way == Subplot::Dots && matches!(shape, Shape::Indented { style: Style::Dots, own: None })
    })
}

/// Whether the "+" menu leaves `way` out for the row `line` because another way it offers
/// draws the same (R3c): a plain `plot` under a field is its arrows (offered as `arrows`),
/// and `dot` under a point typed as coordinates is its plain `plot` (which can be dragged).
pub(crate) fn same_as_another(doc: &Document, line: &Line, way: Subplot) -> bool {
    let defs = doc.resolved();
    let ty = match crate::reading::shape_of(line) {
        crate::reading::Shape::Definition(d) => defs.type_of(d.name()),
        crate::reading::Shape::Function(formula) => crate::styles::type_of(&formula, defs),
        crate::reading::Shape::Blank
        | crate::reading::Shape::Comment
        | crate::reading::Shape::Row { .. }
        | crate::reading::Shape::Solve(_)
        | crate::reading::Shape::Space(_)
        | crate::reading::Shape::Indented { .. }
        | crate::reading::Shape::Error(_) => None,
    };
    let definition = matches!(crate::reading::shape_of(line), crate::reading::Shape::Definition(_));
    match ty.map(|ty| crate::styles::drawn(&ty)) {
        Some(crate::styles::Drawn::Field) => way == Subplot::Plot,
        Some(crate::styles::Drawn::Point) => way == Subplot::Dot && !definition,
        Some(_) | None => false,
    }
}

/// What the "+" menu writes after a `from` line's point (R3e, decision 7): the default range
/// in the system's own time, ` for t from 0 to 10` (` for x from 0 to 10` for y' = x - y), so
/// the range is on the line. Empty where the row isn't a system.
pub(crate) fn range_words(doc: &Document, line: &Line) -> String {
    let formula = match crate::reading::shape_of(line) {
        crate::reading::Shape::Definition(d) => d.name().to_string(),
        crate::reading::Shape::Function(formula) => formula,
        crate::reading::Shape::Blank
        | crate::reading::Shape::Comment
        | crate::reading::Shape::Row { .. }
        | crate::reading::Shape::Solve(_)
        | crate::reading::Shape::Space(_)
        | crate::reading::Shape::Indented { .. }
        | crate::reading::Shape::Error(_) => return String::new(),
    };
    let Ok(system) = mathcore::system_of(&formula, doc.resolved()) else { return String::new() };
    let (from, to) = mathcore::DEFAULT_RANGE;
    format!(" for {} from {} to {}", system.independent(), tidy(from), tidy(to))
}

impl Subplot {
    /// Whether its line goes under another indented line, indented twice: the ways that add
    /// to a row's `equilibria` line.
    #[must_use]
    pub fn is_nested(self) -> bool {
        match self {
            Subplot::Eigenvectors | Subplot::Separatrices => true,
            Subplot::Plot
            | Subplot::Contour
            | Subplot::Gradient
            | Subplot::Tangent
            | Subplot::Hessdet
            | Subplot::Critical
            | Subplot::Extrema
            | Subplot::From
            | Subplot::Arrows
            | Subplot::Slopes
            | Subplot::Particles
            | Subplot::Dot
            | Subplot::Arrow
            | Subplot::Morph
            | Subplot::Eigen
            | Subplot::Equilibria
            | Subplot::Dots => false,
        }
    }
}

/// Where a nested way's line goes in a row's block (`block`, its lines' ids): right after
/// the block's first `equilibria` line and the lines already indented under it. `None` if
/// the block has no `equilibria` line, or one of those lines already says `way`.
pub(crate) fn nested_index(doc: &Document, block: &[ObjectId], way: Subplot) -> Option<usize> {
    use crate::reading::{Shape, Style, shape_of};
    let line = |id: &ObjectId| doc.line(*id).expect("a block's lines exist");
    let parent = block.iter().position(|id| {
        line(id).indent == 1
            && matches!(shape_of(line(id)), Shape::Indented { style: Style::Equilibria, own: None })
    })?;
    let under: Vec<&ObjectId> = block[parent + 1..].iter().take_while(|id| line(id).indent >= 2).collect();
    if under.iter().any(|id| line(id).text.trim().eq_ignore_ascii_case(way.name())) {
        return None;
    }
    let last = under.last().copied().unwrap_or(&block[parent]);
    Some(doc.entries().iter().position(|e| e.id == *last)? + 1)
}
