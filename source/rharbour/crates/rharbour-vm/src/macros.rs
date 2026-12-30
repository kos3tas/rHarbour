//! The macro operator `&` and `Type()`, after xHarbour's
//! `source/vm/macro.c`.
//!
//! A macro string is compiled by the [`MacroCompiler`](crate::MacroCompiler)
//! into a unit of its own. The expression runs in a hidden frame, so it is
//! part of the function that uses it; it sees only PRIVATE and PUBLIC
//! variables and functions, never the LOCAL variables of that function.

use crate::{Fault, Target, Unwind, Vm};
use rharbour_bytecode::{MacroKind, Op};
use rharbour_runtime::error::gen;
use rharbour_runtime::{codepage, RtError, Value};
use std::io::Write;

/// Functions whose result type `Type()` may compute by evaluating them
/// (`source/compiler/reserved.c`); a call of any other function answers
/// "UI". Names of four or more characters may be abbreviated.
const RESERVED: &[&str] = &[
    "AADD",
    "ABS",
    "ASC",
    "AT",
    "BOF",
    "BREAK",
    "CDOW",
    "CHR",
    "CMONTH",
    "COL",
    "CTOD",
    "DATE",
    "DAY",
    "DELETED",
    "DEVPOS",
    "DOW",
    "DTOC",
    "DTOS",
    "EMPTY",
    "EOF",
    "EXP",
    "FCOUNT",
    "FIELDNAME",
    "FLOCK",
    "FOUND",
    "INKEY",
    "INT",
    "LASTREC",
    "LEFT",
    "LEN",
    "LOCK",
    "LOG",
    "LOWER",
    "LTRIM",
    "MAX",
    "MIN",
    "MONTH",
    "PCOL",
    "PCOUNT",
    "PROW",
    "QSELF",
    "RECCOUNT",
    "RECNO",
    "REPLICATE",
    "RLOCK",
    "ROUND",
    "ROW",
    "RTRIM",
    "SECONDS",
    "SELECT",
    "SETPOS",
    "SETPOSBS",
    "SPACE",
    "SQRT",
    "STR",
    "SUBSTR",
    "THROW",
    "TIME",
    "TRANSFORM",
    "TRIM",
    "TYPE",
    "UPPER",
    "VAL",
    "WORD",
    "YEAR",
];

fn is_reserved(name: &str) -> bool {
    RESERVED
        .iter()
        .any(|r| *r == name || (name.len() >= 4 && r.starts_with(name)))
}

/// The function that a name abbreviates: `SUBS` is `SUBSTR`. Clipper
/// accepts four or more characters of its predefined functions.
pub fn abbreviated(name: &str) -> Option<&'static str> {
    if name.len() < 4 {
        return None;
    }
    RESERVED
        .iter()
        .chain(["VALTYPE"].iter())
        .copied()
        .find(|full| full.starts_with(name) && full.len() > name.len())
}

fn is_name_start(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphabetic()
}

fn is_name_char(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphanumeric()
}

/// `hb_macroCheckParam()`: the macro operand must be a string.
pub(crate) fn macro_param(value: &Value) -> Result<Vec<u8>, Fault> {
    match value {
        Value::String(s, _) => Ok(s.to_vec()),
        _ => Err(RtError::subst(gen::ARG, 1065, "&", std::slice::from_ref(value)).into()),
    }
}

/// A macro that does not compile (`hb_macroSyntaxError()`).
fn syntax_error(text: &Value) -> Fault {
    RtError::subst(gen::SYNTAX, 1449, "&", std::slice::from_ref(text)).into()
}

/// Trailing blanks are not part of a macro.
fn trim_end(text: &[u8]) -> &[u8] {
    let end = text.iter().rposition(|c| *c != b' ').map_or(0, |i| i + 1);
    &text[..end]
}

impl Vm {
    /// `hb_macroTextSubst()`: each `&name` (with an optional ending `.`)
    /// whose memvar holds a string is replaced by the string, and the
    /// scan goes on from the start of the replacement. Trailing blanks
    /// are kept aside.
    pub(crate) fn text_subst(&self, text: &[u8]) -> Vec<u8> {
        let body = trim_end(text);
        let pad = text.len() - body.len();
        let mut result = body.to_vec();
        let mut pos = 0;
        // xHarbour loops forever on `a := "&a"`; rHarbour stops.
        let mut budget = 10_000;
        while let Some(found) = result[pos..].iter().position(|c| *c == b'&') {
            let amp = pos + found;
            pos = amp + 1;
            if pos >= result.len() || !is_name_start(result[pos]) {
                continue;
            }
            let mut end = pos;
            while end < result.len() && is_name_char(result[end]) {
                end += 1;
            }
            if &result[pos..end] == b"_" {
                pos = end;
                continue;
            }
            let name = String::from_utf8_lossy(&result[pos..end]).to_ascii_uppercase();
            let value = self
                .symbol_ids
                .get(name.as_str())
                .and_then(|id| self.symbols[*id as usize].memvar.last())
                .map(|cell| self.heap.cell(*cell).clone());
            let Some(Value::String(value, _)) = value else {
                pos = end;
                continue;
            };
            if end < result.len() && result[end] == b'.' {
                end += 1;
            }
            result.splice(amp..end, value.iter().copied());
            pos = amp;
            budget -= 1;
            if budget == 0 {
                break;
            }
        }
        result.extend(std::iter::repeat(b' ').take(pad));
        result
    }

