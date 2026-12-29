//! Small functions of Clipper 5: SoundEx(), Word(), NetName(), DosError(),
//! FKMax()/FKLabel(), the national messages and Memory()
//! (`source/rtl/soundex.c`, `word.c`, `net.c`, `fkmax.c`, `natmsg.c`,
//! `vm/errorapi.c`, `vm/fm.c`).

use crate::error::{gen, RtError};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SOUNDEX", soundex),
    ("WORD", word),
    ("NETNAME", net_name),
    ("DOSERROR", dos_error),
    ("FKMAX", fk_max),
    ("FKLABEL", fk_label),
    ("NATIONMSG", nation_msg),
    ("ISAFFIRM", is_affirm),
    ("ISNEGATIVE", is_negative),
    ("_NATSORTVER", nat_sort_ver),
    ("_NATMSGVER", nat_msg_ver),
    ("MEMORY", memory),
    ("__NONOALERT", no_no_alert),
];

/// The English national messages of Clipper (`NationMsg( 1..13 )`).
pub(super) const NATION_MESSAGES: [&str; 13] = [
    "Database Files    # Records    Last Update     Size",
    "Do you want more samples?",
    "Page No.",
    "** Subtotal **",
    "* Subsubtotal *",
    "*** Total ***",
    "Ins",
    "   ",
    "Invalid date",
    "Range: ",
    " - ",
    "Y/N",
    "INVALID EXPRESSION",
];

/// The message for the Y/N question.
const YES_NO: usize = 11;

/// SoundEx( cString ): the letter and three digits; letters only, the
/// ASCII ones, as Clipper does it.
fn soundex(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    // Codes of the letters A to Z.
    const CODES: &[u8; 26] = b"01230120022455012623010202";
    let mut result = *b"0000";
    if let Some(Value::String(text, _)) = args.first() {
        let mut len = 0;
        let mut previous = b'0';
        for &byte in text.iter() {
            if len == result.len() {
                break;
            }
            let letter = byte.to_ascii_uppercase();
            if !letter.is_ascii_uppercase() {
                continue;
            }
            let code = CODES[usize::from(letter - b'A')];
            if len == 0 {
                result[0] = letter;
                len = 1;
            } else if code != b'0' && code != previous {
                result[len] = code;
                len += 1;
            }
            previous = code;
        }
    }
    Ok(Value::string(result))
}

/// Word( nNumber ): the number as an integer, for CALL; error 1091.
fn word(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first().and_then(Value::as_f64) {
        Some(n) if args[0].is_numeric() => Ok(Value::int_push(n as i32 as i64)),
        _ => Err(RtError::base(gen::ARG, 1091, "WORD", &super::param_errors(args, 1))),
    }
}

/// NetName( [nType] ): the name of the computer, with 1 the name of the
/// user (on Windows; elsewhere the computer name, as xHarbour).
fn net_name(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let user = args.first().and_then(Value::as_f64) == Some(1.0);
    Ok(Value::string(host::name(user)))
}

/// DosError( [nNew] ): the OS code of the last error; sets a new one.
fn dos_error(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = Value::int_push(i64::from(ctx.settings.dos_error));
    if let Some(n) = args.first().filter(|a| a.is_numeric()).and_then(Value::as_f64) {
        ctx.settings.dos_error = n as i64 as u16;
    }
    Ok(old)
}

/// FKMax(): the number of function keys of an IBM keyboard.
fn fk_max(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(40))
}

/// FKLabel( nKey ): "F1" to "F40", otherwise "".
fn fk_label(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let key = args
        .first()
        .filter(|a| a.is_numeric())
        .and_then(Value::as_f64)
        .map_or(0, |n| n as i64);
    if (1..=40).contains(&key) {
        Ok(Value::string(format!("F{key}")))
    } else {
        Ok(Value::string(""))
    }
}

/// NationMsg( nMessage ): the national message; "Invalid argument"
/// without one.
fn nation_msg(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text = match args.first() {
        None => "Invalid argument",
        Some(v) if v.is_numeric() => {
            let n = v.as_f64().map_or(0, |n| n as i64);
            usize::try_from(n - 1)
                .ok()
                .and_then(|i| NATION_MESSAGES.get(i))
                .copied()
                .unwrap_or("")
        }
        Some(_) => "",
    };
    Ok(Value::string(text))
}

/// Whether the first character of the argument, in upper case, is the
/// character `at` of the Y/N message.
fn answer(args: &[Value], at: usize) -> Value {
    let letter = NATION_MESSAGES[YES_NO].as_bytes()[at];
    Value::Logical(matches!(
        args.first(),
        Some(Value::String(s, _)) if s.first().is_some_and(|c| c.to_ascii_uppercase() == letter)
    ))
}

/// IsAffirm( cAnswer ): the answer is "Y".
fn is_affirm(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(answer(args, 0))
}

/// IsNegative( cAnswer ): the answer is "N".
fn is_negative(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(answer(args, 2))
}

fn nat_sort_ver(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string("NATSORT (rHarbour)"))
}

fn nat_msg_ver(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string("NATMSGS (rHarbour)"))
}

/// Memory( nType ): the free memory in KB of Clipper's memory areas;
/// memory is not short any more, so the areas report 9999 KB as Harbour
/// does outside Windows.
fn memory(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let kind = args.first().and_then(Value::as_f64).map_or(0, |n| n as i64);
    let value = match kind {
        0..=2 | 104 => 9999,
        _ => 0,
    };
    Ok(Value::int_push(value))
}

/// __NoNoAlert(): turns off the //NOALERT switch, which rHarbour does not
/// have.
fn no_no_alert(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Nil)
}

#[cfg(windows)]
mod host {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetComputerNameA(buffer: *mut u8, size: *mut u32) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn GetUserNameA(buffer: *mut u8, size: *mut u32) -> i32;
    }

    pub fn name(user: bool) -> Vec<u8> {
        let mut buffer = [0u8; 257];
        let mut size = buffer.len() as u32;
        // SAFETY: the buffer holds `size` bytes.
        let ok = unsafe {
            if user {
                GetUserNameA(buffer.as_mut_ptr(), &mut size)
            } else {
                GetComputerNameA(buffer.as_mut_ptr(), &mut size)
            }
        };
        if ok == 0 {
            return Vec::new();
        }
        let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
        buffer[..end].to_vec()
    }
}

#[cfg(not(windows))]
mod host {
    extern "C" {
        fn gethostname(name: *mut std::ffi::c_char, len: usize) -> std::ffi::c_int;
    }

    pub fn name(_user: bool) -> Vec<u8> {
        let mut buffer = [0u8; 257];
        // SAFETY: the buffer holds `len` bytes and one more for the end.
        let ok = unsafe { gethostname(buffer.as_mut_ptr().cast(), buffer.len() - 1) };
        if ok != 0 {
            return Vec::new();
        }
        let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
        buffer[..end].to_vec()
    }
}
