//! Serial ports of CT: the COM_* functions (`ctcom1.c`, `ctcom2.c` of
//! Harbour's hbct; xHarbour has none) over `crate::com`.

use super::{logical, num, text};
use crate::com::{self, Flow};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("COM_COUNT", com_count),
    ("COM_SCOUNT", com_scount),
    ("COM_FLUSH", com_flush),
    ("COM_SFLUSH", com_sflush),
    ("COM_CTS", com_cts),
    ("COM_DCD", com_dcd),
    ("COM_DSR", com_dsr),
    ("COM_RING", com_ring),
    ("COM_RTS", com_rts),
    ("COM_DTR", com_dtr),
    ("COM_MCR", com_mcr),
    ("COM_MSR", com_msr),
    ("COM_LSR", com_lsr),
    ("COM_BREAK", com_break),
    ("COM_HARD", com_hard),
    ("COM_SOFT", com_soft),
    ("COM_SOFT_R", com_soft_r),
    ("COM_SOFT_S", com_soft_s),
    ("COM_ERRCHR", com_errchr),
    ("COM_REMOTE", com_remote),
    ("COM_SMODE", com_smode),
    ("COM_EVENT", com_event),
    ("COM_KEY", com_key),
    ("COM_SKEY", com_key),
    ("COM_INIT", com_init),
    ("COM_OPEN", com_open),
    ("COM_CLOSE", com_close),
    ("COM_READ", com_read),
    ("COM_SEND", com_send),
    ("COM_NUM", com_num),
    ("COM_GETIO", com_nothing),
    ("COM_SETIO", com_nothing),
    ("COM_GETIRQ", com_nothing),
    ("COM_SETIRQ", com_nothing),
    ("COM_DEVNAME", com_devname),
    ("COM_DOSCON", com_doscon),
    ("COM_CRC", com_crc),
    ("XMOBLOCK", xmoblock),
    ("XMOCHECK", xmocheck),
    ("ZEROINSERT", zeroinsert),
    ("ZEROREMOVE", zeroremove),
];

/// `hb_parni(1)`: the port number.
fn port(args: &[Value]) -> i64 {
    num(args, 0).map_or(0, |n| n as i64)
}

fn count(n: Option<usize>) -> Value {
    Value::int_put(n.map_or(-1, |n| n as i64))
}

/// A character argument given as text or number.
fn char_arg(args: &[Value], index: usize) -> Option<u8> {
    match text(args, index) {
        Some(t) => t.first().copied(),
        None => num(args, index).map(|n| n as i64 as u8),
    }
}

/// `COM_Count(nPort)`: bytes waiting in the input buffer, -1 for a port
/// that is not open.
fn com_count(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(count(com::input_count(port(args))))
}

fn com_scount(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(count(com::output_count(port(args))))
}

fn com_flush(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(com::flush(port(args), true, false)))
}

fn com_sflush(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(com::flush(port(args), false, true)))
}

fn msr_bit(args: &[Value], bit: i32) -> Value {
    Value::Logical(com::msr(port(args)).is_some_and(|m| m & bit != 0))
}

fn com_cts(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(msr_bit(args, com::MSR_CTS))
}

fn com_dcd(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(msr_bit(args, com::MSR_DCD))
}

fn com_dsr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(msr_bit(args, com::MSR_DSR))
}

fn com_ring(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(msr_bit(args, com::MSR_RI))
}

/// `COM_RTS()`/`COM_DTR()`: the line before a new state is set.
fn mcr_line(args: &[Value], bit: i32) -> Value {
    let (clear, set) = match logical(args, 1) {
        Some(true) => (0, bit),
        Some(false) => (bit, 0),
        None => (0, 0),
    };
    Value::Logical(com::mcr(port(args), clear, set).is_some_and(|m| m & bit != 0))
}

fn com_rts(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(mcr_line(args, com::MCR_RTS))
}

fn com_dtr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(mcr_line(args, com::MCR_DTR))
}

/// `COM_MCR(nPort, [nMCR])`: the modem control register before the
/// change, `MCR_ERROR` (0) for a port that is not open.
fn com_mcr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (clear, set) = match num(args, 1) {
        Some(n) => (0xFF, n as i32 & 0xFF),
        None => (0, 0),
    };
    Ok(Value::int_put(i64::from(com::mcr(port(args), clear, set).unwrap_or(0))))
}

