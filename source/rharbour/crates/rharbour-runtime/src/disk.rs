//! Drives, volumes and the operating system: the small parts of the
//! Win32 API and of Unix that the file functions of RTL and CT need,
//! without extra crates.

use std::ffi::OsString;
use std::path::Path;

/// `DriveType()` of CT: 0 RAM disk, 2 removable, 3 fixed, 4 CD-ROM, 5
/// network, 9 unknown (always 9 outside of Windows, as in xHarbour).
pub fn drive_type(root: &str) -> i64 {
    imp::drive_type(root)
}

/// `hb_IsNetShared()`: whether a local device (`"F:"`, `"LPT1"`) is
/// redirected to a network resource.
pub fn net_shared(device: &str) -> bool {
    imp::net_shared(device)
}

/// `Network()` of CT: whether a Microsoft, LAN Manager or NetWare network
/// provider is installed (always false outside of Windows).
pub fn network() -> bool {
    imp::network()
}

/// `SetTime()` of CT: sets the time of day of the system clock; false
/// without the right to do it (and always outside of Windows, where
/// rHarbour leaves the clock alone).
pub fn set_time(hour: u16, minute: u16, second: u16, millis: u16) -> bool {
    imp::set_time(hour, minute, second, millis)
}

/// `SetNewDate()` of CT: sets the date of the system clock, as
/// [`set_time`].
pub fn set_date(year: u16, month: u16, day: u16) -> bool {
    imp::set_date(year, month, day)
}

/// The label and the serial number of a volume (`"C:\"`, the current one
/// for `None`); `None` outside of Windows.
pub fn volume(root: Option<&str>) -> Option<(String, u32)> {
    imp::volume(root)
}

/// `SetVolumeLabelW()`: `None` removes the label.
pub fn set_volume_label(root: Option<&str>, label: Option<&str>) -> bool {
    imp::set_volume_label(root, label)
}

/// The network resource of a local device (`"F:"`, `"LPT1"`).
pub fn net_resource(device: &str) -> Option<String> {
    imp::net_resource(device)
}

/// `WNetCancelConnectionW()`.
pub fn net_cancel(device: &str) -> bool {
    imp::net_cancel(device)
}

/// `WNetAddConnectionW()`: 0 or the error code of Windows.
pub fn net_connect(device: &str, resource: &str, password: Option<&str>) -> u32 {
    imp::net_connect(device, resource, password)
}

/// Whether a NetWare network provider is installed.
pub fn netware() -> bool {
    imp::netware()
}

/// Keys of the keyboard whose state [`key_state`] tells.
#[derive(Clone, Copy, Debug)]
pub enum StateKey {
    Shift,
    Ctrl,
    Alt,
    ScrollLock,
    NumLock,
    CapsLock,
    Insert,
}

/// Whether a key is held down, or a lock key is on; false outside of
/// Windows, where a terminal does not tell.
pub fn key_state(key: StateKey) -> bool {
    imp::key_state(key)
}

/// Turns a lock key on or off by pressing it, when it has the other
/// state.
pub fn set_key_state(key: StateKey, on: bool) {
    if key_state(key) != on {
        imp::press(key);
    }
}

/// The limit of open files of the process, -1 when there is none known.
pub fn files_max() -> i64 {
    imp::files_max()
}

/// `SetFAttr()` of CT: 0, or -2, -3 or -5 for a missing file, a missing
/// path or a denied access; `None` (NIL) after other errors. Always -1
/// outside of Windows, as in xHarbour.
pub fn set_attributes(path: &Path, attr: u32) -> Option<i64> {
    imp::set_attributes(path, attr)
}

/// Bytes available to the caller, total bytes and free bytes of the
/// volume that holds `path`.
pub fn space(path: &Path) -> Option<(u64, u64, u64)> {
    imp::space(path)
}

/// `hb_verPlatform()`: the name and version of the operating system.
pub fn platform() -> String {
    imp::platform()
}

/// The true version of Windows (major, minor, build), `None` elsewhere;
/// unlike `platform()` it does not depend on the manifest of the program.
pub fn windows_version() -> Option<(u32, u32, u32)> {
    imp::windows_version()
}

/// Whether the Windows this runs on is Wine.
pub fn is_wine() -> bool {
    imp::is_wine()
}

/// The name of the user who runs the program.
pub fn user_name() -> Option<OsString> {
    imp::user_name()
}

