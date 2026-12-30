//! The `hb_inet*()` socket functions of Harbour (`src/rtl/hbinet.c`)
//! over `crate::inet`. A socket is a number here (a pointer in Harbour).

use super::param_errors;
use crate::error::RtError;
use crate::inet;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_INETINIT", inet_init),
    ("HB_INETCLEANUP", inet_cleanup),
    ("HB_INETCREATE", inet_create),
    ("HB_INETCLOSE", inet_close),
    ("HB_INETFD", inet_fd),
    ("HB_INETSTATUS", inet_status),
    ("HB_INETERRORCODE", inet_errorcode),
    ("HB_INETERRORDESC", inet_errordesc),
    ("HB_INETCLEARERROR", inet_clearerror),
    ("HB_INETCOUNT", inet_count),
    ("HB_INETADDRESS", inet_address),
    ("HB_INETPORT", inet_port),
    ("HB_INETTIMEOUT", inet_timeout),
    ("HB_INETCLEARTIMEOUT", inet_cleartimeout),
    ("HB_INETTIMELIMIT", inet_timelimit),
    ("HB_INETCLEARTIMELIMIT", inet_cleartimelimit),
    ("HB_INETPERIODCALLBACK", inet_periodcallback),
    ("HB_INETCLEARPERIODCALLBACK", inet_clearperiodcallback),
    ("HB_INETGETSNDBUFSIZE", inet_getsndbufsize),
    ("HB_INETGETRCVBUFSIZE", inet_getrcvbufsize),
    ("HB_INETSETSNDBUFSIZE", inet_setsndbufsize),
    ("HB_INETSETRCVBUFSIZE", inet_setrcvbufsize),
    ("HB_INETRECV", inet_recv),
    ("HB_INETRECVALL", inet_recvall),
    ("HB_INETRECVLINE", inet_recvline),
    ("HB_INETRECVENDBLOCK", inet_recvendblock),
    ("HB_INETDATAREADY", inet_dataready),
    ("HB_INETSEND", inet_send),
    ("HB_INETSENDALL", inet_sendall),
    ("HB_INETGETHOSTS", inet_gethosts),
    ("HB_INETGETALIAS", inet_getalias),
    ("HB_INETIFINFO", inet_ifinfo),
    ("HB_INETSERVER", inet_server),
    ("HB_INETACCEPT", inet_accept),
    ("HB_INETCONNECT", inet_connect),
    ("HB_INETCONNECTIP", inet_connectip),
    ("HB_INETDGRAMBIND", inet_dgrambind),
    ("HB_INETDGRAM", inet_dgram),
    ("HB_INETDGRAMSEND", inet_dgramsend),
    ("HB_INETDGRAMRECV", inet_dgramrecv),
    ("HB_INETCRLF", inet_crlf),
    ("HB_INETISSOCKET", inet_issocket),
    // rHarbour: TLS without hbssl.
    ("HB_INETTLSCONNECT", inet_tlsconnect),
    ("HB_INETISTLS", inet_istls),
    ("HB_INETTLSVERIFY", inet_tlsverify),
    // The names of xHarbour.
    ("INETINIT", inet_init),
    ("INETCLEANUP", inet_cleanup),
    ("INETCREATE", inet_create),
    ("INETCLOSE", inet_close),
    ("INETFD", inet_fd),
    ("INETSTATUS", inet_status),
    ("INETERRORCODE", inet_errorcode),
    ("INETERRORDESC", inet_errordesc),
    ("INETCLEARERROR", inet_clearerror),
    ("INETCOUNT", inet_count),
    ("INETADDRESS", inet_address),
    ("INETPORT", inet_port),
    ("INETGETTIMEOUT", inet_timeout),
    ("INETSETTIMEOUT", inet_timeout),
    ("INETCLEARTIMEOUT", inet_cleartimeout),
    ("INETGETTIMELIMIT", inet_timelimit),
    ("INETSETTIMELIMIT", inet_timelimit),
    ("INETCLEARTIMELIMIT", inet_cleartimelimit),
    ("INETGETPERIODCALLBACK", inet_periodcallback),
    ("INETSETPERIODCALLBACK", inet_periodcallback),
    ("INETCLEARPERIODCALLBACK", inet_clearperiodcallback),
    ("INETRECV", inet_recv),
    ("INETRECVALL", inet_recvall),
    ("INETRECVLINE", inet_recvline),
    ("INETRECVENDBLOCK", inet_recvendblock),
    ("INETDATAREADY", inet_dataready),
    ("INETSEND", inet_send),
    ("INETSENDALL", inet_sendall),
    ("INETGETHOSTS", inet_gethosts),
    ("INETGETALIAS", inet_getalias),
    ("INETSERVER", inet_server),
    ("INETACCEPT", inet_accept),
    ("INETCONNECT", inet_connect),
    ("INETCONNECTIP", inet_connectip),
    ("INETDGRAMBIND", inet_dgrambind),
    ("INETDGRAM", inet_dgram),
    ("INETDGRAMSEND", inet_dgramsend),
    ("INETDGRAMRECV", inet_dgramrecv),
    ("INETCRLF", inet_crlf),
    ("INETISSOCKET", inet_issocket),
    ("ISINETSOCKET", inet_issocket),
    ("INETDESTROY", inet_destroy),
];