fn com_msr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(i64::from(com::msr(port(args)).unwrap_or(0))))
}

fn com_lsr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(i64::from(com::lsr(port(args)).unwrap_or(0))))
}

/// `COM_Break(nPort, [nMillis=100])`.
fn com_break(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let millis = num(args, 1).map_or(100, |n| n.max(0.0) as u64);
    Ok(Value::Logical(com::send_break(port(args), millis)))
}

/// `COM_Hard(nPort, [lNew], [lDtrDsr])`: the hardware handshake before
/// the change (RTS/CTS, or DTR/DSR with the third argument).
fn com_hard(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let p = port(args);
    let Some(mut flow) = com::flow(p) else {
        return Ok(Value::Logical(false));
    };
    let dtr = logical(args, 2) == Some(true);
    let old = if dtr { flow.dtr_dsr } else { flow.rts_cts };
    if let Some(on) = logical(args, 1) {
        flow = Flow { rts_cts: on && !dtr, dtr_dsr: on && dtr, ..flow };
        com::set_flow(p, flow);
    }
    Ok(Value::Logical(old))
}

/// `COM_Soft(nPort, [lNew], [cXON], [cXOFF])`: XON/XOFF handshake before
/// the change.
fn com_soft(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let p = port(args);
    let Some(mut flow) = com::flow(p) else {
        return Ok(Value::Logical(false));
    };
    let old = flow.xon_xoff;
    if let Some(on) = logical(args, 1) {
        flow.xon_xoff = on;
        com::set_flow(p, flow);
    }
    if args.len() > 2 {
        com::set_flow_chars(p, char_arg(args, 2), char_arg(args, 3));
    }
    Ok(Value::Logical(old))
}

/// `COM_Soft_R()`: whether the sending is held by XOFF.
fn com_soft_r(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(com::output_state(port(args)).is_some_and(|s| s.xoff)))
}

/// `COM_Soft_S()`: whether XOFF was sent to the other side (not known).
fn com_soft_s(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(false))
}

/// `COM_ErrChr()`: replacing characters with errors is not supported.
fn com_errchr(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(false))
}

/// `COM_Remote()`: a character that drops the buffer is not supported.
fn com_remote(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(false))
}

/// `COM_SMode()`: `SMODE_EMPTY` (1), `SMODE_SOFT` (2), `SMODE_HARD` (4).
fn com_smode(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mode = com::output_state(port(args)).map_or(0, |s| i64::from(s.empty) | i64::from(s.xoff) << 1 | i64::from(s.hard) << 2);
    Ok(Value::int_put(mode))
}

/// `COM_Event()`: background events are not supported, as in Harbour.
fn com_event(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(0))
}

/// `COM_Key()`, `COM_SKey()`: keys from the port are not supported.
fn com_key(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(false))
}

/// `COM_Init(nPort, [nBaud=300], [cParity=N], [nData=8], [nStop=1])`.
fn com_init(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let baud = num(args, 1).map_or(300, |n| n.max(0.0) as u32);
    let parity = text(args, 2).and_then(|t| t.first().copied()).unwrap_or(b'N');
    let size = num(args, 3).map_or(8, |n| n as i64);
    let stop = num(args, 4).map_or(1, |n| n as i64);
    let ok = u8::try_from(size).is_ok_and(|size| u8::try_from(stop).is_ok_and(|stop| com::init(port(args), baud, parity, size, stop)));
    Ok(Value::Logical(ok))
}

/// `COM_Open(nPort, [nBufferIn], [nBufferOut], [lTrapMode])`: the buffer
/// sizes and the trap mode are left to the system, as in Harbour.
fn com_open(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(com::open(port(args))))
}

/// `COM_Close(nPort)`: drops both buffers and closes the port.
fn com_close(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let p = port(args);
    com::flush(p, true, true);
    Ok(Value::Logical(com::close(p)))
}

/// `COM_Read(nPort, [nLength], [lNoDelete])`: what has arrived, without
/// waiting; `lNoDelete` is not supported, as in Harbour.
fn com_read(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let p = port(args);
    let max = match num(args, 1) {
        Some(n) => n.max(0.0) as usize,
        None => com::input_count(p).unwrap_or(0).max(1024),
    };
    let data = if max == 0 { Vec::new() } else { com::recv(p, max).unwrap_or_default() };
    Ok(Value::string(data))
}

