//! JSON (`source/rtl/hbjson.c` of xHarbour, `src/rtl/hbjson.c` of
//! Harbour): hb_jsonEncode() and hb_jsonDecode(). Where the two differ
//! the comments of the functions say which one rHarbour follows.

use super::cdp::Charset;
use super::math::num_round;
use crate::hash::Hash;
use crate::value::Value;
use crate::error::RtError;
use crate::{Builtin, Ctx, EOL};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_JSONENCODE", json_encode),
    ("HB_JSONDECODE", json_decode),
];

/// Deepest nesting of arrays and objects that the decoder accepts.
const DEPTH_LIMIT: usize = 1000;

struct Encoder<'a, 'b> {
    ctx: &'a Ctx<'b>,
    charset: Option<Charset>,
    /// What one level is indented by; `None` for JSON on one line.
    indent: Option<Vec<u8>>,
    out: Vec<u8>,
    /// The arrays and hashes around the current value.
    open: Vec<Value>,
}

impl Encoder<'_, '_> {
    fn new_line(&mut self, level: usize) {
        if let Some(indent) = &self.indent {
            self.out.extend_from_slice(EOL.as_bytes());
            for _ in 0..level {
                self.out.extend_from_slice(indent);
            }
        }
    }

    fn string(&mut self, text: &[u8]) {
        let text = match self.charset {
            Some(charset) => charset.encode(self.ctx, text),
            None => text.to_vec(),
        };
        self.out.push(b'"');
        for &b in &text {
            let escape = match b {
                b'\\' => b'\\',
                b'"' => b'"',
                0x08 => b'b',
                0x0C => b'f',
                b'\n' => b'n',
                b'\r' => b'r',
                b'\t' => b't',
                0..=0x1F => {
                    self.out.extend_from_slice(format!("\\u00{b:02X}").as_bytes());
                    continue;
                }
                _ => {
                    self.out.push(b);
                    continue;
                }
            };
            self.out.extend_from_slice(&[b'\\', escape]);
        }
        self.out.push(b'"');
    }

    /// The elements of a container that is not empty.
    fn is_container(&self, value: &Value) -> bool {
        match value {
            Value::Array(a) => self.ctx.heap.len(*a) > 0,
            Value::Object(o) => !self.ctx.heap.object(*o).fields.is_empty(),
            Value::Hash(h) => !self.ctx.heap.hash(*h).is_empty(),
            _ => false,
        }
    }

    fn value(&mut self, value: &Value) {
        let heap = &self.ctx.heap;
        match value {
            Value::String(s, _) => self.string(s),
            Value::Int { value, .. } => self.out.extend_from_slice(value.to_string().as_bytes()),
            Value::Double { value, decimals, .. } if value.is_finite() => {
                self.out.extend_from_slice(format!("{value:.*}", usize::from(*decimals)).as_bytes());
            }
            Value::Logical(v) => self.out.extend_from_slice(if *v { b"true" } else { b"false" }),
            Value::Date(julian) => {
                let text = crate::date::to_dtos(*julian);
                self.string(&text);
            }
            // The last digit of the milliseconds gets lost, as in xHarbour.
            Value::Timestamp { julian, millis } => {
                let text = super::dates::timestamp_str(*julian, *millis);
                self.string(&text[..text.len() - 1]);
            }
            Value::Array(_) | Value::Object(_) => {
                let items = match value {
                    Value::Array(a) => heap.items(*a).to_vec(),
                    Value::Object(o) => heap.object(*o).fields.clone(),
                    _ => unreachable!(),
                };
                if items.is_empty() {
                    self.out.extend_from_slice(b"[]");
                } else if self.open.contains(value) {
                    self.out.extend_from_slice(b"null");
                } else {
                    self.open.push(value.clone());
                    self.out.push(b'[');
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            self.out.push(b',');
                        }
                        self.new_line(self.open.len());
                        self.value(item);
                    }
                    self.open.pop();
                    self.new_line(self.open.len());
                    self.out.push(b']');
                }
            }
            Value::Hash(h) => {
                if heap.hash(*h).is_empty() {
                    self.out.extend_from_slice(b"{}");
                } else if self.open.contains(value) {
                    self.out.extend_from_slice(b"null");
                } else {
                    self.object(value, &heap.hash(*h).clone());
                }
            }
            // Blocks, NIL and what JSON cannot say.
            _ => self.out.extend_from_slice(b"null"),
        }
    }

    /// The pairs of a hash; only strings can be keys. A pair that is not
    /// the first in the hash gets a comma even when no string key came
    /// before it, as in xHarbour.
    fn object(&mut self, value: &Value, hash: &Hash) {
        self.open.push(value.clone());
        self.out.push(b'{');
        for (i, (key, item)) in hash.keys().iter().zip(hash.values()).enumerate() {
            let Value::String(key, _) = key else {
                continue;
            };
            if i > 0 {
                self.out.push(b',');
            }
            self.new_line(self.open.len());
            self.string(key);
            self.out.push(b':');
            if self.indent.is_some() {
                // A container begins on a line of its own.
                if self.is_container(item) && !self.open.contains(item) {
                    self.new_line(self.open.len());
                } else {
                    self.out.push(b' ');
                }
            }
            self.value(item);
        }
        self.open.pop();
        self.new_line(self.open.len());
        self.out.push(b'}');
    }
}

