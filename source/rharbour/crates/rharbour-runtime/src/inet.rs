//! Sockets of the `hb_inet*()` functions of Harbour: TCP clients and
//! servers and UDP, with a timeout in milliseconds per socket (-1 waits
//! for ever). A socket is a number (Harbour: a pointer) that stays valid
//! after `hb_inetClose()`.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

/// `HB_INET_ERR_*`.
pub const ERR_OK: i64 = 0;
pub const ERR_TIMEOUT: i64 = -1;
pub const ERR_CLOSEDCONN: i64 = -2;
pub const ERR_BUFFOVERRUN: i64 = -3;
pub const ERR_CLOSEDSOCKET: i64 = -4;
/// Error of a name that cannot be resolved (rHarbour).
pub const ERR_WRONGADDR: i64 = -5;

/// An encrypted connection over a TCP stream (see `tls`).
pub trait Secure: Read + Write {
    fn tcp(&self) -> &TcpStream;
}

enum Conn {
    Closed,
    Tcp(TcpStream),
    Secure(Box<dyn Secure>),
    Listen(TcpListener),
    Udp(UdpSocket),
}

pub struct Socket {
    conn: Conn,
    /// Bytes read ahead (by `hb_inetRecvLine()`) and not yet taken.
    ahead: VecDeque<u8>,
    pub error: i64,
    /// Text of the last error of the system.
    pub error_text: String,
    pub count: i64,
    pub timeout: i64,
    pub time_limit: i64,
    remote: Option<SocketAddr>,
}

impl Socket {
    fn new(timeout: i64) -> Socket {
        Socket {
            conn: Conn::Closed,
            ahead: VecDeque::new(),
            error: ERR_OK,
            error_text: String::new(),
            count: 0,
            timeout,
            time_limit: -1,
            remote: None,
        }
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.conn, Conn::Closed)
    }

    fn tcp(&self) -> Option<&TcpStream> {
        match &self.conn {
            Conn::Tcp(s) => Some(s),
            Conn::Secure(s) => Some(s.tcp()),
            _ => None,
        }
    }

    fn duration(ms: i64) -> Option<Duration> {
        (ms >= 0).then(|| Duration::from_millis(ms.max(1) as u64))
    }

    fn set_error(&mut self, e: &io::Error) {
        self.error = match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => ERR_TIMEOUT,
            _ => i64::from(e.raw_os_error().unwrap_or(-1000)),
        };
        self.error_text = e.to_string();
    }

    /// Reads what arrives within the timeout: Ok(0) when the other side
    /// closed the connection.
    fn read_some(&mut self, buf: &mut [u8], timeout: i64) -> io::Result<usize> {
        if !self.ahead.is_empty() {
            let n = buf.len().min(self.ahead.len());
            for (i, b) in self.ahead.drain(..n).enumerate() {
                buf[i] = b;
            }
            return Ok(n);
        }
        let d = Self::duration(timeout);
        match &mut self.conn {
            Conn::Tcp(s) => {
                s.set_read_timeout(d)?;
                s.read(buf)
            }
            Conn::Secure(s) => {
                s.tcp().set_read_timeout(d)?;
                s.read(buf)
            }
            Conn::Udp(s) => {
                s.set_read_timeout(d)?;
                s.recv(buf)
            }
            _ => Err(io::Error::new(io::ErrorKind::NotConnected, "not connected")),
        }
    }

    fn write_some(&mut self, buf: &[u8]) -> io::Result<usize> {
        let d = Self::duration(self.timeout);
        match &mut self.conn {
            Conn::Tcp(s) => {
                s.set_write_timeout(d)?;
                s.write(buf)
            }
            Conn::Secure(s) => {
                s.tcp().set_write_timeout(d)?;
                let n = s.write(buf)?;
                s.flush()?;
                Ok(n)
            }
            Conn::Udp(s) => s.send(buf),
            _ => Err(io::Error::new(io::ErrorKind::NotConnected, "not connected")),
        }
    }
}

#[derive(Default)]
struct Table {
    next: i64,
    sockets: HashMap<i64, Socket>,
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::new(Table::default());
}

