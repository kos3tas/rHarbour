//! Serial ports for the COM_* functions of CT (`hb_com*` of Harbour):
//! port 1 is `\\.\COM1` on Windows, `/dev/ttyS0` on Linux and
//! `/dev/cuaa0` on macOS unless `COM_DevName()` names another device.
//!
//! Reading never waits; sending waits until the data is written or a few
//! seconds pass (the flow control may hold it).

use std::cell::RefCell;
use std::collections::HashMap;

/// Modem control register bits of CT (`MCR_*`).
pub const MCR_DTR: i32 = 1;
pub const MCR_RTS: i32 = 2;
/// Modem status register bits of CT (`MSR_*`).
pub const MSR_CTS: i32 = 16;
pub const MSR_DSR: i32 = 32;
pub const MSR_RI: i32 = 64;
pub const MSR_DCD: i32 = 128;
/// Line status register bits of CT (`LSR_*`).
pub const LSR_DATA_READY: i32 = 1;
pub const LSR_OVERRUN: i32 = 2;
pub const LSR_PARITY: i32 = 4;
pub const LSR_FRAMING: i32 = 8;
pub const LSR_BREAK: i32 = 16;
pub const LSR_TRANS_HOLD_EMPTY: i32 = 32;
pub const LSR_TRANS_EMPTY: i32 = 64;

/// Flow control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flow {
    pub rts_cts: bool,
    pub dtr_dsr: bool,
    pub xon_xoff: bool,
}

/// What holds the sending (`COM_SMode()`, `COM_Soft_R()`).
#[derive(Clone, Copy, Debug, Default)]
pub struct OutputState {
    pub empty: bool,
    pub xoff: bool,
    pub hard: bool,
}

/// Error codes of `hb_comGetError()` (`HB_COM_ERR_*`).
pub const ERR_WRONGPORT: i64 = 1;
pub const ERR_CLOSED: i64 = 2;
pub const ERR_TIMEOUT: i64 = 3;
pub const ERR_NOSUPPORT: i64 = 4;
pub const ERR_PARAMVALUE: i64 = 5;
const ERR_BUSY: i64 = 6;
const ERR_OTHER: i64 = 7;
pub const ERR_ALREADYOPEN: i64 = 8;
const ERR_IO: i64 = 9;
const ERR_PIPE: i64 = 10;
const ERR_ACCESS: i64 = 11;
const ERR_NOCOM: i64 = 12;

/// Highest port number.
pub const PORT_MAX: i64 = 256;

struct Port {
    sys: sys::Handle,
    /// DTR and RTS as last set (Windows cannot read them back).
    mcr: i32,
    flow: Flow,
    xon: u8,
    xoff: u8,
}

#[derive(Default)]
struct Ports {
    open: HashMap<i64, Port>,
    names: HashMap<i64, String>,
    /// The last error of a port: `HB_COM_ERR_*` and the code of the system.
    errors: HashMap<i64, (i64, i64)>,
}

static PORTS: crate::threads::Table<RefCell<Ports>> = crate::threads::Table::new("com", RefCell::default);

fn valid(port: i64) -> bool {
    (1..=PORT_MAX).contains(&port)
}

/// The device of a port.
pub fn device_name(port: i64) -> String {
    if !valid(port) {
        return String::new();
    }
    PORTS.with(|p| p.borrow().names.get(&port).cloned()).unwrap_or_else(|| sys::default_name(port))
}

/// `COM_DevName()` with a new name; an empty name returns to the default.
pub fn set_device_name(port: i64, name: &str) {
    if valid(port) {
        PORTS.with(|p| {
            let mut p = p.borrow_mut();
            if name.is_empty() {
                p.names.remove(&port);
            } else {
                p.names.insert(port, name.to_string());
            }
        });
    }
}

/// `hb_comFindPort()`: the number of the port with a device; `create`
/// gives a free number to a device that has none. 0 when there is none.
pub fn find_port(device: &str, create: bool) -> i64 {
    if device.is_empty() {
        return 0;
    }
    let same = |name: &str| {
        if cfg!(windows) {
            let bare = |s: &str| s.trim_start_matches("\\\\.\\").trim_end_matches(':').to_ascii_uppercase();
            bare(name) == bare(device)
        } else {
            name == device
        }
    };
    if let Some(port) = (1..=PORT_MAX).find(|&n| same(&device_name(n))) {
        return port;
    }
    if !create || (cfg!(unix) && !std::path::Path::new(device).exists()) {
        return 0;
    }
    let named = |n: i64| PORTS.with(|p| p.borrow().names.contains_key(&n));
    let port = (17..=PORT_MAX).rev().find(|&n| !named(n)).or_else(|| (1..=PORT_MAX).rev().find(|&n| !is_open(n)));
    if let Some(port) = port {
        set_device_name(port, device);
    }
    port.unwrap_or(0)
}

/// The last error of a port and the error code of the system.
pub fn error(port: i64) -> (i64, i64) {
    if valid(port) {
        PORTS.with(|p| p.borrow().errors.get(&port).copied()).unwrap_or((0, 0))
    } else {
        (ERR_WRONGPORT, 0)
    }
}

pub fn set_error(port: i64, error: i64, os: i64) {
    if valid(port) {
        PORTS.with(|p| p.borrow_mut().errors.insert(port, (error, os)));
    }
}