/// hb_jsonEncode( xValue, [lHuman | nIndent], [cCodepage] ): .T. indents
/// by two spaces as xHarbour does. From Harbour: a number is the indent
/// (a negative one means tabs) and ends the text with a new line,
/// cCodepage is the code page of the result ("UTF8").
fn json_encode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(value) = args.first() else {
        return Ok(Value::Nil);
    };
    let (indent, last_line) = match args.get(1) {
        Some(Value::Logical(true)) => (Some(b"  ".to_vec()), false),
        Some(v) if v.is_numeric() => match v.as_f64().unwrap_or(0.0) as i64 {
            0 => (None, false),
            n if n < 0 => (Some(b"\t".to_vec()), true),
            n => (Some(vec![b' '; n.min(100) as usize]), true),
        },
        _ => (None, false),
    };
    let charset = Charset::arg(args, 2);
    let mut encoder = Encoder { ctx, charset, indent, out: Vec::new(), open: Vec::new() };
    encoder.value(value);
    let mut out = encoder.out;
    if last_line {
        out.extend_from_slice(EOL.as_bytes());
    }
    Ok(Value::string(out))
}

struct Decoder<'a, 'b, 'c> {
    ctx: &'a mut Ctx<'b>,
    charset: Option<Charset>,
    text: &'c [u8],
    at: usize,
    depth: usize,
}

