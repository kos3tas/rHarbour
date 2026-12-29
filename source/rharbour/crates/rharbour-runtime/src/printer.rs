//! The printer of SET PRINTER and SET DEVICE TO PRINTER (`source/vm/set.c`
//! and `source/rtl/console.c` of xHarbour): a file, a pipe to a command
//! on Unix ("|lpr"), or a Windows printer that gets the output as one raw
//! print job when it is closed.

use std::io::Write;

/// Name of the default printer device.
pub const DEFAULT_NAME: &str = if cfg!(unix) { "|lpr" } else { "PRN" };

enum Target {
    File(std::fs::File),
    #[cfg(unix)]
    Pipe(std::process::Child),
    /// Output collected for a Windows printer.
    #[cfg_attr(not(windows), allow(dead_code))]
    Spool {
        printer: String,
        data: Vec<u8>,
    },
}

impl Target {
    fn write(&mut self, bytes: &[u8]) {
        match self {
            Target::File(f) => {
                let _ = f.write_all(bytes);
            }
            #[cfg(unix)]
            Target::Pipe(child) => {
                if let Some(stdin) = child.stdin.as_mut() {
                    let _ = stdin.write_all(bytes);
                }
            }
            Target::Spool { data, .. } => data.extend_from_slice(bytes),
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        match self {
            Target::File(_) => {}
            #[cfg(unix)]
            Target::Pipe(child) => {
                drop(child.stdin.take());
                let _ = child.wait();
            }
            Target::Spool { printer, data } => {
                if !data.is_empty() {
                    spool::print_raw(printer, data);
                }
            }
        }
    }
}

/// State of the printer: the open device and the print head position
/// (`PRow()`, `PCol()`).
#[derive(Default)]
pub struct Printer {
    target: Option<Target>,
    /// SET PRINTER TO was not given: the default device opens with SET
    /// PRINTER ON or SET DEVICE TO PRINTER and closes again.
    pub not_default: bool,
    pub row: u16,
    pub col: u16,
}

impl std::fmt::Debug for Printer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Printer")
            .field("open", &self.target.is_some())
            .field("row", &self.row)
            .field("col", &self.col)
            .finish()
    }
}

impl Printer {
    pub fn is_open(&self) -> bool {
        self.target.is_some()
    }

    /// Closes the device; a Windows printer prints the job.
    pub fn close(&mut self) {
        self.target = None;
    }

    /// Writes bytes and moves the column (`hb_fsWrite` and `s_uiPCol`).
    pub fn write(&mut self, bytes: &[u8]) {
        if let Some(t) = &mut self.target {
            t.write(bytes);
            self.col = self.col.wrapping_add(bytes.len() as u16);
        }
    }

    /// Writes bytes without moving the column.
    pub fn write_raw(&mut self, bytes: &[u8]) {
        if let Some(t) = &mut self.target {
            t.write(bytes);
        }
    }

    /// Opens a device (`open_handle()`): "|command" on Unix, a Windows
    /// printer by name ("PRN" is the default printer), otherwise a file,
    /// ".prn" by default, created or with `append` added to.
    pub fn open(&mut self, name: &str, append: bool) -> std::io::Result<()> {
        self.target = None;
        self.target = Some(open_target(name, append)?);
        Ok(())
    }
}

fn open_target(name: &str, append: bool) -> std::io::Result<Target> {
    #[cfg(unix)]
    if let Some(command) = name.strip_prefix('|') {
        let child = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(command)
            .stdin(std::process::Stdio::piped())
            .spawn()?;
        return Ok(Target::Pipe(child));
    }
    #[cfg(windows)]
    {
        let printer = if name.eq_ignore_ascii_case("prn") {
            spool::default_printer().unwrap_or_else(|| "lpt1".to_string())
        } else {
            name.to_string()
        };
        if spool::exists(&printer) {
            return Ok(Target::Spool {
                printer,
                data: Vec::new(),
            });
        }
        if is_legacy_device(&printer) {
            let file = std::fs::OpenOptions::new().write(true).open(&printer)?;
            return Ok(Target::File(file));
        }
    }
    let mut path = name.to_string();
    if std::path::Path::new(&path).extension().is_none() && !is_legacy_device(&path) {
        path.push_str(".prn");
    }
    if append {
        if let Ok(file) = std::fs::OpenOptions::new().append(true).open(&path) {
            return Ok(Target::File(file));
        }
    }
    Ok(Target::File(std::fs::File::create(&path)?))
}

/// DOS device names that are opened, not created.
fn is_legacy_device(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    let upper = upper.trim_end_matches(':');
    matches!(upper, "PRN" | "AUX" | "NUL" | "CON")
        || ((upper.starts_with("LPT") || upper.starts_with("COM"))
            && upper.len() == 4
            && upper.as_bytes()[3].is_ascii_digit())
}

