//! CT functions of the system, the network, the printer and the keyboard
//! (`source/ct/` of xHarbour: `settime.c`, `envparam.c`, `ctnet.c`,
//! `print.c`, `misc3.c`, `keyset.c`, `setlast.c`, `video.c`; hbct of
//! Harbour: `misc4.c`, `ctc.c`).
//!
//! CT reached the hardware of a PC here. What Windows has a call for
//! works on Windows; elsewhere, and where nothing is left of the hardware
//! (fonts and palettes of a VGA card), the functions return the value of
//! a missing device.

use super::{date_of, int, logical, long, num, text};
use crate::disk::{self, StateKey};
use crate::error::{gen, RtError};
use crate::value::Value;
use crate::{codepage, date, fs, Builtin, Ctx};
use std::io::Write;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SETDATE", set_date),
    ("SETNEWDATE", set_new_date),
    ("SETNEWTIME", set_new_time),
    ("ENVPARAM", env_param),
    ("NETCANCEL", net_cancel),
    ("NETPRINTER", net_printer),
    ("NETREDIR", net_redir),
    ("NETRMTNAME", net_rmt_name),
    ("NNETWORK", n_network),
    ("PRINTSTAT", print_stat),
    ("PRINTSEND", print_send),
    ("KBDSTAT", kbd_stat),
    ("KSETINS", k_set_ins),
    ("KSETCAPS", k_set_caps),
    ("KSETNUM", k_set_num),
    ("KSETSCROLL", k_set_scroll),
    ("SETLASTKEY", set_last_key),
    ("ISAT", yes),
    ("DSETKBIOS", yes),
    ("CTINIT", yes),
    ("CTCINIT", yes),
    ("TOOLVER", tool_ver),
    ("VIDEOTYPE", video_type),
    ("VGAPALETTE", vga_palette),
    ("SETFONT", set_font),
    ("CHARPIX", char_pix),
];

type Outcome = Result<Value, RtError>;

/// The text of an argument for the system.
fn name(ctx: &Ctx<'_>, args: &[Value], index: usize) -> String {
    let bytes = text(args, index).unwrap_or(b"");
    String::from_utf8_lossy(&codepage::to_utf8(ctx.settings.codepage, bytes)).into_owned()
}

/// A text of the system in the code page of the program.
fn from_system(ctx: &Ctx<'_>, text: &str) -> Value {
    Value::string(codepage::from_utf8(ctx.settings.codepage, text.as_bytes()))
}

/// SetDate( dDate ): sets the date of the system clock; .F. without the
/// right to do it, and outside of Windows.
fn set_date(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let done = date_of(args, 0).filter(|&julian| julian > 0).is_some_and(|julian| {
        let (year, month, day) = date::decode(julian);
        disk::set_date(year as u16, month as u16, day as u16)
    });
    Ok(Value::Logical(done))
}

/// SetNewDate( nYear, nMonth, nDay ).
fn set_new_date(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let part = |index| long(args, index) as u16;
    Ok(Value::Logical(disk::set_date(part(0), part(1), part(2))))
}

/// SetNewTime( nHour, nMinute, nSecond ).
fn set_new_time(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let part = |index| long(args, index) as u16;
    Ok(Value::Logical(disk::set_time(part(0), part(1), part(2), 0)))
}

/// EnvParam(): the environment as lines `NAME=value` with CR LF.
fn env_param(ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    let page = ctx.settings.codepage;
    let mut out = Vec::new();
    for (name, value) in std::env::vars_os() {
        out.extend(fs::name_bytes(&name, page));
        out.push(b'=');
        out.extend(fs::name_bytes(&value, page));
        out.extend_from_slice(b"\r\n");
    }
    Ok(Value::string(out))
}

/// NetCancel( cDevice ): ends the redirection of a drive or a printer.
fn net_cancel(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(Value::Logical(disk::net_cancel(&name(ctx, args, 0))))
}

/// NetPrinter(): whether the printer of SET PRINTER TO (LPT1 for none) is
/// redirected to the network.
fn net_printer(ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    let file = String::from_utf8_lossy(ctx.settings.term.print_file.as_deref().unwrap_or(b"")).into_owned();
    let local = file.is_empty() || file.eq_ignore_ascii_case("PRN");
    Ok(Value::Logical(disk::net_shared(if local { "LPT1" } else { &file })))
}