/// Records how an operation on an open port ended; a failure takes the
/// error of the system.
pub fn finish(port: i64, done: bool) -> bool {
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    if done {
        set_error(port, 0, 0);
    } else if !is_open(port) {
        set_error(port, ERR_CLOSED, 0);
    } else {
        set_error(port, os_error(code), i64::from(code));
    }
    done
}

/// Records why `open()` failed.
pub fn finish_open(port: i64, done: bool) -> bool {
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    if done {
        set_error(port, 0, 0);
    } else {
        set_error(port, os_error(code), i64::from(code));
    }
    done
}

/// `HB_COM_ERR_*` of an error code of the system.
fn os_error(code: i32) -> i64 {
    if cfg!(windows) {
        match code {
            0 => ERR_OTHER,
            1460 => ERR_TIMEOUT,
            5 | 32 => ERR_BUSY,
            2 | 3 => ERR_NOCOM,
            _ => ERR_OTHER,
        }
    } else {
        match code {
            5 => ERR_IO,
            32 => ERR_PIPE,
            16 => ERR_BUSY,
            11 => ERR_TIMEOUT,
            1 | 13 | 26 => ERR_ACCESS,
            2 | 20 | 25 => ERR_NOCOM,
            _ => ERR_OTHER,
        }
    }
}

/// The handle of the system of an open port, -1 for a closed one.
pub fn raw_handle(port: i64) -> i64 {
    with(port, |p| Some(sys::raw(&p.sys))).unwrap_or(-1)
}

/// `hb_comFlowSet()`: stops or lets go the sending and the receiving
/// (`HB_COM_FL_*` bits); None when the system cannot do it.
pub fn flow_set(port: i64, bits: i32) -> Option<bool> {
    with(port, |p| Some(sys::flow_set(&p.sys, bits))).flatten()
}

/// `hb_comErrorChar()`: the character that replaces bytes with a parity
/// error; None when the system cannot do it.
pub fn error_char(port: i64, ch: Option<u8>) -> Option<bool> {
    with(port, |p| Some(sys::error_char(&p.sys, ch))).flatten()
}

pub fn is_open(port: i64) -> bool {
    PORTS.with(|p| p.borrow().open.contains_key(&port))
}

fn with<T>(port: i64, f: impl FnOnce(&mut Port) -> Option<T>) -> Option<T> {
    PORTS.with(|p| p.borrow_mut().open.get_mut(&port).and_then(f))
}

/// Opens a port (closing it first when it is open).
pub fn open(port: i64) -> bool {
    if !valid(port) {
        return false;
    }
    close(port);
    let Some(sys) = sys::open(&device_name(port)) else {
        return false;
    };
    PORTS.with(|p| {
        p.borrow_mut().open.insert(port, Port { sys, mcr: MCR_DTR | MCR_RTS, flow: Flow::default(), xon: 0x11, xoff: 0x13 });
    });
    true
}

pub fn close(port: i64) -> bool {
    match PORTS.with(|p| p.borrow_mut().open.remove(&port)) {
        Some(p) => {
            sys::close(p.sys);
            true
        }
        None => false,
    }
}

/// Line settings: parity 'N', 'E', 'O', 'M' or 'S', 5 to 8 data bits, 1 or
/// 2 stop bits.
pub fn init(port: i64, baud: u32, parity: u8, size: u8, stop: u8) -> bool {
    let parity = parity.to_ascii_uppercase();
    if !matches!(parity, b'N' | b'E' | b'O' | b'M' | b'S') || !(5..=8).contains(&size) || !(1..=2).contains(&stop) || baud == 0 {
        return false;
    }
    with(port, |p| sys::init(&p.sys, baud, parity, size, stop).then_some(())).is_some()
}

/// Bytes written.
pub fn send(port: i64, data: &[u8]) -> Option<usize> {
    with(port, |p| sys::send(&p.sys, data))
}

/// Up to `max` bytes that have arrived; `peek` leaves them in the buffer
/// where the system can (otherwise they are read anyway).
pub fn recv(port: i64, max: usize) -> Option<Vec<u8>> {
    with(port, |p| sys::recv(&p.sys, max))
}

pub fn input_count(port: i64) -> Option<usize> {
    with(port, |p| sys::queues(&p.sys).map(|q| q.0))
}

pub fn output_count(port: i64) -> Option<usize> {
    with(port, |p| sys::queues(&p.sys).map(|q| q.1))
}

/// Drops the input and/or output buffer.
pub fn flush(port: i64, input: bool, output: bool) -> bool {
    with(port, |p| sys::flush(&p.sys, input, output).then_some(())).is_some()
}

/// Modem control register: clears and then sets bits (DTR, RTS); the
/// value before the change.
pub fn mcr(port: i64, clear: i32, set: i32) -> Option<i32> {
    with(port, |p| {
        let old = sys::mcr_get(&p.sys).unwrap_or(p.mcr);
        let new = (old & !clear) | set;
        let dtr = (new & MCR_DTR != old & MCR_DTR).then_some(new & MCR_DTR != 0);
        let rts = (new & MCR_RTS != old & MCR_RTS).then_some(new & MCR_RTS != 0);
        if (clear | set) & (MCR_DTR | MCR_RTS) != 0 && !sys::mcr_set(&p.sys, dtr, rts) {
            return None;
        }
        p.mcr = new & (MCR_DTR | MCR_RTS);
        Some(old)
    })
}

