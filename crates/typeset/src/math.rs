//! The display tree: math as it is written by hand, before any font is involved.
//!
//! Plain owned data, like `Expr`. It says what to draw (a fraction, a radical, Σ with its
//! limits), not where: `layout` does that.

/// The deepest a `Math` may nest. A `Syntax` level makes up to three levels here (a fence,
/// a row, a script), and layout recurses once per level: this keeps it inside a 1 MB stack
/// in a debug build (tests/stress.rs).
pub const MAX_MATH_DEPTH: usize = 3 * mathcore::MAX_DEPTH;

/// The most atoms (and other leaves) a display holds; past it the display is `TooBig`.
pub const MAX_ATOMS: usize = 5_000;

/// What an atom is, which decides how it is set: the face and the space around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomKind {
    /// A name or letter: italic (`x`, `θ`, `F`).
    Ident,
    /// Upright letters: a function's name (`sin`), `e`, `i`, `d`, words (`for`).
    Upright,
    /// Digits (and a decimal point).
    Number,
    /// A binary operator (`+`, `−`, `·`, `×`): space on both sides.
    Operator,
    /// A relation (`=`, `<`, `≠`, `∈`): wider space on both sides.
    Relation,
    /// A comma: space after.
    Punct,
    /// A symbol with no space around it (`∇`, `∞`, a prefix minus, `!`, a prime).
    Symbol,
}

/// A run of characters set as one: `sin`, `123`, `θ`, `+`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Atom {
    pub kind: AtomKind,
    pub text: String,
}

/// The mark over a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentKind {
    /// A vector's arrow: F⃗.
    Arrow,
    /// A unit vector's hat: î.
    Hat,
}

/// The brackets around a body; they grow to its height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fence {
    Paren,
    Bracket,
    /// `|x|`
    Bar,
    /// `‖F⃗‖`
    DoubleBar,
}

impl Fence {
    /// The opening and closing characters.
    #[must_use]
    pub fn chars(self) -> (char, char) {
        match self {
            Fence::Paren => ('(', ')'),
            Fence::Bracket => ('[', ']'),
            Fence::Bar => ('|', '|'),
            Fence::DoubleBar => ('‖', '‖'),
        }
    }
}

/// A big operator; where its limits go depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigOpKind {
    /// Σ, limits above and below.
    Sum,
    /// ∏, limits above and below.
    Product,
    /// ∫, limits at the side.
    Integral,
}

