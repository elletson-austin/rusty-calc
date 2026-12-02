//! The Risch algorithm (I3, docs/design/cas/i3-risch.md): the fallback after SIN's methods
//! (C3) and I2's reductions that decides. So far (I3c) rational functions of x, in
//! `rational.rs`, over two fields of its own: a tower's numbers (`tower.rs`, I3d), whose
//! level 1, ℚ(t), is where the resultant and subresultants are worked out, and ℚ(√w)
//! (`surd.rs`), where a quadratic's roots live.

pub(crate) mod convert;
pub(crate) mod levels;
pub(crate) mod rational;
mod structure;
mod surd;
pub(crate) mod tower;
