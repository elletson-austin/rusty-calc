//! The pure math core. No UI, no GPU, no state: every function maps input → output.
//!
//! ```text
//! text ──parse──▶ Expr ──diff/simplify──▶ Expr ──compile──▶ Compiled (eval at a point)
//! text ──parse_equation──▶ Equation ──sample_curve/sample_surface──▶ points
//!                                    ──sample_contours──▶ level-curve segments
//! ```
//!
//! Rules (see CLAUDE.md): same input → same output; nothing is mutated; every input
//! is a parameter (`diff(expr, var)` never guesses the variable); bad user input is a
//! `MathError`, never a panic.

mod calculus;
mod compile;
mod contours;
mod equation;
mod error;
mod expr;
mod grid;
mod parser;
mod quadrature;
mod sampling;
mod ticks;
mod tokenizer;

pub use calculus::{diff, expand_calculus, simplify, substitute};
pub use compile::{Compiled, MAX_COST, compile};
pub use contours::{
    AUTO_LEVEL_COUNT, ContourLevel, MAX_LEVELS, Segment2, Segment3, contour_levels, effective_multiplier,
    marching_squares, sample_contours,
};
pub use equation::{Axis, Equation, parse_equation};
pub use error::{MathError, Result};
pub use expr::{BinOp, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, depth, format_number, free_vars, size};
pub use grid::{Grid, linspace};
pub use parser::{MAX_LENGTH, parse};
pub use quadrature::{Rule, gauss_legendre};
pub use sampling::{Point, sample_curve, sample_surface};
pub use ticks::nice_spacing;
pub use tokenizer::{CONSTANTS, Tok, Token, function_names, tokenize};
