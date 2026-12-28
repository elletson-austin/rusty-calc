//! The homemade CAS (Track C, docs/design/cas/): canonical forms (`Canon`), `simplify` with
//! the guards of what cancelled, polynomials (`Poly`), `factor`, partial fractions
//! (`apart`), exact linear systems (`linear`, with `modular`; solved as equations in
//! `system`), and derivatives (`calculus`).
//!
//! One of mathcore's concerns (docs/design/organization.md, O6): exact work, using only
//! `exact` and `lang`. It never evaluates numerically (nothing from `numeric`; O2), though
//! it carries the approximate numbers the user wrote (`Number::Approx`).

pub(crate) mod apart;
pub(crate) mod calculus;
pub(crate) mod canon;
pub(crate) mod certify;
pub(crate) mod composed;
pub(crate) mod cubic;
pub(crate) mod decimals;
pub(crate) mod enclose;
pub(crate) mod factor;
pub(crate) mod factored;
pub(crate) mod field_matrix;
pub(crate) mod fraction_free;
pub(crate) mod identities;
pub(crate) mod integrate;
pub(crate) mod isolate;
pub(crate) mod join;
pub(crate) mod linear;
pub(crate) mod logs;
pub(crate) mod mfactor;
pub(crate) mod modular;
pub(crate) mod mpoly;
pub(crate) mod one_function;
pub(crate) mod poly;
pub(crate) mod quadratic_power;
pub(crate) mod rational;
pub(crate) mod real_roots;
pub(crate) mod resultant;
pub(crate) mod risch;
pub(crate) mod simplify;
pub(crate) mod solve;
pub(crate) mod solve_cases;
pub(crate) mod solve_complex;
pub(crate) mod solve_held;
pub(crate) mod solve_methods;
pub(crate) mod solve_parameters;
pub(crate) mod solve_preimage;
pub(crate) mod solve_range;
pub(crate) mod solve_roots;
pub(crate) mod solve_spans;
pub(crate) mod stationary;
pub(crate) mod sums;
pub(crate) mod system;
pub(crate) mod trig_integrals;
pub(crate) mod words;
