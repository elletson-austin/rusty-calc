//! What each row shows in the display column (front U, docs/design/display.md): the line as
//! it was written, its worked-out result if it has one, and which names are vectors. Pure,
//! from the reading the document already does; no typesetting here (the `typeset` crate turns
//! these into math, the app paints it), so the document knows no egui and no font.
//!
//! ```text
//! a = 2                       Shown: written [a, 2]
//! y = taylor(e^x, x, 0, 3)    Shown: written [y, taylor(…)], result 1 + x + …
//! G(x, y, z) = curl(F)        Shown: written [G(x, y, z), curl(F)], result (0, 0, 2)
//! plot y = x^2                Shown: written [y, x^2]
//!     plot                    Nothing: the row above shows it
//! # notes                     Nothing
//! z = f(x, q)                 Error: the message, shown in the column
//! tangent z = x^2 at (1, 2)   Shown: written [z, its plane], with the line's guards
//! ```

use std::collections::{BTreeMap, BTreeSet};

use crate::held::{held_expr, held_formula, rounded_matrix, rounded_shaped};
use mathcore::{
    BinOp, Cause, Constant, Definition, Definitions, Eigen, ExactEquilibria, Expr, FIELD_MARK,
    FoundEquilibria, IntegralStop, Matrix, Number, Refusal, Simplified, Solved, Syntax, Tag, Verdict,
    compile, component_name, eigen_call, expand_calculus, free_vars, is_map, mentions, parse_with,
    range_as_guards, read_syntax, rewrite_values, simplify, simplify_keeping_form, spell_greek, split_tuple,
};

use crate::actions::{Supported, supported};

use crate::points_list::PointList;
use crate::reading::{Item, Line, Reading, Shape, region_of, shape_of};
use crate::window::{Window, follows_view, searched};

/// What a row shows beside it.
#[derive(Debug, Clone, PartialEq)]
pub enum Display {
    /// A blank line, a comment, or a line that draws the row above it.
    Nothing,
    /// The line doesn't work out: its message, shown in the column (so not under the row).
    Error(String),
    Shown(Shown),
}

/// A line that displays: what was written, then (if an operation was worked out) the result.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// The sides of the line, written between `=` signs: `a = 2` has two, a formula such as
    /// `x^2 + y^2` has one. Never empty.
    pub written: Vec<Written>,
    /// After one more `=`: what an operation in the line worked out to.
    pub result: Option<Worked>,
    /// The names whose type is a vector field: each is drawn with an arrow wherever it appears.
    pub vectors: BTreeSet<String>,
}

/// One side of a line, as written.
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    Formula(Syntax),
    /// `(a, b, c)`: a point, a curve, or a field's components.
    Tuple(Vec<Syntax>),
    /// A vector's coordinates, stacked as a column (display.md, decision 8; Step 9c): a vector
    /// field's body, and `vector(2, 1)`.
    Column(Vec<Syntax>),
    /// Something the reader doesn't read as math (`x'` in a system): its text as typed.
    Text(String),
    /// A map, `x -> cos(x)`, shown x ↦ cos x (maps.md): its variable and its rule.
    Map {
        var: String,
        rule: Box<Written>,
    },
}

/// A result, worked out.
#[derive(Debug, Clone, PartialEq)]
pub enum Worked {
    Formula(Expr),
    /// A value worked out with a numeric integral: written after `≈`, with only the digits
    /// its error supports (at most six, as a decimal is shown here).
    Approximate(Expr),
    /// A point's, vector's or matrix's numbers, some known only to within an error: written
    /// after `≈`, those with only the digits their error supports.
    Rounded(Box<Worked>),
    /// A point's coordinates.
    Tuple(Vec<Expr>),
    /// A vector's, or a vector field's, components: a column (Step 9c).
    Column(Vec<Expr>),
    /// A matrix, in brackets, and its conditions after it (Step 9d).
    Matrix(Matrix),
    /// What a `solve(…)` row found: the roots, families or system as values, for the app to
    /// typeset (display.md, "solve rows"). A row with this has no `written` sides.
    Solved(Box<Verdict<Solved>>),
    /// An `integrate` or `eigen` with no answer: none (proven) or can't tell, in words. A
    /// row with this has no `written` sides.
    Unanswered(Refusal),
    /// What `eigen(A)` found: each eigenvalue with its vectors (Step 9f).
    Eigen(Eigen),
    /// The points of a `critical(…)` or `extrema(…)` row (space_search.rs). A row with this
    /// has no `written` sides.
    Points(PointList),
    /// What an `equilibria` line lists (docs/design/equilibria.md). A row with this has no
    /// `written` sides.
    Equilibria(EquilibriaList),
}