fn insert(socket: Socket) -> i64 {
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        t.next += 1;
        let id = t.next;
        t.sockets.insert(id, socket);
        id
    })
}

/// Runs `f` on a socket; None when the number is no socket.
pub fn with<T>(id: i64, f: impl FnOnce(&mut Socket) -> T) -> Option<T> {
    TABLE.with(|t| t.borrow_mut().sockets.get_mut(&id).map(f))
}

pub fn is_socket(id: i64) -> bool {
    TABLE.with(|t| t.borrow().sockets.contains_key(&id))
}

/// `hb_inetCreate()`: a socket without a connection.
pub fn create(timeout: i64) -> i64 {
    insert(Socket::new(timeout))
}

/// `hb_inetClose()`: 0, or -1 when it was closed already.
pub fn close(id: i64) -> Option<i64> {
    with(id, |s| {
        if !s.is_open() {
            s.error = ERR_CLOSEDSOCKET;
            return -1;
        }
        if let Some(t) = s.tcp() {
            let _ = t.shutdown(Shutdown::Both);
        }
        s.conn = Conn::Closed;
        s.ahead.clear();
        0
    })
}

/// The descriptor of the system, -1 when closed.
pub fn fd(id: i64) -> Option<i64> {
    with(id, |s| {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            match &s.conn {
                Conn::Tcp(t) => i64::from(t.as_raw_fd()),
                Conn::Secure(t) => i64::from(t.tcp().as_raw_fd()),
                Conn::Listen(l) => i64::from(l.as_raw_fd()),
                Conn::Udp(u) => i64::from(u.as_raw_fd()),
                Conn::Closed => -1,
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawSocket;
            match &s.conn {
                Conn::Tcp(t) => t.as_raw_socket() as i64,
                Conn::Secure(t) => t.tcp().as_raw_socket() as i64,
                Conn::Listen(l) => l.as_raw_socket() as i64,
                Conn::Udp(u) => u.as_raw_socket() as i64,
                Conn::Closed => -1,
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            if s.is_open() {
                0
            } else {
                -1
            }
        }
    })
}

/// The remote address and port (a server: its own).
pub fn remote(id: i64) -> Option<Option<SocketAddr>> {
    with(id, |s| s.remote)
}

/// IPv4 addresses of a host name.
pub fn hosts(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(addrs) = (name, 0).to_socket_addrs() {
        for a in addrs {
            if let IpAddr::V4(ip) = a.ip() {
                let s = ip.to_string();
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    out
}

fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs()?.filter(SocketAddr::is_ipv4).collect();
    if addrs.is_empty() {
        Err(io::Error::new(io::ErrorKind::NotFound, "host not found"))
    } else {
        Ok(addrs)
    }
}

/// `hb_inetConnect()`: into a given socket or a new one; the socket is
/// returned also when the connection failed (`hb_inetErrorCode()`).
pub fn connect(host: &str, port: u16, into: Option<i64>, resolve_name: bool) -> i64 {
    let id = into.filter(|&i| is_socket(i)).unwrap_or_else(|| create(-1));
    let timeout = with(id, |s| {
        s.conn = Conn::Closed;
        s.ahead.clear();
        s.timeout
    })
    .unwrap_or(-1);
    let addrs = if resolve_name {
        resolve(host, port)
    } else {
        host.parse::<Ipv4Addr>()
            .map(|ip| vec![SocketAddr::new(IpAddr::V4(ip), port)])
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "wrong address"))
    };
    let resolved = addrs.is_ok();
    let result = addrs.and_then(|addrs| {
        let mut last = io::Error::new(io::ErrorKind::NotFound, "host not found");
        for a in addrs {
            let r = match Socket::duration(timeout) {
                Some(d) => TcpStream::connect_timeout(&a, d),
                None => TcpStream::connect(a),
            };
            match r {
                Ok(s) => return Ok((s, a)),
                Err(e) => last = e,
            }
        }
        Err(last)
    });
    with(id, |s| match result {
        Ok((stream, addr)) => {
            let _ = stream.set_nodelay(true);
            s.conn = Conn::Tcp(stream);
            s.remote = Some(addr);
            s.error = ERR_OK;
        }
        Err(e) => {
            s.set_error(&e);
            if !resolved {
                s.error = ERR_WRONGADDR;
            }
        }
    });
    id
}

/// `hb_inetServer()`: a listening socket.
pub fn server(port: u16, into: Option<i64>, address: Option<&str>, _backlog: i64) -> i64 {
    let id = into.filter(|&i| is_socket(i)).unwrap_or_else(|| create(-1));
    let ip: IpAddr = address.and_then(|a| a.parse().ok()).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let addr = SocketAddr::new(ip, port);
    let result = TcpListener::bind(addr);
    with(id, |s| {
        s.conn = Conn::Closed;
        match result {
            Ok(l) => {
                s.remote = l.local_addr().ok();
                s.conn = Conn::Listen(l);
                s.error = ERR_OK;
            }
            Err(e) => s.set_error(&e),
        }
    });
    id
}

/// `hb_inetAccept()`: the socket of a new connection, None after the
/// timeout or an error.
pub fn accept(id: i64) -> Option<i64> {
    let accepted = with(id, |s| {
        let Conn::Listen(l) = &s.conn else {
            s.error = ERR_CLOSEDSOCKET;
            return None;
        };
        let result = if s.timeout < 0 {
            let _ = l.set_nonblocking(false);
            l.accept()
        } else {
            let _ = l.set_nonblocking(true);
            let start = std::time::Instant::now();
            loop {
                match l.accept() {
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock && start.elapsed().as_millis() < s.timeout as u128 => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    other => break other,
                }
            }
        };
        match result {
            Ok((stream, addr)) => {
                let _ = stream.set_nonblocking(false);
                s.error = ERR_OK;
                Some((stream, addr, s.timeout))
            }
            Err(e) => {
                s.set_error(&e);
                None
            }
        }
    })??;
    let (stream, addr, _timeout) = accepted;
    let mut socket = Socket::new(-1);
    socket.conn = Conn::Tcp(stream);
    socket.remote = Some(addr);
    Some(insert(socket))
}

/// `hb_inetDGramBind()` and `hb_inetDGram()`: an UDP socket.
pub fn dgram(port: Option<u16>, address: Option<&str>, broadcast: bool, multicast: Option<&str>) -> i64 {
    let ip: IpAddr = address.and_then(|a| a.parse().ok()).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let result = UdpSocket::bind(SocketAddr::new(ip, port.unwrap_or(0))).and_then(|u| {
        if broadcast {
            u.set_broadcast(true)?;
        }
        if let Some(group) = multicast.and_then(|m| m.parse::<Ipv4Addr>().ok()) {
            u.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)?;
        }
        Ok(u)
    });
    let mut socket = Socket::new(-1);
    match result {
        Ok(u) => {
            socket.remote = u.local_addr().ok();
            socket.conn = Conn::Udp(u);
        }
        Err(e) => socket.set_error(&e),
    }
    insert(socket)
}