/// Modem status register: CTS, DSR, RI, DCD.
pub fn msr(port: i64) -> Option<i32> {
    with(port, |p| sys::msr(&p.sys))
}

/// Line status register.
pub fn lsr(port: i64) -> Option<i32> {
    with(port, |p| sys::lsr(&p.sys))
}

/// Sends a break of some milliseconds.
pub fn send_break(port: i64, millis: u64) -> bool {
    with(port, |p| sys::send_break(&p.sys, millis).then_some(())).is_some()
}

pub fn flow(port: i64) -> Option<Flow> {
    with(port, |p| Some(p.flow))
}

pub fn set_flow(port: i64, flow: Flow) -> bool {
    with(port, |p| {
        if sys::set_flow(&p.sys, flow, p.xon, p.xoff) {
            p.flow = flow;
            Some(())
        } else {
            None
        }
    })
    .is_some()
}

/// The XON and XOFF characters (None keeps one).
pub fn set_flow_chars(port: i64, xon: Option<u8>, xoff: Option<u8>) -> bool {
    with(port, |p| {
        p.xon = xon.unwrap_or(p.xon);
        p.xoff = xoff.unwrap_or(p.xoff);
        sys::set_flow(&p.sys, p.flow, p.xon, p.xoff).then_some(())
    })
    .is_some()
}

pub fn output_state(port: i64) -> Option<OutputState> {
    with(port, |p| sys::output_state(&p.sys))
}

/// Highest number of a serial port of the system.
pub fn last_number() -> i64 {
    (1..=PORT_MAX).rev().find(|&n| sys::exists(&sys::default_name(n))).unwrap_or(0)
}

#[cfg(windows)]
mod sys {
    use super::{Flow, OutputState, LSR_BREAK, LSR_DATA_READY, LSR_FRAMING, LSR_OVERRUN, LSR_PARITY, LSR_TRANS_EMPTY, LSR_TRANS_HOLD_EMPTY};
    use std::ffi::c_void;

    pub struct Handle(*mut c_void);

