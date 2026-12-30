//! Harbour's own functions that programs written for Harbour 3.2 use:
//! tokens (`src/rtl/hbtoken.c`), bit operations (`hbbitf.c`), hexadecimal
//! numbers (`hbhex2n.c`), binary numbers (`binnum.c`), `Descend()`
//! (`descend.c`), small helpers of `src/rtl/` (hb_ntos, hb_LeftEq,
//! hb_FName*), code page names (`cdpapi.c`), processes (`hbproc.c`) and
//! the Windows functions of `contrib/hbwin` that print and start
//! documents.

use super::param_errors;
use crate::codepage;
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_ATOKENS", hb_atokens),
    ("HB_TOKENCOUNT", hb_tokencount),
    ("HB_TOKENGET", hb_tokenget),
    ("HB_TOKENPTR", hb_tokenptr),
    ("__STRTOKEN", hb_tokenget),
    ("__STRTKPTR", hb_tokenptr),
    ("__STRTOKENCOUNT", hb_tokencount),
    ("HB_BITAND", bit_and),
    ("HB_BITOR", bit_or),
    ("HB_BITXOR", bit_xor),
    ("HB_BITNOT", bit_not),
    ("HB_BITTEST", bit_test),
    ("HB_BITISSET", bit_test),
    ("HB_BITSET", bit_set),
    ("HB_BITRESET", bit_reset),
    ("HB_BITSHIFT", bit_shift),
    ("NUMTOHEX", numtohex),
    ("HB_NUMTOHEX", numtohex),
    ("HEXTONUM", hextonum),
    ("HB_HEXTONUM", hextonum),
    ("BIN2W", bin2w),
    ("BIN2I", bin2i),
    ("BIN2L", bin2l),
    ("BIN2U", bin2u),
    ("I2BIN", i2bin),
    ("W2BIN", i2bin),
    ("L2BIN", l2bin),
    ("U2BIN", l2bin),
    ("DESCEND", descend),
    ("HB_NTOS", hb_ntos),
    ("HB_LEFTEQ", hb_lefteq),
    ("HB_LEFTEQI", hb_lefteqi),
    ("HB_ISEVALITEM", hb_isevalitem),
    ("HB_FNAMEDIR", hb_fnamedir),
    ("HB_DIRSEPADD", hb_dirsepadd),
    ("HB_AT", super::string::at),
    ("HB_STOD", super::dates::stod),
    ("HB_FNAMENAME", hb_fnamename),
    ("HB_FNAMEEXT", hb_fnameext),
    ("HB_FNAMENAMEEXT", hb_fnamenameext),
    ("HB_FNAMEEXTSET", hb_fnameextset),
    ("HB_FNAMESPLIT", hb_fnamesplit),
    ("HB_FNAMEMERGE", hb_fnamemerge),
    ("HB_CDPEXISTS", hb_cdpexists),
    ("HB_CDPUNIID", hb_cdpuniid),
    ("HB_PROCESSRUN", hb_processrun),
    ("HB_RUN", hb_run),
    ("__RUN", hb_run),
    ("WAPI_SHELLEXECUTE", wapi_shellexecute),
    ("WIN_PRINTFILERAW", win_printfileraw),
    ("WIN_PRINTERPORTTONAME", win_printerporttoname),
    ("WIN_PRINTEREXISTS", win_printerexists),
    ("WIN_PRINTERGETDEFAULT", win_printergetdefault),
];

pub(super) fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

pub(super) fn int(n: i64) -> Value {
    Value::int_put(n)
}

fn string_of(ctx: &Ctx<'_>, bytes: &[u8]) -> String {
    String::from_utf8_lossy(&codepage::to_utf8(ctx.settings.codepage, bytes)).into_owned()
}

// ----- tokens --------------------------------------------------------------

/// How the token functions split a line (`hb_tokenParam()`): with no
/// delimiter a run of spaces is one delimiter and the spaces around the
/// line do not count; with a delimiter each one ends a token. The flag
/// arguments after the delimiter keep quoted text whole. `.T.` in place of
/// the delimiter splits a text to lines, with any kind of line end.
struct Tokens<'a> {
    line: &'a [u8],
    /// Where `line` starts in the argument.
    offset: usize,
    delim: &'a [u8],
    exact: bool,
    lines: bool,
    double_quote: bool,
    single_quote: bool,
}

