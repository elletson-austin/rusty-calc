//! The pure math core: where the math the user needs gets done. No UI, no GPU, no state:
//! every function maps input → output.
//!
//! ```text
//! text ──parse──▶ Expr ──diff/simplify──▶ Expr ──compile──▶ Compiled (eval at a point)
//!      (parse = read ──▶ Syntax, what was written ──work_out──▶ Expr, what it means)
//! text ──parse_equation──▶ Equation ──sample_curve/sample_surface──▶ points
//!                                    ──sample_contours──▶ level-curve segments
//! text ──parse_parametric_with──▶ Parametric ──sample_parametric──▶ points
//! ```
//!
//! One crate, its concerns in folders (docs/design/organization.md, O6), each using only
//! the ones listed after it:
//!
//! ```text
//! (top)     work_out, and a folder per feature (definitions/, plot/, critical/, constrained/,
//!           derivatives/, vectors/, matrix/, types/): what the user asks for, using the pieces below
//! numeric/  compile, quadrature, special, grid, ticks, contours (the levels)
//! cas/      canon, simplify, factor, poly, apart, linear, modular, calculus
//! lang/     error, number, expr, tokenizer, syntax, parser
//! exact/    Integer, Rational
//! ```
//!
//! Rules (see CLAUDE.md): same input → same output; nothing is mutated; every input
//! is a parameter (`diff(expr, var)` never guesses the variable); bad user input is a
//! `MathError`, never a panic.

mod cas;
mod exact;
mod lang;
mod numeric;

mod constrained;
mod critical;
mod definitions;
mod derivatives;
mod equilibria;
mod exact_points;
mod maps;
mod matrix;
mod ode;
mod plot;
mod settled;
mod solve_call;
mod types;
mod vectors;

#[cfg(test)]
mod risch_checks;
mod work_out;

pub use cas::apart::{MAX_APART_DEGREE, apart};
pub use cas::calculus::{diff, expand_calculus, hessian_det, substitute, substitute_all};
pub use cas::canon::{Canon, expand};
pub use cas::certify::plane::zeros_in;
pub use cas::certify::{narrowed, roots_in};
pub use cas::decimals::{decimal, long_decimals};
pub use cas::factor::{PolyFactors, factor};
pub use cas::integrate::{
    Integrated, MAX_INTEGRATE_DEPTH, Step, antiderivative, antiderivative_verdict, definite,
};
pub use cas::linear::{MAX_UNKNOWNS, elimination_work, nullspace, solve_linear};
pub use cas::poly::{MAX_POLY_DEGREE, MAX_SEQUENCE_WORK, Poly, SquareFree, Subresultants};
pub use cas::resultant::{MAX_SYLVESTER, resultant};
pub use cas::simplify::{Simplified, simplify, simplify_keeping_form};
pub use cas::solve::{Solutions, UNLISTED_NON_REAL, solve_equation};
pub use cas::solve_cases::Case;
pub use cas::solve_spans::{End, Span};
pub use cas::stationary::{
    FAMILY_SAMPLES, MAX_CANDIDATES, MAX_CASES, MAX_EQUATIONS, MAX_FACTORS, MAX_STATIONARY_POINTS, Stationary,
    Stationary3, index_names, index_names3, solve_stationary, solve_stationary3,
};
pub use cas::system::{MAX_SYSTEM, MAX_SYSTEM_WORK, SystemSolutions, solve_system};
pub use cas::trig_integrals::MAX_TRIG_POWER;
pub use cas::words::Piece;
pub use exact::{Field, Integer, Interval, MAX_BITS, ModP, Precision, Rational};
pub use lang::cause::{Cause, CurveShape, IntegralStop, Part, SearchedRange, Undecided, Unread, ZeroTest};
pub use lang::components::{MARK as FIELD_MARK, component_name, rewrite_fields, rewrite_values};
pub use lang::error::{MathError, Result};
pub use lang::expr::{
    BinOp, Condition, Constant, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, Rel, SumKind, Var, children, depth,
    format_number, free_vars, lift_guards, mentions, size,
};
pub use lang::greek::{GREEK_LETTERS, greek_letter, greek_name, spell_greek};
pub use lang::number::Number;
pub use lang::parser::{MAX_LENGTH, read as read_syntax};
pub use lang::syntax::{Syntax, SyntaxCondition};
pub use lang::tokenizer::{Tok, Token, UNIT_VECTORS, function_names, tokenize, tokenize_with};
pub use lang::verdict::{
    CantTell, Coverage, Exactness, Found, Methods, NO_REAL_SOLUTIONS, NO_SOLUTIONS, OpenProblem, Proof,
    Reason, Rigour, Stop, Theorem, Verdict,
};
pub use numeric::bounded::{Estimate, estimate, estimate_constant};
pub use numeric::compile::{
    Compiled, CompiledComplex, DUAL_COST, MAX_COST, MAX_SUM_TERMS, compile, compile_complex,
};
pub use numeric::complex::Complex;
pub use numeric::contours::{
    ANY_VALUE, AUTO_LEVEL_COUNT, MAX_LEVELS, Segment2, contour_levels, contour_levels_within,
    effective_multiplier, including_level, marching_squares,
};
pub use numeric::find_constrained::MAX_POINTS as MAX_CONSTRAINED_POINTS;
pub use numeric::find_critical::MAX_POINTS as MAX_CRITICAL_POINTS;
pub use numeric::find_roots::{MAX_ROOTS, RootScan, SAMPLES, find_roots};
pub use numeric::grid::{Grid, linspace};
pub use numeric::measured::{Told, ToldPoints, supported_digits};
pub use numeric::ode::{MAX_STEPS, Method, Rates};
pub use numeric::quadrature::{Rule, gauss_legendre};
pub use numeric::random::Random;
pub use numeric::special::{
    MAX_BESSEL_ORDER, MAX_POLYGAMMA_ORDER, bessel_j, beta, digamma, erf, erfc, gamma, lgamma, polygamma,
};
pub use numeric::ticks::nice_spacing;
pub use numeric::wgsl::MAX_WGSL_NODES;
pub use numeric::wgsl::complex::wgsl_map;
pub use ode::{
    Cloud, DEFAULT_RANGE, DEFAULT_STEP, MAX_PARTICLES, MAX_STATE, OdeSystem, ParticleFlow, PlaneField,
    Solution, is_ode, parse_ode_with, parse_solution_with, particle_flow, plane_field, seed_points,
    system_field, system_of,
};
pub use solve_call::{NumericRoots, Solved, solve_in, solve_with, solved_pieces};