/// `hb_inetDGramSend()`: bytes sent or -1.
pub fn dgram_send(id: i64, host: &str, port: u16, data: &[u8]) -> Option<i64> {
    with(id, |s| {
        let Conn::Udp(u) = &s.conn else {
            s.error = ERR_CLOSEDSOCKET;
            return -1;
        };
        let r = resolve(host, port).and_then(|a| u.send_to(data, a[0]));
        match r {
            Ok(n) => {
                s.error = ERR_OK;
                s.count = n as i64;
                n as i64
            }
            Err(e) => {
                s.set_error(&e);
                -1
            }
        }
    })
}

/// `hb_inetDGramRecv()`: a datagram of at most `max` bytes; the sender
/// becomes the remote address.
pub fn dgram_recv(id: i64, max: usize) -> Option<Result<Vec<u8>, ()>> {
    with(id, |s| {
        let Conn::Udp(u) = &s.conn else {
            s.error = ERR_CLOSEDSOCKET;
            return Err(());
        };
        let _ = u.set_read_timeout(Socket::duration(s.timeout));
        let mut buf = vec![0u8; max];
        match u.recv_from(&mut buf) {
            Ok((n, from)) => {
                buf.truncate(n);
                s.remote = Some(from);
                s.error = ERR_OK;
                s.count = n as i64;
                Ok(buf)
            }
            Err(e) => {
                s.set_error(&e);
                Err(())
            }
        }
    })
}

