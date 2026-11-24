//! Tokens → expression tree, by precedence climbing.
//!
//! Precedence, loosest to tightest:
//!
//! ```text
//! + -        left-associative
//! * /        left-associative (implicit multiplication too: 2x)
//! unary -    so -x^2 means -(x^2), like on paper
//! ^          right-associative: 2^3^2 = 2^(3^2)
//! ```

use std::collections::BTreeSet;

use crate::compile::compile;
use crate::definitions::Definitions;
use crate::error::{MathError, Result};
use crate::expr::{BinOp, Expr, Func, Func2, MAX_DEPTH, MAX_SIZE, depth, size};
use crate::number::Number;
use crate::tangent::tangent_call;
use crate::tokenizer::{Tok, Token, tokenize_with};

const TOO_DEEP: &str = "Expression is nested too deeply";

/// The longest text `parse` reads. Far beyond anything typed, and it keeps a pasted
/// megabyte from freezing the app while it's tokenized.
pub const MAX_LENGTH: usize = 10_000;

/// Parses `text` with only the built-in names.
pub fn parse(text: &str) -> Result<Expr> {
    parse_in(text, &Definitions::default(), &BTreeSet::new())
}

/// Parses `text`, inlining `defs`: a constant becomes its value, a call to a defined function
/// becomes its body with the arguments put in.
pub fn parse_with(text: &str, defs: &Definitions) -> Result<Expr> {
    parse_in(text, defs, &BTreeSet::new())
}

/// Like `parse_with`, with `params` also read as (possibly multi-letter) variable names.
pub(crate) fn parse_in(text: &str, defs: &Definitions, params: &BTreeSet<String>) -> Result<Expr> {
    if text.trim().is_empty() {
        return Err(MathError::at("Empty expression", 0));
    }
    if text.len() > MAX_LENGTH && text.chars().count() > MAX_LENGTH {
        return Err(MathError::new(format!("Expression is too long (more than {MAX_LENGTH} characters)")));
    }
    let mut variables = defs.constant_names().clone();
    variables.extend(params.iter().cloned());
    let tokens = tokenize_with(text, &variables, defs.function_names())?;
    let mut parser = Parser { tokens, pos: 0, depth: 0, defs, inlined: 0 };
    let expr = parser.binary(0)?;
    let current = parser.current();
    if current.tok != Tok::Eof {
        return Err(MathError::at(format!("Unexpected '{}'", current.tok), current.pos));
    }
    // The parser counts as it builds, so this is a final check on a tree of bounded size.
    if depth(&expr) > MAX_DEPTH {
        return Err(MathError::new(format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)")));
    }
    Ok(expr)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    defs: &'a Definitions,
    /// Nodes added by writing out calls to defined functions, so far. Bounded by `MAX_SIZE`:
    /// each call is checked on its own, and this stops many calls adding up.
    inlined: usize,
}

fn binary_op(tok: &Tok) -> Option<BinOp> {
    match tok {
        Tok::Plus => Some(BinOp::Add),
        Tok::Minus => Some(BinOp::Sub),
        Tok::Star => Some(BinOp::Mul),
        Tok::Slash => Some(BinOp::Div),
        _ => None,
    }
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Eof => "end of input".to_string(),
        other => format!("'{other}'"),
    }
}