impl<'a> Tokens<'a> {
    fn new(args: &'a [Value], delim_at: usize) -> Self {
        Self::after(args, delim_at, 0)
    }

    /// The tokens after the first `skip` bytes of the line.
    fn after(args: &'a [Value], delim_at: usize, skip: usize) -> Self {
        let mut line = text(args, 0).unwrap_or(b"");
        let mut offset = skip.min(line.len());
        line = &line[offset..];
        let lines = matches!(args.get(delim_at), Some(Value::Logical(true)));
        let (delim, exact) = match text(args, delim_at) {
            Some(d) if !d.is_empty() => (d, true),
            _ => (&b" "[..], false),
        };
        if !exact && !lines {
            let start = line.iter().position(|&b| b != b' ').unwrap_or(line.len());
            let end = line.iter().rposition(|&b| b != b' ').map_or(start, |p| p + 1);
            line = &line[start..end];
            offset += start;
        }
        let quotes = matches!(args.get(delim_at + 1), Some(Value::Logical(true)));
        let only_double = matches!(args.get(delim_at + 2), Some(Value::Logical(true)));
        Tokens {
            line,
            offset,
            delim,
            exact,
            lines,
            double_quote: quotes,
            single_quote: quotes && !only_double,
        }
    }

    /// Start and end of each token.
    fn spans(&self) -> Vec<(usize, usize)> {
        let (line, delim) = (self.line, self.delim);
        let mut spans = Vec::new();
        if line.is_empty() {
            return spans;
        }
        let mut quote = 0u8;
        let mut start = 0;
        let mut i = 0;
        while i < line.len() {
            let c = line[i];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if (c == b'"' && self.double_quote) || (c == b'\'' && self.single_quote) {
                quote = c;
            } else if self.lines {
                if c == b'\n' || c == b'\r' {
                    spans.push((start, i));
                    let pair = if c == b'\n' { b'\r' } else { b'\n' };
                    if line.get(i + 1) == Some(&pair) {
                        i += 1;
                    }
                    start = i + 1;
                }
            } else if c == delim[0] && line[i..].starts_with(delim) {
                spans.push((start, i));
                if !self.exact {
                    while i + 1 < line.len() && line[i + 1] == delim[0] {
                        i += 1;
                    }
                }
                i += delim.len();
                start = i;
                continue;
            }
            i += 1;
        }
        spans.push((start, line.len().max(start)));
        spans
    }
}

/// hb_ATokens( cLine, [cDelim], [lSkipQuotes], [lDoubleQuoteOnly] ): the
/// tokens as an array.
fn hb_atokens(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let tokens = Tokens::new(args, 1);
    let items = tokens
        .spans()
        .into_iter()
        .map(|(s, e)| Value::string(&tokens.line[s..e]))
        .collect();
    Ok(ctx.heap.array(items))
}

/// hb_TokenCount( cLine, [cDelim], [lSkipQuotes], [lDoubleQuoteOnly] ).
fn hb_tokencount(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(Tokens::new(args, 1).spans().len() as i64))
}

/// hb_TokenGet( cLine, nToken, [cDelim], [lSkipQuotes], [lDoubleQuoteOnly] ).
fn hb_tokenget(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let tokens = Tokens::new(args, 2);
    let n = args.get(1).and_then(Value::param_num).unwrap_or(0.0) as i64;
    let spans = tokens.spans();
    let token = usize::try_from(n - 1)
        .ok()
        .and_then(|i| spans.get(i))
        .map_or(&b""[..], |&(s, e)| &tokens.line[s..e]);
    Ok(Value::string(token))
}

/// hb_TokenPtr( cLine, @nSkip, [cDelim], [lSkipQuotes], [lDoubleQuoteOnly] ):
/// the token after the first nSkip bytes; nSkip moves behind it, after the
/// last token behind the end of the line.
fn hb_tokenptr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(whole) = text(args, 0) else {
        ctx.set_ref(1, int(0));
        return Ok(Value::string(""));
    };
    let skip = args.get(1).and_then(Value::param_num).unwrap_or(0.0).max(0.0) as usize;
    let tokens = Tokens::after(args, 2, skip);
    let (start, end) = tokens.spans().first().copied().unwrap_or((0, 0));
    let next = if end >= tokens.line.len() {
        whole.len() + 1
    } else {
        let delim = if !tokens.lines {
            tokens.delim.len()
        } else if tokens.line[end..].starts_with(b"\r\n") || tokens.line[end..].starts_with(b"\n\r") {
            2
        } else {
            1
        };
        tokens.offset + end + delim
    };
    ctx.set_ref(1, int(next as i64));
    Ok(Value::string(&tokens.line[start..end]))
}