fn num(args: &[Value], i: usize) -> Option<i64> {
    args.get(i).and_then(Value::param_num).map(|n| n as i64)
}

fn text(args: &[Value], i: usize) -> Option<&[u8]> {
    match args.get(i) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

fn int(n: i64) -> Value {
    Value::int_put(n)
}

/// The socket of argument `i`; the argument error 3012 of Harbour
/// otherwise.
fn socket(args: &[Value], i: usize, name: &str) -> Result<i64, RtError> {
    match num(args, i) {
        Some(id) if inet::is_socket(id) => Ok(id),
        _ => Err(RtError::arg(3012, name, &param_errors(args, args.len().max(1)))),
    }
}

fn inet_init(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(true))
}

fn inet_cleanup(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Nil)
}

/// `hb_inetCreate([nTimeout])`: a socket without a connection.
fn inet_create(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(inet::create(num(args, 0).unwrap_or(-1))))
}

/// `hb_inetClose(sock)`: 0, -1 when it was closed already.
fn inet_close(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETCLOSE")?;
    Ok(int(inet::close(id).unwrap_or(-1)))
}

fn inet_fd(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETFD")?;
    Ok(int(inet::fd(id).unwrap_or(-1)))
}

/// `hb_inetStatus(sock)`: 1 open, -1 closed.
fn inet_status(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETSTATUS")?;
    Ok(int(if inet::with(id, |s| s.is_open()).unwrap_or(false) { 1 } else { -1 }))
}

fn inet_errorcode(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETERRORCODE")?;
    Ok(int(inet::with(id, |s| s.error).unwrap_or(0)))
}

fn inet_errordesc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETERRORDESC")?;
    Ok(Value::string(inet::error_text(id).unwrap_or_default()))
}

fn inet_clearerror(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETCLEARERROR")?;
    inet::with(id, |s| s.error = inet::ERR_OK);
    Ok(Value::Nil)
}

/// `hb_inetCount(sock)`: bytes of the last send or receive.
fn inet_count(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETCOUNT")?;
    Ok(int(inet::with(id, |s| s.count).unwrap_or(0)))
}

/// `hb_inetAddress(sock)`: the remote IP address ("" without one).
fn inet_address(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETADDRESS")?;
    let addr = inet::remote(id).flatten().map(|a| a.ip().to_string()).unwrap_or_default();
    Ok(Value::string(addr))
}

fn inet_port(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETPORT")?;
    Ok(int(inet::remote(id).flatten().map_or(0, |a| i64::from(a.port()))))
}

/// `hb_inetTimeout(sock, [nMillis])`: the timeout before the change.
fn inet_timeout(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETTIMEOUT")?;
    let new = num(args, 1);
    Ok(int(inet::with(id, |s| {
        let old = s.timeout;
        if let Some(n) = new {
            s.timeout = n;
        }
        old
    })
    .unwrap_or(-1)))
}