/// A system's equilibria, as an `equilibria` line lists them.
#[derive(Debug, Clone, PartialEq)]
pub enum EquilibriaList {
    /// Exact, over the whole plane. `names` are the state variables; `about` the decimals of
    /// each point, worked out with the list.
    Exact { names: Vec<String>, found: ExactEquilibria, about: Vec<PointDecimals> },
    /// Found by the search in `range` (the first state variable's, then the second's):
    /// approximate, and only what was found. `eigenvalues` (real part, imaginary part) for
    /// each point.
    Found {
        names: Vec<String>,
        range: Vec<(f64, f64)>,
        found: FoundEquilibria,
        eigenvalues: Vec<Vec<(f64, f64)>>,
    },
}

/// The decimals beside an exact equilibrium's long values (mathcore's `long_decimals`).
#[derive(Debug, Clone, PartialEq)]
pub struct PointDecimals {
    /// The coordinates'.
    pub at: Option<Vec<String>>,
    /// Each outcome's eigenvalues'.
    pub eigen: Vec<Option<Vec<String>>>,
}

/// The words that are worked out while the line is read: a line using one shows its result.
const OPERATIONS: [&str; 15] = [
    "approx",
    "expand",
    "factor",
    "apart",
    "taylor",
    "tangent",
    "hessdet",
    "diff",
    "integrate",
    "det",
    "inverse",
    "transpose",
    "rref",
    "rank",
    "jacobian",
];

/// The display of every line, in order.
#[must_use]
pub(crate) fn displays(lines: &[Line], reading: &Reading, window: &Window) -> Vec<Display> {
    let defs = reading.resolved();
    let names = Names::of(reading);
    let vectors = vector_names(defs);
    lines
        .iter()
        .zip(reading.lines())
        .map(|(line, read)| display_of(line, &read.item, defs, &names, &vectors, window))
        .collect()
}

/// `old`, with the rows whose answer follows the view worked out again over `window`; the
/// rest are kept (an exact answer is the same over every range).
#[must_use]
pub(crate) fn displays_again(
    lines: &[Line],
    reading: &Reading,
    old: &[Display],
    window: &Window,
) -> Vec<Display> {
    let defs = reading.resolved();
    let names = Names::of(reading);
    let vectors = vector_names(defs);
    lines
        .iter()
        .zip(reading.lines())
        .zip(old)
        .map(|((line, read), display)| {
            if follows_view(display) {
                display_of(line, &read.item, defs, &names, &vectors, window)
            } else {
                display.clone()
            }
        })
        .collect()
}

/// Some text (a plot's label in the legend) as it would be written, read against the
/// definitions like a row of its own: its sides, no result. Bounded like a row's.
#[must_use]
pub(crate) fn shown_text(reading: &Reading, text: &str) -> Shown {
    let names = Names::of(reading);
    let vectors = vector_names(reading.resolved());
    let written = if is_map(text) {
        vec![map_written(text, &names)]
    } else {
        sides(text).iter().map(|t| written(t, &names, &[])).collect()
    };
    Shown { written, result: None, vectors }
}