// ----- bits ----------------------------------------------------------------

/// The integer arguments of a bit function; any number is truncated as
/// in Harbour (xHarbour accepts only integers).
fn bit_args(name: &str, args: &[Value], count: usize) -> Result<Vec<i64>, RtError> {
    (0..count)
        .map(|i| match args.get(i) {
            Some(v) if v.is_numeric() => Ok(v.as_f64().unwrap_or(0.0) as i64),
            _ => Err(RtError::arg(1089, name, &param_errors(args, count))),
        })
        .collect()
}

fn bit_and(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITAND", args, 2)?;
    Ok(int(n[0] & n[1]))
}

fn bit_or(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITOR", args, 2)?;
    Ok(int(n[0] | n[1]))
}

fn bit_xor(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITXOR", args, 2)?;
    Ok(int(n[0] ^ n[1]))
}

fn bit_not(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITNOT", args, 1)?;
    Ok(int(!n[0]))
}

/// hb_BitTest( nValue, nBit ): whether the bit (from 0) is set.
fn bit_test(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITTEST", args, 2)?;
    Ok(Value::Logical((0..64).contains(&n[1]) && (n[0] >> n[1]) & 1 == 1))
}

fn bit_set(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITSET", args, 2)?;
    Ok(int(if (0..64).contains(&n[1]) { n[0] | (1 << n[1]) } else { n[0] }))
}

fn bit_reset(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITRESET", args, 2)?;
    Ok(int(if (0..64).contains(&n[1]) { n[0] & !(1 << n[1]) } else { n[0] }))
}

/// hb_BitShift( nValue, nShift ): to the left for a positive shift, to
/// the right (keeping the sign) for a negative one.
fn bit_shift(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = bit_args("HB_BITSHIFT", args, 2)?;
    let shifted = match n[1] {
        s if s >= 64 => 0,
        s if s >= 0 => n[0] << s,
        s if s <= -64 => n[0] >> 63,
        s => n[0] >> -s,
    };
    Ok(int(shifted))
}

// ----- hexadecimal and binary numbers --------------------------------------

/// NumToHex( nNumber, [nLength] ): upper-case hexadecimal digits of the
/// number as an unsigned value; with a length, padded with zeros or cut
/// to it (1 to 32).
fn numtohex(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(n) = args.first().and_then(Value::param_num) else {
        return Err(RtError::arg(3012, "NUMTOHEX", &param_errors(args, 2)));
    };
    let mut value = n as i64 as u64;
    let length = args
        .get(1)
        .and_then(Value::param_num)
        .map(|l| (l as i64).clamp(1, 32) as usize);
    let mut digits = Vec::new();
    loop {
        digits.push(b"0123456789ABCDEF"[(value & 0xF) as usize]);
        value >>= 4;
        match length {
            Some(l) if digits.len() >= l => break,
            None if value == 0 => break,
            _ => {}
        }
    }
    digits.reverse();
    Ok(Value::string(digits))
}

/// HexToNum( cHex ): the value of hexadecimal digits after leading
/// spaces; 0 when another character comes.
fn hextonum(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(hex) = text(args, 0) else {
        return Err(RtError::arg(3012, "HEXTONUM", &param_errors(args, 1)));
    };
    let start = hex.iter().position(|&b| b != b' ').unwrap_or(hex.len());
    let mut value: u64 = 0;
    for &b in &hex[start..] {
        let Some(d) = (b as char).to_digit(16) else {
            value = 0;
            break;
        };
        value = (value << 4) | u64::from(d);
    }
    Ok(int(value as i64))
}

/// The first `n` bytes of a string argument, missing ones as 0.
fn le_bytes<const N: usize>(args: &[Value]) -> Option<[u8; N]> {
    let s = text(args, 0)?;
    let mut bytes = [0u8; N];
    for (b, s) in bytes.iter_mut().zip(s) {
        *b = *s;
    }
    Some(bytes)
}

/// Bin2W( cBuffer ): unsigned 16-bit number (little endian).
fn bin2w(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(le_bytes::<2>(args).map_or(0, |b| i64::from(u16::from_le_bytes(b)))))
}

