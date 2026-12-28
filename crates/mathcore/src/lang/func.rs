//! The built-in functions: `Func` (one argument), `Func2` (two) and the named `Constant`s.
//! Split out of expr.rs (O8b); `expr` re-exports them, so paths are unchanged.

use crate::lang::error::MathError;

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
    Erf,
    Erfc,
}

impl Func {
    pub const ALL: [Func; 39] = [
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
        Func::Erf,
        Func::Erfc,
    ];

    /// Defined for every real number (so cancelling it can't lose a hole: sin(x) − sin(x)
    /// needs no guard, ln(x) − ln(x) does).
    #[must_use]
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
            | Func::Sign
            | Func::Erf
            | Func::Erfc => true,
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

    #[must_use]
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
            Func::Erf => "erf",
            Func::Erfc => "erfc",
        }
    }

    #[must_use]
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
    /// `beta(a, b)` = Γ(a)Γ(b)/Γ(a + b), for any a and b (6c).
    Beta,
    /// `besselJ(n, x)`: the Bessel function Jₙ (6d). n is a whole number (up to
    /// `MAX_BESSEL_ORDER` either way), and can't depend on the variable `diff` is taking.
    /// Spelled as Desmos does, the one capital letter among the names.
    BesselJ,
}

impl Func2 {
    pub const ALL: [Func2; 5] = [Func2::Min, Func2::Max, Func2::Polygamma, Func2::Beta, Func2::BesselJ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Func2::Min => "min",
            Func2::Max => "max",
            Func2::Polygamma => "polygamma",
            Func2::Beta => "beta",
            Func2::BesselJ => "besselJ",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Func2> {
        Func2::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// What `inf` anywhere but a bound is told.
pub const INF_ONLY_A_BOUND: &str = "inf is only a bound of integrate(f, t, a, b): it isn't a number";

/// The named constants. No `Number` holds them exactly: they stay symbols (as in
/// Mathematica and SymPy). π and e are irrational, and `compile` turns them into f64s; i,
/// the imaginary unit (C4b, values.md decision 4), is no real number at all: Canon knows
/// i² = −1, the complex evaluator computes with it, and the real compiler refuses it
/// (`real_value`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Constant {
    Pi,
    E,
    I,
    /// ∞, written `inf` (the user's word, 2026-12-27): no number, only a bound of
    /// `integrate(f, t, a, b)` (`work_out` refuses it anywhere else).
    Inf,
}

impl Constant {
    pub const ALL: [Constant; 4] = [Constant::Pi, Constant::E, Constant::I, Constant::Inf];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Constant::Pi => "pi",
            Constant::E => "e",
            Constant::I => "i",
            Constant::Inf => "inf",
        }
    }

    /// The nearest f64, for a real constant; inf is none and i has none, so it's refused with a message
    /// saying why (what `compile` says of `y = i*x`).
    pub fn real_value(self) -> Result<f64, MathError> {
        match self {
            Constant::Pi => Ok(std::f64::consts::PI),
            Constant::E => Ok(std::f64::consts::E),
            Constant::Inf => Err(MathError::new(INF_ONLY_A_BOUND)),
            Constant::I => Err(MathError::new(
                "i is the imaginary unit: this needs a real number, and the value here is complex",
            )),
        }
    }
}
