//! A row that is one `critical(f)` or `extrema(f, g = c)` call with f or the constraint in
//! x, y and z (docs/design/critical-points.md and constrained-extrema.md, "Editor rows"):
//! its answer shows in the display column, as a `solve(…)` row's does, and its points are
//! dots in the 3D box. Pure; the box is an argument.

use mathcore::{
    Axis, ConstrainedKind, ConstrainedVolume, CriticalVolume, CurveShape, Definitions, MathError, Verdict,
    constrained_word, curve_of_extrema, family_reaches_any_box, split_tuple, verdict_word,
};

use crate::plot::{Color, Plot};
use crate::points_list::PointList;
use crate::reading::Item;

/// What the search is.
#[derive(Debug, Clone, PartialEq)]
pub enum SpaceSearch {
    Critical(Box<CriticalVolume>),
    Extrema(Box<ConstrainedVolume>),
}

/// The line's search and the words it uses.
#[derive(Debug, Clone, PartialEq)]
pub struct SpacePlot {
    /// The whole call, as typed.
    pub text: String,
    /// What the value of f is called: its name, else `f`.
    pub name: String,
    pub search: SpaceSearch,
}

/// The points to draw, each with its word, and what to say when there's none.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceDots {
    pub dots: Vec<([f64; 3], &'static str)>,
    pub note: Option<String>,
}

const USAGE: &str = "a line reads critical(f) or extrema(f, g = c) with f or g in x, y and z; in the plane write `critical points` or `extrema on g = c` under the surface, or type the call in the command bar";

/// Whether `text` is, as a whole, one `critical(…)` or `extrema(…)` call.
pub(crate) fn is_space_call(text: &str) -> bool {
    let text = text.trim();
    ["critical", "extrema"]
        .iter()
        .any(|word| text.strip_prefix(word).and_then(split_tuple).is_some_and(|(_, rest)| rest.is_empty()))
}

/// f's name: `name` if it's defined, else `f`.
pub(crate) fn value_name(name: &str, defs: &Definitions) -> String {
    let name = name.trim();
    if defs.order().iter().any(|defined| defined == name) { name.to_string() } else { "f".to_string() }
}

/// The call `text`, ready to search, or what's wrong with it.
fn read(text: &str, defs: &Definitions) -> Result<SpacePlot, MathError> {
    let text = text.trim();
    let mut found = None;
    if let Some((args, _)) = text.strip_prefix("critical").and_then(split_tuple) {
        if let [f] = args.as_slice() {
            found = CriticalVolume::read(f, defs)?
                .map(|search| (value_name(f, defs), SpaceSearch::Critical(Box::new(search))));
        }
    } else if let Some((args, _)) = text.strip_prefix("extrema").and_then(split_tuple)
        && let [f, g] = args.as_slice()
    {
        found = ConstrainedVolume::read(f, g, defs)?
            .map(|search| (value_name(f, defs), SpaceSearch::Extrema(Box::new(search))));
    }
    let (name, search) = found.ok_or_else(|| MathError::new(USAGE))?;
    Ok(SpacePlot { text: text.to_string(), name, search })
}

/// The row's item: a plot of its points, or the message for its ⚠.
pub(crate) fn item(
    text: &str,
    defs: &Definitions,
    color: Color,
    explain: &dyn Fn(MathError, &str) -> String,
) -> Item {
    match read(text, defs) {
        Ok(space) => Item::Plot(Box::new(Plot::space(space, color))),
        Err(e) => Item::Error(explain(e, text)),
    }
}

impl SpacePlot {
    /// The answer: exact over all of space, else searched in the box `ranges`.
    pub(crate) fn list(&self, ranges: [(f64, f64); 3], defs: &Definitions) -> Result<PointList, String> {
        use crate::critical_points::f_of;
        match &self.search {
            SpaceSearch::Critical(search) => {
                let f = f_of(&self.text, "critical");
                crate::critical_points::space_list(search, &self.name, ranges, &f, defs)
            }
            SpaceSearch::Extrema(search) => {
                let f = f_of(&self.text, "extrema");
                crate::constrained_extrema::space_list(search, &self.name, ranges, &f, defs)
            }
        }
    }

    /// The points inside the box `ranges`, to draw.
    #[must_use]
    pub fn dots(&self, ranges: [(f64, f64); 3]) -> SpaceDots {
        let dots = match &self.search {
            SpaceSearch::Critical(search) => critical_dots(search, ranges),
            SpaceSearch::Extrema(search) => extrema_dots(search, ranges),
        };
        match dots {
            Ok((dots, note)) => SpaceDots { dots, note },
            Err(why) => SpaceDots { dots: Vec::new(), note: Some(why) },
        }
    }
}

