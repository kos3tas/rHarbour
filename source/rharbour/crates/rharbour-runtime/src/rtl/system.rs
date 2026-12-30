//! The program and the computer: environment, user, operating system,
//! version and random numbers of Harbour (`gete.c`, `netusr.c`, `version.c`,
//! `hbrandom.c`, `hbrand.c`, `cmdarg.c`, `oemansi.c`).

use super::hb::{int, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{disk, fs, Builtin, Ctx};
use ring::rand::{SecureRandom, SystemRandom};
use std::ffi::OsString;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_SETENV", setenv),
    ("SETENV", setenv),
    ("SETE", setenv),
    ("HB_USERNAME", hb_username),
    ("HB_USERLANG", hb_userlang),
    ("HB_OSCPU", |_, _| Ok(Value::string(cpu()))),
    ("HB_OSIS64BIT", |_, _| Ok(Value::Logical(cfg!(target_pointer_width = "64")))),
    ("HB_OSISWIN9X", |_, _| Ok(Value::Logical(false))),
    ("HB_OSISWINCE", |_, _| Ok(Value::Logical(false))),
    ("HB_OSISWINNT", |_, _| windows(0, 0, 0)),
    ("HB_OSISWIN2K", |_, _| windows(5, 0, 0)),
    ("HB_OSISWINVISTA", |_, _| windows(6, 0, 0)),
    ("HB_OSISWIN7", |_, _| windows(6, 1, 0)),
    ("HB_OSISWIN8", |_, _| windows(6, 2, 0)),
    ("HB_OSISWIN81", |_, _| windows(6, 3, 0)),
    ("HB_OSISWIN10", |_, _| windows(10, 0, 0)),
    ("HB_OSISWIN11", |_, _| windows(10, 0, 22000)),
    ("HB_OSISWINE", |_, _| Ok(Value::Logical(disk::is_wine()))),
    ("HB_VERSION", hb_version),
    ("HB_COMPILER", |_, _| Ok(Value::string(compiler()))),
    ("HB_RAND32", |_, _| Ok(int(i64::from(random_u64() as u32)))),
    ("HB_RANDSTR", hb_randstr),
    ("HB_RANDNUM", hb_randnum),
    ("HB_RANDINT", hb_randint),
    ("HB_RANDOMINTMAX", |_, _| Ok(int(0x7FFF_FFFD))),
    ("HB_RELEASECPU", hb_releasecpu),
    ("HB_GETSTDIN", |_, _| Ok(int(0))),
    ("HB_GETSTDOUT", |_, _| Ok(int(1))),
    ("HB_GETSTDERR", |_, _| Ok(int(2))),
    ("HB_ACMDLINE", hb_acmdline),
    ("HB_CMDLINE", hb_cmdline),
    ("HB_ISHASHKEY", hb_ishashkey),
    ("HB_ISSYMBOL", |_, args| Ok(Value::Logical(matches!(args.first(), Some(Value::Func(_)))))),
    ("HB_ANSITOOEM", |_, args| convert(args, disk::ansi_to_oem)),
    ("HB_OEMTOANSI", |_, args| convert(args, disk::oem_to_ansi)),
];

type Result<T> = std::result::Result<T, RtError>;

fn number(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).filter(|a| a.is_numeric()).and_then(Value::as_f64).map(|n| n as i64)
}

// ----- environment and user ------------------------------------------------

/// hb_SetEnv( cName, [cValue] ): changes a variable of the environment for
/// this program and those it starts; removes it without a value.
fn setenv(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let name = text(args, 0).unwrap_or(b"");
    let bad = |s: &[u8]| s.contains(&0);
    if name.is_empty() || name.contains(&b'=') || bad(name) || text(args, 1).is_some_and(bad) {
        return Ok(Value::Logical(false));
    }
    let os = |s: &[u8]| fs::os_path(s, ctx.settings.codepage).into_os_string();
    match text(args, 1) {
        Some(value) => std::env::set_var(os(name), os(value)),
        None => std::env::remove_var(os(name)),
    }
    Ok(Value::Logical(true))
}

fn hb_username(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value> {
    let name = disk::user_name().unwrap_or_default();
    Ok(Value::string(fs::name_bytes(&name, ctx.settings.codepage)))
}

/// hb_UserLang(): the language of the user, such as `cs-CZ`.
fn hb_userlang(_ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value> {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|name| std::env::var(name).ok());
    let name = match set {
        Some(name) => name.split('.').next().unwrap_or("").replace('_', "-"),
        None => disk::user_language(),
    };
    Ok(Value::string(name))
}

/// Whether this is Windows of the version or a later one.
fn windows(major: u32, minor: u32, build: u32) -> Result<Value> {
    Ok(Value::Logical(disk::windows_version().is_some_and(|v| v >= (major, minor, build))))
}

// ----- version -------------------------------------------------------------

fn cpu() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x86-64",
        "aarch64" => "ARM64",
        "arm" => "ARM",
        other => other,
    }
}

fn compiler() -> String {
    format!("rustc ({}-bit)", usize::BITS)
}

