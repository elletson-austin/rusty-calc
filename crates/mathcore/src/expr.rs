//! Expression trees.
//!
//! An expression like `2*sin(x) + y` is stored as a tree:
//!
//! ```text
//! Bin(Add, Bin(Mul, Num(2), Call(Sin, Var("x"))), Var("y"))
//! ```
//!
//! Trees are values: every operation (diff, simplify, substitute, ...) takes `&Expr`
//! and builds a *new* tree, so the input is never changed.
//!
//! Each kind of node is its own variant, so a malformed tree can't be built:
//! `sin` always has exactly one argument, and the variable of `integrate` is always
//! a name, never an arbitrary expression. A `match` over `Expr` that forgets a
//! variant doesn't compile.

use std::collections::BTreeSet;
use std::fmt;

use crate::number::Number;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A number, exact (`0.1`, `1/3`) or approximate (`approx(0.1)`): see `Number`.
    Num(Number),
    /// A named constant, `pi` or `e`: exact, and a number only when compiled.
    Const(Constant),
    Var(String),
    Neg(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// A one-argument function: `sin(x)`.
    Call(Func, Box<Expr>),
    /// A two-argument function: `min(a, b)`.
    Call2(Func2, Box<Expr>, Box<Expr>),
    /// `diff(f, x)` is ∂f/∂x. `diff(f)` (var `None`) only works when f has one variable.
    Diff(Box<Expr>, Option<String>),
    /// `integrate(f, t, lo, hi)` is ∫ from lo to hi of f dt. `t` is bound inside `f`.
    Integrate {
        f: Box<Expr>,
        var: String,
        lo: Box<Expr>,
        hi: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

impl BinOp {
    pub fn symbol(self) -> char {
        match self {
            BinOp::Add => '+',
            BinOp::Sub => '-',
            BinOp::Mul => '*',
            BinOp::Div => '/',
            BinOp::Pow => '^',
        }
    }

    /// How tightly the operator binds; unary minus sits at 3, between `*` and `^`.
    pub fn precedence(self) -> u8 {
        match self {
            BinOp::Add | BinOp::Sub => 1,
            BinOp::Mul | BinOp::Div => 2,
            BinOp::Pow => 4,
        }
    }
}

const NEG_PRECEDENCE: u8 = 3; // -x^2 is -(x^2), but -x*y is (-x)*y

/// A postfix `!` binds tighter than anything: 2^3! is 2^(3!), -3! is -(3!).
const POSTFIX_PRECEDENCE: u8 = 5;

/// Built-in functions of one argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
    Sec,
    Csc,
    Cot,
    Asec,
    Acsc,
    /// The (0, π) convention: continuous, acot(0) = π/2 (Stewart's calculus).
    Acot,
    Sech,
    Csch,
    Coth,
    Asech,
    Acsch,
    Acoth,
    Exp,
    Log,
    Ln,
    Sqrt,
    Cbrt,
    Abs,
    Floor,
    Ceil,
    Sign,
    Gamma,
    Lgamma,
    Digamma,
    /// `x!` = Γ(x + 1). Printed as a postfix `!`; `factorial(x)` reads the same.
    Factorial,
}

impl Func {
    pub const ALL: [Func; 37] = [
        Func::Sin,
        Func::Cos,
        Func::Tan,
        Func::Asin,
        Func::Acos,
        Func::Atan,
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Asinh,
        Func::Acosh,
        Func::Atanh,
        Func::Sec,
        Func::Csc,
        Func::Cot,
        Func::Asec,
        Func::Acsc,
        Func::Acot,
        Func::Sech,
        Func::Csch,
        Func::Coth,
        Func::Asech,
        Func::Acsch,
        Func::Acoth,
        Func::Exp,
        Func::Log,
        Func::Ln,
        Func::Sqrt,
        Func::Cbrt,
        Func::Abs,
        Func::Floor,
        Func::Ceil,
        Func::Sign,
        Func::Gamma,
        Func::Lgamma,
        Func::Digamma,
        Func::Factorial,
    ];

    /// Defined for every real number (so cancelling it can't lose a hole: sin(x) − sin(x)
    /// needs no guard, ln(x) − ln(x) does).
    pub fn is_total(self) -> bool {
        match self {
            Func::Sin
            | Func::Cos
            | Func::Atan
            | Func::Acot
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Asinh
            | Func::Sech
            | Func::Exp
            | Func::Cbrt
            | Func::Abs
            | Func::Floor
            | Func::Ceil
            | Func::Sign => true,
            Func::Tan
            | Func::Asin
            | Func::Acos
            | Func::Acosh
            | Func::Atanh
            | Func::Sec
            | Func::Csc
            | Func::Cot
            | Func::Asec
            | Func::Acsc
            | Func::Csch
            | Func::Coth
            | Func::Asech
            | Func::Acsch
            | Func::Acoth
            | Func::Log
            | Func::Ln
            | Func::Sqrt
            | Func::Gamma
            | Func::Lgamma
            | Func::Digamma
            | Func::Factorial => false,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Asin => "asin",
            Func::Acos => "acos",
            Func::Atan => "atan",
            Func::Sinh => "sinh",
            Func::Cosh => "cosh",
            Func::Tanh => "tanh",
            Func::Asinh => "asinh",
            Func::Acosh => "acosh",
            Func::Atanh => "atanh",
            Func::Sec => "sec",
            Func::Csc => "csc",
            Func::Cot => "cot",
            Func::Asec => "asec",
            Func::Acsc => "acsc",
            Func::Acot => "acot",
            Func::Sech => "sech",
            Func::Csch => "csch",
            Func::Coth => "coth",
            Func::Asech => "asech",
            Func::Acsch => "acsch",
            Func::Acoth => "acoth",
            Func::Exp => "exp",
            Func::Log => "log",
            Func::Ln => "ln",
            Func::Sqrt => "sqrt",
            Func::Cbrt => "cbrt",
            Func::Abs => "abs",
            Func::Floor => "floor",
            Func::Ceil => "ceil",
            Func::Sign => "sign",
            Func::Gamma => "gamma",
            Func::Lgamma => "lgamma",
            Func::Digamma => "digamma",
            Func::Factorial => "factorial",
        }
    }

    pub fn from_name(name: &str) -> Option<Func> {
        Func::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// Built-in functions of two arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Func2 {
    Min,
    Max,
    /// `polygamma(n, x)`: the n-th derivative of digamma. n is a whole number (0 to
    /// `MAX_POLYGAMMA_ORDER`), and can't depend on the variable `diff` is taking.
    Polygamma,
}

impl Func2 {
    pub const ALL: [Func2; 3] = [Func2::Min, Func2::Max, Func2::Polygamma];

    pub fn name(self) -> &'static str {
        match self {
            Func2::Min => "min",
            Func2::Max => "max",
            Func2::Polygamma => "polygamma",
        }
    }

    pub fn from_name(name: &str) -> Option<Func2> {
        Func2::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// The named constants. Irrational, so no `Number` holds them exactly: they stay symbols
/// (as in Mathematica and SymPy) until `compile` turns them into f64s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Constant {
    Pi,
    E,
}

impl Constant {
    pub const ALL: [Constant; 2] = [Constant::Pi, Constant::E];

    pub fn name(self) -> &'static str {
        match self {
            Constant::Pi => "pi",
            Constant::E => "e",
        }
    }

    /// The nearest f64.
    pub fn value(self) -> f64 {
        match self {
            Constant::Pi => std::f64::consts::PI,
            Constant::E => std::f64::consts::E,
        }
    }
}

// ---- constructors, so building trees reads like the math --------------------

impl Expr {
    /// An exact whole number.
    pub fn int(n: i64) -> Expr {
        Expr::Num(Number::int(n))
    }

    pub fn var(name: &str) -> Expr {
        Expr::Var(name.to_string())
    }

    pub fn negate(operand: Expr) -> Expr {
        Expr::Neg(Box::new(operand))
    }

    pub fn bin(op: BinOp, left: Expr, right: Expr) -> Expr {
        Expr::Bin(op, Box::new(left), Box::new(right))
    }

    pub fn call(func: Func, arg: Expr) -> Expr {
        Expr::Call(func, Box::new(arg))
    }

    pub fn call2(func: Func2, a: Expr, b: Expr) -> Expr {
        Expr::Call2(func, Box::new(a), Box::new(b))
    }
}

// ---- limits -----------------------------------------------------------------------
//
// Every operation on a tree (printing, simplify, diff, compile, evaluate) recurses once per
// level, and the app's main thread has a fixed stack. A tree deeper than this would crash
// the app instead of giving an error, so parsing and diff refuse to build one.

/// The deepest tree any operation builds: `x+x+…+x` with 100 terms is 100 levels deep. Every
/// operation on a tree this deep fits in a 1 MB stack even in a debug build, with at least
/// 1.5× to spare (tests/stress.rs checks); the app's main thread has 8 MB.
pub const MAX_DEPTH: usize = 100;
/// The most nodes a derivative may have: repeated `diff` of a product grows exponentially.
pub const MAX_SIZE: usize = 20_000;

/// Levels in the tree: 1 for `x`, 2 for `-x`, 3 for `x + y*z`.
pub fn depth(expr: &Expr) -> usize {
    1 + children(expr).iter().map(|c| depth(c)).max().unwrap_or(0)
}

/// Nodes in the tree: 1 for `x`, 5 for `x + y*z`.
pub fn size(expr: &Expr) -> usize {
    1 + children(expr).iter().map(|c| size(c)).sum::<usize>()
}

pub(crate) fn children(expr: &Expr) -> Vec<&Expr> {
    match expr {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => vec![],
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => vec![f],
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => vec![a, b],
        Expr::Integrate { f, lo, hi, .. } => vec![f, lo, hi],
    }
}

/// Variables the expression's value depends on, sorted by name.
///
/// Bound variables don't count: in `integrate(t^2, t, 0, x)`, `t` is bound and
/// only `x` is free.
pub fn free_vars(expr: &Expr) -> BTreeSet<String> {
    let mut vars = BTreeSet::new();
    collect_free_vars(expr, &mut vars);
    vars
}

fn collect_free_vars(expr: &Expr, vars: &mut BTreeSet<String>) {
    match expr {
        Expr::Num(_) | Expr::Const(_) => {}
        Expr::Var(name) => {
            vars.insert(name.clone());
        }
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => collect_free_vars(f, vars),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => {
            collect_free_vars(a, vars);
            collect_free_vars(b, vars);
        }
        Expr::Integrate { f, var, lo, hi } => {
            let mut inner = free_vars(f);
            inner.remove(var);
            vars.extend(inner);
            collect_free_vars(lo, vars);
            collect_free_vars(hi, vars);
        }
    }
}

// ---- printing ---------------------------------------------------------------

/// Prints text that `parse` reads back to the same tree.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&to_text(self, 0))
    }
}