/// The language of the user as the system knows it (`cs-CZ`), empty when
/// it has no such setting.
pub fn user_language() -> String {
    imp::user_language()
}

/// `CharToOemBuff()`; the same text outside of Windows.
pub fn ansi_to_oem(text: &[u8]) -> Vec<u8> {
    imp::ansi_to_oem(text)
}

/// `OemToCharBuff()`; the same text outside of Windows.
pub fn oem_to_ansi(text: &[u8]) -> Vec<u8> {
    imp::oem_to_ansi(text)
}

#[cfg(windows)]
mod imp {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::Path;

    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }

    #[repr(C)]
    struct OsVersionInfoEx {
        base: OsVersionInfo,
        sp_major: u16,
        sp_minor: u16,
        suite: u16,
        product_type: u8,
        reserved: u8,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn SetFileAttributesW(name: *const u16, attr: u32) -> i32;
        fn GetLastError() -> u32;
        fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        fn GetVersionExW(info: *mut OsVersionInfoEx) -> i32;
        fn GetLocalTime(time: *mut SystemTime);
        fn SetLocalTime(time: *const SystemTime) -> i32;
        fn GetModuleHandleA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        fn GetVolumeInformationW(
            root: *const u16,
            label: *mut u16,
            label_size: u32,
            serial: *mut u32,
            component: *mut u32,
            flags: *mut u32,
            system: *mut u16,
            system_size: u32,
        ) -> i32;
        fn SetVolumeLabelW(root: *const u16, label: *const u16) -> i32;
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }

    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn GetUserNameW(name: *mut u16, size: *mut u32) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn CharToOemBuffA(source: *const u8, dest: *mut u8, len: u32) -> i32;
        fn OemToCharBuffA(source: *const u8, dest: *mut u8, len: u32) -> i32;
        fn GetKeyState(key: i32) -> i16;
        fn keybd_event(key: u8, scan: u8, flags: u32, extra: usize);
    }

    pub fn windows_version() -> Option<(u32, u32, u32)> {
        // SAFETY: zeroed is a valid value of the plain structure.
        let mut info: OsVersionInfo = unsafe { std::mem::zeroed() };
        info.size = std::mem::size_of::<OsVersionInfo>() as u32;
        // SAFETY: the size field tells the call how much it may fill.
        (unsafe { RtlGetVersion(&mut info) } == 0).then_some((info.major, info.minor, info.build))
    }

    pub fn is_wine() -> bool {
        // SAFETY: both names end with a zero byte; a missing module gives
        // a null handle, which is not used.
        unsafe {
            let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
            !ntdll.is_null() && !GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_null()
        }
    }

    pub fn user_name() -> Option<OsString> {
        let mut buffer = [0u16; 257];
        let mut size = buffer.len() as u32;
        // SAFETY: the buffer holds `size` characters.
        if unsafe { GetUserNameW(buffer.as_mut_ptr(), &mut size) } == 0 {
            return None;
        }
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(OsString::from_wide(&buffer[..end]))
    }

    pub fn user_language() -> String {
        let mut buffer = [0u16; 85];
        // SAFETY: the buffer holds as many characters as the call is told.
        let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
        // The length counts the zero at the end.
        String::from_utf16_lossy(&buffer[..(len - 1).max(0) as usize])
    }

    type Convert = unsafe extern "system" fn(*const u8, *mut u8, u32) -> i32;

    fn convert(text: &[u8], call: Convert) -> Vec<u8> {
        let mut out = vec![0; text.len()];
        if !text.is_empty() {
            // SAFETY: both buffers have the length that is passed.
            unsafe { call(text.as_ptr(), out.as_mut_ptr(), text.len() as u32) };
        }
        out
    }

    pub fn ansi_to_oem(text: &[u8]) -> Vec<u8> {
        convert(text, CharToOemBuffA)
    }

    pub fn oem_to_ansi(text: &[u8]) -> Vec<u8> {
        convert(text, OemToCharBuffA)
    }

    #[link(name = "mpr")]
    extern "system" {
        fn WNetGetConnectionW(local: *const u16, remote: *mut u16, length: *mut u32) -> u32;
        fn WNetGetProviderNameW(net_type: u32, name: *mut u16, length: *mut u32) -> u32;
        fn WNetCancelConnectionW(name: *const u16, force: i32) -> u32;
        fn WNetAddConnectionW(remote: *const u16, password: *const u16, local: *const u16) -> u32;
    }

    const MSNET: u32 = 0x0001_0000;
    const LANMAN: u32 = 0x0002_0000;
    const NETWARE: u32 = 0x0003_0000;

    fn provider(net_type: u32) -> bool {
        let mut name = [0u16; 80];
        let mut length = name.len() as u32;
        // SAFETY: the buffer and its length in characters match.
        unsafe { WNetGetProviderNameW(net_type, name.as_mut_ptr(), &mut length) == 0 }
    }

    pub fn network() -> bool {
        [MSNET, LANMAN, NETWARE].into_iter().any(provider)
    }

    pub fn netware() -> bool {
        provider(NETWARE)
    }

    pub fn net_resource(device: &str) -> Option<String> {
        let local = wide(device);
        let mut remote = [0u16; 1024];
        let mut length = remote.len() as u32;
        // SAFETY: the buffer and its length in characters match.
        let found = unsafe { WNetGetConnectionW(local.as_ptr(), remote.as_mut_ptr(), &mut length) == 0 };
        found.then(|| from_wide(&remote))
    }

    pub fn net_cancel(device: &str) -> bool {
        let name = wide(device);
        // SAFETY: the name is NUL terminated.
        unsafe { WNetCancelConnectionW(name.as_ptr(), 1) == 0 }
    }

    pub fn net_connect(device: &str, resource: &str, password: Option<&str>) -> u32 {
        let (local, remote) = (wide(device), wide(resource));
        let password = password.map(wide);
        // SAFETY: the names are NUL terminated; without a password Windows
        // takes the one of the user.
        unsafe { WNetAddConnectionW(remote.as_ptr(), pointer(password.as_ref()), local.as_ptr()) }
    }

    pub fn volume(root: Option<&str>) -> Option<(String, u32)> {
        let root = root.map(wide);
        let mut label = [0u16; 256];
        let mut serial = 0u32;
        let null = std::ptr::null_mut();
        // SAFETY: the name is NUL terminated, the buffer has the length
        // passed and the call takes null for the parts not wanted.
        let ok = unsafe {
            GetVolumeInformationW(
                pointer(root.as_ref()),
                label.as_mut_ptr(),
                label.len() as u32,
                &mut serial,
                null,
                null,
                std::ptr::null_mut(),
                0,
            )
        };
        (ok != 0).then(|| (from_wide(&label), serial))
    }

    pub fn set_volume_label(root: Option<&str>, label: Option<&str>) -> bool {
        let (root, label) = (root.map(wide), label.map(wide));
        // SAFETY: the names are NUL terminated or null.
        unsafe { SetVolumeLabelW(pointer(root.as_ref()), pointer(label.as_ref())) != 0 }
    }

    fn virtual_key(key: super::StateKey) -> u8 {
        use super::StateKey::*;
        match key {
            Shift => 0x10,
            Ctrl => 0x11,
            Alt => 0x12,
            CapsLock => 0x14,
            Insert => 0x2D,
            NumLock => 0x90,
            ScrollLock => 0x91,
        }
    }

    pub fn key_state(key: super::StateKey) -> bool {
        use super::StateKey::*;
        // SAFETY: the call has no memory arguments.
        let state = unsafe { GetKeyState(i32::from(virtual_key(key))) };
        match key {
            Shift | Ctrl | Alt => state < 0,
            _ => state & 1 != 0,
        }
    }

    pub fn press(key: super::StateKey) {
        const EXTENDED: u32 = 1;
        const UP: u32 = 2;
        let key = virtual_key(key);
        // SAFETY: the calls have no memory arguments.
        unsafe {
            keybd_event(key, 0x45, EXTENDED, 0);
            keybd_event(key, 0x45, EXTENDED | UP, 0);
        }
    }

    pub fn files_max() -> i64 {
        -1
    }

    pub fn set_date(year: u16, month: u16, day: u16) -> bool {
        let mut time = SystemTime::default();
        // SAFETY: the structure is SYSTEMTIME.
        unsafe { GetLocalTime(&mut time) };
        time.year = year;
        time.month = month;
        time.day = day;
        // SAFETY: as above.
        unsafe { SetLocalTime(&time) != 0 }
    }

    fn from_wide(text: &[u16]) -> String {
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        String::from_utf16_lossy(&text[..end])
    }

    /// The address of a NUL terminated text, null for none.
    fn pointer(text: Option<&Vec<u16>>) -> *const u16 {
        text.map_or(std::ptr::null(), |t| t.as_ptr())
    }

    pub fn set_time(hour: u16, minute: u16, second: u16, millis: u16) -> bool {
        let mut time = SystemTime::default();
        // SAFETY: the structure is SYSTEMTIME.
        unsafe { GetLocalTime(&mut time) };
        time.hour = hour;
        time.minute = minute;
        time.second = second;
        time.millis = millis;
        // SAFETY: as above.
        unsafe { SetLocalTime(&time) != 0 }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn wide_path(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn drive_type(root: &str) -> i64 {
        let root = wide(root);
        // SAFETY: the name is NUL terminated.
        match unsafe { GetDriveTypeW(root.as_ptr()) } {
            6 => 0, // DRIVE_RAMDISK
            2 => 2, // DRIVE_REMOVABLE
            3 => 3, // DRIVE_FIXED
            5 => 4, // DRIVE_CDROM
            4 => 5, // DRIVE_REMOTE
            _ => 9,
        }
    }

    pub fn net_shared(device: &str) -> bool {
        let local = wide(device);
        let mut remote = [0u16; 80];
        let mut length = remote.len() as u32;
        // SAFETY: the buffer and its length in characters match.
        unsafe { WNetGetConnectionW(local.as_ptr(), remote.as_mut_ptr(), &mut length) == 0 }
    }

    pub fn set_attributes(path: &Path, attr: u32) -> Option<i64> {
        // Read only, hidden, system, archive, pinned and unpinned; the
        // bits are those of FILE_ATTRIBUTE_*.
        let flags = attr & (0x1 | 0x2 | 0x4 | 0x20 | 0x8_0000 | 0x10_0000);
        let name = wide_path(path);
        // SAFETY: the name is NUL terminated.
        if unsafe { SetFileAttributesW(name.as_ptr(), flags) } != 0 {
            return Some(0);
        }
        // SAFETY: no arguments.
        match unsafe { GetLastError() } {
            2 => Some(-2),
            3 => Some(-3),
            5 => Some(-5),
            _ => None,
        }
    }

    pub fn space(path: &Path) -> Option<(u64, u64, u64)> {
        let name = wide_path(path);
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        // SAFETY: the name is NUL terminated and the outputs are valid.
        let ok = unsafe { GetDiskFreeSpaceExW(name.as_ptr(), &mut avail, &mut total, &mut free) };
        (ok != 0).then_some((avail, total, free))
    }

    pub fn platform() -> String {
        // SAFETY: zeroed is a valid value of the plain structure.
        let mut info: OsVersionInfoEx = unsafe { std::mem::zeroed() };
        info.base.size = std::mem::size_of::<OsVersionInfoEx>() as u32;
        // SAFETY: the size field tells the call how much it may fill.
        if unsafe { GetVersionExW(&mut info) } == 0 {
            return "Windows".to_string();
        }
        let v = &info.base;
        let workstation = info.product_type == 1;
        // Without a manifest Windows reports 6.2 from Windows 8 on, which
        // is what xHarbour shows too.
        let name = match (v.platform, v.major, v.minor) {
            (1, 4, m) if m < 10 => " 95",
            (1, 4, 10) => " 98",
            (1, _, _) => " ME",
            (2, 6, 2) if workstation => " 8",
            (2, 6, 2) => " Server 2012",
            (2, 6, 1) if workstation => " 7",
            (2, 6, 1) => " Server 2008 R2",
            (2, 6, 0) if workstation => " Vista",
            (2, 6, 0) => " Server 2008",
            (2, 6, _) => "",
            (2, 5, m) if m >= 2 && workstation => " XP x64",
            (2, 5, m) if m >= 2 => " Server 2003",
            (2, 5, 1) => " XP",
            (2, 5, _) => " 2000",
            (2, m, _) if m > 6 => "",
            (2, _, _) => " NT",
            (0, _, _) => " 32s",
            (3, _, _) => " CE",
            _ => "",
        };
        let mut text = format!("Windows{name} {}.{}.{:04}", v.major, v.minor, v.build & 0xFFFF);
        let len = v.csd.iter().position(|&c| c == 0).unwrap_or(v.csd.len());
        let csd = String::from_utf16_lossy(&v.csd[..len]);
        let csd = csd.trim_start();
        if !csd.is_empty() {
            text.push(' ');
            text.push_str(csd);
        }
        text
    }
}

#[cfg(not(windows))]
mod imp {
    use std::ffi::OsString;
    use std::path::Path;

    extern "C" {
        fn getuid() -> u32;
        fn getdtablesize() -> i32;
    }

    pub fn windows_version() -> Option<(u32, u32, u32)> {
        None
    }

    pub fn is_wine() -> bool {
        false
    }

    /// The name of the user id in the list of local users, otherwise what
    /// the environment says.
    pub fn user_name() -> Option<OsString> {
        // SAFETY: the call takes nothing and cannot fail.
        let id = unsafe { getuid() }.to_string();
        let users = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        let name = users.lines().find_map(|line| {
            let mut fields = line.split(':');
            let name = fields.next()?;
            (fields.nth(1)? == id).then(|| OsString::from(name))
        });
        name.or_else(|| std::env::var_os("USER")).or_else(|| std::env::var_os("LOGNAME"))
    }

    pub fn user_language() -> String {
        String::new()
    }

    pub fn ansi_to_oem(text: &[u8]) -> Vec<u8> {
        text.to_vec()
    }

    pub fn oem_to_ansi(text: &[u8]) -> Vec<u8> {
        text.to_vec()
    }

    pub fn drive_type(_root: &str) -> i64 {
        9
    }

    pub fn net_shared(_device: &str) -> bool {
        false
    }

    pub fn network() -> bool {
        false
    }

    pub fn netware() -> bool {
        false
    }

    pub fn net_resource(_device: &str) -> Option<String> {
        None
    }

    pub fn net_cancel(_device: &str) -> bool {
        false
    }

    pub fn net_connect(_device: &str, _resource: &str, _password: Option<&str>) -> u32 {
        /// `ERROR_NOT_SUPPORTED`
        const NOT_SUPPORTED: u32 = 50;
        NOT_SUPPORTED
    }

    pub fn volume(_root: Option<&str>) -> Option<(String, u32)> {
        None
    }

    pub fn set_volume_label(_root: Option<&str>, _label: Option<&str>) -> bool {
        false
    }

    pub fn key_state(_key: super::StateKey) -> bool {
        false
    }

    pub fn press(_key: super::StateKey) {}

    pub fn files_max() -> i64 {
        // SAFETY: the call takes nothing and cannot fail.
        i64::from(unsafe { getdtablesize() })
    }

    pub fn set_date(_year: u16, _month: u16, _day: u16) -> bool {
        false
    }

    pub fn set_time(_hour: u16, _minute: u16, _second: u16, _millis: u16) -> bool {
        false
    }

    pub fn set_attributes(_path: &Path, _attr: u32) -> Option<i64> {
        Some(-1)
    }

    /// `struct statvfs` of glibc and musl on 64-bit Linux.
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    #[repr(C)]
    struct StatVfs {
        bsize: u64,
        frsize: u64,
        blocks: u64,
        bfree: u64,
        bavail: u64,
        files: u64,
        ffree: u64,
        favail: u64,
        fsid: u64,
        flag: u64,
        namemax: u64,
        spare: [i32; 6],
    }

    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    extern "C" {
        fn statvfs(path: *const std::os::raw::c_char, buf: *mut StatVfs) -> i32;
    }

    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    pub fn space(path: &Path) -> Option<(u64, u64, u64)> {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: zeroed is a valid value of the plain structure.
        let mut st: StatVfs = unsafe { std::mem::zeroed() };
        // SAFETY: the name is NUL terminated and the buffer is the
        // structure of this platform.
        if unsafe { statvfs(name.as_ptr(), &mut st) } != 0 {
            return None;
        }
        let unit = st.frsize.max(1);
        Some((st.bavail * unit, st.blocks * unit, st.bfree * unit))
    }

    #[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
    pub fn space(_path: &Path) -> Option<(u64, u64, u64)> {
        None
    }

    pub fn platform() -> String {
        let read = |name: &str| {
            std::fs::read_to_string(format!("/proc/sys/kernel/{name}"))
                .ok()
                .map(|s| s.trim().to_string())
        };
        match (read("ostype"), read("osrelease")) {
            (Some(system), Some(release)) => {
                format!("{system} {release} {}", std::env::consts::ARCH)
            }
            _ => std::env::consts::OS.to_string(),
        }
    }
}
