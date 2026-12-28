//! Resolving definitions that are only known to within an error (`set/uncertain.rs`): each
//! one added with its error, the held reading kept beside the plain one, and a point's
//! coordinates and a matrix's entries worked out one by one.

use std::collections::BTreeSet;

use crate::definitions::parse::{Definition, Resolution};
use crate::definitions::set::{Definitions, Resolved, finished};
use crate::lang::components::component_name;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Constant, Expr, mentions};
use crate::lang::var::Var;
use crate::matrix::value::Matrix;
use crate::numeric::bounded::Known;
use crate::numeric::compile::{compile, compile_complex};
use crate::vectors::shaped::Shaped;
use crate::work_out::shape_out::{Value, parse_value_and_inputs};

/// The hidden name of the entry at `row`, `column` (from 0) of the matrix `name`: letters no
/// one types, so it is a variable's name and nothing else's.
fn entry_name(name: &str, row: usize, column: usize) -> String {
    const DIGITS: [char; 10] = ['ᵃ', 'ᵇ', 'ᶜ', 'ᵈ', 'ᵉ', 'ᶠ', 'ᵍ', 'ʰ', 'ⁱ', 'ʲ'];
    let digits = |n: usize| -> String {
        n.to_string().bytes().map(|digit| DIGITS[usize::from(digit - b'0')]).collect()
    };
    format!("{name}ʳ{}ʷ{}", digits(row), digits(column))
}

/// A hidden name as the variable it is in the held reading.
fn held_variable(name: &str) -> Expr {
    Expr::Var(Var::new(name).expect("a hidden name is letters"))
}

impl Definitions {
    /// Works `def` out against the definitions so far, and adds it, with the errors of what
    /// it defines.
    pub(crate) fn define(&mut self, name: &str, def: &Definition) -> Result<()> {
        let Resolution { value, known } = self.resolve(def)?;
        let known: Vec<(String, Known)> = known
            .into_iter()
            .map(|(at, known)| (if at.is_empty() { name.to_string() } else { at }, known))
            .collect();
        self.hold(name, def, &value, &known);
        self.add(name, value);
        self.uncertain.extend(known);
        self.note_body(name, def.params(), def.body());
        Ok(())
    }

    /// Adds `value` to the held reading, which begins with the first uncertain constant: what
    /// is uncertain by its name, and a function worked out again so that its body names them.
    fn hold(&mut self, name: &str, def: &Definition, value: &Resolved, known: &[(String, Known)]) {
        let mut held = match self.held.take() {
            Some(held) => held,
            None if known.is_empty() => return,
            None => Box::new(self.clone()),
        };
        held.uncertain.extend(known.iter().cloned());
        let uncertain = |at: &str| known.iter().any(|(name, _)| name == at);
        let value = match value {
            Resolved::Constant(_) | Resolved::ComplexConstant { .. } if uncertain(name) => {
                // no value here, so that its name stays a name
                held.constants.insert(name.to_string());
                self.held = Some(held);
                return;
            }
            Resolved::Shaped(shaped) => {
                let parts = shaped.parts().iter().enumerate().map(|(index, part)| {
                    let at = component_name(name, index);
                    if uncertain(&at) { held_variable(&at) } else { part.clone() }
                });
                Resolved::Shaped(shaped.with_parts(parts.collect()))
            }
            Resolved::Matrix { matrix, inputs } if inputs.is_empty() => {
                let rows = matrix.rows().iter().enumerate().map(|(r, row)| {
                    let entries = row.iter().enumerate().map(|(c, entry)| {
                        let at = entry_name(name, r, c);
                        if uncertain(&at) { held_variable(&at) } else { entry.clone() }
                    });
                    entries.collect()
                });
                Resolved::Matrix { matrix: matrix.with_rows(rows.collect()), inputs: Vec::new() }
            }
            Resolved::Function { .. }
            | Resolved::Vector { .. }
            | Resolved::Matrix { .. }
            | Resolved::MatrixFunction { .. }
            | Resolved::OfMatrices { .. } => match held.resolve(def) {
                Ok(again) => again.value,
                Err(_) => {
                    // what can't be read with the names can't be printed: its value stays
                    // for plots, which don't ask here
                    held.functions.insert(name.to_string());
                    held.broken.insert(name.to_string());
                    self.held = Some(held);
                    return;
                }
            },
            Resolved::Constant(_)
            | Resolved::ComplexConstant { .. }
            | Resolved::Grid(_)
            | Resolved::OnGrid { .. } => value.clone(),
        };
        held.add(name, value);
        held.note_body(name, def.params(), def.body());
        self.held = Some(held);
    }