/// hb_Version( [nWhat] ): the constants HB_VERSION_* of hbver.ch, with the
/// name and the numbers of rHarbour.
fn hb_version(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let part = |s: &str| Ok(int(s.parse().unwrap_or(0)));
    match number(args, 0).unwrap_or(0) {
        0 => Ok(Value::string(concat!("rHarbour ", env!("CARGO_PKG_VERSION")))),
        1 => Ok(Value::string(compiler())),
        2 => part(env!("CARGO_PKG_VERSION_MAJOR")),
        3 => part(env!("CARGO_PKG_VERSION_MINOR")),
        4 => part(env!("CARGO_PKG_VERSION_PATCH")),
        5 => Ok(Value::string(env!("CARGO_PKG_VERSION_PRE"))),
        6 => Ok(int(0)),
        17 => Ok(int(i64::from(usize::BITS))),
        18 => Ok(int(if cfg!(target_endian = "little") { 1 } else { 2 })),
        19 | 25 | 26 => Ok(Value::Logical(false)),
        20 => Ok(Value::Logical(cfg!(unix))),
        21 | 22 => Ok(Value::string(match std::env::consts::OS {
            "windows" => "WIN".to_string(),
            "macos" => "DARWIN".to_string(),
            other if other.ends_with("bsd") => "BSD".to_string(),
            other => other.to_ascii_uppercase(),
        })),
        24 => Ok(Value::string(cpu())),
        31 => Ok(int(64)),
        7..=16 | 23 | 27..=30 => Ok(Value::string("")),
        _ => Ok(Value::Nil),
    }
}

// ----- random numbers ------------------------------------------------------

/// Bytes of the random generator of the system, fit for passwords and keys.
fn random_bytes(len: usize) -> Vec<u8> {
    let mut data = vec![0; len];
    SystemRandom::new().fill(&mut data).expect("the random generator of the system");
    data
}

fn random_u64() -> u64 {
    let mut n = [0; 8];
    n.copy_from_slice(&random_bytes(8));
    u64::from_ne_bytes(n)
}

/// 0 <= n < 1
fn random_unit() -> f64 {
    (random_u64() >> 11) as f64 / (1u64 << 53) as f64
}

/// hb_RandStr( nLen ): random bytes.
fn hb_randstr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::string(random_bytes(number(args, 0).unwrap_or(0).max(0) as usize)))
}

/// hb_RandNum( [n1], [n2] ): 0 to 1, 0 to n1 or between both.
fn hb_randnum(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let float = |i: usize| args.get(i).filter(|a| a.is_numeric()).and_then(Value::as_f64);
    let n = random_unit();
    let n = match (float(0), float(1)) {
        (None, _) => n,
        (Some(to), None) => n * to,
        (Some(a), Some(b)) => n * (a.max(b) - a.min(b)) + a.min(b),
    };
    Ok(Value::double(n, ctx.settings.decimals))
}

/// hb_RandInt( [n1], [n2] ): 0 or 1, 1 to n1 or n1 to n2, both included.
fn hb_randint(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (a, b) = match (number(args, 0), number(args, 1)) {
        (None, _) => (0, 1),
        (Some(to), None) => (1, to),
        (Some(a), Some(b)) => (a, b),
    };
    let (low, high) = (a.min(b), a.max(b));
    let count = high.wrapping_sub(low) as u64;
    let n = match count.checked_add(1) {
        // Numbers of the last, shorter round would come more often.
        Some(count) => loop {
            let n = random_u64();
            if n < u64::MAX - u64::MAX % count {
                break n % count;
            }
        },
        None => random_u64(),
    };
    Ok(int(low.wrapping_add(n as i64)))
}

// ----- the rest ------------------------------------------------------------

/// hb_ReleaseCPU(): lets other programs run for a moment.
fn hb_releasecpu(_ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value> {
    crate::threads::sleep(std::time::Duration::from_millis(1));
    Ok(Value::Nil)
}

fn arguments(ctx: &Ctx<'_>) -> Vec<Vec<u8>> {
    let bytes = |a: &OsString| fs::name_bytes(a, ctx.settings.codepage);
    ctx.settings.program.args.iter().skip(1).map(bytes).collect()
}

/// hb_ACmdLine(): the arguments of the program in an array.
fn hb_acmdline(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value> {
    let items = arguments(ctx).into_iter().map(Value::string).collect();
    Ok(ctx.heap.array(items))
}

/// hb_CmdLine(): the arguments of the program with spaces between them.
fn hb_cmdline(ctx: &mut Ctx<'_>, _: &[Value]) -> Result<Value> {
    Ok(Value::string(arguments(ctx).join(&b' ')))
}

/// hb_IsHashKey( xValue ).
fn hb_ishashkey(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::Logical(matches!(
        args.first(),
        Some(
            Value::String(..)
                | Value::Int { .. }
                | Value::Double { .. }
                | Value::Date(_)
                | Value::Timestamp { .. }
        )
    )))
}

/// hb_ANSIToOEM() and hb_OEMToANSI(): between the code pages of Windows;
/// other systems have no such pair and return the text as it is.
fn convert(args: &[Value], change: fn(&[u8]) -> Vec<u8>) -> Result<Value> {
    Ok(Value::string(text(args, 0).map_or_else(Vec::new, change)))
}