type Dots = (Vec<([f64; 3], &'static str)>, Option<String>);

/// The box as words, `-10 ≤ x ≤ 10, …`.
pub(crate) fn box_words(ranges: [(f64, f64); 3]) -> String {
    let ranges: Vec<String> = Axis::ALL
        .iter()
        .zip(ranges)
        .map(|(a, (lo, hi))| {
            let number = |v| crate::format::format_g(v, 6);
            format!("{} ≤ {a} ≤ {}", number(lo), number(hi))
        })
        .collect();
    ranges.join(", ")
}

/// How the points of a box were looked for, which says what an empty box may claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sought {
    /// From an exact answer: every point there is in the box was looked at, a family's
    /// members too (mathcore's `family_reaches_any_box`).
    Exact,
    /// From an exact answer with a family whose members in the box can't be told from the
    /// box, so only those near 0 are tried (mathcore's `INDEX_WINDOW`); or with too many
    /// members to try them all.
    Members,
    /// By the numeric search.
    Search,
    /// By the numeric search, with a proof that what it lists is all there is.
    Proven,
}

/// The note for a box with nothing to show: "none" only where that is proven.
#[must_use]
pub fn nothing_in(what: &str, ranges: &str, sought: Sought) -> String {
    match sought {
        Sought::Exact => format!("no {what} in {ranges}, exact"),
        Sought::Members => format!("no {what} found in {ranges}: not every member of a family was tried"),
        Sought::Search => format!("no {what} found in {ranges}, approximate"),
        Sought::Proven => format!("no {what} in {ranges}"),
    }
}

/// What the note says about the dots, if anything: none to show, or not all of them.
fn note_for(dots: usize, cut: bool, sought: Sought, what: &str, ranges: [(f64, f64); 3]) -> Option<String> {
    if dots == 0 {
        // members left untried might be in the box
        let sought = if cut && sought == Sought::Exact { Sought::Members } else { sought };
        return Some(nothing_in(what, &box_words(ranges), sought));
    }
    (cut || sought == Sought::Members).then(|| format!("not every one of the {what} in the box may be shown"))
}

fn critical_dots(search: &CriticalVolume, ranges: [(f64, f64); 3]) -> Result<Dots, String> {
    let verdict = search.exact();
    let far = matches!(&verdict, Ok(Verdict::Found(found))
        if found.value.points.iter().any(|p| !family_reaches_any_box(&p.at, &p.indices)));
    let exact = match verdict {
        Ok(Verdict::Found(found)) => search.exact_in_box(&found.value, ranges).ok(),
        Ok(Verdict::None(_)) => Some((Vec::new(), false)),
        Ok(Verdict::CantTell(_)) | Err(_) => None,
    };
    let sought = sought_of(exact.is_some(), far);
    let (points, cut, shape_note) = match exact {
        Some((points, cut)) => (points, cut, None),
        None => {
            if search.cost() > crate::plot::MAX_PLOT_COST {
                return Err("too slow to search for critical points".to_string());
            }
            let found = search.find(ranges).map_err(|e| e.to_string())?;
            let why = found.shapes.reason("f", found.points.is_empty());
            (found.points, found.truncated, why)
        }
    };
    let dots: Vec<_> = points.iter().map(|p| (p.at, verdict_word(&p.verdict))).collect();
    let note = match shape_note {
        Some(why) => Some(format!("can't tell: {why}")),
        None => note_for(dots.len(), cut, sought, "critical points", ranges),
    };
    Ok((dots, note))
}

/// `far`: whether some family's members can't all be told from the box.
fn sought_of(exact: bool, far: bool) -> Sought {
    match (exact, far) {
        (true, false) => Sought::Exact,
        (true, true) => Sought::Members,
        (false, _) => Sought::Search,
    }
}

/// The word a singular point of the constraint is labelled with.
const SINGULAR: &str = "singular";

fn extrema_dots(search: &ConstrainedVolume, ranges: [(f64, f64); 3]) -> Result<Dots, String> {
    let verdict = search.exact();
    let far = matches!(&verdict, Ok(Verdict::Found(found))
        if found.value.points.iter().any(|p| !family_reaches_any_box(&p.at, &p.indices)));
    let exact = match verdict {
        Ok(Verdict::Found(found)) => search.exact_in_box(&found.value, ranges).ok(),
        Ok(Verdict::None(_)) => Some(mathcore::SpaceExtrema {
            points: Vec::new(),
            singular: Vec::new(),
            curves: Vec::new(),
            truncated: false,
        }),
        Ok(Verdict::CantTell(_)) | Err(_) => None,
    };
    let sought = sought_of(exact.is_some(), far);
    let found = match exact {
        Some(found) => found,
        None => {
            if search.cost() > crate::plot::MAX_PLOT_COST {
                return Err("too slow to search for extrema".to_string());
            }
            search.find(ranges).map_err(|e| e.to_string())?
        }
    };
    let mut dots: Vec<_> = found.points.iter().map(|p| (p.at, constrained_word(&p.verdict))).collect();
    dots.extend(found.singular.iter().map(|&(at, _)| (at, SINGULAR)));
    let note = if found.curves.is_empty() {
        note_for(dots.len(), found.truncated, sought, "extrema", ranges)
    } else {
        let why = curve_of_extrema("f", &found.curves, CurveShape::CurveOrSurface, dots.is_empty());
        Some(format!("can't tell: {why}"))
    };
    Ok((dots, note))
}

/// What a point of an exact answer is, as words: `: max`, or the singular point's sentence.
pub(crate) fn kind_words(kind: &ConstrainedKind) -> String {
    match kind {
        ConstrainedKind::Regular { verdict, .. } => format!(": {}", constrained_word(verdict)),
        ConstrainedKind::Singular => ": singular point of the constraint (its gradient is 0)".to_string(),
    }
}
