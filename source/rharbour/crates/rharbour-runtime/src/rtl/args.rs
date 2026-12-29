//! The command line and the program file (`source/vm/cmdarg.c`,
//! `source/ct/ctmisc.prg`; `hb_DirBase()` and `hb_ProgName()` are
//! functions of Harbour).

use crate::error::RtError;
use crate::fs;
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::ffi::OsStr;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_ARGC", hb_argc),
    ("HB_ARGV", hb_argv),
    ("HB_ARGSHIFT", hb_argshift),
    ("HB_ARGCHECK", hb_argcheck),
    ("HB_ARGSTRING", hb_argstring),
    ("HB_DIRBASE", hb_dirbase),
    ("HB_PROGNAME", hb_progname),
    ("EXENAME", exename),
    ("DOSPARAM", dosparam),
];

fn string(ctx: &Ctx<'_>, text: &OsStr) -> Value {
    Value::string(fs::name_bytes(text, ctx.settings.codepage))
}

fn switch(ctx: &Ctx<'_>, args: &[Value]) -> Option<String> {
    match args.first() {
        Some(Value::String(name, _)) => ctx
            .settings
            .program
            .switch(&String::from_utf8_lossy(name)),
        _ => None,
    }
}

/// HB_ArgC(): the number of arguments, `//` switches included.
fn hb_argc(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value, RtError> {
    let count = ctx.settings.program.args.len().saturating_sub(1);
    Ok(Value::int_put(count as i64))
}

/// HB_ArgV( n ): an argument; 0 is the program as it was started.
fn hb_argv(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let arg = args
        .first()
        .and_then(Value::param_num)
        .filter(|n| *n > -1.0)
        .and_then(|n| ctx.settings.program.args.get(n as usize));
    Ok(match arg {
        Some(arg) => string(ctx, arg),
        None => Value::string(""),
    })
}

/// hb_argShift( [lProgram] ): takes away the first argument; with .T. the
/// first one that is no `//` switch becomes the name of the program
/// (`hb_ArgV( 0 )`).
fn hb_argshift(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let list = &mut ctx.settings.program.args;
    let mut at = 1;
    if matches!(args.first(), Some(Value::Logical(true))) {
        let plain = |arg: &std::ffi::OsString| !arg.to_string_lossy().starts_with("//");
        match list.iter().skip(1).position(plain) {
            Some(i) => {
                at = i + 1;
                list[0] = list[at].clone();
            }
            None => return Ok(Value::Nil),
        }
    }
    if at < list.len() {
        list.remove(at);
    }
    Ok(Value::Nil)
}

/// HB_ArgCheck( cSwitch ): whether `//cSwitch` was given.
fn hb_argcheck(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(switch(ctx, args).is_some()))
}

/// HB_ArgString( cSwitch ): the value of a switch, NIL when it was not
/// given.
fn hb_argstring(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if !matches!(args.first(), Some(Value::String(..))) {
        return Ok(Value::string(""));
    }
    Ok(match switch(ctx, args) {
        Some(value) => string(ctx, OsStr::new(&value)),
        None => Value::Nil,
    })
}

/// hb_DirBase(): the folder of the program with a separator at the end.
/// Under `rharbour run` it is the folder of the source or `.rbc` file.
fn hb_dirbase(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(dir_base(ctx)))
}

pub(super) fn dir_base(ctx: &Ctx<'_>) -> Vec<u8> {
    fs::name_bytes(&ctx.settings.program.folder(), ctx.settings.codepage)
}

/// hb_ProgName(): the full path of the program.
fn hb_progname(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value, RtError> {
    Ok(string(ctx, ctx.settings.program.file.as_os_str()))
}

/// ExeName(): the full path on Windows, elsewhere `HB_ArgV( 0 )`.
fn exename(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value, RtError> {
    if cfg!(windows) {
        hb_progname(ctx, &[])
    } else {
        hb_argv(ctx, &[Value::int_put(0)])
    }
}

/// DosParam(): all arguments separated by spaces.
fn dosparam(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value, RtError> {
    let args: Vec<_> = ctx.settings.program.args.iter().skip(1).cloned().collect();
    Ok(string(ctx, &args.join(OsStr::new(" "))))
}
