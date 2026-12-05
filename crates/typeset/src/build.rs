//! What `Syntax` and `Expr` conversions share: precedence, parentheses, names, numbers and
//! the infix forms. Each conversion walks its own tree and builds `Piece`s with these.

use std::collections::BTreeSet;

use mathcore::{Number, Rel};

use crate::math::{AccentKind, AtomKind, Fence, MAX_ATOMS, Math};

/// How tightly a piece binds, to know where it needs parentheses.
pub(crate) const ADD: u8 = 1;
pub(crate) const MUL: u8 = 2;
pub(crate) const NEG: u8 = 3;
pub(crate) const POW: u8 = 4;
pub(crate) const FRAC: u8 = 5;
pub(crate) const ATOM: u8 = 6;

/// A built display and how tightly it binds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub math: Math,
    pub prec: u8,
    /// The same display closed on its right, when `math` ends in a function applied without
    /// parentheses (`sin t`): anything written after it would run into the argument
    /// (`sin(t)*t` as `sin tt`), so a factor, an exponent or a `!` after it takes this one,
    /// `sin(t) t`.
    pub closed: Option<Box<Math>>,
}

impl Piece {
    pub(crate) fn new(math: Math, prec: u8) -> Piece {
        Piece { math, prec, closed: None }
    }

    /// This piece's display with nothing open on its right, for something to follow it.
    pub(crate) fn closed(self) -> Piece {
        match self.closed {
            Some(closed) => Piece::new(*closed, self.prec),
            None => self,
        }
    }

    pub(crate) fn atom(kind: AtomKind, text: &str) -> Piece {
        Piece::new(Math::atom(kind, text), ATOM)
    }
}

/// The modifier letter a field operation's operand name carries (mathcore, Step 9b).
const MARK: char = 'ᵛ';

/// What a conversion carries along: the names that are vectors and the budget of nodes.
pub(crate) struct Ctx<'a> {
    pub vectors: &'a BTreeSet<String>,
    nodes: usize,
    pub over: bool,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(vectors: &'a BTreeSet<String>) -> Ctx<'a> {
        Ctx { vectors, nodes: 0, over: false }
    }

    /// Counts one more node; false (and the whole display is too big) past the caps.
    pub(crate) fn visit(&mut self, depth: usize) -> bool {
        self.nodes += 1;
        if self.nodes > MAX_ATOMS || depth > mathcore::MAX_DEPTH {
            self.over = true;
        }
        !self.over
    }

    /// The finished display: `TooBig` if a cap was hit anywhere.
    pub(crate) fn finish(&self, piece: Piece) -> Math {
        if self.over { Math::TooBig } else { piece.math.capped() }
    }

    pub(crate) fn too_big() -> Piece {
        Piece::new(Math::TooBig, ATOM)
    }

    /// A name as it is shown: Greek spelled out becomes its letter, `ihat` a hatted i, a
    /// vector (or `force`d, as an operand of a vector operation) gets an arrow.
    pub(crate) fn name(&self, name: &str, force_vector: bool) -> Piece {
        let name = name.strip_suffix(MARK).unwrap_or(name);
        if let Some(unit) = unit_vector(name) {
            return Piece::new(Math::accent(AccentKind::Hat, Math::atom(AtomKind::Upright, unit)), ATOM);
        }
        let shown = name_math(name);
        if force_vector || self.vectors.contains(name) {
            Piece::new(Math::accent(AccentKind::Arrow, shown), ATOM)
        } else {
            Piece::new(shown, ATOM)
        }
    }
}

fn unit_vector(name: &str) -> Option<&'static str> {
    match name {
        "ihat" => Some("i"),
        "jhat" => Some("j"),
        "khat" => Some("k"),
        _other => None,
    }
}