/// `hb_inetRecv()` (`all` false: what arrives first) and
/// `hb_inetRecvAll()`: the bytes, or the error result -1 (0: closed).
pub fn recv(id: i64, max: usize, all: bool) -> Option<Result<Vec<u8>, i64>> {
    with(id, |s| {
        if !s.is_open() {
            s.error = ERR_CLOSEDSOCKET;
            return Err(-1);
        }
        s.error = ERR_OK;
        let mut out = vec![0u8; max];
        let mut got = 0;
        let mut last = 1i64;
        while got < max {
            let timeout = if got > 0 && !all { 0 } else { s.timeout };
            match s.read_some(&mut out[got..], timeout) {
                Ok(0) => {
                    last = 0;
                    break;
                }
                Ok(n) => {
                    got += n;
                    if !all {
                        break;
                    }
                }
                Err(e) => {
                    s.set_error(&e);
                    last = -1;
                    break;
                }
            }
        }
        s.count = got as i64;
        if last == 0 {
            s.error = ERR_CLOSEDCONN;
        }
        out.truncate(got);
        if got > 0 || max == 0 {
            Ok(out)
        } else {
            Err(last)
        }
    })
}

/// `hb_inetRecvLine()`/`hb_inetRecvEndBlock()`: the bytes before the
/// first of the endings (without it) and the count with it, or an empty
/// text and -1 (error, buffer overrun with `max`) or 0 (closed).
pub fn recv_until(id: i64, endings: &[Vec<u8>], max: usize) -> Option<(Vec<u8>, i64)> {
    with(id, |s| {
        if !s.is_open() {
            s.error = ERR_CLOSEDSOCKET;
            return (Vec::new(), -1);
        }
        s.error = ERR_OK;
        let mut line = Vec::new();
        let mut chunk = [0u8; 512];
        loop {
            // The bytes read ahead first.
            while let Some(b) = s.ahead.pop_front() {
                line.push(b);
                if let Some(e) = endings.iter().find(|e| !e.is_empty() && line.ends_with(e)) {
                    let n = line.len();
                    line.truncate(n - e.len());
                    s.count = n as i64;
                    return (line, n as i64);
                }
                if max > 0 && line.len() >= max {
                    s.error = ERR_BUFFOVERRUN;
                    return (Vec::new(), -1);
                }
            }
            let timeout = s.timeout;
            match s.read_some(&mut chunk, timeout) {
                Ok(0) => {
                    s.error = ERR_CLOSEDCONN;
                    return (Vec::new(), 0);
                }
                Ok(n) => s.ahead.extend(&chunk[..n]),
                Err(e) => {
                    s.set_error(&e);
                    // What arrived stays for the next call.
                    let mut rest: VecDeque<u8> = line.into_iter().collect();
                    rest.extend(s.ahead.drain(..));
                    s.ahead = rest;
                    return (Vec::new(), -1);
                }
            }
        }
    })
}

/// `hb_inetDataReady()`: 1 when something can be read, 0 after the
/// timeout, -1 on an error.
pub fn data_ready(id: i64, timeout: i64) -> Option<i64> {
    with(id, |s| {
        if !s.is_open() {
            s.error = ERR_CLOSEDSOCKET;
            return -1;
        }
        s.error = ERR_OK;
        if !s.ahead.is_empty() {
            return 1;
        }
        let mut b = [0u8; 1];
        match s.read_some(&mut b, timeout.max(0)) {
            Ok(1) => {
                s.ahead.push_back(b[0]);
                1
            }
            // Closed by the other side: reading tells it at once.
            Ok(_) => 1,
            Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => 0,
            Err(e) => {
                s.set_error(&e);
                -1
            }
        }
    })
}