/// The caption under a typed row (R3h, decision 8), in class notation: `f : ℝ² → ℝ` for a
/// named function, `P ∈ ℝ²` for a named value, the type alone for a formula row (`ℝ² → ℝ`, a
/// system's `ℝ × ℝ² → ℝ²`). `None` for a line without a type (drawing lines, errors, blank
/// lines) and when `types off` hides them.
#[must_use]
pub fn type_caption(doc: &crate::Document, id: crate::ObjectId) -> Option<String> {
    if !doc.view().types_shown() {
        return None;
    }
    let reading = doc.reading_of(id)?;
    let ty = reading.ty.as_ref()?;
    // points say how many there are, which their type doesn't
    if let Item::Definition(definition) = &reading.item
        && let Some(grid) = doc.resolved().grid(definition.name())
    {
        return Some(grid.caption());
    }
    // and a value at a grid's points says whose
    if let Item::Definition(definition) = &reading.item
        && let Some(points) = doc.resolved().values_at(definition.name())
    {
        let (name, points) = (shown_name(definition.name()), shown_name(points));
        return Some(format!("{name} ∈ {ty} at each of {points}'s points"));
    }
    Some(match &reading.item {
        Item::Definition(definition) if ty.input().is_empty() => {
            format!("{} ∈ {ty}", shown_name(definition.name()))
        }
        Item::Definition(definition) => format!("{} : {ty}", shown_name(definition.name())),
        Item::Function(_)
        | Item::Plot(_)
        | Item::Solve { .. }
        | Item::Unanswered(_)
        | Item::Error(_)
        | Item::Blank
        | Item::Comment => ty.to_string(),
    })
}

/// A name as the display column sets it: a Greek name as its letter (`theta` is θ), its
/// primes kept.
fn shown_name(name: &str) -> String {
    let letters = name.trim_end_matches('\'');
    match mathcore::greek_letter(letters) {
        Some(letter) => format!("{letter}{}", &name[letters.len()..]),
        None => name.to_string(),
    }
}

/// The names shown with an arrow: every vector field (not a named surface, R3g), and every
/// defined vector (not point).
fn vector_names(defs: &Definitions) -> BTreeSet<String> {
    let fields = defs.vectors().keys().filter(|n| defs.surface(n).is_none()).cloned();
    let vectors = defs.points().keys().filter(|n| defs.shaped(n).is_some_and(|s| s.tag() == Tag::Vector));
    fields.chain(vectors.cloned()).collect()
}

/// The names the reader needs to tokenize by.
#[derive(Clone)]
struct Names {
    variables: BTreeSet<String>,
    functions: BTreeSet<String>,
    /// The vector fields and their sizes, for mathcore's rewrite of field operations.
    vectors: BTreeMap<String, usize>,
    /// The points and vectors and their sizes, for `P.x`.
    points: BTreeMap<String, usize>,
}

impl Names {
    fn of(reading: &Reading) -> Names {
        let defs = reading.resolved();
        let mut names = Names {
            variables: BTreeSet::new(),
            functions: BTreeSet::new(),
            vectors: defs.vectors().clone(),
            points: defs.points().clone(),
        };
        for read in reading.lines() {
            if let Item::Definition(d) = &read.item {
                let set = if d.is_function() { &mut names.functions } else { &mut names.variables };
                let _ = set.insert(d.name().to_string());
            }
        }
        // `P.x` is read as the hidden name of that coordinate
        for (name, count) in &names.points {
            names.variables.extend((0..*count).map(|index| component_name(name, index)));
        }
        names
    }
}

