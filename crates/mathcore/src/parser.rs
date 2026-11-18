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

use crate::error::{MathError, Result};
use crate::expr::{BinOp, Expr, Func, Func2};
use crate::tokenizer::{Tok, Token, tokenize};

/// Deeper nesting than this is an error instead of a stack overflow.
const MAX_DEPTH: usize = 200;

pub fn parse(text: &str) -> Result<Expr> {
    if text.trim().is_empty() {
        return Err(MathError::at("Empty expression", 0));
    }
    let mut parser = Parser { tokens: tokenize(text)?, pos: 0, depth: 0 };
    let expr = parser.binary(0)?;
    let current = parser.current();
    if current.tok != Tok::Eof {
        return Err(MathError::at(format!("Unexpected '{}'", current.tok), current.pos));
    }
    Ok(expr)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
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

impl Parser {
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

    fn binary(&mut self, min_prec: u8) -> Result<Expr> {
        let mut left = self.unary()?;
        while let Some(op) = binary_op(&self.current().tok)
            && op.precedence() >= min_prec
        {
            self.advance();
            let right = self.binary(op.precedence() + 1)?;
            left = Expr::bin(op, left, right);
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(MathError::at("Expression is nested too deeply", self.current().pos));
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
        let base = self.primary()?;
        if self.current().tok == Tok::Caret {
            self.advance();
            let exponent = self.unary()?; // allows 2^-x, and makes 2^3^2 right-associative
            return Ok(Expr::bin(BinOp::Pow, base, exponent));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<Expr> {
        let token = self.advance();
        match token.tok {
            Tok::Number(value) => Ok(Expr::Num(value)),
            Tok::Variable(name) => Ok(Expr::Var(name.to_string())),
            Tok::Function(name) => {
                self.eat(Tok::LParen)?;
                let mut args = vec![self.binary(0)?];
                while self.current().tok == Tok::Comma {
                    self.advance();
                    args.push(self.binary(0)?);
                }
                self.eat(Tok::RParen)?;
                build_call(name, args, token.pos)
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
fn build_call(name: &str, args: Vec<Expr>, pos: usize) -> Result<Expr> {
    let wrong_count = |count: usize| MathError::at(format!("{name}() can't take {count} argument(s)"), pos);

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