fn inet_cleartimeout(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETCLEARTIMEOUT")?;
    inet::with(id, |s| s.timeout = -1);
    Ok(Value::Nil)
}

fn inet_timelimit(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETTIMELIMIT")?;
    let new = num(args, 1);
    Ok(int(inet::with(id, |s| {
        let old = s.time_limit;
        if let Some(n) = new {
            s.time_limit = n;
        }
        old
    })
    .unwrap_or(-1)))
}

fn inet_cleartimelimit(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETCLEARTIMELIMIT")?;
    inet::with(id, |s| s.time_limit = -1);
    Ok(Value::Nil)
}

/// `hb_inetPeriodCallback()`: callbacks during waiting are not
/// supported; NIL.
fn inet_periodcallback(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    socket(args, 0, "HB_INETPERIODCALLBACK")?;
    Ok(Value::Nil)
}

fn inet_clearperiodcallback(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    socket(args, 0, "HB_INETCLEARPERIODCALLBACK")?;
    Ok(Value::Nil)
}

fn bufsize(args: &[Value], name: &str, send: bool, set: bool) -> Result<Value, RtError> {
    let id = socket(args, 0, name)?;
    let value = if set { num(args, 1) } else { None };
    Ok(int(inet::buffer_size(id, send, value).unwrap_or(-1)))
}

fn inet_getsndbufsize(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    bufsize(args, "HB_INETGETSNDBUFSIZE", true, false)
}

fn inet_getrcvbufsize(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    bufsize(args, "HB_INETGETRCVBUFSIZE", false, false)
}

fn inet_setsndbufsize(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    bufsize(args, "HB_INETSETSNDBUFSIZE", true, true)
}

fn inet_setrcvbufsize(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    bufsize(args, "HB_INETSETRCVBUFSIZE", false, true)
}

/// `hb_inetRecv(sock, @cBuffer, [nLen])` and `hb_inetRecvAll()`: the
/// bytes go into the buffer passed by reference (at most its length).
fn recv_into(ctx: &mut Ctx<'_>, args: &[Value], name: &str, all: bool) -> Result<Value, RtError> {
    let id = socket(args, 0, name)?;
    let Some(buf) = text(args, 1).map(<[u8]>::to_vec).filter(|_| matches!(ctx.refs.get(1), Some(Value::Ref(_)))) else {
        return Err(RtError::arg(3012, name, &param_errors(args, args.len())));
    };
    let max = num(args, 2).map_or(buf.len(), |n| (n.max(0) as usize).min(buf.len()));
    match inet::recv(id, max, all).unwrap_or(Err(-1)) {
        Ok(data) => {
            let n = data.len();
            let mut buf = buf;
            buf[..n].copy_from_slice(&data);
            ctx.set_ref(1, Value::string(buf));
            Ok(int(n as i64))
        }
        Err(code) => Ok(int(code)),
    }
}

fn inet_recv(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    recv_into(ctx, args, "HB_INETRECV", false)
}

fn inet_recvall(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    recv_into(ctx, args, "HB_INETRECVALL", true)
}

/// A line or block: `@nResult` gets the count with the ending, or -1/0.
fn recv_pattern(ctx: &mut Ctx<'_>, args: &[Value], id: i64, endings: &[Vec<u8>], at: usize) -> Value {
    let max = num(args, at + 1).map_or(0, |n| n.max(0) as usize);
    let (data, result) = inet::recv_until(id, endings, max).unwrap_or((Vec::new(), -1));
    ctx.set_ref(at, int(result));
    Value::string(data)
}

/// `hb_inetRecvLine(sock, [@nResult], [nMax], [nBufSize])`.
fn inet_recvline(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETRECVLINE")?;
    Ok(recv_pattern(ctx, args, id, &[b"\r\n".to_vec()], 1))
}