fn display_of(
    line: &Line,
    item: &Item,
    defs: &Definitions,
    names: &Names,
    vectors: &BTreeSet<String>,
    window: &Window,
) -> Display {
    let shown = |written: Vec<Written>, result: Option<Worked>| {
        Display::Shown(Shown { written, result, vectors: vectors.clone() })
    };
    match item {
        Item::Blank | Item::Comment => Display::Nothing,
        Item::Error(_) if line.text.trim().is_empty() => Display::Nothing,
        Item::Error(message) => Display::Error(message.clone()),
        Item::Unanswered(refusal) => shown(Vec::new(), Some(Worked::Unanswered(refusal.clone()))),
        Item::Definition(definition) => {
            let written = definition_sides(definition, names);
            let result = result_of(definition, &written[1], definition.body(), defs);
            let (written, result) = vectors_as_columns(definition, written, result, defs);
            shown(written, result)
        }
        Item::Function(text) if is_map(text) => shown(vec![map_written(text, names)], None),
        Item::Function(text) => {
            let texts = sides(text);
            let written: Vec<Written> = texts.iter().map(|t| written(t, names, &[])).collect();
            let result = texts.last().zip(written.last()).and_then(|(t, w)| formula_result(t, w, defs));
            // an answer that is a reason stands alone, as a `solve(…)` row's does
            if matches!(result, Some(Worked::Unanswered(_))) {
                return shown(Vec::new(), result);
            }
            shown(written, result)
        }
        // the reading searched the default range: another view's is searched again
        Item::Solve { call, answer } => {
            let range = window.view[0];
            let again = (searched(answer) && range != crate::DEFAULT_RANGE)
                .then(|| crate::solve_rows::answer(call, defs, range).ok())
                .flatten();
            shown(Vec::new(), Some(Worked::Solved(again.map_or_else(|| answer.clone(), Box::new))))
        }
        // a `critical(…)` or `extrema(…)` row lists its points (space_search.rs)
        Item::Plot(plot) if let Some(space) = plot.space_of() => match space.list(window.bounds, defs) {
            Ok(list) => shown(Vec::new(), Some(Worked::Points(list))),
            Err(message) => Display::Error(message),
        },
        // an `equilibria` line lists its points (equilibria.md, decision 5): exact, or found
        // over what the view shows, the 3D box for a system in space
        Item::Plot(plot)
            if plot.kind() == crate::PlotKind::Equilibria
                && let Some(equilibria) = plot.equilibria_of() =>
        {
            let ranges =
                if equilibria.dimension() == 2 { window.view[..2].to_vec() } else { window.bounds.to_vec() };
            let exact = plot.exact_equilibria().expect("an `equilibria` line's plot searches for them");
            let listed = crate::equilibria_rows::list(equilibria, exact, &ranges).and_then(|listed| {
                // a search on values with errors is listed by what they support
                Ok(match crate::equilibria_rows::told(equilibria, &listed, defs)? {
                    Some(points) => Worked::Points(points),
                    None => Worked::Equilibria(listed),
                })
            });
            match listed {
                Ok(worked) => shown(Vec::new(), Some(worked)),
                Err(message) => Display::Error(message.to_string()),
            }
        }
        Item::Plot(_) if line.indent > 0 => Display::Nothing,
        Item::Plot(plot) => match shape_of(line) {
            Shape::Row { formula, .. } => {
                // a tangent row shows the line or plane it draws, not its graph
                let formula = plot.tangent_plane().map_or(formula, |t| t.plane.text.clone());
                // a restriction belongs to the last side: `y = x^2 {x > 0}`
                let formula = match region_of(line) {
                    Some(region) => format!("{formula} {region}"),
                    None => formula,
                };
                let texts = sides(&formula);
                let written: Vec<Written> = texts.iter().map(|t| written(t, names, &[])).collect();
                shown(written, None)
            }
            Shape::Blank
            | Shape::Comment
            | Shape::Definition(_)
            | Shape::Function(_)
            | Shape::Solve(_)
            | Shape::Space(_)
            | Shape::Indented { .. }
            | Shape::Error(_) => Display::Nothing,
        },
    }
}

/// The two sides of a definition: `f(x, y)` and its body (a tuple for a field).
fn definition_sides(definition: &Definition, names: &Names) -> Vec<Written> {
    let params = definition.params();
    let head = if params.is_empty() {
        Syntax::Name { name: definition.name().to_string(), pos: 0 }
    } else {
        Syntax::UserCall {
            name: definition.name().to_string(),
            args: params.iter().map(|p| Syntax::Name { name: p.clone(), pos: 0 }).collect(),
            pos: 0,
        }
    };
    let body =
        grid_written(definition.body(), names).unwrap_or_else(|| written(definition.body(), names, params));
    vec![Written::Formula(head), body]
}