/// `hb_inetSend()` (`all` false: one write) and `hb_inetSendAll()`.
pub fn send(id: i64, data: &[u8], all: bool) -> Option<i64> {
    with(id, |s| {
        if !s.is_open() {
            s.error = ERR_CLOSEDSOCKET;
            return -1;
        }
        s.error = ERR_OK;
        let mut sent = 0;
        let mut last = 0i64;
        while sent < data.len() {
            match s.write_some(&data[sent..]) {
                Ok(0) => {
                    last = 0;
                    break;
                }
                Ok(n) => {
                    sent += n;
                    if !all {
                        break;
                    }
                }
                Err(e) => {
                    s.set_error(&e);
                    last = -1;
                    break;
                }
            }
        }
        s.count = sent as i64;
        if sent > 0 || data.is_empty() {
            sent as i64
        } else {
            last
        }
    })
}

/// Starts an encrypted connection over the TCP connection of a socket.
pub fn secure(id: i64, wrap: impl FnOnce(TcpStream) -> io::Result<Box<dyn Secure>>) -> Option<bool> {
    with(id, |s| {
        let Conn::Tcp(stream) = std::mem::replace(&mut s.conn, Conn::Closed) else {
            s.error = ERR_CLOSEDSOCKET;
            return false;
        };
        let _ = stream.set_read_timeout(Socket::duration(if s.timeout < 0 { 30000 } else { s.timeout }));
        match wrap(stream) {
            Ok(secure) => {
                s.conn = Conn::Secure(secure);
                s.error = ERR_OK;
                true
            }
            Err(e) => {
                s.set_error(&e);
                false
            }
        }
    })
}

pub fn is_secure(id: i64) -> bool {
    with(id, |s| matches!(s.conn, Conn::Secure(_))).unwrap_or(false)
}

/// Send or receive buffer size of the system (`SO_SNDBUF`, `SO_RCVBUF`),
/// changed when `value` is given; -1 when it cannot be read.
pub fn buffer_size(id: i64, send: bool, value: Option<i64>) -> Option<i64> {
    with(id, |s| match &s.conn {
        Conn::Closed => {
            s.error = ERR_CLOSEDSOCKET;
            -1
        }
        conn => sockopt::size(conn_fd(conn), send, value),
    })
}

#[cfg(unix)]
fn conn_fd(conn: &Conn) -> i64 {
    use std::os::unix::io::AsRawFd;
    i64::from(match conn {
        Conn::Tcp(t) => t.as_raw_fd(),
        Conn::Secure(t) => t.tcp().as_raw_fd(),
        Conn::Listen(l) => l.as_raw_fd(),
        Conn::Udp(u) => u.as_raw_fd(),
        Conn::Closed => -1,
    })
}

#[cfg(windows)]
fn conn_fd(conn: &Conn) -> i64 {
    use std::os::windows::io::AsRawSocket;
    match conn {
        Conn::Tcp(t) => t.as_raw_socket() as i64,
        Conn::Secure(t) => t.tcp().as_raw_socket() as i64,
        Conn::Listen(l) => l.as_raw_socket() as i64,
        Conn::Udp(u) => u.as_raw_socket() as i64,
        Conn::Closed => -1,
    }
}

#[cfg(not(any(unix, windows)))]
fn conn_fd(_conn: &Conn) -> i64 {
    -1
}

#[cfg(unix)]
mod sockopt {
    use std::ffi::{c_int, c_void};

    #[cfg(any(target_os = "linux", target_os = "android"))]
    const SOL_SOCKET: c_int = 1;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const SO_SNDBUF: c_int = 7;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const SO_RCVBUF: c_int = 8;
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    const SOL_SOCKET: c_int = 0xFFFF;
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    const SO_SNDBUF: c_int = 0x1001;
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    const SO_RCVBUF: c_int = 0x1002;

    extern "C" {
        fn getsockopt(fd: c_int, level: c_int, name: c_int, value: *mut c_void, len: *mut u32) -> c_int;
        fn setsockopt(fd: c_int, level: c_int, name: c_int, value: *const c_void, len: u32) -> c_int;
    }