/// Bin2I( cBuffer ): signed 16-bit number.
fn bin2i(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(le_bytes::<2>(args).map_or(0, |b| i64::from(i16::from_le_bytes(b)))))
}

/// Bin2L( cBuffer ): signed 32-bit number; from a buffer of fewer than
/// three bytes only the first two count, as in xHarbour.
fn bin2l(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let short = text(args, 0).is_some_and(|s| s.len() < 3);
    let value = le_bytes::<4>(args).map_or(0, |mut b| {
        if short {
            b[2] = 0;
            b[3] = 0;
        }
        i64::from(i32::from_le_bytes(b))
    });
    Ok(int(value))
}

/// Bin2U( cBuffer ): unsigned 32-bit number.
fn bin2u(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(le_bytes::<4>(args).map_or(0, |b| i64::from(u32::from_le_bytes(b)))))
}

/// I2Bin( nNumber ) and W2Bin(): two bytes, little endian.
fn i2bin(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = args.first().and_then(Value::param_num).unwrap_or(0.0) as i64;
    Ok(Value::string((n as u16).to_le_bytes()))
}

/// L2Bin( nNumber ) and U2Bin(): four bytes, little endian.
fn l2bin(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = args.first().and_then(Value::param_num).unwrap_or(0.0) as i64;
    Ok(Value::string((n as u32).to_le_bytes()))
}

/// Descend( xValue ): a value that sorts the other way: each byte of a
/// string as 256 minus it (a single Chr(0) stays), a date as a number,
/// a number negated, a logical value inverted.
fn descend(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    const DATE_BASE: i64 = 5_231_808;
    Ok(match args.first() {
        Some(Value::String(s, _)) => {
            if s.len() == 1 && s[0] == 0 {
                Value::string([0u8])
            } else {
                Value::string(s.iter().map(|&b| 0u8.wrapping_sub(b)).collect::<Vec<u8>>())
            }
        }
        Some(Value::Timestamp { julian, millis }) => Value::double(
            DATE_BASE as f64 - (f64::from(*julian) + f64::from(*millis) / 86_400_000.0),
            ctx.settings.decimals,
        ),
        Some(Value::Date(j)) => int(DATE_BASE - i64::from(*j)),
        Some(v) if v.is_numeric() => {
            Value::double(-v.as_f64().unwrap_or(0.0), ctx.settings.decimals)
        }
        Some(Value::Logical(b)) => Value::Logical(!b),
        _ => Value::Nil,
    })
}

// ----- small helpers -------------------------------------------------------

/// hb_ntos( nNumber ): the number as Str() writes it, without spaces;
/// "" for another type.
fn hb_ntos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(v) if v.is_numeric() => {
            let shown = v.to_display_bytes(ctx.settings);
            let start = shown.iter().position(|&b| b != b' ').unwrap_or(shown.len());
            Ok(Value::string(&shown[start..]))
        }
        _ => Ok(Value::string("")),
    }
}

fn left_eq(args: &[Value], fold: bool, name: &str) -> Result<Value, RtError> {
    let (Some(a), Some(b)) = (text(args, 0), text(args, 1)) else {
        return Err(RtError::arg(1071, name, &param_errors(args, 2)));
    };
    let equal = a.len() >= b.len()
        && if fold {
            a[..b.len()].eq_ignore_ascii_case(b)
        } else {
            a.starts_with(b)
        };
    Ok(Value::Logical(equal))
}

/// hb_LeftEq( cString, cStart ): whether the string begins with cStart.
fn hb_lefteq(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    left_eq(args, false, "HB_LEFTEQ")
}

/// hb_LeftEqI(): the same without regard to the case of ASCII letters.
fn hb_lefteqi(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    left_eq(args, true, "HB_LEFTEQI")
}

/// hb_DirSepAdd( cDir ): the directory with a separator at the end ("" stays
/// "").
fn hb_dirsepadd(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut dir = text(args, 0).unwrap_or(b"").to_vec();
    let sep = if cfg!(windows) { b'\\' } else { b'/' };
    let ends = |c: u8| c == sep || c == b'/' || (cfg!(windows) && c == b':');
    if dir.last().is_some_and(|&c| !ends(c)) {
        dir.push(sep);
    }
    Ok(Value::string(dir))
}

/// hb_IsEvalItem( xValue ): whether Eval() can run it (a block or a
/// function reference).
fn hb_isevalitem(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(matches!(args.first(), Some(Value::Block(_) | Value::Func(_)))))
}

