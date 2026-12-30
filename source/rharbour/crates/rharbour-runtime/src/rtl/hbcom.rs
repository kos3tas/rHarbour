//! Serial ports of Harbour: `hb_com*()` (`src/rtl/hbcomhb.c`) over
//! `crate::com`, with the constants of `hbcom.ch`.

use super::param_errors;
use crate::codepage;
use crate::com::{self, Flow};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::time::{Duration, Instant};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_COMOPEN", open),
    ("HB_COMCLOSE", close),
    ("HB_COMINIT", init),
    ("HB_COMSEND", send),
    ("HB_COMRECV", recv),
    ("HB_COMFLUSH", flush),
    ("HB_COMINPUTCOUNT", input_count),
    ("HB_COMOUTPUTCOUNT", output_count),
    ("HB_COMINPUTSTATE", input_state),
    ("HB_COMOUTPUTSTATE", output_state),
    ("HB_COMMCR", mcr),
    ("HB_COMMSR", msr),
    ("HB_COMLSR", lsr),
    ("HB_COMSENDBREAK", send_break),
    ("HB_COMFLOWCONTROL", flow_control),
    ("HB_COMFLOWSET", flow_set),
    ("HB_COMFLOWCHARS", flow_chars),
    ("HB_COMDISCARDCHAR", discard_char),
    ("HB_COMERRORCHAR", error_char),
    ("HB_COMGETERROR", get_error),
    ("HB_COMGETOSERROR", get_os_error),
    ("HB_COMSETERROR", set_error),
    ("HB_COMGETDEVICE", get_device),
    ("HB_COMSETDEVICE", set_device),
    ("HB_COMGETDEVICEHANDLE", get_device_handle),
    ("HB_COMFINDPORT", find_port),
    ("HB_COMLASTNUM", last_num),
];

type Outcome = Result<Value, RtError>;

/// `HB_COM_FLOW_*`: hb_comFlowControl().
const FLOW_RTSCTS: i64 = 0x01 | 0x02;
const FLOW_DTRDSR: i64 = 0x04 | 0x08;
const FLOW_SOFT: i64 = 0x20 | 0x40;
/// `HB_COM_TX_*`: hb_comOutputState().
const TX_CTS: i64 = 0x01;
const TX_XOFF: i64 = 0x08;
const TX_EMPTY: i64 = 0x10;

fn num(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).and_then(Value::param_num).map(|n| n as i64)
}

fn port(args: &[Value]) -> i64 {
    num(args, 0).unwrap_or(0)
}

fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

/// A character given by its text or code; None for a negative code.
fn character(args: &[Value], index: usize) -> Option<u8> {
    match text(args, index) {
        Some(s) => Some(s.first().copied().unwrap_or(0)),
        None => match num(args, index).unwrap_or(0) {
            n if n < 0 => None,
            n => Some(n as u8),
        },
    }
}

fn int(n: i64) -> Outcome {
    Ok(Value::int_push(n))
}

fn done(port: i64, ok: bool) -> Outcome {
    Ok(Value::Logical(com::finish(port, ok)))
}

/// Success of an operation that this system may not have.
fn supported(port: i64, result: Option<bool>) -> Outcome {
    match result {
        None if com::is_open(port) => {
            com::set_error(port, com::ERR_NOSUPPORT, 0);
            Ok(Value::Logical(false))
        }
        result => done(port, result.unwrap_or(false)),
    }
}

/// A value of the port, -1 when it cannot be read.
fn value(port: i64, value: Option<i64>) -> Outcome {
    com::finish(port, value.is_some());
    int(value.unwrap_or(-1))
}

/// Success, and the value stored to the second argument.
fn register(ctx: &mut Ctx<'_>, port: i64, value: Option<i32>) -> Outcome {
    ctx.set_ref(1, Value::int_push(i64::from(value.unwrap_or(0))));
    done(port, value.is_some())
}

/// hb_comOpen( nPort ).
fn open(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    if com::is_open(port) {
        com::set_error(port, com::ERR_ALREADYOPEN, 0);
        return Ok(Value::Logical(false));
    }
    Ok(Value::Logical(com::finish_open(port, com::open(port))))
}

