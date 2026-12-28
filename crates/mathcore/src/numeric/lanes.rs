//! A compiled expression worked out at `LANES` inputs at once, for a loop over many points
//! (the bifurcation diagram): the tree is written out once as a list of operations, and each
//! is then picked once for all the lanes, where `eval` picks it again at every point.
//!
//! ```text
//! r*x*(1 - x)  →  r, x, *, 1, x, -, *
//! ```
//!
//! Each lane's answer is `eval`'s to the bit: the same operations of `f64`, in the same order.

use crate::lang::expr::{BinOp, Func, Func2};
use crate::numeric::compile::{Compiled, Node};
use crate::numeric::scalar::{self, Scalar};

/// How many inputs are worked out together.
pub(crate) const LANES: usize = 16;

pub(crate) type Lanes = [f64; LANES];

/// One operation on a stack of lanes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Const(f64),
    Input(usize),
    Neg,
    Bin(BinOp),
    Call(Func),
    Call2(Func2),
}

/// An expression as operations in the order they're done.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Program(Vec<Op>);

impl Program {
    /// `None` for an expression that takes another road at another point (a condition, an
    /// integral, a sum, a root sum): those are worked out one point at a time.
    pub(crate) fn new(compiled: &Compiled) -> Option<Program> {
        let mut ops = Vec::new();
        write(compiled.root(), &mut ops)?;
        Some(Program(ops))
    }

    /// The value in each lane, from the inputs' lanes in input order. `stack` is the working
    /// space, kept by the caller.
    pub(crate) fn run(&self, inputs: &[Lanes], stack: &mut Vec<Lanes>) -> Lanes {
        stack.clear();
        for op in &self.0 {
            match *op {
                Op::Const(value) => stack.push([value; LANES]),
                Op::Input(i) => stack.push(inputs[i]),
                Op::Neg => each(top(stack), |a| -a),
                Op::Call(func) => each(top(stack), |a| scalar::apply(func, a)),
                Op::Bin(op) => {
                    let b = pop(stack);
                    let a = top(stack);
                    // one loop an operation, so each is a straight loop over the lanes
                    match op {
                        BinOp::Add => both(a, &b, |a, b| a + b),
                        BinOp::Sub => both(a, &b, |a, b| a - b),
                        BinOp::Mul => both(a, &b, |a, b| a * b),
                        BinOp::Div => both(a, &b, |a, b| a / b),
                        BinOp::Pow => both(a, &b, Scalar::pow),
                    }
                }
                Op::Call2(func) => {
                    let b = pop(stack);
                    both(top(stack), &b, |a, b| {
                        // as in `eval_node`: no value goes into a two-argument function
                        if a.is_nan() || b.is_nan() { f64::NAN } else { scalar::apply2(func, a, b) }
                    });
                }
            }
        }
        pop(stack)
    }
}

fn pop(stack: &mut Vec<Lanes>) -> Lanes {
    stack.pop().expect("an operation's operands are on the stack")
}

fn top(stack: &mut [Lanes]) -> &mut Lanes {
    stack.last_mut().expect("an operation's operands are on the stack")
}

#[inline]
fn each(a: &mut Lanes, f: impl Fn(f64) -> f64) {
    for a in a {
        *a = f(*a);
    }
}

#[inline]
fn both(a: &mut Lanes, b: &Lanes, f: impl Fn(f64, f64) -> f64) {
    for (a, b) in a.iter_mut().zip(b) {
        *a = f(*a, *b);
    }
}

impl Compiled {
    /// `eval` for a loop over points: it keeps the working space in `slots`, so a step
    /// allocates nothing (`slots` holds nothing from one call to the next).
    pub(crate) fn eval_in(&self, args: &[f64], slots: &mut Vec<f64>) -> f64 {
        self.run(args, slots)
    }
}

/// The tree in the order `eval_node` does it. Recurses as deep as the tree (`MAX_DEPTH`).
fn write(node: &Node, ops: &mut Vec<Op>) -> Option<()> {
    match node {
        Node::Const(value) => ops.push(Op::Const(*value)),
        Node::Slot(i) => ops.push(Op::Input(*i)),
        Node::Neg(a) => {
            write(a, ops)?;
            ops.push(Op::Neg);
        }
        Node::Bin(op, a, b) => {
            write(a, ops)?;
            write(b, ops)?;
            ops.push(Op::Bin(*op));
        }
        Node::Call(func, a) => {
            write(a, ops)?;
            ops.push(Op::Call(*func));
        }
        Node::Call2(func, a, b) => {
            write(a, ops)?;
            write(b, ops)?;
            ops.push(Op::Call2(*func));
        }
        Node::I
        | Node::Integrate { .. }
        | Node::RootSum(_)
        | Node::Sum { .. }
        | Node::Piecewise { .. }
        | Node::Guarded(..) => return None,
    }
    Some(())
}