/// The parts of a file name (`hb_fsFNameSplit()`): directory with its
/// last separator, name, and extension with its dot. A dot at the start
/// of the name does not begin an extension.
pub(super) fn split_name(name: &[u8]) -> (&[u8], &[u8], &[u8]) {
    let dir_end = name
        .iter()
        .rposition(|&b| b == b'/' || b == b'\\' || b == b':')
        .map_or(0, |p| p + 1);
    let (dir, file) = name.split_at(dir_end);
    match file.iter().rposition(|&b| b == b'.') {
        Some(dot) if dot > 0 => (dir, &file[..dot], &file[dot..]),
        _ => (dir, file, &b""[..]),
    }
}

fn name_part(args: &[Value], pick: impl Fn((&[u8], &[u8], &[u8])) -> Vec<u8>) -> Value {
    Value::string(text(args, 0).map_or(Vec::new(), |n| pick(split_name(n))))
}

/// hb_FNameDir( cFile ): the directory with its last separator.
fn hb_fnamedir(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(name_part(args, |(d, _, _)| d.to_vec()))
}

/// hb_FNameName( cFile ): the name without directory and extension.
fn hb_fnamename(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(name_part(args, |(_, n, _)| n.to_vec()))
}

/// hb_FNameExt( cFile ): the extension with its dot.
fn hb_fnameext(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(name_part(args, |(_, _, e)| e.to_vec()))
}

/// hb_FNameNameExt( cFile ): the name with its extension.
fn hb_fnamenameext(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(name_part(args, |(_, n, e)| [n, e].concat()))
}

/// hb_FNameExtSet( cFile, [cExt] ): the name with another extension (a
/// dot is added when cExt has none); without cExt, the extension removed.
fn hb_fnameextset(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let ext = text(args, 1).unwrap_or(b"");
    Ok(name_part(args, |(d, n, _)| {
        let mut out = [d, n].concat();
        if !ext.is_empty() && ext[0] != b'.' {
            out.push(b'.');
        }
        out.extend_from_slice(ext);
        out
    }))
}

/// hb_FNameSplit( cFile, [@cPath], [@cName], [@cExt], [@cDrive] ): the
/// parts of a file name; the path keeps its last separator.
fn hb_fnamesplit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = text(args, 0).unwrap_or(b"").to_vec();
    let (dir, base, ext) = split_name(&name);
    let drive: &[u8] = if cfg!(windows) && dir.len() >= 2 && dir[1] == b':' {
        &dir[..2]
    } else {
        b""
    };
    ctx.set_ref(1, Value::string(dir));
    ctx.set_ref(2, Value::string(base));
    ctx.set_ref(3, Value::string(ext));
    ctx.set_ref(4, Value::string(drive));
    Ok(Value::Nil)
}

/// hb_FNameMerge( [cPath], [cName], [cExt] ): a file name of its parts;
/// a separator goes after a path without one and a dot before the
/// extension.
fn hb_fnamemerge(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let path = text(args, 0).unwrap_or(b"");
    let name = text(args, 1).unwrap_or(b"");
    let ext = text(args, 2).unwrap_or(b"");
    let mut out = path.to_vec();
    let delimiter = |b: &u8| *b == b'/' || (cfg!(windows) && (*b == b'\\' || *b == b':'));
    if !out.is_empty() && !out.last().is_some_and(delimiter) {
        out.push(if cfg!(windows) { b'\\' } else { b'/' });
    }
    out.extend_from_slice(name);
    if !ext.is_empty() {
        if ext[0] != b'.' {
            out.push(b'.');
        }
        out.extend_from_slice(ext);
    }
    Ok(Value::string(out))
}

/// A code page by its id or by the id of its character set, as
/// `hb_cdpFindExt()` looks it up.
pub(super) fn find_page(id: &[u8]) -> Option<&'static codepage::Codepage> {
    let id = String::from_utf8_lossy(id);
    codepage::find(&id).or_else(|| {
        codepage::ids()
            .filter_map(codepage::find)
            .find(|p| p.unicode.id.eq_ignore_ascii_case(&id))
    })
}

/// hb_cdpExists( cId ): whether the code page is known.
fn hb_cdpexists(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(super::cdp::is_utf8(args, 0) || text(args, 0).and_then(find_page).is_some()))
}

