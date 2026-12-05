//! `Var`: the name of a variable (O8f).
//!
//! A name is what the tokenizer can read as one variable: one or more letters (any script:
//! `x`, `theta`, `θ`, `Fˣ`, the hidden names of lang/components.rs included), then any number
//! of primes (`y'`, `y''`, an ODE's state). No digits, no spaces, no operators: `x1` is `x·1`,
//! and a name like that couldn't be printed and read back. So an `Expr` can't hold one.

use std::borrow::Borrow;
use std::fmt;

use crate::lang::error::{MathError, Result};

/// A valid variable name. Build one with `Var::new` (user text: an error when it isn't a
/// name) or `Var::literal` (our own names: a bug when it isn't).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Var(String);

impl Var {
    /// Whether `name` is a variable name: letters, then primes.
    #[must_use]
    pub fn is_valid(name: &str) -> bool {
        let letters = name.trim_end_matches('\'');
        !letters.is_empty() && letters.chars().all(char::is_alphabetic)
    }

    /// The variable named `name`, or an error saying it isn't a name.
    pub fn new(name: &str) -> Result<Var> {
        if Var::is_valid(name) {
            Ok(Var(name.to_string()))
        } else {
            Err(MathError::new(format!("'{name}' isn't a variable name (letters, then primes)")))
        }
    }

    /// A name written in our own code, never the user's. Panics on a bug: a name that isn't one.
    #[must_use]
    pub fn literal(name: &str) -> Var {
        Var::new(name).expect("a variable name written in the code is letters, then primes")
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for Var {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialEq<str> for Var {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for Var {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for Var {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

/// So a set or map keyed by `Var` can be asked with a `&str`.
impl Borrow<str> for Var {
    fn borrow(&self) -> &str {
        &self.0
    }
}