impl Decoder<'_, '_, '_> {
    fn peek(&self) -> u8 {
        self.text.get(self.at).copied().unwrap_or(0)
    }

    fn eat(&mut self, text: &[u8]) -> bool {
        let found = self.text[self.at..].starts_with(text);
        if found {
            self.at += text.len();
        }
        found
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), b' ' | b'\t' | b'\n' | b'\r') {
            self.at += 1;
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at + 4)?;
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
    }

    /// A `\uXXXX` after its `\u` in the character set of the text.
    fn unicode(&mut self) -> Option<Vec<u8>> {
        let mut code = self.hex4()?;
        // A pair of surrogates is one character.
        if (0xD800..0xDC00).contains(&code) && self.text[self.at..].starts_with(b"\\u") {
            let back = self.at;
            self.at += 2;
            match self.hex4()? {
                low @ 0xDC00..=0xDFFF => code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00),
                _ => self.at = back,
            }
        }
        let mut buffer = [0; 4];
        let utf8 = char::from_u32(code).unwrap_or('?').encode_utf8(&mut buffer).as_bytes().to_vec();
        Some(match self.charset {
            Some(Charset::Utf8) => utf8,
            Some(Charset::Page(page)) => crate::codepage::from_utf8(page, &utf8),
            None => crate::codepage::from_utf8(self.ctx.settings.codepage, &utf8),
        })
    }

    fn string(&mut self) -> Option<Value> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let b = self.peek();
            self.at += 1;
            match b {
                b'"' => break,
                b'\\' => {
                    let letter = self.peek();
                    self.at += 1;
                    out.push(match letter {
                        b'"' | b'\\' | b'/' => letter,
                        b'b' => 0x08,
                        b'f' => 0x0C,
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'u' => {
                            out.extend(self.unicode()?);
                            continue;
                        }
                        _ => return None,
                    });
                }
                0..=0x1F => return None,
                _ => out.push(b),
            }
        }
        Some(Value::string(match self.charset {
            Some(charset) => charset.decode(self.ctx, &out),
            None => out,
        }))
    }

    fn digits(&mut self) -> &[u8] {
        let start = self.at;
        while self.peek().is_ascii_digit() {
            self.at += 1;
        }
        &self.text[start..self.at]
    }

    /// A number, less strictly than JSON has it. With an exponent that is
    /// not negative and takes all decimals the number is an integer.
    fn number(&mut self) -> Value {
        let negative = self.eat(b"-");
        let start = self.at;
        let mut int: i64 = 0;
        for &d in self.digits() {
            int = int.wrapping_mul(10).wrapping_add(i64::from(d - b'0'));
        }
        let mut decimals = 0i64;
        let mut double = false;
        if self.eat(b".") {
            double = true;
            decimals = self.digits().len() as i64;
        }
        let mantissa = String::from_utf8_lossy(&self.text[start..self.at]).into_owned();
        let mut exponent = 0i64;
        if matches!(self.peek(), b'e' | b'E') {
            self.at += 1;
            let down = self.eat(b"-");
            if !down {
                self.eat(b"+");
            }
            for &d in self.digits() {
                exponent = (exponent * 10 + i64::from(d - b'0')).min(9999);
            }
            if down {
                decimals += exponent;
                exponent = -exponent;
            }
            double = down || exponent < decimals;
        }
        let value: f64 = format!("0{mantissa}e{exponent}").parse().unwrap_or(0.0);
        if double {
            // More decimals than a double has say nothing.
            let decimals = decimals.min(99) as u16;
            let value = num_round(value, i32::from(decimals));
            return Value::double(if negative { -value } else { value }, decimals);
        }
        if exponent != 0 || mantissa.contains('.') {
            int = value as i64;
        }
        Value::int_put(if negative { int.wrapping_neg() } else { int })
    }

    fn value(&mut self) -> Option<Value> {
        match self.peek() {
            b'"' => self.string(),
            b'-' | b'0'..=b'9' => Some(self.number()),
            b'n' if self.eat(b"null") => Some(Value::Nil),
            b't' if self.eat(b"true") => Some(Value::Logical(true)),
            b'f' if self.eat(b"false") => Some(Value::Logical(false)),
            b'[' | b'{' if self.depth >= DEPTH_LIMIT => None,
            b'[' => {
                let mut items = Vec::new();
                self.members(b']', |this| {
                    items.push(this.value()?);
                    Some(())
                })?;
                Some(self.ctx.heap.array(items))
            }
            b'{' => {
                let mut hash = Hash::new();
                hash.set_keep_order(true);
                self.members(b'}', |this| {
                    let key = this.value()?;
                    this.skip_space();
                    if !matches!(key, Value::String(..)) || !this.eat(b":") {
                        return None;
                    }
                    this.skip_space();
                    let value = this.value()?;
                    hash.insert(key, value);
                    Some(())
                })?;
                Some(Value::Hash(self.ctx.heap.new_hash(hash)))
            }
            _ => None,
        }
    }

    /// The members of an array or object up to its closing bracket.
    fn members(&mut self, close: u8, mut member: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        self.depth += 1;
        self.skip_space();
        if self.peek() != close {
            loop {
                member(self)?;
                self.skip_space();
                if self.peek() == close {
                    break;
                }
                if !self.eat(b",") {
                    return None;
                }
                self.skip_space();
            }
        }
        self.at += 1;
        self.depth -= 1;
        Some(())
    }
}

/// hb_jsonDecode( cJSON, [@xValue], [cCodepage] ): with a variable the
/// value goes to it and the result is the number of bytes read, 0 for a
/// wrong text. Without one the result is the value, as in Harbour (xHarbour
/// returns the number of bytes even then). Hashes keep the order of the
/// text (`hb_HKeepOrder()`), in xHarbour their keys are sorted.
fn json_decode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    let text = match args.first() {
        Some(Value::String(s, _)) => s.clone(),
        _ => std::rc::Rc::from(&b""[..]),
    };
    let charset = Charset::arg(args, 2);
    let mut decoder = Decoder { ctx, charset, text: &text, at: 0, depth: 0 };
    decoder.skip_space();
    let value = decoder.value();
    let size = if value.is_some() { decoder.at } else { 0 };
    let value = value.unwrap_or(Value::Nil);
    if by_ref {
        ctx.set_ref(1, value);
        return Ok(Value::int_put(size as i64));
    }
    Ok(value)
}