/// NetRedir( cDevice, cResource, [cPassword], [lError] ): connects a
/// drive or a printer to the network; with lError a failure is a runtime
/// error.
fn net_redir(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let (device, resource) = (name(ctx, args, 0), name(ctx, args, 1));
    let password = text(args, 2).map(|_| name(ctx, args, 2));
    let code = disk::net_connect(&device, &resource, password.as_deref());
    if code != 0 && logical(args, 3) == Some(true) {
        let operation = format!("NETREDIR(\"{device}\", \"{resource}\")");
        let mut error = RtError::base(gen::OPEN, 9999, &operation, &[]);
        error.subsystem = "CT";
        error.os_code = (code as u16).into();
        return Err(error);
    }
    Ok(Value::Logical(code == 0))
}

/// NetRmtName( cDevice ): the network resource of a device, "" for none.
fn net_rmt_name(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let resource = disk::net_resource(&name(ctx, args, 0));
    Ok(from_system(ctx, &resource.unwrap_or_default()))
}

/// NNetwork(): whether a NetWare network is there.
fn n_network(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(Value::Logical(disk::netware()))
}

/// PrintStat( [nPort] ): the status of the printer from the BIOS; 0, as
/// in xHarbour on every system but DOS.
fn print_stat(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(int(0))
}

/// PrintSend( cnText, [nPort] ): sends a text or a character directly to
/// the port LPTn. Returns the number of bytes written, as xHarbour does
/// on Windows (CT returned the number of those left).
fn print_send(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let data = match text(args, 0) {
        Some(s) => s.to_vec(),
        None if num(args, 0).is_some() => vec![long(args, 0) as u8],
        None => Vec::new(),
    };
    let port = if num(args, 1).is_some() { long(args, 1) } else { 1 };
    let sent = cfg!(windows)
        && !data.is_empty()
        && (1..=9).contains(&port)
        && std::fs::OpenOptions::new()
            .write(true)
            .open(format!("lpt{port}"))
            .and_then(|mut file| file.write_all(&data))
            .is_ok();
    Ok(int(if sent { data.len() as i64 } else { 0 }))
}

/// KbdStat(): the state of the keyboard as the BIOS had it: 1 Shift, 4
/// Ctrl, 8 Alt, 16 Scroll Lock, 32 Num Lock, 64 Caps Lock, 128 Insert.
fn kbd_stat(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    let bits = [
        (StateKey::Shift, 1),
        (StateKey::Ctrl, 4),
        (StateKey::Alt, 8),
        (StateKey::ScrollLock, 16),
        (StateKey::NumLock, 32),
        (StateKey::CapsLock, 64),
        (StateKey::Insert, 128),
    ];
    Ok(int(bits.iter().filter(|(key, _)| disk::key_state(*key)).map(|(_, bit)| bit).sum()))
}

/// The state of a lock key; a logical argument sets it.
fn lock_key(args: &[Value], key: StateKey) -> Outcome {
    let old = disk::key_state(key);
    if let Some(on) = logical(args, 0) {
        disk::set_key_state(key, on);
    }
    Ok(Value::Logical(old))
}

/// KSetIns( [lOn] ).
fn k_set_ins(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    lock_key(args, StateKey::Insert)
}

/// KSetCaps( [lOn] ).
fn k_set_caps(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    lock_key(args, StateKey::CapsLock)
}

/// KSetNum( [lOn] ).
fn k_set_num(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    lock_key(args, StateKey::NumLock)
}

/// KSetScroll( [lOn] ).
fn k_set_scroll(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    lock_key(args, StateKey::ScrollLock)
}

/// SetLastKey( nKey ): the key that `LastKey()` returns.
fn set_last_key(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    ctx.gt.keys.last = long(args, 0) as i32;
    Ok(Value::string(""))
}

/// IsAT(), DSetKBIOS(), CtInit() and CtCInit(): always .T.
fn yes(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(Value::Logical(true))
}

/// ToolVer(): the version of CT that Harbour gives.
fn tool_ver(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(Value::string("5.20 - 3.0b"))
}

/// VideoType(): 0, no known video card.
fn video_type(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(int(0))
}

/// VGAPalette( cnColor, nRed, nGreen, nBlue ): .F., there is no VGA card
/// to set.
fn vga_palette(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(Value::Logical(false))
}

/// SetFont( ... ): -2 as in Harbour, there is no font memory to load.
fn set_font(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(int(-2))
}

/// CharPix(): the height of the characters in points, 0 as in Harbour.
fn char_pix(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(int(0))
}
