//! Memo line functions (`source/rtl/mlcfunc.c`, `mtran.c`, `hardcr.c`):
//! `MemoLine()`, `MLCount()`, `MLPos()`, `MLCToPos()`, `MPosToLC()`,
//! `MemoTran()`, `HardCR()`.
//!
//! A line ends at the end-of-line string of the system or at the width,
//! where word wrapping breaks it at the last blank. A soft carriage return
//! (`Chr(141) + Chr(10)`, written by `MemoEdit()`) joins lines when wrapping
//! and ends a line otherwise.

use crate::value::Value;
use crate::{Ctx, EOL};

pub(super) const FUNCTIONS: &[(&str, crate::Builtin)] = &[
    ("MEMOLINE", memoline),
    ("MLCOUNT", mlcount),
    ("MLPOS", mlpos),
    ("MLCTOPOS", mlctopos),
    ("MPOSTOLC", mpostolc),
    ("MEMOTRAN", memotran),
    ("HARDCR", hardcr),
];

const SOFT1: u8 = 0x8D;
const LF: u8 = b'\n';
const CR: u8 = b'\r';
const HT: u8 = b'\t';

/// Width, tab size, word wrapping and the text of the memo functions.
struct Params<'a> {
    text: &'a [u8],
    width: usize,
    tab: usize,
    wrap: bool,
}

fn int_arg(args: &[Value], index: usize) -> Option<i64> {
    match args.get(index) {
        Some(Value::Int { value, .. }) => Some(*value),
        Some(Value::Double { value, .. }) => Some(*value as i64),
        _ => None,
    }
}

/// `hb_mlGetParams()`: the text is argument 1, the width argument 2
/// (default 79); the tab size and word wrapping follow after `extra`
/// arguments of the function.
fn params(args: &[Value], extra: usize) -> Option<Params<'_>> {
    let Some(Value::String(text, _)) = args.first() else {
        return None;
    };
    let width = int_arg(args, 1).unwrap_or(79).max(0) as usize;
    let mut tab = int_arg(args, 2 + extra).unwrap_or(4).max(0) as usize;
    let wrap = match args.get(3 + extra) {
        Some(Value::Logical(l)) => *l,
        _ => true,
    };
    if tab >= width {
        tab = width.saturating_sub(1);
    } else if tab == 0 {
        tab = 1;
    }
    Some(Params {
        text,
        width,
        tab: tab.max(1),
        wrap,
    })
}

fn is_soft(text: &[u8], at: usize) -> bool {
    text.get(at) == Some(&SOFT1) && text.get(at + 1) == Some(&LF)
}

fn eol_at(text: &[u8], at: usize) -> Option<usize> {
    let eol = EOL.as_bytes();
    text[at..].starts_with(eol).then_some(eol.len())
}

impl Params<'_> {
    /// `hb_mlGetLine()`: scans one line from `offset`; returns the offset
    /// after it, its width in columns and the length of the end of line
    /// that ended it (0 if none). With `max_pos` the scan stops there and
    /// an end of line is counted in the columns, not skipped.
    fn line(&self, mut offset: usize, width: usize, max_pos: usize, wrap: bool) -> (usize, usize, usize) {
        let text = self.text;
        let (mut col, mut blank_col, mut blank_pos) = (0usize, 0usize, 0usize);
        let mut eol_len = 0;
        while offset < text.len() && (max_pos == 0 || offset < max_pos) {
            if is_soft(text, offset) {
                offset += 2;
                if !wrap {
                    break;
                }
                continue;
            }
            if let Some(len) = eol_at(text, offset) {
                if max_pos != 0 {
                    col += len;
                } else {
                    offset += len;
                }
                eol_len = len;
                break;
            }
            let c = text[offset];
            if c == b' ' || c == HT {
                blank_col = col;
                blank_pos = offset;
            }
            if col >= width {
                if wrap {
                    if blank_col == 0 || c == b' ' || c == HT {
                        col = width;
                        if text.get(offset) == Some(&b' ') {
                            offset += 1;
                        }
                        if is_soft(text, offset) {
                            offset += 2;
                        }
                    } else {
                        col = blank_col;
                        offset = blank_pos + 1;
                    }
                } else {
                    if col > width {
                        offset -= 1;
                    }
                    col = width;
                }
                break;
            }
            col += if c == HT { self.tab - (col % self.tab) } else { 1 };
            offset += 1;
        }
        (offset, col, eol_len)
    }

    /// The offset after the line at `offset`, at least one byte further:
    /// with a width of 0 xHarbour would loop forever.
    fn next(&self, offset: usize) -> usize {
        self.line(offset, self.width, 0, self.wrap).0.max(offset + 1)
    }

    /// Offset of line `line` (1-based; 0 is 1).
    fn skip_lines(&self, line: i64) -> usize {
        let mut line = line.max(1);
        let mut offset = 0;
        while {
            line -= 1;
            line > 0
        } && offset < self.text.len()
        {
            offset = self.next(offset);
        }
        offset
    }
}