impl Parser<'_> {
    fn current(&self) -> &Token {
        // the tokenizer always ends with Eof, and nothing advances past it
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if token.tok != Tok::Eof {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, expected: Tok) -> Result<()> {
        let current = self.current();
        if current.tok != expected {
            return Err(MathError::at(
                format!("Expected '{expected}', found {}", describe(&current.tok)),
                current.pos,
            ));
        }
        self.advance();
        Ok(())
    }

    /// `a, b, c)`: comma-separated arguments and the closing parenthesis.
    fn arguments(&mut self) -> Result<Vec<Expr>> {
        let mut args = vec![self.binary(0)?];
        while self.current().tok == Tok::Comma {
            self.advance();
            args.push(self.binary(0)?);
        }
        self.eat(Tok::RParen)?;
        Ok(args)
    }

    fn binary(&mut self, min_prec: u8) -> Result<Expr> {
        let mut left = self.unary()?;
        // Each operator in a chain like x+x+x adds a level to the tree, and whatever is
        // parsed next sits below all of them, so `depth` counts them too. (An error ends the
        // whole parse, so it doesn't matter that `depth` isn't restored then.)
        let mut chain = 0;
        while let Some(op) = binary_op(&self.current().tok)
            && op.precedence() >= min_prec
        {
            chain += 1;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                // stop now: even building (and later freeing) a deeper tree recurses too deep
                return Err(MathError::at(
                    format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)"),
                    self.current().pos,
                ));
            }
            self.advance();
            let right = self.binary(op.precedence() + 1)?;
            left = fraction(op, left, right);
        }
        self.depth -= chain;
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(MathError::at(
                format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)"),
                self.current().pos,
            ));
        }
        let result = match self.current().tok {
            Tok::Plus => {
                self.advance();
                self.unary()
            }
            Tok::Minus => {
                self.advance();
                self.unary().map(|operand| match operand {
                    Expr::Num(value) => Expr::Num(-value), // "-3" is the number -3
                    other => Expr::negate(other),
                })
            }
            _ => self.power(),
        };
        self.depth -= 1;
        result
    }

    fn power(&mut self) -> Result<Expr> {
        let base = self.postfix()?;
        if self.current().tok == Tok::Caret {
            self.advance();
            let exponent = self.unary()?; // allows 2^-x, and makes 2^3^2 right-associative
            return Ok(Expr::bin(BinOp::Pow, base, exponent));
        }
        Ok(base)
    }

    /// A primary with an optional `!` after it: `5!`, `(x + 1)!`. At most one: `x!!` is
    /// usually the double factorial, which this isn't, so it's refused.
    fn postfix(&mut self) -> Result<Expr> {
        let operand = self.primary()?;
        if self.current().tok != Tok::Bang {
            return Ok(operand);
        }
        let bang = self.advance();
        if self.current().tok == Tok::Bang {
            let message =
                "x!! (the double factorial) isn't supported; for a factorial of a factorial, write (x!)!";
            return Err(MathError::at(message, self.current().pos));
        }
        // the factorial is a level above its operand: counted like any other
        if self.depth + 1 > MAX_DEPTH {
            return Err(MathError::at(format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)"), bang.pos));
        }
        Ok(Expr::call(Func::Factorial, operand))
    }

    fn primary(&mut self) -> Result<Expr> {
        let token = self.advance();
        match token.tok {
            Tok::Number(value) => Ok(Expr::Num(value)),
            Tok::Constant(c) => Ok(Expr::Const(c)),
            Tok::Variable(name) | Tok::UserFunction(name) if self.defs.is_broken(&name) => {
                Err(MathError::at(format!("uses {name}, which has an error"), token.pos))
            }
            Tok::Variable(name) => Ok(match self.defs.value(&name) {
                Some(value) => Expr::Num(value),
                None => Expr::Var(name),
            }),
            Tok::Function(name) => {
                self.eat(Tok::LParen)?;
                let args = self.arguments()?;
                build_call(name, args, token.pos)
            }
            Tok::UserFunction(name) => {
                self.eat(Tok::LParen)?;
                let args = self.arguments()?;
                let result = self.defs.call(&name, args, token.pos)?;
                self.inlined = self.inlined.saturating_add(size(&result));
                if self.inlined > MAX_SIZE {
                    let message =
                        format!("Too much to write out: the calls add up to more than {MAX_SIZE} nodes");
                    return Err(MathError::at(message, token.pos));
                }
                Ok(result)
            }
            Tok::LParen => {
                let inner = self.binary(0)?;
                self.eat(Tok::RParen)?;
                Ok(inner)
            }
            Tok::Pipe => {
                // |expr| is abs(expr)
                let inner = self.binary(0)?;
                self.eat(Tok::Pipe)?;
                Ok(Expr::call(Func::Abs, inner))
            }
            other => Err(MathError::at(format!("Unexpected {}", describe(&other)), token.pos)),
        }
    }
}

/// `name(args)` → the right kind of node, checking the number and kind of arguments.
/// `left op right`, except that an exact integer over an exact integer (not 0) is one
/// number: `1/3` reads as the fraction 1/3, as in Mathematica and SymPy, just as `-3` reads
/// as the number −3. So the fraction prints as `1/3` and reads back as itself.
fn fraction(op: BinOp, left: Expr, right: Expr) -> Expr {
    if op == BinOp::Div
        && let (Expr::Num(a), Expr::Num(b)) = (&left, &right)
        && a.exact_integer().is_some()
        && b.exact_integer().is_some_and(|b| b != 0)
        && let Some(quotient) = Number::fold(BinOp::Div, *a, *b)
    {
        return Expr::Num(quotient);
    }
    Expr::bin(op, left, right)
}

