//! Which nodes bind a variable, and where (O9f C, organization.md). The one home of the
//! rule: `free_vars`, `substitute`, `substitute_all` and `bound_vars` read it from here.
//! `diff` binds nothing: in `diff(f, x)` x stays free.

use crate::lang::expr::{Expr, Var};

/// A node that binds a variable: the variable, the parts it's bound in and the parts it
/// isn't.
pub(crate) struct Binder<'a> {
    pub(crate) var: &'a Var,
    /// In these, `var` is the node's own: an outer variable of that name isn't seen.
    pub(crate) inside: Vec<&'a Expr>,
    /// These are read as if there were no binder: the bounds.
    pub(crate) outside: Vec<&'a Expr>,
}

/// `expr`'s binder, if it binds a variable. Its parts, `inside` then `outside`, are its
/// children in order.
#[must_use]
pub(crate) fn binder(expr: &Expr) -> Option<Binder<'_>> {
    match expr {
        // ∫ from lo to hi of f dt, and the sum or product of f: t is f's
        Expr::Integrate { f, var, lo, hi } | Expr::Sum { f, var, lo, hi, .. } => {
            Some(Binder { var, inside: vec![f], outside: vec![lo, hi] })
        }
        // the sum of the body over the polynomial's roots: z is both's
        Expr::RootSum { poly, var, body } => {
            Some(Binder { var, inside: vec![poly, body], outside: Vec::new() })
        }
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => None,
    }
}

/// The binder `expr` with its variable `var` and new parts, `inside` then `outside`, as
/// many of each as `binder` gave.
#[must_use]
pub(crate) fn rebound(expr: &Expr, var: Var, parts: Vec<Expr>) -> Expr {
    let mut parts = parts.into_iter();
    let mut next = || Box::new(parts.next().expect("a new part for each part of the binder"));
    match expr {
        Expr::Integrate { .. } => Expr::Integrate { f: next(), var, lo: next(), hi: next() },
        Expr::Sum { kind, .. } => Expr::Sum { kind: *kind, f: next(), var, lo: next(), hi: next() },
        Expr::RootSum { .. } => Expr::RootSum { poly: next(), var, body: next() },
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => unreachable!("rebound is only called on a node `binder` accepts"),
    }
}