impl BigOpKind {
    #[must_use]
    pub fn symbol(self) -> char {
        match self {
            BigOpKind::Sum => 'Σ',
            BigOpKind::Product => '∏',
            BigOpKind::Integral => '∫',
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Math {
    /// Things side by side on one baseline.
    Row(Vec<Math>),
    Atom(Atom),
    /// A thin space (a sixth of an em), as in `sin x`.
    Space,
    /// A stacked fraction: numerator over denominator.
    Frac(Box<Math>, Box<Math>),
    /// A base with a superscript and/or a subscript.
    Script {
        base: Box<Math>,
        sup: Option<Box<Math>>,
        sub: Option<Box<Math>>,
    },
    /// A radical; `index` is the small number at its left (`∛`).
    Root {
        index: Option<Box<Math>>,
        radicand: Box<Math>,
    },
    /// Σ, ∏ or ∫ with its limits (an empty row is no limit); what it applies to follows it
    /// in the row.
    BigOp {
        kind: BigOpKind,
        lower: Box<Math>,
        upper: Box<Math>,
    },
    /// A piecewise function: a big brace and a (value, condition) row for each piece.
    Cases(Vec<(Math, Math)>),
    /// A grid of cells in parentheses, row by row. Short rows are padded with blanks.
    Matrix(Vec<Vec<Math>>),
    /// The same grid in square brackets: a matrix as a value (Step 9d); a vector is `Matrix`.
    Grid(Vec<Vec<Math>>),
    Accent(AccentKind, Box<Math>),
    Fenced(Fence, Box<Math>),
    /// What a display too deep or too long for the caps becomes.
    TooBig,
}

impl Math {
    #[must_use]
    pub fn atom(kind: AtomKind, text: &str) -> Math {
        Math::Atom(Atom { kind, text: text.to_string() })
    }

    #[must_use]
    pub fn row(parts: Vec<Math>) -> Math {
        Math::Row(parts)
    }

    #[must_use]
    pub fn frac(numerator: Math, denominator: Math) -> Math {
        Math::Frac(Box::new(numerator), Box::new(denominator))
    }

    #[must_use]
    pub fn superscript(base: Math, sup: Math) -> Math {
        Math::Script { base: Box::new(base), sup: Some(Box::new(sup)), sub: None }
    }

    #[must_use]
    pub fn subscript(base: Math, sub: Math) -> Math {
        Math::Script { base: Box::new(base), sup: None, sub: Some(Box::new(sub)) }
    }

    #[must_use]
    pub fn accent(kind: AccentKind, body: Math) -> Math {
        Math::Accent(kind, Box::new(body))
    }

    #[must_use]
    pub fn fenced(fence: Fence, body: Math) -> Math {
        Math::Fenced(fence, Box::new(body))
    }

    /// Items in parentheses, separated by commas: a point, `(1, 2, 3)` (decision 8).
    #[must_use]
    pub fn tuple(items: Vec<Math>) -> Math {
        let mut parts = Vec::new();
        for (i, item) in items.into_iter().enumerate() {
            if i > 0 {
                parts.push(Math::atom(AtomKind::Punct, ","));
            }
            parts.push(item);
        }
        Math::fenced(Fence::Paren, Math::Row(parts))
    }

    /// Items stacked in parentheses: a vector's value as a column (decision 8).
    #[must_use]
    pub fn column(items: Vec<Math>) -> Math {
        Math::Matrix(items.into_iter().map(|item| vec![item]).collect())
    }

    /// How many leaves (atoms, spaces, the mark of a too-big display) it has.
    #[must_use]
    pub fn atom_count(&self) -> usize {
        match self {
            Math::Atom(_) | Math::Space | Math::TooBig => 1,
            Math::Row(parts) => parts.iter().map(Math::atom_count).sum(),
            Math::Frac(a, b) => a.atom_count() + b.atom_count(),
            Math::Script { base, sup, sub } => {
                base.atom_count()
                    + sup.as_ref().map_or(0, |m| m.atom_count())
                    + sub.as_ref().map_or(0, |m| m.atom_count())
            }
            Math::Root { index, radicand } => {
                1 + index.as_ref().map_or(0, |m| m.atom_count()) + radicand.atom_count()
            }
            Math::BigOp { lower, upper, .. } => 1 + lower.atom_count() + upper.atom_count(),
            Math::Cases(pieces) => {
                1 + pieces.iter().map(|(v, c)| v.atom_count() + c.atom_count()).sum::<usize>()
            }
            Math::Matrix(rows) | Math::Grid(rows) => {
                1 + rows.iter().flatten().map(Math::atom_count).sum::<usize>()
            }
            Math::Accent(_, body) | Math::Fenced(_, body) => 1 + body.atom_count(),
        }
    }

    /// How deep it nests, counting up to `limit` and no further (so it is safe on any
    /// tree): `limit + 1` means "deeper than the limit".
    #[must_use]
    pub fn depth_up_to(&self, limit: usize) -> usize {
        if limit == 0 {
            return 1;
        }
        let below = |m: &Math| m.depth_up_to(limit - 1);
        1 + match self {
            Math::Atom(_) | Math::Space | Math::TooBig => 0,
            Math::Row(parts) => parts.iter().map(below).max().unwrap_or(0),
            Math::Frac(a, b) => below(a).max(below(b)),
            Math::Script { base, sup, sub } => [Some(&**base), sup.as_deref(), sub.as_deref()]
                .into_iter()
                .flatten()
                .map(below)
                .max()
                .unwrap_or(0),
            Math::Root { index, radicand } => below(radicand).max(index.as_deref().map_or(0, below)),
            Math::BigOp { lower, upper, .. } => below(lower).max(below(upper)),
            Math::Cases(pieces) => pieces.iter().map(|(v, c)| below(v).max(below(c))).max().unwrap_or(0),
            Math::Matrix(rows) | Math::Grid(rows) => rows.iter().flatten().map(below).max().unwrap_or(0),
            Math::Accent(_, body) | Math::Fenced(_, body) => below(body),
        }
    }

    /// This display, or `TooBig` when it is past the caps.
    #[must_use]
    pub fn capped(self) -> Math {
        if self.depth_up_to(MAX_MATH_DEPTH) > MAX_MATH_DEPTH || self.atom_count() > MAX_ATOMS {
            Math::TooBig
        } else {
            self
        }
    }
}