/// hb_cdpUniID( cId ): the id of the character set of a code page, ""
/// for an unknown one.
fn hb_cdpuniid(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if super::cdp::is_utf8(args, 0) {
        return Ok(Value::string("utf8"));
    }
    Ok(Value::string(text(args, 0).and_then(find_page).map_or("", |p| p.unicode.id)))
}

// ----- processes -----------------------------------------------------------

/// A command line as a program and its arguments: words split at spaces,
/// quotes keep spaces in a word. Apostrophes and `\\` before a character
/// work as in a Unix shell.
#[cfg_attr(windows, allow(dead_code))]
fn split_command(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quote, mut any) = (None, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quote != Some('\'') => word.extend(chars.next()),
            c if quote == Some(c) => quote = None,
            '"' | '\'' if quote.is_none() => {
                quote = Some(c);
                any = true;
            }
            c if c.is_whitespace() && quote.is_none() => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

/// The process of a command line, started without a shell. On Windows
/// the line goes to the program as it is, as `CreateProcess()` takes it.
pub(super) fn command(line: &str) -> Option<std::process::Command> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let line = line.trim_start();
        let (program, rest) = if let Some(quoted) = line.strip_prefix('"') {
            let end = quoted.find('"').unwrap_or(quoted.len());
            (&quoted[..end], quoted.get(end + 1..).unwrap_or(""))
        } else {
            let end = line.find(char::is_whitespace).unwrap_or(line.len());
            (&line[..end], &line[end..])
        };
        if program.is_empty() {
            return None;
        }
        let mut cmd = std::process::Command::new(program);
        cmd.raw_arg(rest.trim_start());
        Some(cmd)
    }
    #[cfg(not(windows))]
    {
        let mut words = split_command(line).into_iter();
        let mut cmd = std::process::Command::new(words.next()?);
        cmd.args(words);
        Some(cmd)
    }
}

/// hb_processRun( cCommand, [cStdIn], [@cStdOut], [@cStdErr], [lDetach] ):
/// runs a program and waits for it; its exit code, -1 when it does not
/// start. Output that is not asked for by reference goes to the console.
/// A detached program is not waited for.
fn hb_processrun(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    use std::process::Stdio;
    let line = string_of(ctx, text(args, 0).unwrap_or(b""));
    let Some(mut cmd) = command(&line) else {
        return Ok(int(-1));
    };
    let by_ref = |i: usize| matches!(ctx.refs.get(i), Some(Value::Ref(_)));
    let (want_out, want_err) = (by_ref(2), by_ref(3));
    let input = text(args, 1).map(<[u8]>::to_vec);
    if matches!(args.get(4), Some(Value::Logical(true))) {
        let started = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return Ok(int(if started.is_ok() { 0 } else { -1 }));
    }
    let _ = ctx.out.flush();
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    cmd.stdout(if want_out { Stdio::piped() } else { Stdio::inherit() });
    cmd.stderr(if want_err { Stdio::piped() } else { Stdio::inherit() });
    let Ok(mut child) = cmd.spawn() else {
        return Ok(int(-1));
    };
    if let (Some(data), Some(mut stdin)) = (input, child.stdin.take()) {
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = stdin.write_all(&data);
        });
    }
    let Ok(output) = crate::threads::allow(|| child.wait_with_output()) else {
        return Ok(int(-1));
    };
    if want_out {
        ctx.set_ref(2, Value::string(output.stdout));
    }
    if want_err {
        ctx.set_ref(3, Value::string(output.stderr));
    }
    Ok(int(i64::from(output.status.code().unwrap_or(-1))))
}

/// hb_Run( cCommand ) and `__Run()` of RUN: the command through the shell
/// of the system; its exit code.
fn hb_run(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = string_of(ctx, text(args, 0).unwrap_or(b""));
    let _ = ctx.out.flush();
    let status = if cfg!(windows) {
        let mut cmd = std::process::Command::new("cmd");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.arg("/c").raw_arg(&line);
        }
        crate::threads::allow(|| cmd.status())
    } else {
        crate::threads::allow(|| std::process::Command::new("sh").arg("-c").arg(&line).status())
    };
    Ok(int(status.map_or(-1, |s| i64::from(s.code().unwrap_or(-1)))))
}

// ----- Windows -------------------------------------------------------------