    #[repr(C)]
    #[derive(Default)]
    struct Dcb {
        length: u32,
        baud: u32,
        bits: u32,
        reserved: u16,
        xon_lim: u16,
        xoff_lim: u16,
        byte_size: u8,
        parity: u8,
        stop_bits: u8,
        xon_char: u8,
        xoff_char: u8,
        error_char: u8,
        eof_char: u8,
        evt_char: u8,
        reserved1: u16,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Timeouts {
        read_interval: u32,
        read_multiplier: u32,
        read_constant: u32,
        write_multiplier: u32,
        write_constant: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ComStat {
        flags: u32,
        in_queue: u32,
        out_queue: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(name: *const u16, access: u32, share: u32, security: *const c_void, disposition: u32, flags: u32, template: *mut c_void) -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn GetCommState(h: *mut c_void, dcb: *mut Dcb) -> i32;
        fn SetCommState(h: *mut c_void, dcb: *const Dcb) -> i32;
        fn SetCommTimeouts(h: *mut c_void, t: *const Timeouts) -> i32;
        fn SetupComm(h: *mut c_void, input: u32, output: u32) -> i32;
        fn ReadFile(h: *mut c_void, buf: *mut u8, len: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
        fn WriteFile(h: *mut c_void, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
        fn ClearCommError(h: *mut c_void, errors: *mut u32, stat: *mut ComStat) -> i32;
        fn PurgeComm(h: *mut c_void, flags: u32) -> i32;
        fn EscapeCommFunction(h: *mut c_void, func: u32) -> i32;
        fn GetCommModemStatus(h: *mut c_void, status: *mut u32) -> i32;
        fn SetCommBreak(h: *mut c_void) -> i32;
        fn ClearCommBreak(h: *mut c_void) -> i32;
        fn QueryDosDeviceW(name: *const u16, target: *mut u16, max: u32) -> u32;
    }

    const INVALID: *mut c_void = -1isize as *mut c_void;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn default_name(port: i64) -> String {
        format!("\\\\.\\COM{port}")
    }

    pub fn exists(name: &str) -> bool {
        let short = name.trim_start_matches("\\\\.\\");
        let mut buf = [0u16; 256];
        unsafe { QueryDosDeviceW(wide(short).as_ptr(), buf.as_mut_ptr(), buf.len() as u32) != 0 }
    }

    pub fn open(name: &str) -> Option<Handle> {
        const GENERIC_RW: u32 = 0x8000_0000 | 0x4000_0000;
        const OPEN_EXISTING: u32 = 3;
        let h = unsafe { CreateFileW(wide(name).as_ptr(), GENERIC_RW, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()) };
        if h == INVALID || h.is_null() {
            return None;
        }
        unsafe {
            SetupComm(h, 4096, 4096);
            // Reading returns at once with what has arrived.
            let t = Timeouts { read_interval: u32::MAX, read_multiplier: 0, read_constant: 0, write_multiplier: 10, write_constant: 5000 };
            SetCommTimeouts(h, &t);
            let mut dcb = Dcb { length: std::mem::size_of::<Dcb>() as u32, ..Dcb::default() };
            if GetCommState(h, &mut dcb) != 0 {
                // Binary, DTR and RTS on, no flow control.
                dcb.bits = 1 | 1 << 4 | 1 << 12;
                SetCommState(h, &dcb);
            }
        }
        Some(Handle(h))
    }

    pub fn close(h: Handle) {
        unsafe {
            PurgeComm(h.0, 0xF);
            CloseHandle(h.0);
        }
    }

    fn state(h: &Handle, f: impl FnOnce(&mut Dcb)) -> bool {
        let mut dcb = Dcb { length: std::mem::size_of::<Dcb>() as u32, ..Dcb::default() };
        unsafe {
            if GetCommState(h.0, &mut dcb) == 0 {
                return false;
            }
            f(&mut dcb);
            SetCommState(h.0, &dcb) != 0
        }
    }

    pub fn init(h: &Handle, baud: u32, parity: u8, size: u8, stop: u8) -> bool {
        state(h, |dcb| {
            dcb.baud = baud;
            dcb.byte_size = size;
            dcb.parity = match parity {
                b'O' => 1,
                b'E' => 2,
                b'M' => 3,
                b'S' => 4,
                _ => 0,
            };
            dcb.stop_bits = if stop == 2 { 2 } else { 0 };
            dcb.bits = (dcb.bits & !2) | if parity == b'N' { 0 } else { 2 } | 1;
        })
    }

    pub fn send(h: &Handle, data: &[u8]) -> Option<usize> {
        let mut written = 0u32;
        let ok = unsafe { WriteFile(h.0, data.as_ptr(), data.len() as u32, &mut written, std::ptr::null_mut()) };
        (ok != 0 || written > 0).then_some(written as usize)
    }

    pub fn recv(h: &Handle, max: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; max];
        let mut read = 0u32;
        if unsafe { ReadFile(h.0, buf.as_mut_ptr(), max as u32, &mut read, std::ptr::null_mut()) } == 0 {
            return None;
        }
        buf.truncate(read as usize);
        Some(buf)
    }

    fn status(h: &Handle) -> Option<(u32, ComStat)> {
        let mut errors = 0u32;
        let mut stat = ComStat::default();
        (unsafe { ClearCommError(h.0, &mut errors, &mut stat) } != 0).then_some((errors, stat))
    }

    pub fn queues(h: &Handle) -> Option<(usize, usize)> {
        status(h).map(|(_, s)| (s.in_queue as usize, s.out_queue as usize))
    }

    pub fn flush(h: &Handle, input: bool, output: bool) -> bool {
        let flags = if input { 0x8 | 0x2 } else { 0 } | if output { 0x4 | 0x1 } else { 0 };
        unsafe { PurgeComm(h.0, flags) != 0 }
    }

    pub fn raw(h: &Handle) -> i64 {
        h.0 as usize as i64
    }

    pub fn flow_set(h: &Handle, bits: i32) -> Option<bool> {
        let (soft, rts, dtr) = (bits & 0x10 != 0, bits & 0x20 != 0, bits & 0x40 != 0);
        // SETXOFF, SETXON, CLRRTS, SETRTS, CLRDTR, SETDTR
        let func = match bits & 0xF {
            b if soft && b & 1 != 0 => 1,
            b if soft && b & 2 != 0 => 2,
            b if !soft && rts && b & 4 != 0 => 4,
            b if !soft && rts && b & 8 != 0 => 3,
            b if !soft && !rts && dtr && b & 4 != 0 => 6,
            b if !soft && !rts && dtr && b & 8 != 0 => 5,
            _ => return None,
        };
        Some(unsafe { EscapeCommFunction(h.0, func) } != 0)
    }

    pub fn error_char(h: &Handle, ch: Option<u8>) -> Option<bool> {
        Some(state(h, |dcb| {
            dcb.bits &= !(1 << 10);
            if let Some(ch) = ch {
                dcb.bits |= 1 << 10;
                dcb.error_char = ch;
            }
        }))
    }

    pub fn mcr_get(_h: &Handle) -> Option<i32> {
        None
    }

    pub fn mcr_set(h: &Handle, dtr: Option<bool>, rts: Option<bool>) -> bool {
        let mut ok = true;
        unsafe {
            if let Some(on) = dtr {
                ok &= EscapeCommFunction(h.0, if on { 5 } else { 6 }) != 0;
            }
            if let Some(on) = rts {
                ok &= EscapeCommFunction(h.0, if on { 3 } else { 4 }) != 0;
            }
        }
        ok
    }

    pub fn msr(h: &Handle) -> Option<i32> {
        let mut status = 0u32;
        (unsafe { GetCommModemStatus(h.0, &mut status) } != 0).then_some((status & 0xF0) as i32)
    }

    pub fn lsr(h: &Handle) -> Option<i32> {
        let (errors, stat) = status(h)?;
        let mut v = 0;
        if stat.in_queue > 0 {
            v |= LSR_DATA_READY;
        }
        if errors & 0x3 != 0 {
            v |= LSR_OVERRUN;
        }
        if errors & 0x4 != 0 {
            v |= LSR_PARITY;
        }
        if errors & 0x8 != 0 {
            v |= LSR_FRAMING;
        }
        if errors & 0x10 != 0 {
            v |= LSR_BREAK;
        }
        if stat.out_queue == 0 {
            v |= LSR_TRANS_HOLD_EMPTY | LSR_TRANS_EMPTY;
        }
        Some(v)
    }

    pub fn send_break(h: &Handle, millis: u64) -> bool {
        unsafe {
            if SetCommBreak(h.0) == 0 {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(millis));
            ClearCommBreak(h.0) != 0
        }
    }

    pub fn set_flow(h: &Handle, flow: Flow, xon: u8, xoff: u8) -> bool {
        state(h, |dcb| {
            let mut bits = dcb.bits & !(1 << 2 | 1 << 3 | 3 << 4 | 1 << 6 | 1 << 8 | 1 << 9 | 3 << 12);
            bits |= if flow.rts_cts { 1 << 2 | 2 << 12 } else { 1 << 12 };
            bits |= if flow.dtr_dsr { 1 << 3 | 2 << 4 } else { 1 << 4 };
            if flow.xon_xoff {
                bits |= 1 << 8 | 1 << 9;
            }
            dcb.bits = bits;
            dcb.xon_char = xon;
            dcb.xoff_char = xoff;
            dcb.xon_lim = 512;
            dcb.xoff_lim = 512;
        })
    }

    pub fn output_state(h: &Handle) -> Option<OutputState> {
        let (_, stat) = status(h)?;
        Some(OutputState { empty: stat.out_queue == 0, xoff: stat.flags & 0x8 != 0, hard: stat.flags & 0x7 != 0 })
    }
}

#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
mod sys {
    use super::{Flow, OutputState, LSR_DATA_READY, LSR_TRANS_EMPTY, LSR_TRANS_HOLD_EMPTY, MCR_DTR, MCR_RTS, MSR_CTS, MSR_DCD, MSR_DSR, MSR_RI};
    use crate::gt::trm::Termios;
    use std::ffi::{c_int, c_ulong, c_void, CString};

    pub struct Handle(c_int);

    extern "C" {
        #[link_name = "open"]
        fn c_open(path: *const std::ffi::c_char, flags: c_int, ...) -> c_int;
        #[link_name = "close"]
        fn c_close(fd: c_int) -> c_int;
        fn read(fd: c_int, buf: *mut c_void, len: usize) -> isize;
        fn write(fd: c_int, buf: *const c_void, len: usize) -> isize;
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
        fn tcgetattr(fd: c_int, termios: *mut Termios) -> c_int;
        fn tcsetattr(fd: c_int, action: c_int, termios: *const Termios) -> c_int;
        fn cfmakeraw(termios: *mut Termios);
        fn cfsetispeed(termios: *mut Termios, speed: Speed) -> c_int;
        fn cfsetospeed(termios: *mut Termios, speed: Speed) -> c_int;
        fn tcflush(fd: c_int, which: c_int) -> c_int;
        fn tcsendbreak(fd: c_int, duration: c_int) -> c_int;
        fn tcflow(fd: c_int, action: c_int) -> c_int;
    }

    #[cfg(target_os = "macos")]
    mod os {
        pub type Flag = u64;
        pub const DEFAULT: &str = "/dev/cuaa";
        pub const O_NONBLOCK: i32 = 0x4;
        pub const O_NOCTTY: i32 = 0x20000;
        pub const CFLAG: usize = 16;
        pub const IFLAG: usize = 0;
        pub const CC: usize = 32;
        pub const VSTART: usize = 12;
        pub const VSTOP: usize = 13;
        pub const CSIZE: Flag = 0x300;
        pub const CSTOPB: Flag = 0x400;
        pub const CREAD: Flag = 0x800;
        pub const PARENB: Flag = 0x1000;
        pub const PARODD: Flag = 0x2000;
        pub const CLOCAL: Flag = 0x8000;
        pub const CRTSCTS: Flag = 0x30000;
        pub const CDTRDSR: Flag = 0x0;
        pub const CMSPAR: Flag = 0;
        pub const IXON: Flag = 0x200;
        pub const IXOFF: Flag = 0x400;
        pub const INPCK: Flag = 0x10;
        pub const FIONREAD: u64 = 0x4004_667f;
        pub const TIOCOUTQ: u64 = 0x4004_7473;
        pub const TIOCMGET: u64 = 0x4004_746a;
        pub const TIOCMBIS: u64 = 0x8004_746c;
        pub const TIOCMBIC: u64 = 0x8004_746b;
        pub const TCIFLUSH: i32 = 1;
        pub const TCOFLUSH: i32 = 2;
        pub const TCIOFLUSH: i32 = 3;
        pub fn speed(baud: u32) -> Option<super::Speed> {
            Some(super::Speed::from(baud))
        }
    }

    #[cfg(not(target_os = "macos"))]
    mod os {
        pub type Flag = u32;
        pub const DEFAULT: &str = "/dev/ttyS";
        pub const O_NONBLOCK: i32 = 0o4000;
        pub const O_NOCTTY: i32 = 0o400;
        pub const CFLAG: usize = 8;
        pub const IFLAG: usize = 0;
        pub const CC: usize = 17;
        pub const VSTART: usize = 8;
        pub const VSTOP: usize = 9;
        pub const CSIZE: Flag = 0o60;
        pub const CSTOPB: Flag = 0o100;
        pub const CREAD: Flag = 0o200;
        pub const PARENB: Flag = 0o400;
        pub const PARODD: Flag = 0o1000;
        pub const CLOCAL: Flag = 0o4000;
        pub const CRTSCTS: Flag = 0o20000000000;
        pub const CDTRDSR: Flag = 0;
        pub const CMSPAR: Flag = 0o10000000000;
        pub const IXON: Flag = 0o2000;
        pub const IXOFF: Flag = 0o10000;
        pub const INPCK: Flag = 0o20;
        pub const FIONREAD: u64 = 0x541B;
        pub const TIOCOUTQ: u64 = 0x5411;
        pub const TIOCMGET: u64 = 0x5415;
        pub const TIOCMBIS: u64 = 0x5416;
        pub const TIOCMBIC: u64 = 0x5417;
        pub const TCIFLUSH: i32 = 0;
        pub const TCOFLUSH: i32 = 1;
        pub const TCIOFLUSH: i32 = 2;
        /// The B* constants of Linux.
        pub fn speed(baud: u32) -> Option<super::Speed> {
            const LOW: [u32; 16] = [0, 50, 75, 110, 134, 150, 200, 300, 600, 1200, 1800, 2400, 4800, 9600, 19200, 38400];
            const HIGH: [u32; 15] = [57600, 115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000, 2000000, 2500000, 3000000, 3500000, 4000000];
            if let Some(i) = LOW.iter().position(|&b| b == baud) {
                return Some(i as super::Speed);
            }
            HIGH.iter().position(|&b| b == baud).map(|i| 0o10001 + i as super::Speed)
        }
    }

    #[cfg(target_os = "macos")]
    type Speed = u64;
    #[cfg(not(target_os = "macos"))]
    type Speed = u32;

    use os::Flag;

    const TIOCM_DTR: c_int = 0x002;
    const TIOCM_RTS: c_int = 0x004;
    const TIOCM_CTS: c_int = 0x020;
    const TIOCM_CAR: c_int = 0x040;
    const TIOCM_RNG: c_int = 0x080;
    const TIOCM_DSR: c_int = 0x100;
    const O_RDWR: c_int = 2;

    pub fn default_name(port: i64) -> String {
        format!("{}{}", os::DEFAULT, port - 1)
    }

    pub fn exists(name: &str) -> bool {
        std::path::Path::new(name).exists()
    }

    pub fn open(name: &str) -> Option<Handle> {
        let path = CString::new(name).ok()?;
        let fd = unsafe { c_open(path.as_ptr(), O_RDWR | os::O_NOCTTY | os::O_NONBLOCK) };
        if fd < 0 {
            return None;
        }
        let h = Handle(fd);
        attrs(&h, |t| {
            unsafe { cfmakeraw(t) };
            let c = flag(&t.0, os::CFLAG) | os::CREAD | os::CLOCAL;
            set_flag(&mut t.0, os::CFLAG, c);
        });
        Some(h)
    }

    pub fn close(h: Handle) {
        unsafe { c_close(h.0) };
    }

    fn flag(t: &[u8], at: usize) -> Flag {
        const N: usize = std::mem::size_of::<Flag>();
        let mut b = [0u8; N];
        b.copy_from_slice(&t[at..at + N]);
        Flag::from_ne_bytes(b)
    }

    fn set_flag(t: &mut [u8], at: usize, v: Flag) {
        let b = v.to_ne_bytes();
        t[at..at + b.len()].copy_from_slice(&b);
    }

    /// Changes the terminal attributes; the buffer is larger than any
    /// `struct termios`.
    fn attrs(h: &Handle, f: impl FnOnce(&mut Termios)) -> bool {
        let mut t = Termios([0u8; 256]);
        unsafe {
            if tcgetattr(h.0, &mut t) != 0 {
                return false;
            }
            f(&mut t);
            tcsetattr(h.0, 0, &t) == 0
        }
    }

    pub fn init(h: &Handle, baud: u32, parity: u8, size: u8, stop: u8) -> bool {
        let Some(speed) = os::speed(baud) else {
            return false;
        };
        attrs(h, |t| {
            unsafe {
                cfsetispeed(t, speed);
                cfsetospeed(t, speed);
            }
            let t = &mut t.0;
            let mut c = flag(t, os::CFLAG) & !(os::CSIZE | os::CSTOPB | os::PARENB | os::PARODD | os::CMSPAR);
            c |= match size {
                5 => 0,
                6 => os::CSIZE / 3,
                7 => os::CSIZE / 3 * 2,
                _ => os::CSIZE,
            };
            if stop == 2 {
                c |= os::CSTOPB;
            }
            c |= match parity {
                b'E' => os::PARENB,
                b'O' => os::PARENB | os::PARODD,
                b'M' => os::PARENB | os::PARODD | os::CMSPAR,
                b'S' => os::PARENB | os::CMSPAR,
                _ => 0,
            };
            set_flag(t, os::CFLAG, c);
            let i = flag(t, os::IFLAG);
            set_flag(t, os::IFLAG, if parity == b'N' { i & !os::INPCK } else { i | os::INPCK });
        })
    }

    pub fn send(h: &Handle, data: &[u8]) -> Option<usize> {
        let start = std::time::Instant::now();
        let mut done = 0;
        while done < data.len() {
            let n = unsafe { write(h.0, data[done..].as_ptr().cast(), data.len() - done) };
            if n > 0 {
                done += n as usize;
            } else if start.elapsed().as_secs() >= 5 {
                break;
            } else {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        Some(done)
    }

    pub fn recv(h: &Handle, max: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; max];
        let n = unsafe { read(h.0, buf.as_mut_ptr().cast(), max) };
        buf.truncate(n.max(0) as usize);
        Some(buf)
    }

    fn ioctl_int(h: &Handle, request: u64) -> Option<c_int> {
        let mut v: c_int = 0;
        (unsafe { ioctl(h.0, request as c_ulong, &mut v as *mut c_int) } == 0).then_some(v)
    }

    pub fn queues(h: &Handle) -> Option<(usize, usize)> {
        Some((ioctl_int(h, os::FIONREAD)? as usize, ioctl_int(h, os::TIOCOUTQ).unwrap_or(0) as usize))
    }

    pub fn flush(h: &Handle, input: bool, output: bool) -> bool {
        let which = match (input, output) {
            (true, true) => os::TCIOFLUSH,
            (true, false) => os::TCIFLUSH,
            (false, true) => os::TCOFLUSH,
            _ => return true,
        };
        unsafe { tcflush(h.0, which) == 0 }
    }

    pub fn raw(h: &Handle) -> i64 {
        i64::from(h.0)
    }

    pub fn flow_set(h: &Handle, bits: i32) -> Option<bool> {
        // TCOOFF, TCOON, TCIOFF, TCION; numbered from 1 on macOS.
        let base = c_int::from(cfg!(target_os = "macos"));
        let mut ok = true;
        for (on, off, first) in [(2, 1, 0), (8, 4, 2)] {
            if bits & on != 0 {
                ok &= unsafe { tcflow(h.0, base + first + 1) } == 0;
            } else if bits & off != 0 {
                ok &= unsafe { tcflow(h.0, base + first) } == 0;
            }
        }
        Some(ok)
    }

    pub fn error_char(_h: &Handle, _ch: Option<u8>) -> Option<bool> {
        None
    }

    pub fn mcr_get(h: &Handle) -> Option<i32> {
        let v = ioctl_int(h, os::TIOCMGET)?;
        Some(if v & TIOCM_DTR != 0 { MCR_DTR } else { 0 } | if v & TIOCM_RTS != 0 { MCR_RTS } else { 0 })
    }

    pub fn mcr_set(h: &Handle, dtr: Option<bool>, rts: Option<bool>) -> bool {
        let mut ok = true;
        for (line, value) in [(TIOCM_DTR, dtr), (TIOCM_RTS, rts)] {
            if let Some(on) = value {
                let request = if on { os::TIOCMBIS } else { os::TIOCMBIC };
                let bits: c_int = line;
                ok &= unsafe { ioctl(h.0, request as c_ulong, &bits as *const c_int) } == 0;
            }
        }
        ok
    }

    pub fn msr(h: &Handle) -> Option<i32> {
        let v = ioctl_int(h, os::TIOCMGET)?;
        let mut r = 0;
        for (line, bit) in [(TIOCM_CTS, MSR_CTS), (TIOCM_DSR, MSR_DSR), (TIOCM_RNG, MSR_RI), (TIOCM_CAR, MSR_DCD)] {
            if v & line != 0 {
                r |= bit;
            }
        }
        Some(r)
    }

    pub fn lsr(h: &Handle) -> Option<i32> {
        let (input, output) = queues(h)?;
        let mut v = 0;
        if input > 0 {
            v |= LSR_DATA_READY;
        }
        if output == 0 {
            v |= LSR_TRANS_HOLD_EMPTY | LSR_TRANS_EMPTY;
        }
        Some(v)
    }

    pub fn send_break(h: &Handle, millis: u64) -> bool {
        // tcsendbreak(0) sends 0.25 to 0.5 seconds; longer breaks repeat it.
        let times = millis.div_ceil(250).max(1);
        (0..times).all(|_| unsafe { tcsendbreak(h.0, 0) } == 0)
    }

    pub fn set_flow(h: &Handle, flow: Flow, xon: u8, xoff: u8) -> bool {
        attrs(h, |t| {
            let t = &mut t.0;
            let mut c = flag(t, os::CFLAG) & !(os::CRTSCTS | os::CDTRDSR);
            if flow.rts_cts {
                c |= os::CRTSCTS;
            }
            if flow.dtr_dsr {
                c |= os::CDTRDSR;
            }
            set_flag(t, os::CFLAG, c);
            let mut i = flag(t, os::IFLAG) & !(os::IXON | os::IXOFF);
            if flow.xon_xoff {
                i |= os::IXON | os::IXOFF;
            }
            set_flag(t, os::IFLAG, i);
            t[os::CC + os::VSTART] = xon;
            t[os::CC + os::VSTOP] = xoff;
        })
    }

    pub fn output_state(h: &Handle) -> Option<OutputState> {
        let (_, output) = queues(h)?;
        Some(OutputState { empty: output == 0, xoff: false, hard: false })
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android", target_os = "macos")))]
mod sys {
    use super::{Flow, OutputState};

    pub struct Handle;

    pub fn default_name(port: i64) -> String {
        format!("/dev/ttyS{}", port - 1)
    }
    pub fn exists(_name: &str) -> bool {
        false
    }
    pub fn open(_name: &str) -> Option<Handle> {
        None
    }
    pub fn close(_h: Handle) {}
    pub fn init(_h: &Handle, _baud: u32, _parity: u8, _size: u8, _stop: u8) -> bool {
        false
    }
    pub fn send(_h: &Handle, _data: &[u8]) -> Option<usize> {
        None
    }
    pub fn recv(_h: &Handle, _max: usize) -> Option<Vec<u8>> {
        None
    }
    pub fn queues(_h: &Handle) -> Option<(usize, usize)> {
        None
    }
    pub fn flush(_h: &Handle, _input: bool, _output: bool) -> bool {
        false
    }
    pub fn mcr_get(_h: &Handle) -> Option<i32> {
        None
    }
    pub fn mcr_set(_h: &Handle, _dtr: Option<bool>, _rts: Option<bool>) -> bool {
        false
    }
    pub fn msr(_h: &Handle) -> Option<i32> {
        None
    }
    pub fn lsr(_h: &Handle) -> Option<i32> {
        None
    }
    pub fn send_break(_h: &Handle, _millis: u64) -> bool {
        false
    }
    pub fn set_flow(_h: &Handle, _flow: Flow, _xon: u8, _xoff: u8) -> bool {
        false
    }
    pub fn output_state(_h: &Handle) -> Option<OutputState> {
        None
    }
    pub fn raw(_h: &Handle) -> i64 {
        -1
    }
    pub fn flow_set(_h: &Handle, _bits: i32) -> Option<bool> {
        None
    }
    pub fn error_char(_h: &Handle, _ch: Option<u8>) -> Option<bool> {
        None
    }
}

/// CRC of CT `COM_CRC()`: bits from the highest of each byte, the
/// polynomial with its highest bit (0x11021 is CRC-16 X.25/CCITT).
pub fn crc(start: u64, data: &[u8], polynomial: u64) -> u64 {
    if polynomial < 2 {
        return start;
    }
    let width = 63 - polynomial.leading_zeros();
    let top = 1u64 << (width - 1);
    let mask = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
    let mut crc = start & mask;
    for &byte in data {
        for i in (0..8).rev() {
            let bit = u64::from(byte >> i & 1);
            let out = crc & top != 0;
            crc = (crc << 1 | bit) & mask;
            if out {
                crc ^= polynomial & mask;
            }
        }
    }
    // The augmentation: as many zero bits as the width.
    for _ in 0..width {
        let out = crc & top != 0;
        crc = (crc << 1) & mask;
        if out {
            crc ^= polynomial & mask;
        }
    }
    crc
}

/// `ZeroInsert()`: a 0 bit after each five 1 bits (HDLC), the last byte
/// filled with 0 bits; the text itself when nothing was inserted.
pub fn zero_insert(data: &[u8]) -> Vec<u8> {
    struct Bits {
        out: Vec<u8>,
        acc: u8,
        n: u32,
    }
    impl Bits {
        fn push(&mut self, bit: u8) {
            self.acc = self.acc << 1 | bit;
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.acc);
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    let mut bits = Bits { out: Vec::with_capacity(data.len() + data.len() / 5 + 1), acc: 0, n: 0 };
    let (mut ones, mut inserted) = (0, false);
    for &byte in data {
        for i in (0..8).rev() {
            let bit = byte >> i & 1;
            bits.push(bit);
            if bit == 1 {
                ones += 1;
                if ones == 5 {
                    bits.push(0);
                    ones = 0;
                    inserted = true;
                }
            } else {
                ones = 0;
            }
        }
    }
    if !inserted {
        return data.to_vec();
    }
    while bits.n != 0 {
        bits.push(0);
    }
    bits.out
}

/// `ZeroRemove()`: drops the 0 bit after each five 1 bits; an empty
/// result when a 1 follows them (not CCITT). Bits of an incomplete last
/// byte are dropped.
pub fn zero_remove(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let (mut acc, mut nbits, mut ones) = (0u8, 0, 0);
    for &byte in data {
        for i in (0..8).rev() {
            let bit = byte >> i & 1;
            if ones == 5 {
                if bit == 1 {
                    return Vec::new();
                }
                ones = 0;
                continue;
            }
            ones = if bit == 1 { ones + 1 } else { 0 };
            acc = acc << 1 | bit;
            nbits += 1;
            if nbits == 8 {
                out.push(acc);
                acc = 0;
                nbits = 0;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_known() {
        // CRC-16/XMODEM of "123456789" is 0x31C3.
        assert_eq!(crc(0, b"123456789", 0x11021), 0x31C3);
        // The CRC appended gives 0.
        let mut block = b"hello".to_vec();
        let c = crc(0, &block, 0x11021) as u16;
        block.extend_from_slice(&c.to_be_bytes());
        assert_eq!(crc(0, &block, 0x11021), 0);
    }

    #[test]
    fn zero_stuffing() {
        assert_eq!(zero_insert(b"AB"), b"AB");
        let data = [0xFFu8, 0x7E, 0x00, 0xF8];
        let stuffed = zero_insert(&data);
        assert_ne!(stuffed, data);
        assert_eq!(stuffed.len(), data.len() + 1);
        assert_eq!(zero_remove(&stuffed), data);
        assert_eq!(zero_remove(&[0xFC]), Vec::<u8>::new());
    }

    #[test]
    fn closed_ports() {
        assert!(!is_open(3));
        assert!(send(3, b"x").is_none());
        assert!(!close(3));
        assert!(!open(0));
        set_device_name(5, "/dev/null-port");
        assert_eq!(device_name(5), "/dev/null-port");
        set_device_name(5, "");
        assert_ne!(device_name(5), "/dev/null-port");
    }
}