/// A vector's value is a column and a point's a tuple (Step 9c; display.md, decision 8): a
/// vector field's tuple body and `vector(2, 1)` become columns; a point or vector worked out
/// from other values (`P + v`, `2*ihat`) adds its value as the result.
fn vectors_as_columns(
    definition: &Definition,
    mut written: Vec<Written>,
    result: Option<Worked>,
    defs: &Definitions,
) -> (Vec<Written>, Option<Worked>) {
    let name = definition.name();
    // a field's components in a column; a named surface's stay a list, its points' (R3g)
    if defs.vectors().contains_key(name) && defs.surface(name).is_none() {
        let result = result.map(|worked| match worked {
            Worked::Tuple(parts) => Worked::Column(parts),
            other @ (Worked::Formula(_)
            | Worked::Approximate(_)
            | Worked::Rounded(_)
            | Worked::Column(_)
            | Worked::Matrix(_)
            | Worked::Solved(_)
            | Worked::Unanswered(_)
            | Worked::Eigen(_)
            | Worked::Points(_)
            | Worked::Equilibria(_)) => other,
        });
        if let Written::Tuple(parts) = &written[1] {
            written[1] = Written::Column(parts.clone());
        }
        return (written, result);
    }
    let Some(shaped) = defs.shaped(name) else {
        let rounded = defs.matrix(name).zip(defs.holding().and_then(|held| held.matrix(name)));
        let rounded = rounded.and_then(|(plain, held)| rounded_matrix(plain, held, defs));
        return (written, rounded.or(result));
    };
    let worked: fn(Vec<Expr>) -> Worked = match shaped.tag() {
        Tag::Point => Worked::Tuple,
        Tag::Vector => Worked::Column,
    };
    let rounded = rounded_shaped(name, defs, worked);
    match &written[1] {
        // a point written as its coordinates is its own display
        Written::Tuple(_) if shaped.tag() == Tag::Point => (written, rounded),
        Written::Formula(Syntax::Call { name, args, .. }) if name == "vector" && args.len() > 1 => {
            written[1] = Written::Column(args.clone());
            (written, rounded)
        }
        Written::Formula(_)
        | Written::Tuple(_)
        | Written::Column(_)
        | Written::Text(_)
        | Written::Map { .. } => {
            let plain = worked(shaped.parts().to_vec());
            (written, Some(rounded.unwrap_or(plain)))
        }
    }
}

/// The result of a definition: a field operation's components, or an operation worked out.
fn result_of(definition: &Definition, written: &Written, body: &str, defs: &Definitions) -> Option<Worked> {
    if definition.vector_parts().is_none()
        && let Some(count) = definition.vector_length()
    {
        // each component is `G(x, y, z).x`, worked out by the reader as it is for any text
        let call = format!("{}({})", definition.name(), definition.params().join(", "));
        let parts: Option<Vec<Expr>> = ["x", "y", "z"]
            .iter()
            .take(count)
            .map(|axis| parse_with(&format!("{call}.{axis}"), defs).ok())
            .collect();
        return parts.map(Worked::Tuple);
    }
    if definition.is_function() {
        // the parameters are only known to the definition's own body: worked out as the
        // function called on them, `f(x)`, which reads the body with them in place
        let Written::Formula(syntax) = written else { return None };
        if !has_operation(syntax) {
            return None;
        }
        let call = format!("{}({})", definition.name(), definition.params().join(", "));
        let (expr, simplified) = worked_out(&call, defs).ok()?;
        return integral_result(&call, &expr, &simplified, defs)
            .unwrap_or_else(|| Some(Worked::Formula(simplified.to_expr())));
    }
    formula_result(body, written, defs)
}

/// The result of a formula (the last side of a row), when an operation is in it.
fn formula_result(text: &str, written: &Written, defs: &Definitions) -> Option<Worked> {
    let Written::Formula(syntax) = written else { return None };
    // `eigen(A)`: the eigenvalues with their vectors (Step 9f)
    if let Ok(Some(found)) = eigen_call(text, defs) {
        return Some(match found {
            Verdict::Found(found) => Worked::Eigen(found.value),
            Verdict::None(proof) => Worked::Unanswered(Refusal::None(proof.to_string())),
            Verdict::CantTell(why) => Worked::Unanswered(Refusal::CantTell(why)),
        });
    }
    // a matrix worked out from others (`A*B`, `inverse(A)`, `jacobian(F)`); one written out is its own display
    if !matches!(syntax, Syntax::Matrix(_))
        && let Some(matrix) = crate::vector_rows::matrix_of(text, defs)
    {
        let held = defs.holding().and_then(|held| crate::vector_rows::matrix_of(text, held));
        let rounded = held.and_then(|held| rounded_matrix(&matrix, &held, defs));
        return Some(rounded.unwrap_or(Worked::Matrix(matrix)));
    }
    if !has_operation(syntax) {
        return constant_value(text, syntax, defs);
    }
    let (expr, simplified) = worked_out(text, defs).ok()?;
    integral_result(text, &expr, &simplified, defs)
        .unwrap_or_else(|| Some(Worked::Formula(simplified.to_expr())))
}