/// MemoLine( cText, [nWidth], [nLine], [nTab], [lWrap], , [@nPos] ): line
/// `nLine` padded to the width, tabs expanded.
fn memoline(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let Some(p) = params(args, 1) else {
        return Ok(Value::string(""));
    };
    let line = int_arg(args, 2).unwrap_or(0);
    let mut offset = match int_arg(args, 6) {
        Some(pos) => (pos - 1).max(0) as usize,
        None => 0,
    };
    let mut line = if line == 0 { 1 } else { line };
    while {
        line -= 1;
        line != 0
    } && offset < p.text.len()
    {
        offset = p.next(offset);
    }
    let mut end = offset;
    let result = if offset < p.text.len() {
        let (after, cols, _) = p.line(offset, p.width, 0, p.wrap);
        end = after;
        let mut out = Vec::with_capacity(p.width);
        let mut col = 0;
        while col < cols {
            match p.text.get(offset) {
                Some(&HT) => {
                    let mut n = p.tab - (col % p.tab);
                    loop {
                        out.push(b' ');
                        col += 1;
                        n -= 1;
                        if n == 0 || col >= cols {
                            break;
                        }
                    }
                }
                _ if is_soft(p.text, offset) => offset += 1,
                Some(&c) => {
                    out.push(c);
                    col += 1;
                }
                None => break,
            }
            offset += 1;
        }
        out.resize(p.width, b' ');
        Value::string(out)
    } else {
        Value::string("")
    };
    ctx.set_ref(6, Value::int_put(end as i64 + 1));
    Ok(result)
}

/// MLCount( cText, [nWidth], [nTab], [lWrap] ): number of lines.
fn mlcount(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let mut lines = 0;
    if let Some(p) = params(args, 0) {
        let mut offset = 0;
        while offset < p.text.len() {
            lines += 1;
            offset = p.next(offset);
        }
    }
    Ok(Value::int_push(lines))
}

/// MLPos( cText, nWidth, nLine, [nTab], [lWrap] ): position of a line.
fn mlpos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let mut offset = 0;
    if let Some(p) = params(args, 1) {
        offset = p.skip_lines(int_arg(args, 2).unwrap_or(0));
        if offset < p.text.len() {
            offset += 1;
        }
    }
    Ok(Value::int_push(offset as i64))
}

/// MLCToPos( cText, nWidth, nLine, nCol, [nTab], [lWrap] ): position of
/// a line and column (column 0 is the start of the line).
fn mlctopos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let mut offset = 0;
    if let Some(p) = params(args, 2) {
        let line = int_arg(args, 2).unwrap_or(0);
        let col = int_arg(args, 3);
        if p.width > 4 && line != 0 {
            if let Some(col) = col {
                offset = p.skip_lines(line);
                if offset < p.text.len() && col != 0 {
                    offset = p.line(offset, col.max(0) as usize, p.text.len(), false).0;
                }
            }
        }
    }
    Ok(Value::int_push(offset as i64 + 1))
}

/// MPosToLC( cText, nWidth, nPos, [nTab], [lWrap] ): `{ nLine, nCol }` of
/// a position.
fn mpostolc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let (mut line, mut col) = (0usize, 0usize);
    if let Some(p) = params(args, 1) {
        let pos = int_arg(args, 2).unwrap_or(0).max(0) as usize;
        let text = p.text;
        if pos != 0 && !text.is_empty() {
            let pos = pos - 1;
            if pos != 0 {
                let mut offset = 0;
                loop {
                    line += 1;
                    let (after, cols, eol) = p.line(offset, p.width, pos, p.wrap);
                    offset = after.max(offset + usize::from(eol == 0));
                    col = cols;
                    if eol != 0 {
                        if offset + eol == pos {
                            col = 0;
                            line += 1;
                            break;
                        }
                        offset += eol;
                    }
                    if !(offset < text.len() && offset < pos) {
                        break;
                    }
                }
                if line != 0
                    && col == p.width
                    && pos <= text.len()
                    && (eol_at(text, pos).is_some()
                        || is_soft(text, pos)
                        || (pos > 0 && is_soft(text, pos - 1))
                        || (pos > 1 && is_soft(text, pos - 2)))
                {
                    col = 0;
                    line += 1;
                }
            } else {
                line += 1;
            }
        }
    }
    let items = vec![Value::int_put(line as i64), Value::int_put(col as i64)];
    Ok(ctx.heap.array(items))
}