/// wapi_ShellExecute( [hWnd], [cOperation], cFile, [cParameters],
/// [cDirectory], [nShowCmd] ): opens a document or starts a program as
/// Explorer does; a number above 32 on success. Outside of Windows it
/// opens the file with `xdg-open` (`open` on macOS) and gives 33, or 2.
fn wapi_shellexecute(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let arg = |i: usize| text(args, i).map(|t| string_of(ctx, t));
    let (operation, file, params, dir) = (arg(1), arg(2).unwrap_or_default(), arg(3), arg(4));
    let show = args.get(5).and_then(Value::param_num).map_or(1, |n| n as i32);
    Ok(int(shell::execute(operation, &file, params, dir, show)))
}

/// win_PrintFileRaw( cPrinter, cFile, [cDocName] ): sends a file to a
/// printer as one raw job; 1, or a negative error code as in Harbour.
pub(super) fn win_printfileraw(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(printer), Some(file)) = (text(args, 0), text(args, 1)) else {
        return Ok(int(-1));
    };
    let printer = string_of(ctx, printer);
    let doc = string_of(ctx, text(args, 2).unwrap_or(text(args, 1).unwrap_or(b"")));
    let path = crate::fs::os_path(file, ctx.settings.codepage);
    Ok(int(crate::printer::print_file_raw(&printer, &path, &doc)))
}

/// win_PrinterPortToName( cPort, [lSubStr] ): the name of the printer on a
/// port ("LPT1:"), "" when there is none.
pub(super) fn win_printerporttoname(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(port) = text(args, 0).filter(|p| !p.is_empty()) else {
        return Ok(Value::string(""));
    };
    let port = string_of(ctx, port);
    let prefix = matches!(args.get(1), Some(Value::Logical(true)));
    let name = crate::printer::printer_on_port(&port, prefix).unwrap_or_default();
    Ok(Value::string(codepage::from_utf8(ctx.settings.codepage, name.as_bytes())))
}

/// win_PrinterExists( cPrinter ).
pub(super) fn win_printerexists(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = string_of(ctx, text(args, 0).unwrap_or(b""));
    Ok(Value::Logical(!name.is_empty() && crate::printer::printer_exists(&name)))
}

/// win_PrinterGetDefault(): the name of the default printer, or "".
pub(super) fn win_printergetdefault(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let name = crate::printer::default_printer().unwrap_or_default();
    Ok(Value::string(codepage::from_utf8(ctx.settings.codepage, name.as_bytes())))
}

#[cfg(windows)]
mod shell {
    use std::ffi::c_void;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> *mut c_void;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn execute(
        operation: Option<String>,
        file: &str,
        params: Option<String>,
        dir: Option<String>,
        show: i32,
    ) -> i64 {
        let (operation, params, dir) = (operation.map(|s| wide(&s)), params.map(|s| wide(&s)), dir.map(|s| wide(&s)));
        let file = wide(file);
        let ptr = |w: &Option<Vec<u16>>| w.as_ref().map_or(std::ptr::null(), |w| w.as_ptr());
        let result = unsafe {
            ShellExecuteW(std::ptr::null_mut(), ptr(&operation), file.as_ptr(), ptr(&params), ptr(&dir), show)
        };
        result as isize as i64
    }
}

#[cfg(not(windows))]
mod shell {
    pub fn execute(
        _operation: Option<String>,
        file: &str,
        _params: Option<String>,
        dir: Option<String>,
        _show: i32,
    ) -> i64 {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let mut cmd = std::process::Command::new(opener);
        cmd.arg(file);
        if let Some(dir) = dir.filter(|d| !d.is_empty()) {
            cmd.current_dir(dir);
        }
        match cmd.spawn() {
            Ok(_) => 33,
            Err(_) => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{split_command, split_name};

    #[test]
    fn names() {
        assert_eq!(split_name(b"c:\\a.b\\file.tar.gz"), (&b"c:\\a.b\\"[..], &b"file.tar"[..], &b".gz"[..]));
        assert_eq!(split_name(b"/home/.bashrc"), (&b"/home/"[..], &b".bashrc"[..], &b""[..]));
        assert_eq!(split_name(b"name"), (&b""[..], &b"name"[..], &b""[..]));
    }

    #[test]
    fn command_words() {
        assert_eq!(split_command(r#"php -f "my file.php" -- a"#), ["php", "-f", "my file.php", "--", "a"]);
        assert_eq!(split_command(r#"a "" b"#), ["a", "", "b"]);
    }
}