/// A value with no variables and a numeric integral or an uncertain constant in it, as `show`
/// would give it but to the column's six digits: `≈` and what its error supports, or why it
/// can't tell. `None` for anything else; `Some(None)` where there is no value to show.
fn integral_result(
    text: &str,
    expr: &Expr,
    simplified: &Simplified,
    defs: &Definitions,
) -> Option<Option<Worked>> {
    if !free_vars(&simplified.expr).is_empty() {
        let form = asks_for_a_form(text);
        return match held_formula(text, defs, &simplified.expr, form, 6) {
            Ok(None) => None,
            Ok(Some(Ok(formula))) => Some(Some(Worked::Approximate(formula))),
            Ok(Some(Err(why))) => Some(Some(Worked::Unanswered(Refusal::CantTell(why)))),
            Err(_) => Some(None),
        };
    }
    let held = match held_expr(text, defs, &simplified.expr) {
        Ok(held) => held,
        Err(_) => return Some(None),
    };
    if let Some(exact @ Expr::Num(_)) = &held {
        return Some(Some(Worked::Formula(exact.clone())));
    }
    if held.is_none() && (!free_vars(expr).is_empty() || matches!(simplified.expr, Expr::Num(_))) {
        return None;
    }
    let complex = mentions(expr, Constant::I) || mentions(&simplified.expr, Constant::I);
    let why = match defs.estimate_constant(held.as_ref().unwrap_or(expr), complex).ok()?? {
        Verdict::Found(found) => match supported(found.value, 6) {
            Some(Supported::Digits(re, im)) => return Some(number(&re, &im).map(Worked::Approximate)),
            Some(Supported::Number(_)) => return None,
            None => Cause::NumericIntegral(IntegralStop::NoDigits).into(),
        },
        Verdict::None(proof) => return Some(Some(Worked::Unanswered(Refusal::None(proof.to_string())))),
        Verdict::CantTell(why) => why,
    };
    Some(Some(Worked::Unanswered(Refusal::CantTell(why))))
}

/// Two parts, each written as a number, as the expression `a + b*i`.
pub(crate) fn number(re: &str, im: &str) -> Option<Expr> {
    let real = |text: &str| text.parse().ok().map(|x| Expr::Num(Number::Approx(x)));
    if im == "0" {
        return real(re);
    }
    let imaginary = Expr::bin(BinOp::Mul, real(im)?, Expr::Const(Constant::I));
    if re == "0" { Some(imaginary) } else { Some(Expr::bin(BinOp::Add, real(re)?, imaginary)) }
}

/// A row with no operation whose value is a constant (`sin(theta)` with `theta = 2`, `a + 1`,
/// `f(2)`): that value, exact when it simplifies to a number, else the decimal `approx`
/// would give. Nothing for a bare number (`2`, the right side of `a = 2`), for a row with a
/// variable left in it, or where the value isn't a finite real.
fn constant_value(text: &str, syntax: &Syntax, defs: &Definitions) -> Option<Worked> {
    if matches!(syntax, Syntax::Num(_)) {
        return None;
    }
    let (expr, simplified) = worked_out(text, defs).ok()?;
    if !free_vars(&expr).is_empty() {
        return None;
    }
    if let Some(worked) = integral_result(text, &expr, &simplified, defs) {
        return worked;
    }
    let value = simplified.to_expr();
    if matches!(value, Expr::Num(_)) {
        return Some(Worked::Formula(value));
    }
    let number = compile(&expr, &[]).ok()?.eval(&[]);
    if !number.is_finite() {
        return None;
    }
    // six significant digits, as the log prints a decimal (`sin θ = 0.909297`)
    let shown: f64 = format!("{number:.5e}").parse().ok()?;
    Some(Worked::Formula(Expr::Num(Number::Approx(shown))))
}

/// `text` worked out as `show` and the display column both show it: parsed, every
/// `diff` taken (parsing keeps it as d/dx until compiled), then simplified, in the form
/// asked for if the line is one `factor(…)`, `expand(…)` or `apart(…)` (never swapped for a
/// smaller one, C2 decision 12). Also the expression before simplifying: what `show`
/// evaluates, undefined wherever a guard fails.
pub(crate) fn worked_out(text: &str, defs: &Definitions) -> mathcore::Result<(Expr, Simplified)> {
    let expr = expand_calculus(&parse_with(text, defs)?)?;
    let simplified = if asks_for_a_form(text) { simplify_keeping_form(&expr) } else { simplify(&expr) };
    Ok((expr, simplified))
}