/// hb_comClose( nPort ).
fn close(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    done(port(args), com::close(port(args)))
}

/// hb_comInit( nPort, [nBaud], [cParity], [nSize], [nStop] ): 9600 bauds,
/// no parity, 8 bits and 1 stop bit where an argument is left out.
fn init(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    let given = |i: usize, default: i64| num(args, i).filter(|&n| n != 0).unwrap_or(default);
    let (baud, size, stop) = (given(1, 9600), given(3, 8), given(4, 1));
    let parity = text(args, 2).and_then(|p| p.first().copied()).unwrap_or(b'N').to_ascii_uppercase();
    let valid = b"NEOSM".contains(&parity) && (5..=8).contains(&size) && (1..=2).contains(&stop) && baud > 0;
    if com::is_open(port) && !valid {
        com::set_error(port, com::ERR_PARAMVALUE, 0);
        return Ok(Value::Logical(false));
    }
    done(port, com::init(port, baud as u32, parity, size as u8, stop as u8))
}

/// hb_comSend( nPort, cData, [nLen], [nTimeout] ): bytes sent, -1 after an
/// error. rHarbour waits by itself while the flow control holds the data.
fn send(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    let data = text(args, 1).unwrap_or(b"");
    let len = num(args, 2).filter(|&n| n >= 0).map_or(data.len(), |n| data.len().min(n as usize));
    value(port, com::send(port, &data[..len]).map(|n| n as i64))
}

/// hb_comRecv( nPort, @cBuffer, [nLen], [nTimeout] ): reads into the
/// buffer, whose length does not change; the bytes read. When nothing
/// comes in `nTimeout` milliseconds (negative waits for ever) it is -1 and
/// the error is `HB_COM_ERR_TIMEOUT`.
fn recv(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    let Some(buffer) = text(args, 1).filter(|_| by_ref) else {
        return Err(RtError::arg(3012, "HB_COMRECV", &param_errors(args, args.len())));
    };
    let len = num(args, 2).filter(|&n| n >= 0).map_or(buffer.len(), |n| buffer.len().min(n as usize));
    let timeout = num(args, 3).unwrap_or(0);
    let start = Instant::now();
    let data = loop {
        let Some(data) = com::recv(port, len) else {
            return value(port, None);
        };
        if !data.is_empty() || len == 0 {
            break data;
        }
        if timeout >= 0 && start.elapsed() >= Duration::from_millis(timeout as u64) {
            com::set_error(port, com::ERR_TIMEOUT, 0);
            return int(-1);
        }
        crate::threads::sleep(Duration::from_millis(5));
    };
    let mut buffer = buffer.to_vec();
    buffer[..data.len()].copy_from_slice(&data);
    ctx.set_ref(1, Value::string(buffer));
    value(port, Some(data.len() as i64))
}

/// hb_comFlush( nPort, [nType] ): drops the input (1), the output (2) or
/// both (3).
fn flush(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    let which = num(args, 1).unwrap_or(3);
    if com::is_open(port) && !(1..=3).contains(&which) {
        com::set_error(port, com::ERR_PARAMVALUE, 0);
        return Ok(Value::Logical(false));
    }
    done(port, com::flush(port, which & 1 != 0, which & 2 != 0))
}

/// hb_comInputCount( nPort ).
fn input_count(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    value(port(args), com::input_count(port(args)).map(|n| n as i64))
}

/// hb_comOutputCount( nPort ).
fn output_count(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    value(port(args), com::output_count(port(args)).map(|n| n as i64))
}

/// hb_comInputState( nPort ): no system tells it.
fn input_state(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    supported(port(args), None)?;
    int(-1)
}

/// hb_comOutputState( nPort ): `HB_COM_TX_*`.
fn output_state(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let state = com::output_state(port(args)).map(|s| {
        [(s.empty, TX_EMPTY), (s.xoff, TX_XOFF), (s.hard, TX_CTS)]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, bit)| bit)
            .sum()
    });
    value(port(args), state)
}