    /// `def`'s body read with the uncertain constants as names; `None` when there is none.
    fn held_value(&self, def: &Definition) -> Result<Option<Value>> {
        let Some(held) = self.held.as_deref() else { return Ok(None) };
        parse_value_and_inputs(def.body(), held, &BTreeSet::new()).map(|(value, _)| Some(value))
    }

    /// The constant `def` defines, from its worked-out body.
    pub(crate) fn constant_value_of(&self, def: &Definition, body: &Expr) -> Result<Resolution> {
        let found = self.valued(body, || {
            Ok(match self.held_value(def)? {
                Some(Value::Scalar(expr)) => Some(expr),
                Some(Value::Shaped(_) | Value::Matrix(_)) | None => None,
            })
        })?;
        finished(found, def.body())
    }

    /// One coordinate or entry, named `at`: worked out as a constant is when it has a numeric
    /// integral or an uncertain constant in it, with its number put in for an integral. One
    /// that isn't a finite number is left as it is written.
    fn part(
        &self,
        at: String,
        part: &Expr,
        held: Option<&Expr>,
        known: &mut Vec<(String, Known)>,
    ) -> Result<Expr> {
        let integrates = if mentions(part, Constant::I) {
            compile_complex(part, &[]).is_ok_and(|c| c.integrates())
        } else {
            compile(part, &[]).is_ok_and(|c| c.integrates())
        };
        let held = held.filter(|expr| self.uses_uncertain(expr));
        if !integrates && held.is_none() {
            return Ok(part.clone());
        }
        let found = self.valued(part, || Ok(held.cloned()))?;
        if !found.is_finite() {
            return Ok(part.clone());
        }
        known.extend(found.known().map(|known| (at, known)));
        Ok(if found.integrates { found.written() } else { part.clone() })
    }

    /// A point or vector `def` defines: its coordinates by `part`.
    pub(crate) fn shaped_value(&self, def: &Definition, shaped: Shaped) -> Result<Resolution> {
        let held = match self.held_value(def)? {
            Some(Value::Shaped(held)) => Some(held),
            Some(Value::Scalar(_) | Value::Matrix(_)) | None => None,
        };
        let mut known = Vec::new();
        let mut parts = Vec::with_capacity(shaped.dimension());
        for (index, (part, axis)) in shaped.parts().iter().zip(["x", "y", "z"]).enumerate() {
            let held = held.as_ref().and_then(|held| held.parts().get(index));
            let at = component_name(def.name(), index);
            let part = self
                .part(at, part, held, &mut known)
                .map_err(|e| MathError::new(format!("the {axis} coordinate: {e}")))?;
            parts.push(part);
        }
        Ok(Resolution { value: Resolved::Shaped(shaped.with_parts(parts)), known })
    }

    /// A constant matrix `def` defines: its entries by `part`.
    pub(crate) fn matrix_value(&self, def: &Definition, matrix: Matrix) -> Result<Resolution> {
        let held = match self.held_value(def)? {
            Some(Value::Matrix(held)) => Some(held),
            Some(Value::Scalar(_) | Value::Shaped(_)) | None => None,
        };
        let mut known = Vec::new();
        let mut rows = Vec::with_capacity(matrix.row_count());
        for (r, row) in matrix.rows().iter().enumerate() {
            let mut entries = Vec::with_capacity(row.len());
            for (c, entry) in row.iter().enumerate() {
                let held = held.as_ref().and_then(|held| held.rows().get(r)?.get(c));
                let entry = self
                    .part(entry_name(def.name(), r, c), entry, held, &mut known)
                    .map_err(|e| MathError::new(format!("entry [{}, {}]: {e}", r + 1, c + 1)))?;
                entries.push(entry);
            }
            rows.push(entries);
        }
        Ok(Resolution {
            value: Resolved::Matrix { matrix: matrix.with_rows(rows), inputs: Vec::new() },
            known,
        })
    }
}