/// MemoTran( cText, [cHard], [cSoft] ): replaces hard (CR LF) and soft
/// carriage returns by one character each (default `;` and a space).
fn memotran(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let Some(Value::String(text, _)) = args.first() else {
        return Ok(Value::string(""));
    };
    let first = |index: usize, default: u8| match args.get(index) {
        Some(Value::String(s, _)) => s.first().copied(),
        _ => Some(default),
    };
    let (hard, soft) = (first(1, b';'), first(2, b' '));
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let next = text.get(i + 1) == Some(&LF);
        if text[i] == CR && next {
            out.extend(hard);
            i += 2;
        } else if text[i] == SOFT1 && next {
            out.extend(soft);
            i += 2;
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    Ok(Value::string(out))
}

/// HardCR( cText ): soft carriage returns become hard ones (CR LF).
fn hardcr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, crate::RtError> {
    let Some(Value::String(text, _)) = args.first() else {
        return Ok(Value::string(""));
    };
    let mut out = text.to_vec();
    for i in 0..out.len() {
        if out[i] == SOFT1 && out.get(i + 1) == Some(&LF) {
            out[i] = CR;
        }
    }
    Ok(Value::string(out))
}
/// The lines of a text as hb_MLEval() gives them to its block
/// (`src/rtl/mlcfunc.c` of Harbour), and a place in them.
pub struct Lines {
    /// Each line and whether it was broken because of its width.
    pub lines: Vec<(Vec<u8>, bool)>,
    /// The line and column of the position asked for, 0 for none.
    pub row: usize,
    pub col: usize,
}

/// Splits a text into lines of up to `width` columns. Unlike MemoLine()
/// the lines keep the blanks at their end and are not filled.
pub fn split_lines(text: &[u8], width: usize, tab: usize, wrap: bool, pos: i64) -> Lines {
    let width = width.min(0xFFFF);
    let tab = tab.min(width - 1).max(1);
    // Harbour counts from zero without a sign: 0 is past every text.
    let pos = usize::try_from(pos - 1).unwrap_or(usize::MAX);
    let mut result = Lines { lines: Vec::new(), row: 0, col: 0 };
    let mut at = 0;
    let (mut soft, mut hard);
    loop {
        (soft, hard) = (false, false);
        let number = result.lines.len() + 1;
        let mut line: Vec<u8> = Vec::new();
        let mut col = 0;
        // After the last blank: the place in the text, the column of the
        // blank and the length of the line.
        let mut blank = (0, 0, 0);
        while !soft && at < text.len() {
            match (text[at], text.get(at + 1)) {
                (0x8D, Some(0x0A)) => {
                    at += 2;
                    if wrap {
                        continue;
                    }
                    break;
                }
                (first @ (b'\r' | b'\n'), second) => {
                    let pair = if first == b'\r' { b'\n' } else { b'\r' };
                    at += 1 + usize::from(second == Some(&pair));
                    hard = true;
                    break;
                }
                _ => {}
            }
            let ch = text[at];
            at += 1;
            line.push(ch);
            if result.row == 0 && at > pos {
                (result.row, result.col) = (number, col);
            }
            if ch == b' ' || ch == b'\t' {
                blank = (at, col, line.len());
            }
            let mut more = if ch == b'\t' { tab - col % tab - 1 } else { 0 };
            loop {
                col += 1;
                if col >= width {
                    if wrap && blank.1 > 0 {
                        (at, col) = (blank.0, blank.1);
                        line.truncate(blank.2);
                        if at <= pos {
                            (result.row, result.col) = (0, 0);
                        }
                    }
                    soft = true;
                    break;
                }
                if more == 0 {
                    break;
                }
                more -= 1;
                line.push(ch);
            }
        }
        if result.row == 0 && at >= pos && !soft {
            (result.row, result.col) = (number, col);
        }
        result.lines.push((line, soft));
        if at >= text.len() {
            break;
        }
    }
    if soft || hard {
        result.lines.push((Vec::new(), false));
    }
    if result.row == 0 && at >= pos {
        (result.row, result.col) = (result.lines.len(), 0);
    }
    result
}