/// What Windows knows about a printer.
pub struct Details {
    pub name: String,
    pub port: String,
    pub driver: String,
    pub share: String,
    pub local: bool,
    /// `PRINTER_STATUS_*`, 0 when it is ready.
    pub status: u32,
}

#[cfg(windows)]
mod spool {
    use std::ffi::c_void;
    use super::Details;

    #[repr(C)]
    struct DocInfo1 {
        doc_name: *const u16,
        output_file: *const u16,
        datatype: *const u16,
    }

    #[link(name = "winspool")]
    extern "system" {
        fn GetDefaultPrinterW(buffer: *mut u16, size: *mut u32) -> i32;
        fn OpenPrinterW(name: *const u16, handle: *mut *mut c_void, defaults: *const c_void) -> i32;
        fn ClosePrinter(handle: *mut c_void) -> i32;
        fn StartDocPrinterW(handle: *mut c_void, level: u32, info: *const DocInfo1) -> u32;
        fn EndDocPrinter(handle: *mut c_void) -> i32;
        fn StartPagePrinter(handle: *mut c_void) -> i32;
        fn EndPagePrinter(handle: *mut c_void) -> i32;
        fn WritePrinter(handle: *mut c_void, buf: *const c_void, count: u32, written: *mut u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn default_printer() -> Option<String> {
        let mut size: u32 = 0;
        unsafe { GetDefaultPrinterW(std::ptr::null_mut(), &mut size) };
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u16; size as usize];
        if unsafe { GetDefaultPrinterW(buf.as_mut_ptr(), &mut size) } == 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    fn open(name: &str) -> Option<*mut c_void> {
        let name = wide(name);
        let mut handle = std::ptr::null_mut();
        let ok = unsafe { OpenPrinterW(name.as_ptr(), &mut handle, std::ptr::null()) };
        (ok != 0 && !handle.is_null()).then_some(handle)
    }

    pub fn exists(name: &str) -> bool {
        match open(name) {
            Some(h) => {
                unsafe { ClosePrinter(h) };
                true
            }
            None => false,
        }
    }

    /// Sends the bytes as one raw job (`hb_PrintFileRaw()`).
    pub fn print_raw(name: &str, data: &[u8]) {
        let _ = print_job(name, "rHarbour", data);
    }

    /// One raw job: 1, or the error codes of Harbour's win_PrintFileRaw():
    /// -2 no printer, -3 no document, -4 no page, -7 a failed write.
    pub fn print_job(name: &str, doc_name: &str, data: &[u8]) -> i64 {
        let Some(handle) = open(name) else {
            return -2;
        };
        let doc = wide(doc_name);
        let raw = wide("RAW");
        let info = DocInfo1 {
            doc_name: doc.as_ptr(),
            output_file: std::ptr::null(),
            datatype: raw.as_ptr(),
        };
        let mut result = -3;
        unsafe {
            if StartDocPrinterW(handle, 1, &info) != 0 {
                result = -4;
                if StartPagePrinter(handle) != 0 {
                    result = 1;
                    let mut done = 0;
                    while done < data.len() {
                        let mut written = 0u32;
                        let chunk = &data[done..];
                        let ok = WritePrinter(handle, chunk.as_ptr().cast(), chunk.len().min(u32::MAX as usize) as u32, &mut written);
                        if ok == 0 || written == 0 {
                            result = if ok == 0 { -7 } else { -8 };
                            break;
                        }
                        done += written as usize;
                    }
                    EndPagePrinter(handle);
                }
                EndDocPrinter(handle);
            }
            ClosePrinter(handle);
        }
        result
    }

    #[repr(C)]
    struct PrinterInfo5 {
        printer_name: *const u16,
        port_name: *const u16,
        attributes: u32,
        device_timeout: u32,
        retry_timeout: u32,
    }

    #[link(name = "winspool")]
    extern "system" {
        fn EnumPrintersW(flags: u32, name: *const u16, level: u32, buf: *mut u8, size: u32, needed: *mut u32, returned: *mut u32) -> i32;
    }

    fn from_wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut len = 0;
        unsafe {
            while *p.add(len) != 0 {
                len += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
        }
    }

    #[repr(C)]
    struct PrinterInfo2 {
        server: *const u16,
        printer_name: *const u16,
        share_name: *const u16,
        port_name: *const u16,
        driver_name: *const u16,
        comment: *const u16,
        location: *const u16,
        dev_mode: *const c_void,
        separator: *const u16,
        processor: *const u16,
        datatype: *const u16,
        parameters: *const u16,
        security: *const c_void,
        attributes: u32,
        priority: u32,
        default_priority: u32,
        start_time: u32,
        until_time: u32,
        status: u32,
        jobs: u32,
        average_ppm: u32,
    }

    #[link(name = "winspool")]
    extern "system" {
        fn SetDefaultPrinterW(name: *const u16) -> i32;
    }

    pub fn set_default_printer(name: &str) -> bool {
        // SAFETY: the name ends with a zero.
        unsafe { SetDefaultPrinterW(wide(name).as_ptr()) != 0 }
    }

    /// Local and connected printers with all that is known about them.
    pub fn details() -> Vec<Details> {
        const FLAGS: u32 = 2 | 4; // PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS
        const LOCAL: u32 = 0x40; // PRINTER_ATTRIBUTE_LOCAL
        let (mut needed, mut count) = (0u32, 0u32);
        unsafe { EnumPrintersW(FLAGS, std::ptr::null(), 2, std::ptr::null_mut(), 0, &mut needed, &mut count) };
        if needed == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let ok = unsafe {
            EnumPrintersW(FLAGS, std::ptr::null(), 2, buf.as_mut_ptr().cast(), needed, &mut needed, &mut count)
        };
        if ok == 0 {
            return Vec::new();
        }
        let infos = buf.as_ptr().cast::<PrinterInfo2>();
        (0..count as usize)
            .map(|i| unsafe {
                let info = &*infos.add(i);
                Details {
                    name: from_wide(info.printer_name),
                    port: from_wide(info.port_name),
                    driver: from_wide(info.driver_name),
                    share: from_wide(info.share_name),
                    local: info.attributes & LOCAL != 0,
                    status: info.status,
                }
            })
            .collect()
    }

    /// Local and connected printers with their ports.
    pub fn printers() -> Vec<(String, String)> {
        const FLAGS: u32 = 2 | 4; // PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS
        let (mut needed, mut count) = (0u32, 0u32);
        unsafe { EnumPrintersW(FLAGS, std::ptr::null(), 5, std::ptr::null_mut(), 0, &mut needed, &mut count) };
        if needed == 0 {
            return Vec::new();
        }
        // u64 elements keep the buffer aligned for the structures.
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let ok = unsafe {
            EnumPrintersW(FLAGS, std::ptr::null(), 5, buf.as_mut_ptr().cast(), needed, &mut needed, &mut count)
        };
        if ok == 0 {
            return Vec::new();
        }
        let infos = buf.as_ptr().cast::<PrinterInfo5>();
        (0..count as usize)
            .map(|i| unsafe {
                let info = &*infos.add(i);
                (from_wide(info.printer_name), from_wide(info.port_name))
            })
            .collect()
    }
}

#[cfg(not(windows))]
mod spool {
    pub fn print_raw(_name: &str, _data: &[u8]) {}

    pub fn print_job(_name: &str, _doc_name: &str, _data: &[u8]) -> i64 {
        -2
    }

    pub fn printers() -> Vec<(String, String)> {
        Vec::new()
    }

    pub fn details() -> Vec<super::Details> {
        Vec::new()
    }

    pub fn set_default_printer(_name: &str) -> bool {
        false
    }

    pub fn default_printer() -> Option<String> {
        None
    }

    pub fn exists(_name: &str) -> bool {
        false
    }
}

/// Sends a file to a Windows printer as one raw job (`win_PrintFileRaw()`):
/// 1, -6 when the file cannot be read, or the codes of the spooler (-2
/// for an unknown printer, always outside of Windows).
pub fn print_file_raw(printer: &str, file: &std::path::Path, doc_name: &str) -> i64 {
    if !cfg!(windows) {
        return -2;
    }
    match std::fs::read(file) {
        Ok(data) => spool::print_job(printer, doc_name, &data),
        Err(_) => -6,
    }
}

/// The printer on a port such as "LPT1:" (compared without regard to
/// case, or only its start with `prefix`).
pub fn printer_on_port(port: &str, prefix: bool) -> Option<String> {
    let port = port.to_lowercase();
    spool::printers().into_iter().find_map(|(name, p)| {
        let p = p.to_lowercase();
        let found = if prefix { p.starts_with(&port) } else { p == port };
        found.then_some(name)
    })
}

/// Names of the Windows printers (local and connected).
pub fn printer_names() -> Vec<String> {
    spool::printers().into_iter().map(|(name, _)| name).collect()
}

/// Whether a Windows printer of the name exists.
pub fn printer_exists(name: &str) -> bool {
    spool::exists(name)
}

/// The Windows printers with their ports, drivers and states.
pub fn details() -> Vec<Details> {
    spool::details()
}

pub fn set_default_printer(name: &str) -> bool {
    spool::set_default_printer(name)
}

/// The default Windows printer.
pub fn default_printer() -> Option<String> {
    spool::default_printer()
}

/// Whether a printer port such as "LPT1" can take output
/// (`hb_printerIsReady()`): a Windows printer of that name or on that
/// port, or a device that opens for writing.
pub fn port_ready(port: &str) -> bool {
    if port.is_empty() {
        return false;
    }
    if cfg!(windows) {
        let with_colon = format!("{}:", port.trim_end_matches(':'));
        if spool::exists(port) || printer_on_port(&with_colon, false).is_some() {
            return true;
        }
    }
    std::fs::OpenOptions::new().write(true).open(port).is_ok()
}