/// `approx(e)`: every number and constant in `e` approximate, and each piece with no
/// variables worked out to one approximate number (`approx(1/3)` is 0.333…, `approx(x/3)`
/// is x/approx(3)). Works bottom up, so each node is worked out once.
fn approximate(expr: &Expr) -> Expr {
    let approx = |e: &Expr| Box::new(approximate(e));
    let node = match expr {
        Expr::Num(n) => return Expr::Num(n.approximate()),
        Expr::Const(c) => return Expr::Num(Number::Approx(c.value())),
        Expr::Var(_) => return expr.clone(),
        Expr::Neg(f) => Expr::Neg(approx(f)),
        Expr::Bin(op, a, b) => Expr::Bin(*op, approx(a), approx(b)),
        Expr::Call(func, a) => Expr::Call(*func, approx(a)),
        Expr::Call2(func, a, b) => Expr::Call2(*func, approx(a), approx(b)),
        Expr::Diff(f, var) => return Expr::Diff(approx(f), var.clone()),
        Expr::Integrate { f, var, lo, hi } => {
            return Expr::Integrate { f: approx(f), var: var.clone(), lo: approx(lo), hi: approx(hi) };
        }
    };
    let all_numbers = match &node {
        Expr::Neg(a) | Expr::Call(_, a) => matches!(**a, Expr::Num(_)),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => matches!((&**a, &**b), (Expr::Num(_), Expr::Num(_))),
        _ => false,
    };
    if all_numbers
        && let Ok(f) = compile(&node, &[])
        && let value = f.eval(&[])
        && value.is_finite()
    {
        return Expr::Num(Number::Approx(value));
    }
    node
}

fn build_call(name: &str, args: Vec<Expr>, pos: usize) -> Result<Expr> {
    let wrong_count = |count: usize| MathError::at(format!("{name}() can't take {count} argument(s)"), pos);

    if name == "approx" {
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => Ok(approximate(&e)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "expand" {
        // worked out now, like approx(): what follows sees only the expanded form
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => crate::canon::expand(&e).map_err(|e| MathError::at(e.message, pos)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "factor" {
        // worked out now, like expand()
        return match <[Expr; 1]>::try_from(args) {
            Ok([e]) => crate::factor::factor(&e).map_err(|e| MathError::at(e.message, pos)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }

    if name == "diff" {
        let usage = MathError::at("diff() is written diff(f) or diff(f, x)", pos);
        return match <[Expr; 1]>::try_from(args) {
            Ok([f]) => Ok(Expr::Diff(Box::new(f), None)),
            Err(args) => match <[Expr; 2]>::try_from(args) {
                Ok([f, Expr::Var(var)]) => Ok(Expr::Diff(Box::new(f), Some(var))),
                _ => Err(usage),
            },
        };
    }
    if name == "tangent" {
        // written out now, like a defined function: the compiler and diff never see it
        let (f, point) = args.split_first().expect("arguments() reads at least one");
        return tangent_call(f, point).map_err(|e| MathError::at(e.message, pos));
    }
    if name == "hessdet" {
        // written out now, like tangent(): the variables are always written in the call
        return match <[Expr; 3]>::try_from(args) {
            Ok([f, Expr::Var(a), Expr::Var(b)]) => {
                crate::calculus::hessian_det(&f, &a, &b).map_err(|e| MathError::at(e.message, pos))
            }
            _ => {
                Err(MathError::at("hessdet() is written hessdet(f, x, y): f_xx·f_yy − f_xy² in x and y", pos))
            }
        };
    }
    if name == "integrate" {
        return match <[Expr; 4]>::try_from(args) {
            Ok([f, Expr::Var(var), lo, hi]) => {
                Ok(Expr::Integrate { f: Box::new(f), var, lo: Box::new(lo), hi: Box::new(hi) })
            }
            _ => {
                Err(MathError::at("integrate() is written integrate(f, t, a, b): ∫ from a to b of f dt", pos))
            }
        };
    }
    if let Some(func) = Func2::from_name(name) {
        return match <[Expr; 2]>::try_from(args) {
            Ok([a, b]) => Ok(Expr::call2(func, a, b)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }
    if let Some(func) = Func::from_name(name) {
        return match <[Expr; 1]>::try_from(args) {
            Ok([arg]) => Ok(Expr::call(func, arg)),
            Err(args) => Err(wrong_count(args.len())),
        };
    }
    Err(MathError::at(format!("Unknown function {name}()"), pos))
}
