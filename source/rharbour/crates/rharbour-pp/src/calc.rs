//! Integer expressions of `#if` and `#elif` (xHarbour `hb_pp_calcValue`).

use crate::tok::Tok;
use rharbour_lexer::TokenKind;

const PREC_NUL: u8 = 0;
const PREC_NOT: u8 = 1;
const PREC_LOG: u8 = 2;
const PREC_REL: u8 = 3;
const PREC_BIT: u8 = 4;
const PREC_PLUS: u8 = 5;
const PREC_MULT: u8 = 6;
const PREC_NEG: u8 = 7;

#[derive(Clone, Copy)]
enum Op {
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
    And,
    Or,
    BitOr,
    BitAnd,
    BitXor,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

/// Evaluates the tokens; `None` is an error in the expression.
pub(crate) fn evaluate(toks: &[Tok]) -> Option<i64> {
    let mut calc = Calc { toks, pos: 0 };
    let value = calc.value(PREC_NUL)?;
    (calc.pos == toks.len()).then_some(value)
}

struct Calc<'a> {
    toks: &'a [Tok],
    pos: usize,
}

impl Calc<'_> {
    fn kind(&self, offset: usize) -> Option<TokenKind> {
        self.toks.get(self.pos + offset).map(|t| t.kind)
    }

    fn adjacent(&self, offset: usize) -> bool {
        self.toks
            .get(self.pos + offset)
            .is_some_and(|t| t.spaces == 0)
    }

    /// Next binary operator, its precedence and its length in tokens.
    fn operator(&self) -> (Option<Op>, u8, usize) {
        use TokenKind::*;
        let Some(kind) = self.kind(0) else {
            return (None, PREC_NUL, 0);
        };
        match kind {
            EqEq => (Some(Op::Eq), PREC_REL, 1),
            NotEq => (Some(Op::Ne), PREC_REL, 1),
            TokenKind::Le => (Some(Op::Le), PREC_REL, 1),
            TokenKind::Ge => (Some(Op::Ge), PREC_REL, 1),
            TokenKind::Lt => (Some(Op::Lt), PREC_REL, 1),
            TokenKind::Gt => (Some(Op::Gt), PREC_REL, 1),
            TokenKind::And => (Some(Op::And), PREC_LOG, 1),
            TokenKind::Or => (Some(Op::Or), PREC_LOG, 1),
            Pipe if self.kind(1) == Some(Pipe) && self.adjacent(1) => (Some(Op::Or), PREC_LOG, 2),
            Pipe => (Some(Op::BitOr), PREC_BIT, 1),
            Amp => (Some(Op::BitAnd), PREC_BIT, 1),
            Power => (Some(Op::BitXor), PREC_BIT, 1),
            Plus => (Some(Op::Add), PREC_PLUS, 1),
            Minus => (Some(Op::Sub), PREC_PLUS, 1),
            Star => (Some(Op::Mul), PREC_MULT, 1),
            Slash => (Some(Op::Div), PREC_MULT, 1),
            Percent => (Some(Op::Mod), PREC_MULT, 1),
            _ => (None, PREC_NUL, 0),
        }
    }

    fn value(&mut self, prec: u8) -> Option<i64> {
        use TokenKind::*;
        let tok = self.toks.get(self.pos)?;
        let mut value = match tok.kind {
            Minus => {
                self.pos += 1;
                self.value(PREC_NEG)?.wrapping_neg()
            }
            Plus => {
                self.pos += 1;
                self.value(prec)?
            }
            Not => {
                self.pos += 1;
                i64::from(self.value(PREC_NOT)? == 0)
            }
            LParen => {
                self.pos += 1;
                let v = self.value(PREC_NUL)?;
                if self.kind(0) != Some(RParen) {
                    return None;
                }
                self.pos += 1;
                v
            }
            Int => {
                self.pos += 1;
                parse_int(&tok.text)?
            }
            True | False => {
                self.pos += 1;
                i64::from(tok.kind == True)
            }
            _ => return None,
        };
        while self.pos < self.toks.len() && self.kind(0) != Some(RParen) {
            let (op, next_prec, len) = self.operator();
            let op = match op {
                Some(op) if next_prec >= PREC_LOG => op,
                _ => return None,
            };
            if next_prec <= prec {
                break;
            }
            self.pos += len;
            let right = self.value(next_prec)?;
            value = apply(value, right, op)?;
        }
        Some(value)
    }
}

fn parse_int(text: &str) -> Option<i64> {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else {
        text.parse().ok()
    }
}

fn apply(left: i64, right: i64, op: Op) -> Option<i64> {
    Some(match op {
        Op::Eq => i64::from(left == right),
        Op::Ne => i64::from(left != right),
        Op::Le => i64::from(left <= right),
        Op::Ge => i64::from(left >= right),
        Op::Lt => i64::from(left < right),
        Op::Gt => i64::from(left > right),
        Op::And => i64::from(left != 0 && right != 0),
        Op::Or => i64::from(left != 0 || right != 0),
        Op::BitOr => left | right,
        Op::BitAnd => left & right,
        Op::BitXor => left ^ right,
        Op::Add => left.wrapping_add(right),
        Op::Sub => left.wrapping_sub(right),
        Op::Mul => left.wrapping_mul(right),
        Op::Div => left.checked_div(right)?,
        Op::Mod => left.checked_rem(right)?,
    })
}