/// Whether `text` is one call to `factor`, `expand` or `apart`, as a whole: `factor(x^2 - 1)`, but not
/// `factor(x) + 1` or `factor(x)*expand(y)`.
pub(crate) fn asks_for_a_form(text: &str) -> bool {
    let text = text.trim();
    let Some(inside) = ["factor(", "expand(", "apart("].iter().find_map(|name| text.strip_prefix(name))
    else {
        return false;
    };
    let mut depth = 1usize; // the parenthesis after the name closes at the very end
    for (i, ch) in inside.char_indices() {
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth == 0 {
                return i + 1 == inside.len();
            }
        }
    }
    false
}

/// Whether a bare row is an answer: it calls one of the operations that are worked out
/// (`diff(…)`, `expand(…)`), and they work out. Such a row shows its result even when it
/// can't be drawn (`diff(sin(t)*t, t)`: plots use x, y, z, but the derivative is still an
/// answer; a `plot` under it says why). The operations are built-in words, so no defined
/// names are needed to find them.
pub(crate) fn is_an_answer(text: &str, defs: &Definitions) -> bool {
    read_syntax(text, &BTreeSet::new(), &BTreeSet::new()).is_ok_and(|syntax| has_operation(&syntax))
        && worked_out(text, defs).is_ok()
}

/// Whether `syntax` calls one of the operations that are worked out.
fn has_operation(syntax: &Syntax) -> bool {
    match syntax {
        Syntax::Num(_) | Syntax::Const(_) | Syntax::Name { .. } => false,
        Syntax::Neg(inner) | Syntax::Factorial(inner) | Syntax::Abs(inner) => has_operation(inner),
        Syntax::Tuple(items) => items.iter().any(has_operation),
        Syntax::Matrix(rows) => rows.iter().flatten().any(has_operation),
        // `A[1, 2]` is a number worked out of a matrix
        Syntax::Entry { .. } => true,
        Syntax::Bin(_, left, right) => has_operation(left) || has_operation(right),
        Syntax::Call { name, args, .. } => {
            OPERATIONS.contains(&name.as_str()) || args.iter().any(has_operation)
        }
        Syntax::UserCall { args, .. } => args.iter().any(has_operation),
        Syntax::Guarded(value, _) => has_operation(value),
        Syntax::Piecewise { pieces, otherwise } => {
            pieces.iter().any(|(_, v)| has_operation(v)) || otherwise.as_deref().is_some_and(has_operation)
        }
    }
}