/// The names that are Greek letters, spelled out (decision 3). `pi` is a constant in the
/// language and shown as π by `constant_math`; it is here too for a name that says it.
const GREEK: [(&str, char); 46] = [
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("iota", 'ι'),
    ("kappa", 'κ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("omicron", 'ο'),
    ("pi", 'π'),
    ("rho", 'ρ'),
    ("sigma", 'σ'),
    ("tau", 'τ'),
    ("upsilon", 'υ'),
    ("phi", 'φ'),
    ("chi", 'χ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Upsilon", 'Υ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
    ("varepsilon", 'ϵ'),
    ("vartheta", 'ϑ'),
    ("varphi", 'ϕ'),
    ("varrho", 'ϱ'),
    ("varsigma", 'ς'),
    ("hbar", 'ℏ'),
    ("ell", 'ℓ'),
    ("aleph", 'ℵ'),
    ("infinity", '∞'),
    ("inf", '∞'),
    ("partial", '∂'),
];

/// The letter a Greek name stands for.
#[must_use]
pub(crate) fn greek(name: &str) -> Option<char> {
    GREEK.iter().find(|(word, _)| *word == name).map(|&(_, letter)| letter)
}

/// An identifier as set: its Greek letter, `a_1` as a with a subscript 1, else its letters.
fn name_math(name: &str) -> Math {
    // a coordinate's hidden name (`P.x` is read as `Pˣ`, Steps 9a and 9c): P with a subscript x
    if let Some(base) = name.strip_suffix(['ˣ', 'ʸ', 'ᶻ'])
        && !base.is_empty()
    {
        let axis = match name.chars().last() {
            Some('ʸ') => "y",
            Some('ᶻ') => "z",
            _x => "x",
        };
        return Math::subscript(name_math(base), Math::atom(AtomKind::Ident, axis));
    }
    if let Some((base, sub)) = name.split_once('_')
        && !base.is_empty()
        && !sub.is_empty()
    {
        return Math::subscript(name_math(base), name_math(sub));
    }
    if name.chars().all(|c| c.is_ascii_digit()) {
        return Math::atom(AtomKind::Number, name);
    }
    match greek(name) {
        Some(letter) => Math::atom(AtomKind::Ident, &letter.to_string()),
        None => Math::atom(AtomKind::Ident, name),
    }
}

// ---- pieces ---------------------------------------------------------------------------

/// `piece`, in parentheses when it binds more loosely than `min`.
pub(crate) fn wrapped(piece: Piece, min: u8) -> Math {
    if piece.prec < min { Math::fenced(Fence::Paren, piece.math) } else { piece.math }
}

/// Appends `math` to a row's parts, splicing a row in so rows stay flat.
pub(crate) fn push(parts: &mut Vec<Math>, math: Math) {
    match math {
        Math::Row(inner) => parts.extend(inner),
        other => parts.push(other),
    }
}

pub(crate) fn row_of(items: Vec<Math>) -> Math {
    let mut parts = Vec::new();
    for item in items {
        push(&mut parts, item);
    }
    Math::Row(parts)
}

fn op(text: &str) -> Math {
    Math::atom(AtomKind::Operator, text)
}

pub(crate) fn symbol(text: &str) -> Math {
    Math::atom(AtomKind::Symbol, text)
}

/// A sign in front of a number or a negation: `−`.
pub(crate) fn minus() -> Math {
    symbol("−")
}

pub(crate) fn add(left: Piece, right: Piece) -> Piece {
    Piece::new(row_of(vec![left.math, op("+"), wrapped(right, ADD)]), ADD)
}

pub(crate) fn sub(left: Piece, right: Piece) -> Piece {
    let right = if right.prec <= ADD || right.prec == NEG { wrapped(right, ATOM) } else { right.math };
    Piece::new(row_of(vec![left.math, op("−"), right]), ADD)
}

/// Whether a display's first (or last) leaf is of this kind.
fn edge_is(math: &Math, first: bool, test: fn(&crate::math::Atom) -> bool) -> bool {
    match math {
        Math::Atom(atom) => test(atom),
        Math::Row(parts) => {
            let part = if first { parts.first() } else { parts.last() };
            part.is_some_and(|m| edge_is(m, first, test))
        }
        Math::Script { base, .. } if first => edge_is(base, true, test),
        Math::Space
        | Math::Frac(..)
        | Math::Script { .. }
        | Math::Root { .. }
        | Math::BigOp { .. }
        | Math::Cases(_)
        | Math::Matrix(_)
        | Math::Grid(_)
        | Math::Accent(..)
        | Math::Fenced(..)
        | Math::TooBig => false,
    }
}

fn is_number(atom: &crate::math::Atom) -> bool {
    atom.kind == AtomKind::Number
}

fn is_word(atom: &crate::math::Atom) -> bool {
    atom.kind == AtomKind::Upright && atom.text.chars().count() > 1
}

/// `a·b`: written side by side, with a dot where two numbers would run together, and a thin
/// space beside a function's name.
pub(crate) fn mul(left: Piece, right: Piece) -> Piece {
    // a call closed to make room (`sin(t) t`) keeps a space, as `sin t` had one
    let was_open = left.closed.is_some() && left.prec >= MUL;
    let left = wrapped(left.closed(), MUL);
    let right_closed = right.closed.clone();
    let right_bare = !(right.prec < MUL || right.prec == NEG);
    let right = if right_bare { right.math } else { wrapped(right, ATOM) };
    let numeric = edge_is(&right, true, is_number);
    let spaced = was_open || edge_is(&left, false, is_word) || edge_is(&right, true, is_word);
    let product = |right: Math| {
        let mut parts = vec![left.clone()];
        if numeric {
            parts.push(op("·"));
        } else if spaced {
            parts.push(Math::Space);
        }
        parts.push(right);
        row_of(parts)
    };
    // `x sin t` is still open on its right, as `sin t` is
    let closed = right_closed.filter(|_| right_bare).map(|c| Box::new(product(*c)));
    Piece { closed, ..Piece::new(product(right), MUL) }
}

pub(crate) fn div(left: Piece, right: Piece) -> Piece {
    Piece::new(Math::frac(left.math, right.math), FRAC)
}

pub(crate) fn pow(base: Piece, exponent: Piece) -> Piece {
    Piece::new(Math::superscript(wrapped(base.closed(), ATOM), exponent.math), POW)
}

pub(crate) fn neg(operand: Piece) -> Piece {
    let closed = operand.closed.clone().filter(|_| operand.prec >= MUL);
    let negated = |math: Math| row_of(vec![minus(), math]);
    let closed = closed.map(|c| Box::new(negated(*c)));
    Piece { closed, ..Piece::new(negated(wrapped(operand, MUL)), NEG) }
}

pub(crate) fn factorial(operand: Piece) -> Piece {
    Piece::new(row_of(vec![wrapped(operand.closed(), ATOM), symbol("!")]), ATOM)
}

pub(crate) fn abs(operand: Piece) -> Piece {
    Piece::new(Math::fenced(Fence::Bar, operand.math), ATOM)
}

/// `(a, b, c)` after something: a call's arguments.
pub(crate) fn arguments(args: Vec<Piece>) -> Math {
    Math::tuple(args.into_iter().map(|a| a.math).collect())
}

// ---- numbers and constants ------------------------------------------------------------

/// A number: digits, a stacked fraction for `1/3`, `m × 10ⁿ` for `1e20`; `approx(x)` shows x.
pub(crate) fn number(n: &Number) -> Piece {
    let text = n.to_string();
    let text = text.strip_prefix("approx(").and_then(|t| t.strip_suffix(')')).unwrap_or(&text);
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (math, prec) = if let Some((top, bottom)) = digits.split_once('/') {
        (Math::frac(Math::atom(AtomKind::Number, top), Math::atom(AtomKind::Number, bottom)), FRAC)
    } else if let Some((mantissa, exponent)) = digits.split_once('e') {
        let (exp_negative, exponent) = match exponent.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, exponent.strip_prefix('+').unwrap_or(exponent)),
        };
        let mut shown = vec![Math::atom(AtomKind::Number, exponent)];
        if exp_negative {
            shown.insert(0, minus());
        }
        let ten = Math::superscript(Math::atom(AtomKind::Number, "10"), Math::Row(shown));
        (row_of(vec![Math::atom(AtomKind::Number, mantissa), op("×"), ten]), MUL)
    } else {
        (Math::atom(AtomKind::Number, digits), ATOM)
    };
    if negative {
        Piece::new(row_of(vec![minus(), wrapped(Piece::new(math, prec), MUL)]), NEG)
    } else {
        Piece::new(math, prec)
    }
}