pub use constrained::curves::curve_of_extrema;
pub use constrained::exact::{
    ConstrainedKind, DrawnConstrained, ExactConstrained, ExactConstrainedOutcome, ExactConstrainedPoint,
    exact_constrained,
};
pub use constrained::numeric::{
    CURVE_SAMPLES, ConstrainedExtrema, ConstrainedPoint, ConstrainedSurface, CurveExtremum, SingularPoint,
    constrained_word, curve_test_fails,
};
pub use constrained::space::{
    ConstrainedVolume, ExactConstrainedSpace, ExactSpaceExtremum, SpaceExtrema, SpaceExtremum,
};
pub use critical::exact::{
    DrawnPoint, ExactCritical, ExactOutcome, ExactPoint, INDEX_TRIES, exact_critical, exact_in_window,
};
pub use critical::hessdet::{Extremum, Hessdet, if_critical, parse_hessdet_with, test_fails};
pub use critical::numeric::{CriticalCurves, CriticalPoint, CriticalPoints, CriticalSurface, verdict_word};
pub use critical::space::{
    CriticalVolume, ExactCriticalSpace, ExactSpacePoint, SpaceCurves, SpaceOutcome, SpacePoint, SpacePoints,
};
pub use definitions::grid::{MAX_GRID_POINTS, PointGrid, grid_arguments};
pub use definitions::parse::{
    Definition, MAX_DEFINITIONS, Problem, VARIABLE_NAMES, is_definition, parse_definition,
};
pub use definitions::set::{Definitions, exact_complex};
pub use derivatives::jacobian::{MAX_JACOBIAN_NODES, at as jacobian_at, partials as jacobian_partials};
pub use derivatives::linearization::linearize;
pub use derivatives::paths::{
    CompiledPartials, FIELD_POINT_CROSSOVER, Operation, POINT_CROSSOVER, Path, Where, Workload, curl_at,
    curl_formula, directional_at, divergence_at, divergence_formula, gradient_at, gradient_formula,
    hessian_det_formula, hessian_formula, path, tangent_at,
};
pub use derivatives::taylor::{MAX_TAYLOR_ORDER, taylor};
pub use equilibria::{
    Direction, Eigenvalues, Equilibria, EquilibriumKind, ExactEquilibria, ExactEquilibrium,
    ExactEquilibriumOutcome, FoundEquilibria, FoundEquilibrium, MAX_SEPARATRIX_SADDLES, MAX_SEPARATRIX_STEPS,
    Separatrix, Stability, UnstableDimension,
};
pub use exact_points::{INDEX_WINDOW, MAX_WINDOW_POINTS, family_reaches_any_box, members_in};
pub use maps::coloring::{Coloring, coloring_of};
pub use maps::diagram::{Diagram, MAX_DIAGRAM_DOTS, MAX_DIAGRAM_WORK};
pub use maps::map::{Map, is_map, parse_map_with};
pub use maps::run::{MAX_MAP_STEPS, MapPicture, MapShader, Run, parse_run_with};
pub use matrix::eigen::{Eigen, EigenLine, Eigenpair, eigen, eigen_call};
pub use matrix::value::Matrix;
pub use numeric::iterate::Ending;
pub use plot::axis::{Axis, Point};
pub use plot::equation::{Equation, graph_of, parse_equation, parse_equation_with};
pub use plot::meaning::{Meaning, meaning};
pub use plot::parametric::{
    DEFAULT_T_RANGE, Parametric, ParametricSurface, Tuple, is_parametric, parse_named_surface,
    parse_parametric_with, parse_tuple_with, range_as_guards, split_tuple,
};
pub use plot::restrict::{
    CompiledRestriction, MAX_COMPARISONS, MAX_RESTRICTIONS, Restriction, parse_restrictions,
    split_restrictions,
};
pub use plot::sampling::{
    ContourLevel, FieldSamples, Segment3, sample_contours, sample_curve, sample_field, sample_parametric,
    sample_parametric_surface, sample_surface,
};
pub use plot::tangent::{Tangent, parse_tangent_with, split_tangent_text};
pub use types::formula::formula_type;
pub use types::rules::{Argument, Mismatch, TypeRule, result_type};
pub use types::value::{NumberSet, Shape, Space, Type};
pub use vectors::field::{VectorField, gradient_field, vector_call, vector_field, vector_operation_value};
pub use vectors::shaped::{Shaped, Tag};
pub use work_out::shape_out::{parse_matrix, parse_shaped};
pub use work_out::{Refusal, field_operation, integral_refusal, parse, parse_naming_constants, parse_with};