/// `hb_inetRecvEndBlock(sock, [cEnd|aEnds], [@nResult], [nMax],
/// [nBufSize])`: CR LF without an ending.
fn inet_recvendblock(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETRECVENDBLOCK")?;
    let mut endings: Vec<Vec<u8>> = match args.get(1) {
        Some(Value::String(s, _)) if !s.is_empty() => vec![s.to_vec()],
        Some(Value::Array(a)) => {
            let items = ctx.heap.items(*a).to_vec();
            items
                .iter()
                .filter_map(|v| match v {
                    Value::String(s, _) if !s.is_empty() => Some(s.to_vec()),
                    _ => None,
                })
                .collect()
        }
        _ => Vec::new(),
    };
    if endings.is_empty() {
        endings.push(b"\r\n".to_vec());
    }
    Ok(recv_pattern(ctx, args, id, &endings, 2))
}

/// `hb_inetDataReady(sock, [nMillis])`: 1, 0 or -1.
fn inet_dataready(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETDATAREADY")?;
    Ok(int(inet::data_ready(id, num(args, 1).unwrap_or(0)).unwrap_or(-1)))
}

fn send(args: &[Value], name: &str, all: bool) -> Result<Value, RtError> {
    let id = socket(args, 0, name)?;
    let Some(data) = text(args, 1) else {
        return Err(RtError::arg(3012, name, &param_errors(args, args.len())));
    };
    let len = num(args, 2).map_or(data.len(), |n| (n.max(0) as usize).min(data.len()));
    Ok(int(inet::send(id, &data[..len], all).unwrap_or(-1)))
}

/// `hb_inetSend(sock, cData, [nLen])`: bytes sent by one write.
fn inet_send(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    send(args, "HB_INETSEND", false)
}

fn inet_sendall(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    send(args, "HB_INETSENDALL", true)
}

fn names(ctx: &mut Ctx<'_>, list: Vec<String>) -> Value {
    let items = list.into_iter().map(Value::string).collect();
    ctx.heap.array(items)
}

/// `hb_inetGetHosts(cName)`: the IPv4 addresses.
fn inet_gethosts(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Err(RtError::arg(3012, "HB_INETGETHOSTS", &param_errors(args, 1)));
    };
    let list = inet::hosts(&String::from_utf8_lossy(name));
    Ok(names(ctx, list))
}

/// `hb_inetGetAlias(cName)`: the system does not report aliases here; an
/// empty array.
fn inet_getalias(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() {
        return Err(RtError::arg(3012, "HB_INETGETALIAS", &param_errors(args, 1)));
    }
    Ok(ctx.heap.array(Vec::new()))
}

/// `hb_inetIfInfo()`: network interfaces are not listed; an empty array.
fn inet_ifinfo(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(ctx.heap.array(Vec::new()))
}

fn existing(args: &[Value], i: usize, name: &str) -> Result<Option<i64>, RtError> {
    match args.get(i) {
        None | Some(Value::Nil) => Ok(None),
        _ => socket(args, i, name).map(Some),
    }
}

/// `hb_inetServer(nPort, [sock], [cAddress], [nListen])`.
fn inet_server(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(port) = num(args, 0) else {
        return Err(RtError::arg(3012, "HB_INETSERVER", &param_errors(args, args.len().max(1))));
    };
    let into = existing(args, 1, "HB_INETSERVER")?;
    let address = text(args, 2).map(|t| String::from_utf8_lossy(t).into_owned());
    Ok(int(inet::server(port as u16, into, address.as_deref(), num(args, 3).unwrap_or(10))))
}

/// `hb_inetAccept(sock)`: the socket of a new connection, NIL after the
/// timeout.
fn inet_accept(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETACCEPT")?;
    Ok(inet::accept(id).map_or(Value::Nil, int))
}

fn connect(args: &[Value], name: &str, resolve: bool) -> Result<Value, RtError> {
    let (Some(host), Some(port)) = (text(args, 0), num(args, 1).filter(|&p| p != 0)) else {
        return Err(RtError::arg(3012, name, &param_errors(args, args.len().max(2))));
    };
    let into = existing(args, 2, name)?;
    Ok(int(inet::connect(&String::from_utf8_lossy(host), port as u16, into, resolve)))
}

/// `hb_inetConnect(cHost, nPort, [sock])`: the socket also when the
/// connection failed (`hb_inetErrorCode()`).
fn inet_connect(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    connect(args, "HB_INETCONNECT", true)
}