/// hb_comMCR( nPort, [@nValue], [nClear], [nSet] ).
fn mcr(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let bits = |i: usize| num(args, i).unwrap_or(0) as i32;
    let value = com::mcr(port(args), bits(2), bits(3));
    register(ctx, port(args), value)
}

/// hb_comMSR( nPort, @nValue ).
fn msr(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    register(ctx, port(args), com::msr(port(args)))
}

/// hb_comLSR( nPort, @nValue ).
fn lsr(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    register(ctx, port(args), com::lsr(port(args)))
}

/// hb_comSendBreak( nPort, [nMilliseconds] ).
fn send_break(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let millis = num(args, 1).unwrap_or(50).max(0) as u64;
    done(port(args), com::send_break(port(args), millis))
}

/// hb_comFlowControl( nPort, @nOldFlow, [nNewFlow] ): rHarbour switches
/// each kind of control for the input and the output together.
fn flow_control(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    let old = com::flow(port);
    let bits = old.map_or(0, |f| {
        [(f.rts_cts, FLOW_RTSCTS), (f.dtr_dsr, FLOW_DTRDSR), (f.xon_xoff, FLOW_SOFT)]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, bits)| bits)
            .sum()
    });
    ctx.set_ref(1, Value::int_push(bits));
    let set = num(args, 2).filter(|&n| n >= 0).map_or(true, |new| {
        com::set_flow(
            port,
            Flow {
                rts_cts: new & FLOW_RTSCTS != 0,
                dtr_dsr: new & FLOW_DTRDSR != 0,
                xon_xoff: new & FLOW_SOFT != 0,
            },
        )
    });
    done(port, old.is_some() && set)
}

/// hb_comFlowSet( nPort, nFlow ): stops or lets go the line,
/// `HB_COM_FL_*`.
fn flow_set(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let bits = num(args, 1).unwrap_or(0) as i32;
    supported(port(args), com::flow_set(port(args), bits))
}

/// hb_comFlowChars( nPort, nXON|cXON, nXOFF|cXOFF ).
fn flow_chars(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    done(port(args), com::set_flow_chars(port(args), character(args, 1), character(args, 2)))
}

/// hb_comDiscardChar( nPort, nChar|cChar ): not supported.
fn discard_char(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    supported(port(args), None)
}

/// hb_comErrorChar( nPort, nChar|cChar ): replaces the bytes with an error
/// of parity; only on Windows.
fn error_char(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    supported(port(args), com::error_char(port(args), character(args, 1)))
}

/// hb_comGetError( nPort ): `HB_COM_ERR_*` of the last operation.
fn get_error(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    int(com::error(port(args)).0)
}

/// hb_comGetOSError( nPort ): the error code of the system.
fn get_os_error(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    int(com::error(port(args)).1)
}

/// hb_comSetError( nPort, nError ).
fn set_error(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    com::set_error(port, num(args, 1).unwrap_or(0), com::error(port).1);
    Ok(Value::Nil)
}

/// hb_comGetDevice( nPort ): the name of the device.
fn get_device(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let name = com::device_name(port(args));
    Ok(Value::string(codepage::from_utf8(ctx.settings.codepage, name.as_bytes())))
}

fn device(ctx: &Ctx<'_>, args: &[Value], index: usize) -> String {
    let name = codepage::to_utf8(ctx.settings.codepage, text(args, index).unwrap_or(b""));
    String::from_utf8_lossy(&name).into_owned()
}

/// hb_comSetDevice( nPort, [cDevice] ): another device for the port; the
/// default one without a name.
fn set_device(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let port = port(args);
    com::set_device_name(port, &device(ctx, args, 1));
    Ok(Value::Logical((1..=com::PORT_MAX).contains(&port)))
}

/// hb_comGetDeviceHandle( nPort ): the handle of the system, or -1.
fn get_device_handle(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    int(com::raw_handle(port(args)))
}

/// hb_comFindPort( cDevice, [lCreate] ): the port with the device; a free
/// port takes it with `lCreate`. 0 when there is none.
fn find_port(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let create = matches!(args.get(1), Some(Value::Logical(true)));
    int(com::find_port(&device(ctx, args, 0), create))
}

/// hb_comLastNum(): the highest port of the system.
fn last_num(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    int(com::last_number())
}