    pub fn size(fd: i64, send: bool, value: Option<i64>) -> i64 {
        let name = if send { SO_SNDBUF } else { SO_RCVBUF };
        let fd = fd as c_int;
        unsafe {
            if let Some(v) = value {
                let v = v as c_int;
                if setsockopt(fd, SOL_SOCKET, name, (&v as *const c_int).cast(), 4) != 0 {
                    return -1;
                }
            }
            let mut v: c_int = 0;
            let mut len = 4u32;
            if getsockopt(fd, SOL_SOCKET, name, (&mut v as *mut c_int).cast(), &mut len) != 0 {
                return -1;
            }
            i64::from(v)
        }
    }
}

#[cfg(windows)]
mod sockopt {
    use std::ffi::c_void;

    #[link(name = "ws2_32")]
    extern "system" {
        fn getsockopt(s: usize, level: i32, name: i32, value: *mut c_void, len: *mut i32) -> i32;
        fn setsockopt(s: usize, level: i32, name: i32, value: *const c_void, len: i32) -> i32;
    }

    pub fn size(fd: i64, send: bool, value: Option<i64>) -> i64 {
        let name = if send { 0x1001 } else { 0x1002 };
        let s = fd as usize;
        unsafe {
            if let Some(v) = value {
                let v = v as i32;
                if setsockopt(s, 0xFFFF, name, (&v as *const i32).cast(), 4) != 0 {
                    return -1;
                }
            }
            let mut v: i32 = 0;
            let mut len = 4i32;
            if getsockopt(s, 0xFFFF, name, (&mut v as *mut i32).cast(), &mut len) != 0 {
                return -1;
            }
            i64::from(v)
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod sockopt {
    pub fn size(_fd: i64, _send: bool, _value: Option<i64>) -> i64 {
        -1
    }
}

/// Text of an error code of a socket.
pub fn error_text(id: i64) -> Option<String> {
    with(id, |s| match s.error {
        ERR_OK => String::new(),
        ERR_TIMEOUT => "Timeout".to_string(),
        ERR_CLOSEDCONN => "Connection closed".to_string(),
        ERR_CLOSEDSOCKET => "Closed socket".to_string(),
        ERR_BUFFOVERRUN => "Buffer overrun".to_string(),
        ERR_WRONGADDR => "Wrong address".to_string(),
        _ => s.error_text.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_echo() {
        let server_id = server(0, None, Some("127.0.0.1"), 10);
        let port = remote(server_id).unwrap().unwrap().port();
        let client = connect("127.0.0.1", port, None, true);
        assert_eq!(with(client, |s| s.error), Some(ERR_OK));
        with(server_id, |s| s.timeout = 2000);
        let peer = accept(server_id).expect("accepted");
        assert_eq!(send(client, b"HELLO\r\nWORLD|END", true), Some(16));
        assert_eq!(recv_until(peer, &[b"\r\n".to_vec()], 0), Some((b"HELLO".to_vec(), 7)));
        assert_eq!(recv_until(peer, &[b"|END".to_vec(), b"x".to_vec()], 0), Some((b"WORLD".to_vec(), 9)));
        with(peer, |s| s.timeout = 50);
        assert_eq!(data_ready(peer, 10), Some(0));
        assert_eq!(recv(peer, 10, false).map(|r| r.is_err()), Some(true));
        assert_eq!(with(peer, |s| s.error), Some(ERR_TIMEOUT));
        send(peer, b"abc", true);
        assert_eq!(recv(client, 3, true), Some(Ok(b"abc".to_vec())));
        close(client);
        assert_eq!(close(client), Some(-1));
        assert_eq!(recv(peer, 10, false), Some(Err(0)));
        assert_eq!(with(peer, |s| s.error), Some(ERR_CLOSEDCONN));
    }

    #[test]
    fn wrong_host() {
        let id = connect("no.such.host.invalid", 80, None, true);
        assert_eq!(with(id, |s| s.error), Some(ERR_WRONGADDR));
        assert_eq!(hosts("127.0.0.1"), vec!["127.0.0.1".to_string()]);
    }
}
