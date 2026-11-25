//! The pure math core. No UI, no GPU, no state: every function maps input → output.
//!
//! ```text
//! text ──parse──▶ Expr ──diff/simplify──▶ Expr ──compile──▶ Compiled (eval at a point)
//!      (parse = read ──▶ Syntax, what was written ──work_out──▶ Expr, what it means)
//! text ──parse_equation──▶ Equation ──sample_curve/sample_surface──▶ points
//!                                    ──sample_contours──▶ level-curve segments
//! text ──parse_parametric_with──▶ Parametric ──sample_parametric──▶ points
//! ```
//!
//! Rules (see CLAUDE.md): same input → same output; nothing is mutated; every input
//! is a parameter (`diff(expr, var)` never guesses the variable); bad user input is a
//! `MathError`, never a panic.

mod apart;
mod calculus;
mod canon;
mod compile;
mod contours;
mod definitions;
mod equation;
mod error;
mod exact;
mod expr;
mod factor;
mod grid;
mod hessdet;
mod linear;
mod meaning;
mod modular;
mod number;
mod parametric;
mod parser;
mod poly;
mod quadrature;
mod restrict;
mod sampling;
mod simplify;
mod special;
mod syntax;
mod tangent;
mod ticks;
mod tokenizer;
mod work_out;

pub use apart::{MAX_APART_DEGREE, apart};
pub use calculus::{diff, expand_calculus, hessian_det, substitute, substitute_all};
pub use canon::{Canon, expand};
pub use compile::{Compiled, MAX_COST, compile};
pub use contours::{
    ANY_VALUE, AUTO_LEVEL_COUNT, ContourLevel, MAX_LEVELS, Segment2, Segment3, contour_levels,
    contour_levels_within, effective_multiplier, marching_squares, sample_contours,
};
pub use definitions::{
    Definition, Definitions, MAX_DEFINITIONS, Problem, VARIABLE_NAMES, is_definition, parse_definition,
};
pub use equation::{Axis, Equation, graph_of, parse_equation, parse_equation_with};
pub use error::{MathError, Result};
pub use exact::{Integer, Rational};
pub use expr::{
    BinOp, Condition, Constant, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, Rel, depth, format_number, free_vars,
    lift_guards, size,
};
pub use factor::{PolyFactors, factor};
pub use grid::{Grid, linspace};
pub use hessdet::{Hessdet, Verdict, parse_hessdet_with};
pub use linear::{MAX_UNKNOWNS, solve_linear};
pub use meaning::{Meaning, meaning};
pub use number::Number;
pub use parametric::{DEFAULT_T_RANGE, Parametric, is_parametric, parse_parametric_with, split_tuple};
pub use parser::MAX_LENGTH;
pub use poly::{Poly, SquareFree};
pub use quadrature::{Rule, gauss_legendre};
pub use restrict::{
    CompiledRestriction, MAX_COMPARISONS, MAX_RESTRICTIONS, Restriction, parse_restrictions,
    split_restrictions,
};
pub use sampling::{Point, sample_curve, sample_parametric, sample_surface};
pub use simplify::{Simplified, simplify, simplify_keeping_form};
pub use special::{
    MAX_BESSEL_ORDER, MAX_POLYGAMMA_ORDER, bessel_j, beta, digamma, erf, erfc, gamma, lgamma, polygamma,
};
pub use tangent::{Tangent, linearize, parse_tangent_with, split_tangent_text};
pub use ticks::nice_spacing;
pub use tokenizer::{Tok, Token, function_names, tokenize, tokenize_with};
pub use work_out::{parse, parse_with};