/// `COM_Send(nPort, cText|nChar)`: the number of bytes NOT sent.
fn com_send(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let data = match text(args, 1) {
        Some(t) => t.to_vec(),
        None => match num(args, 1) {
            Some(n) => vec![n as i64 as u8],
            None => Vec::new(),
        },
    };
    let mut left = data.len();
    if left > 0 {
        if let Some(sent) = com::send(port(args), &data) {
            left -= sent.min(left);
        }
    }
    Ok(Value::int_put(left as i64))
}

/// `COM_Num()`: the highest serial port of the system.
fn com_num(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(com::last_number()))
}

/// `COM_GetIO()`, `COM_SetIO()`, `COM_GetIRQ()`, `COM_SetIRQ()`: hardware
/// addresses of DOS; NIL as in Harbour.
fn com_nothing(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Nil)
}

/// `COM_DevName(nPort, [cNewName])`: the device of the port before the
/// change.
fn com_devname(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let p = port(args);
    let old = com::device_name(p);
    if let Some(name) = text(args, 1) {
        com::set_device_name(p, &String::from_utf8_lossy(name));
    }
    Ok(Value::string(old.into_bytes()))
}

/// `COM_DosCon(cText, [nRow], [nCol])`: writes the text on the console
/// (at the position when given) and returns "".
fn com_doscon(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(t) = text(args, 0).filter(|t| !t.is_empty()) {
        let t = t.to_vec();
        if num(args, 1).is_some() || num(args, 2).is_some() {
            let (row, col) = ctx.gt.pos();
            let row = num(args, 1).map_or(row, |n| n as i32);
            let col = num(args, 2).map_or(col, |n| n as i32);
            ctx.gt.set_pos(ctx.out, row, col);
        }
        let _ = ctx.gt.write_con(ctx.out, &t);
    }
    Ok(Value::string(Vec::new()))
}

/// `COM_CRC(cText, [nStart], [nPolynomial=0x11021])`.
fn com_crc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let start = num(args, 1).map_or(0, |n| n as i64 as u64);
    let Some(t) = text(args, 0) else {
        return Ok(Value::int_put(start as i64));
    };
    let poly = num(args, 2).map_or(0, |n| n as i64 as u64);
    let poly = if poly == 0 { 0x11021 } else { poly };
    Ok(Value::int_put(com::crc(start, t, poly) as i64))
}

fn sum(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

/// `XMoBlock(cText, nBlock, [lCRC], [nMode])`: an XModem block of 128
/// (nMode 2: 1024) bytes with a checksum or CRC.
fn xmoblock(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let data = text(args, 0).unwrap_or(&[]);
    let block = num(args, 1).map_or(0, |n| n as i64) as u8;
    let crc = logical(args, 2) == Some(true);
    let size = if num(args, 3).map(|n| n as i64) == Some(2) { 1024 } else { 128 };
    let len = data.len().min(size);
    let mut out = vec![if size == 128 { 1 } else { 2 }, block, 0xFF - block];
    out.extend_from_slice(&data[..len]);
    out.resize(3 + size, 0);
    if crc {
        let c = com::crc(0, &out[3..], 0x11021) as u16;
        out.extend_from_slice(&c.to_be_bytes());
    } else {
        out.push(sum(&data[..len]));
    }
    Ok(Value::string(out))
}

/// `XMoCheck(cBlock, [lCRC])`: the number of a correct XModem block, -1
/// otherwise.
fn xmocheck(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let b = text(args, 0).unwrap_or(&[]);
    let crc = logical(args, 1) == Some(true);
    let mut result = -1;
    if b.len() >= 132 {
        let size = match b[0] {
            1 => 128,
            2 => 1024,
            _ => b.len(),
        };
        if b.len() == size + if crc { 5 } else { 4 } && u16::from(b[1]) + u16::from(b[2]) == 0xFF {
            let ok = if crc { com::crc(0, &b[3..3 + size + 2], 0x11021) == 0 } else { sum(&b[3..3 + size]) == b[3 + size] };
            if ok {
                result = i64::from(b[1]);
            }
        }
    }
    Ok(Value::int_put(result))
}

/// `ZeroInsert(cText)`: HDLC bit stuffing.
fn zeroinsert(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(text(args, 0).map(com::zero_insert).unwrap_or_default()))
}

/// `ZeroRemove(cBlock)`.
fn zeroremove(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(text(args, 0).map(com::zero_remove).unwrap_or_default()))
}