/// `text` split at the `=` signs that are relations of the line itself: not inside brackets
/// or braces, and not part of `<=`, `>=`, `!=`, `==`.
fn sides(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let (mut depth, mut start) = (0usize, 0usize);
    let mut parts = Vec::new();
    for (k, &(at, c)) in chars.iter().enumerate() {
        match c {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth = depth.saturating_sub(1),
            '=' if depth == 0 => {
                let before = k.checked_sub(1).map(|j| chars[j].1);
                let after = chars.get(k + 1).map(|&(_, c)| c);
                let part_of_longer =
                    matches!(before, Some('<' | '>' | '!' | '=' | '≤' | '≥' | '≠')) || after == Some('=');
                if !part_of_longer {
                    parts.push(&text[start..at]);
                    start = at + 1;
                }
            }
            _other => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// One side, read: a tuple, a formula, or (if the reader can't) its text.
fn written(text: &str, names: &Names, params: &[String]) -> Written {
    if let Some((parts, rest)) = split_tuple(text)
        && rest.is_empty()
        && parts.len() > 1
    {
        let read: Option<Vec<Syntax>> = parts.iter().map(|p| read_syntax_of(p, names, params)).collect();
        return match read {
            Some(parts) => Written::Tuple(parts),
            None => Written::Text(text.trim().to_string()),
        };
    }
    // a curve's or surface's range is set as its guards, `(…), 0 ≤ t ≤ 6π` (R3f)
    if let Some((parts, rest)) = split_tuple(text)
        && parts.len() > 1
        && let Some(guards) = range_as_guards(rest)
    {
        let tuple = &text.trim()[..text.trim().len() - rest.len()];
        if let Some(syntax) = read_syntax_of(&format!("{} {guards}", tuple.trim()), names, params) {
            return Written::Formula(syntax);
        }
    }
    match read_syntax_of(text, names, params) {
        Some(syntax) => Written::Formula(syntax),
        None => Written::Text(text.trim().to_string()),
    }
}

/// `grid(a, b, n)`, set as the call it looks like.
fn grid_written(body: &str, names: &Names) -> Option<Written> {
    let args = mathcore::grid_arguments(body)?;
    let args = args.iter().map(|a| read_syntax_of(a, names, &[])).collect::<Option<Vec<_>>>()?;
    Some(Written::Formula(Syntax::Call { name: "grid".to_string(), args, pos: 0 }))
}

/// A map's row, `name -> rule`: the name is the row's, whatever else it means outside.
fn map_written(text: &str, names: &Names) -> Written {
    let (name, rule) = text.split_once("->").unwrap_or((text, ""));
    let var = spell_greek(name.trim());
    let mut names = names.clone();
    names.functions.remove(&var);
    let rule = Box::new(written(rule.trim(), &names, std::slice::from_ref(&var)));
    Written::Map { var, rule }
}

/// `text` read as the display needs it, after mathcore's own rewrite of field operations
/// (`nabla f` is `grad(f)`, `|F|` is `norm(F)`, an operand `F` in `div(F)` is marked), the
/// one `work_out` does before reading.
fn read_syntax_of(text: &str, names: &Names, params: &[String]) -> Option<Syntax> {
    let mut variables = names.variables.clone();
    variables.extend(params.iter().cloned());
    let text = rewrite_values(text, &names.vectors, &names.points, &names.functions).ok()?;
    if text.contains(FIELD_MARK) {
        // an operand is a name (`Fᵛ`), not a call
        variables.extend(names.functions.iter().map(|name| format!("{name}{FIELD_MARK}")));
    }
    read_syntax(&text, &variables, &names.functions).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_split_at_the_lines_own_equals_signs() {
        assert_eq!(sides("z = x^2 + y"), ["z ", " x^2 + y"]);
        assert_eq!(sides("a = b = c"), ["a ", " b ", " c"]);
        // not inside brackets or braces
        assert_eq!(sides("y = f(t = 1) {x = 0}"), ["y ", " f(t = 1) {x = 0}"]);
        assert_eq!(sides("y = (a, (b = 1), c)"), ["y ", " (a, (b = 1), c)"]);
        // not part of a longer relation
        for text in ["x <= 1", "x >= 1", "x != 1", "x == 1", "x ≤= 1"] {
            assert_eq!(sides(text), [text], "{text}");
        }
        // a stray closing bracket doesn't make the depth go below 0
        assert_eq!(sides(") = 1"), [") ", " 1"]);
    }

    #[test]
    fn a_form_is_asked_for_by_one_call_as_a_whole() {
        assert!(asks_for_a_form("factor(x^2 - 1)"));
        assert!(asks_for_a_form(" expand(((u + 1))^2) "));
        assert!(asks_for_a_form("apart(1/((x - 1)*(x + 1)))"));
        assert!(!asks_for_a_form("factor(x) + 1"));
        assert!(!asks_for_a_form("factor(x)*expand(y)"));
        assert!(!asks_for_a_form("factor((x)"));
        assert!(!asks_for_a_form("simplify(x)"));
    }

    #[test]
    fn an_operation_anywhere_in_a_formula_counts() {
        let has = |text: &str| {
            let names = BTreeSet::from(["f".to_string()]);
            has_operation(&read_syntax(text, &BTreeSet::new(), &names).expect(text))
        };
        assert!(has("diff(x^2, x) + 1"));
        assert!(has("1 + diff(x^2, x)"));
        assert!(has("{x < 0: diff(x^2, x), x}"));
        assert!(has("{x < 0: x, diff(x^2, x)}"));
        assert!(has("-|f(expand(x))|"));
        assert!(!has("{x < 0: x, x^2}"));
        assert!(!has("sin(x) + f(x)"));
    }
}
