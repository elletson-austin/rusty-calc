//! Numbers from exact math: `compile` turns an `Expr` into something evaluated at a point
//! (working out `diff(…)` first, with the CAS), Gauss–Legendre `quadrature` for integrals (and
//! `adaptive`, the rule that estimates its error, with `bounded`'s values that carry one),
//! `special` functions (gamma, erf, Bessel J, …), grids, tick spacing, and contour levels
//! with marching squares; ODE stepping, a system's rates as WGSL for the GPU, and a seeded
//! random generator, and `iterate`, a map's run.
//!
//! One of mathcore's concerns (docs/design/organization.md, O6): it uses `lang` and `cas`,
//! never the top (equations, sampling): those use it.

pub(crate) mod adaptive;
pub(crate) mod alternating;
pub(crate) mod bounded;
mod coefficient;
pub(crate) mod compile;
pub(crate) mod complex;
mod complex_scalar;
pub(crate) mod contours;
pub(crate) mod dual;
pub(crate) mod find_constrained;
pub(crate) mod find_constrained_space;
pub(crate) mod find_critical;
pub(crate) mod find_roots;
pub(crate) mod find_space;
pub(crate) mod float_field;
pub(crate) mod grid;
pub(crate) mod iterate;
pub(crate) mod lanes;
pub(crate) mod measured;
pub(crate) mod ode;
pub(crate) mod quadrature;
pub(crate) mod random;
pub(crate) mod root_sum;
pub(crate) mod roots;
pub(crate) mod scalar;
pub(crate) mod special;
pub(crate) mod ticks;
pub(crate) mod wgsl;