/// Whole numbers print without a decimal point: `2`, not `2.0`.
pub fn format_number(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value:?}") // shortest text that reads back to the same f64, e.g. 0.1, 1e-20
    }
}

fn to_text(expr: &Expr, parent_prec: u8) -> String {
    let wrap = |text: String, needs_parens: bool| if needs_parens { format!("({text})") } else { text };
    match expr {
        // an exact negative number reads like unary minus, and a fraction like a division:
        // both need parentheses wherever something tighter than `*` holds them (`x^(-1)`,
        // `x/(1/3)`); `approx(…)` never does
        Expr::Num(n) => {
            let loose = n.is_exact() && (n.is_negative() || n.prints_as_fraction());
            wrap(n.to_string(), loose && parent_prec >= NEG_PRECEDENCE)
        }
        Expr::Const(c) => c.name().to_string(),
        Expr::Var(name) => name.clone(),
        Expr::Neg(operand) => {
            wrap(format!("-{}", to_text(operand, NEG_PRECEDENCE)), parent_prec >= NEG_PRECEDENCE)
        }
        Expr::Bin(op, left, right) => {
            let prec = op.precedence();
            let (left, right) = if *op == BinOp::Pow {
                (to_text(left, prec + 1), to_text(right, prec)) // right-associative
            } else {
                (to_text(left, prec), to_text(right, prec + 1)) // left-associative
            };
            let symbol = op.symbol();
            let text =
                if prec == 1 { format!("{left} {symbol} {right}") } else { format!("{left}{symbol}{right}") };
            wrap(text, prec < parent_prec)
        }
        // `x!`, with parentheses around anything but a single term; `(x!)!`, since `x!!`
        // would read as a double factorial
        Expr::Call(Func::Factorial, arg) => {
            let nested = matches!(**arg, Expr::Call(Func::Factorial, _));
            format!("{}!", wrap(to_text(arg, POSTFIX_PRECEDENCE), nested))
        }
        Expr::Call(func, arg) => format!("{}({})", func.name(), to_text(arg, 0)),
        Expr::Call2(func, a, b) => format!("{}({}, {})", func.name(), to_text(a, 0), to_text(b, 0)),
        Expr::Diff(f, None) => format!("diff({})", to_text(f, 0)),
        Expr::Diff(f, Some(var)) => format!("diff({}, {var})", to_text(f, 0)),
        Expr::Integrate { f, var, lo, hi } => {
            format!("integrate({}, {var}, {}, {})", to_text(f, 0), to_text(lo, 0), to_text(hi, 0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_names_are_unique_and_read_back() {
        let mut names: Vec<&str> = Func::ALL.iter().map(|f| f.name()).collect();
        names.extend(Func2::ALL.iter().map(|f| f.name()));
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count, "two functions share a name");
        for f in Func::ALL {
            assert_eq!(Func::from_name(f.name()), Some(f));
        }
        for f in Func2::ALL {
            assert_eq!(Func2::from_name(f.name()), Some(f));
        }
    }
}