    /// Compiles a macro (or finds it compiled); returns its unit and
    /// whether it is a codeblock literal.
    pub(crate) fn compile_macro(&mut self, text: &[u8], kind: MacroKind) -> Option<(u32, bool)> {
        let key = (text.to_vec(), kind);
        if let Some(found) = self.macro_units.get(&key) {
            return Some(*found);
        }
        let compiler = self.macro_compiler?;
        let page = self.settings.codepage;
        let source = String::from_utf8_lossy(&codepage::to_utf8(page, text)).into_owned();
        let mut unit = compiler(&source, kind).ok()?;
        for string in &mut unit.module.strings {
            *string = codepage::from_utf8(page, string);
        }
        rharbour_bytecode::verify(&unit.module).ok()?;
        let id = self.add_unit(unit.module);
        let found = (id, unit.is_block);
        self.macro_units.insert(key, found);
        Some(found)
    }

    /// Runs function 0 of a macro unit in a hidden frame; its RETURN
    /// pushes the value.
    pub(crate) fn enter_macro(&mut self, unit: u32, argc: usize) -> Result<(), Fault> {
        self.enter(unit, 0, argc)?;
        self.frames.last_mut().expect("frame").hidden = true;
        Ok(())
    }

    /// `&expr` as a value (`hb_macroGetValue()`), or as an array of the
    /// values of a list.
    pub(crate) fn macro_push(&mut self, kind: MacroKind) -> Result<(), Fault> {
        let value = self.pop();
        let text = macro_param(&value)?;
        let text = self.text_subst(&text);
        let Some((unit, _)) = self.compile_macro(&text, kind) else {
            return Err(syntax_error(&value));
        };
        self.enter_macro(unit, 0)
    }

    /// `&expr := value` (`hb_macroSetValue()`): no text substitution.
    pub(crate) fn macro_pop(&mut self, _out: &mut dyn Write) -> Result<(), Fault> {
        let value = self.pop();
        let name = self.pop();
        let text = macro_param(&name)?;
        let Some((unit, _)) = self.compile_macro(trim_end(&text), MacroKind::Assign) else {
            return Err(syntax_error(&name));
        };
        self.stack.push(value);
        self.enter_macro(unit, 1)
    }

    /// `&name( args )` (`hb_macroPushSymbol()`): the string must name a
    /// function.
    pub(crate) fn macro_call(&mut self, argc: usize, out: &mut dyn Write) -> Result<(), Fault> {
        let start = self.stack.len() - argc;
        let name = self.read(&self.stack[start - 1]);
        let text = macro_param(&name)?;
        let text = self.text_subst(&text);
        let text = trim_end(&text);
        let valid = text.first().is_some_and(|c| is_name_start(*c))
            && text.iter().all(|c| is_name_char(*c));
        if !valid {
            return Err(syntax_error(&name));
        }
        let symbol = self.symbol(&String::from_utf8_lossy(text).to_ascii_uppercase());
        self.stack.remove(start - 1);
        self.call(symbol, argc, out)
    }

    /// `Type( cExpr )` (`hb_macroGetType()`): the type letter of the
    /// expression, "U" for an undefined variable or function, "UI" when
    /// it calls a function that is not reserved, "UE" for any other error.
    pub(crate) fn type_of(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::String(text, _)) = args.first() else {
            return Err(RtError::subst(gen::ARG, 1121, "TYPE", args).into());
        };
        let text = text.to_vec();
        let answer = |s: &str| Ok(Value::string(s));
        let Some((unit, is_block)) = self.compile_macro(&text, MacroKind::Value) else {
            return answer("UE");
        };
        if is_block {
            return answer("B");
        }
        let unit_ref = &self.units[unit as usize];
        let mut unknown = false;
        let mut udf = false;
        for function in &unit_ref.module.functions {
            for op in &function.code {
                if let Op::Call { symbol, .. } = op {
                    let global = &self.symbols[unit_ref.symbols[*symbol as usize] as usize];
                    match global.target {
                        Target::Undefined => unknown = true,
                        _ if !is_reserved(&global.name) => udf = true,
                        _ => {}
                    }
                }
            }
        }
        if unknown {
            return answer("U");
        }
        if udf {
            return answer("UI");
        }
        let (frames, height, handlers) = (self.frames.len(), self.stack.len(), self.handlers.len());
        self.probes += 1;
        let result = self
            .enter_macro(unit, 0)
            .map_err(|_| Unwind::Probe(gen::ARG))
            .and_then(|()| self.execute(out, frames));
        self.probes -= 1;
        match result {
            Ok(value) => {
                let letter = self.read(&value).type_letter().to_string();
                answer(&letter)
            }
            Err(Unwind::Probe(code)) => {
                self.drop_frames(frames);
                self.stack.truncate(height);
                if self.handlers.len() > handlers {
                    self.pop_handlers(handlers);
                }
                answer(if code == gen::NOVAR { "U" } else { "UE" })
            }
            Err(other) => Err(other.into()),
        }
    }
}