fn inet_connectip(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    connect(args, "HB_INETCONNECTIP", false)
}

/// `hb_inetDGramBind(nPort, [cAddress], [lBroadcast], [cMulticast])`.
fn inet_dgrambind(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(port) = num(args, 0) else {
        return Err(RtError::arg(3012, "HB_INETDGRAMBIND", &param_errors(args, 1)));
    };
    let address = text(args, 1).map(|t| String::from_utf8_lossy(t).into_owned());
    let multicast = text(args, 3).map(|t| String::from_utf8_lossy(t).into_owned());
    let broadcast = matches!(args.get(2), Some(Value::Logical(true)));
    Ok(int(inet::dgram(Some(port as u16), address.as_deref(), broadcast, multicast.as_deref())))
}

/// `hb_inetDGram([lBroadcast])`.
fn inet_dgram(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let broadcast = matches!(args.first(), Some(Value::Logical(true)));
    Ok(int(inet::dgram(None, None, broadcast, None)))
}

/// `hb_inetDGramSend(sock, cAddress, nPort, cData, [nLen])`.
fn inet_dgramsend(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETDGRAMSEND")?;
    let (Some(host), Some(port), Some(data)) = (text(args, 1), num(args, 2), text(args, 3)) else {
        return Err(RtError::arg(3012, "HB_INETDGRAMSEND", &param_errors(args, args.len())));
    };
    let len = num(args, 4).map_or(data.len(), |n| (n.max(0) as usize).min(data.len()));
    Ok(int(inet::dgram_send(id, &String::from_utf8_lossy(host), port as u16, &data[..len]).unwrap_or(-1)))
}

/// `hb_inetDGramRecv(sock, @cBuffer, [nLen])`.
fn inet_dgramrecv(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETDGRAMRECV")?;
    let Some(buf) = text(args, 1).map(<[u8]>::to_vec) else {
        return Err(RtError::arg(3012, "HB_INETDGRAMRECV", &param_errors(args, args.len())));
    };
    let max = num(args, 2).map_or(buf.len(), |n| (n.max(0) as usize).min(buf.len()));
    match inet::dgram_recv(id, max).unwrap_or(Err(())) {
        Ok(data) => {
            let n = data.len();
            let mut buf = buf;
            buf[..n].copy_from_slice(&data);
            ctx.set_ref(1, Value::string(buf));
            Ok(int(n as i64))
        }
        Err(()) => Ok(int(-1)),
    }
}

fn inet_crlf(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(b"\r\n"))
}

fn inet_issocket(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(num(args, 0).is_some_and(inet::is_socket)))
}

/// `inetDestroy(sock)`: closes what is a socket.
fn inet_destroy(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(id) if inet::is_socket(id) => inet_close(ctx, args),
        _ => Ok(Value::Nil),
    }
}

/// `hb_inetTLSConnect(sock, [cHost])` (rHarbour): starts TLS as a client
/// on a connected socket (also STARTTLS); `cHost` is the name the
/// certificate must carry, the remote address without it.
fn inet_tlsconnect(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = socket(args, 0, "HB_INETTLSCONNECT")?;
    let host = match text(args, 1) {
        Some(h) if !h.is_empty() => String::from_utf8_lossy(h).into_owned(),
        _ => inet::remote(id).flatten().map(|a| a.ip().to_string()).unwrap_or_default(),
    };
    let verify = crate::tls::set_verify(None);
    Ok(Value::Logical(inet::secure(id, |stream| crate::tls::client(stream, &host, verify)).unwrap_or(false)))
}

/// `hb_inetIsTLS(sock)` (rHarbour).
fn inet_istls(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(num(args, 0).is_some_and(inet::is_secure)))
}

/// `hb_inetTLSVerify([lOn])` (rHarbour): whether TLS checks the
/// certificate of the server (default .T.); the setting before.
fn inet_tlsverify(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let on = match args.first() {
        Some(Value::Logical(on)) => Some(*on),
        _ => None,
    };
    Ok(Value::Logical(crate::tls::set_verify(on)))
}
