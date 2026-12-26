//! The language: numbers (`Number`, exact or approximate), expression trees (`Expr`), errors,
//! tokens, and reading text into what was written (`Syntax`, by `parser`). What a `Syntax`
//! means (names looked up, operations worked out) is decided by `work_out`, at the top.
//!
//! One of mathcore's concerns (docs/design/organization.md, O6): it uses only `exact`.

pub(crate) mod analysis;
pub(crate) mod binding;
pub(crate) mod cause;
pub(crate) mod components;
pub(crate) mod condition;
pub(crate) mod error;
pub(crate) mod expr;
pub(crate) mod func;
pub(crate) mod greek;
pub(crate) mod number;
pub(crate) mod parser;
pub(crate) mod syntax;
pub(crate) mod tokenizer;
pub(crate) mod var;
pub(crate) mod verdict;