/// `pi` is π; `e` and `i` stand upright.
pub(crate) fn constant(name: &str) -> Piece {
    match name {
        "pi" => Piece::atom(AtomKind::Symbol, "π"),
        other => Piece::atom(AtomKind::Upright, other),
    }
}

// ---- conditions -----------------------------------------------------------------------

/// The inside of `{…}`, built.
pub(crate) enum Cond {
    NotEqual(Math, Math),
    Defined(Math),
    Compare(Vec<Math>, Vec<Rel>),
    Integer(Math),
}

fn relation(text: &str) -> Math {
    Math::atom(AtomKind::Relation, text)
}

pub(crate) fn condition(cond: Cond) -> Math {
    match cond {
        Cond::NotEqual(a, b) => row_of(vec![a, relation("≠"), b]),
        Cond::Defined(e) => row_of(vec![e, Math::Space, Math::atom(AtomKind::Upright, "defined")]),
        Cond::Integer(e) => row_of(vec![e, relation("∈"), Math::atom(AtomKind::Upright, "ℤ")]),
        Cond::Compare(sides, ops) => {
            let mut parts = Vec::new();
            for (i, side) in sides.into_iter().enumerate() {
                if i > 0 {
                    let rel = ops.get(i - 1).map_or("<", |rel| rel.symbol());
                    parts.push(relation(rel));
                }
                parts.push(side);
            }
            row_of(parts)
        }
    }
}

/// A value and its conditions: `x, x ≠ 0`.
pub(crate) fn guarded(value: Piece, conditions: Vec<Math>) -> Piece {
    let mut parts = vec![wrapped(value, ADD)];
    for cond in conditions {
        parts.push(Math::atom(AtomKind::Punct, ","));
        parts.push(cond);
    }
    Piece::new(row_of(parts), 0)
}

/// A piecewise function: a brace and a row for each piece, then `otherwise`.
pub(crate) fn cases(pieces: Vec<(Math, Math)>, otherwise: Option<Math>) -> Piece {
    let mut rows = pieces;
    if let Some(value) = otherwise {
        rows.push((value, Math::atom(AtomKind::Upright, "otherwise")));
    }
    Piece::new(Math::Cases(rows), ATOM)
}
