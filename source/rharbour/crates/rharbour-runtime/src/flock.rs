//! Byte range locks and share locks of open files (`hb_fsLockLarge()` and
//! the `FXO_SHARELOCK` lock of `hb_fsExtOpen()`).
//!
//! The locks belong to the open file (the handle), not to the process: two
//! handles of the same file conflict even inside one process. That is the
//! behaviour of `LockFileEx()` on Windows; on Linux the open file
//! description locks (`F_OFD_SETLK`) give the same, and xHarbour reaches it
//! with its own table of locks per file. Other Unix systems use classic
//! POSIX locks, which belong to the process.

use std::fs::File;

/// How a range is locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockMode {
    /// Exclusive (write) lock; shared (read) lock otherwise (`FLX_SHARED`).
    pub exclusive: bool,
    /// Wait until the lock is granted (`FLX_WAIT`).
    pub wait: bool,
}

impl LockMode {
    pub const EXCLUSIVE: LockMode = LockMode { exclusive: true, wait: false };
    pub const EXCLUSIVE_WAIT: LockMode = LockMode { exclusive: true, wait: true };
    pub const SHARED_WAIT: LockMode = LockMode { exclusive: false, wait: true };
}

/// Locks `len` bytes from `start`; `false` when another handle holds a
/// conflicting lock (and `mode.wait` is not set).
pub fn lock(file: &File, start: u64, len: u64, mode: LockMode) -> bool {
    imp::lock(file, start, len, mode)
}

/// Releases a range locked by [`lock`].
pub fn unlock(file: &File, start: u64, len: u64) -> bool {
    imp::unlock(file, start, len)
}

/// The share lock of a newly opened file on Unix (`flock()` in
/// `hb_fsExtOpen()` with `FXO_SHARELOCK`): shared for shared or read-only
/// opens, exclusive otherwise. Windows share modes do this when the file
/// is opened, so there it always succeeds.
pub fn share_lock(file: &File, exclusive: bool) -> bool {
    imp::share_lock(file, exclusive)
}

#[cfg(windows)]
mod imp {
    use super::LockMode;
    use std::ffi::c_void;
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;

    const LOCKFILE_FAIL_IMMEDIATELY: u32 = 1;
    const LOCKFILE_EXCLUSIVE_LOCK: u32 = 2;

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: *mut c_void,
    }

    impl Overlapped {
        fn at(start: u64) -> Overlapped {
            Overlapped {
                internal: 0,
                internal_high: 0,
                offset: start as u32,
                offset_high: (start >> 32) as u32,
                event: std::ptr::null_mut(),
            }
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LockFileEx(
            file: *mut c_void,
            flags: u32,
            reserved: u32,
            len_low: u32,
            len_high: u32,
            overlapped: *mut Overlapped,
        ) -> i32;
        fn UnlockFileEx(
            file: *mut c_void,
            reserved: u32,
            len_low: u32,
            len_high: u32,
            overlapped: *mut Overlapped,
        ) -> i32;
    }

    pub fn lock(file: &File, start: u64, len: u64, mode: LockMode) -> bool {
        let mut flags = 0;
        if mode.exclusive {
            flags |= LOCKFILE_EXCLUSIVE_LOCK;
        }
        if !mode.wait {
            flags |= LOCKFILE_FAIL_IMMEDIATELY;
        }
        let mut overlapped = Overlapped::at(start);
        // SAFETY: the handle is open for the lifetime of `file`; the
        // OVERLAPPED structure lives until the synchronous call returns.
        unsafe {
            LockFileEx(
                file.as_raw_handle().cast(),
                flags,
                0,
                len as u32,
                (len >> 32) as u32,
                &mut overlapped,
            ) != 0
        }
    }

    pub fn unlock(file: &File, start: u64, len: u64) -> bool {
        let mut overlapped = Overlapped::at(start);
        // SAFETY: as in `lock`.
        unsafe {
            UnlockFileEx(
                file.as_raw_handle().cast(),
                0,
                len as u32,
                (len >> 32) as u32,
                &mut overlapped,
            ) != 0
        }
    }

    pub fn share_lock(_file: &File, _exclusive: bool) -> bool {
        true
    }
}

#[cfg(all(unix, any(target_os = "linux", target_os = "android"), target_pointer_width = "64"))]
mod imp {
    use super::LockMode;
    use std::fs::File;
    use std::os::raw::{c_int, c_short};
    use std::os::unix::io::AsRawFd;

    const F_RDLCK: c_short = 0;
    const F_WRLCK: c_short = 1;
    const F_UNLCK: c_short = 2;
    const F_OFD_SETLK: c_int = 37;
    const F_OFD_SETLKW: c_int = 38;

    #[repr(C)]
    struct Flock {
        l_type: c_short,
        l_whence: c_short,
        l_start: i64,
        l_len: i64,
        l_pid: c_int,
    }

    extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }

    fn set(file: &File, kind: c_short, start: u64, len: u64, wait: bool) -> bool {
        let mut lock = Flock {
            l_type: kind,
            l_whence: 0,
            l_start: start as i64,
            l_len: len as i64,
            l_pid: 0,
        };
        let cmd = if wait { F_OFD_SETLKW } else { F_OFD_SETLK };
        loop {
            // SAFETY: fcntl reads the structure, which lives until it returns.
            let rc = unsafe { fcntl(file.as_raw_fd(), cmd, &mut lock as *mut Flock) };
            if rc == 0 {
                return true;
            }
            if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return false;
            }
        }
    }

    pub fn lock(file: &File, start: u64, len: u64, mode: LockMode) -> bool {
        set(file, if mode.exclusive { F_WRLCK } else { F_RDLCK }, start, len, mode.wait)
    }

    pub fn unlock(file: &File, start: u64, len: u64) -> bool {
        set(file, F_UNLCK, start, len, false)
    }

    pub fn share_lock(file: &File, exclusive: bool) -> bool {
        super::flock_share(file, exclusive)
    }
}

#[cfg(all(
    unix,
    any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    )
))]
mod imp {
    use super::LockMode;
    use std::fs::File;
    use std::os::raw::{c_int, c_short};
    use std::os::unix::io::AsRawFd;

    const F_UNLCK: c_short = 2;
    const F_WRLCK: c_short = 3;
    const F_RDLCK: c_short = 1;
    const F_SETLK: c_int = 8;
    const F_SETLKW: c_int = 9;

    #[repr(C)]
    struct Flock {
        l_start: i64,
        l_len: i64,
        l_pid: c_int,
        l_type: c_short,
        l_whence: c_short,
    }

    extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }

    fn set(file: &File, kind: c_short, start: u64, len: u64, wait: bool) -> bool {
        let mut lock = Flock {
            l_start: start as i64,
            l_len: len as i64,
            l_pid: 0,
            l_type: kind,
            l_whence: 0,
        };
        let cmd = if wait { F_SETLKW } else { F_SETLK };
        loop {
            // SAFETY: fcntl reads the structure, which lives until it returns.
            let rc = unsafe { fcntl(file.as_raw_fd(), cmd, &mut lock as *mut Flock) };
            if rc == 0 {
                return true;
            }
            if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return false;
            }
        }
    }

    pub fn lock(file: &File, start: u64, len: u64, mode: LockMode) -> bool {
        set(file, if mode.exclusive { F_WRLCK } else { F_RDLCK }, start, len, mode.wait)
    }

    pub fn unlock(file: &File, start: u64, len: u64) -> bool {
        set(file, F_UNLCK, start, len, false)
    }

    pub fn share_lock(file: &File, exclusive: bool) -> bool {
        super::flock_share(file, exclusive)
    }
}

/// Other systems: locks are not available and always succeed.
#[cfg(not(any(
    windows,
    all(unix, any(target_os = "linux", target_os = "android"), target_pointer_width = "64"),
    all(
        unix,
        any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        )
    )
)))]
mod imp {
    use super::LockMode;
    use std::fs::File;

    pub fn lock(_file: &File, _start: u64, _len: u64, _mode: LockMode) -> bool {
        true
    }

    pub fn unlock(_file: &File, _start: u64, _len: u64) -> bool {
        true
    }

    pub fn share_lock(_file: &File, _exclusive: bool) -> bool {
        true
    }
}

/// `flock()` without waiting, as `hb_fsExtOpen()` uses it on Linux.
#[cfg(unix)]
#[allow(dead_code)]
fn flock_share(file: &File, exclusive: bool) -> bool {
    use std::os::raw::c_int;
    use std::os::unix::io::AsRawFd;
    const LOCK_SH: c_int = 1;
    const LOCK_EX: c_int = 2;
    const LOCK_NB: c_int = 4;
    extern "C" {
        fn flock(fd: c_int, operation: c_int) -> c_int;
    }
    let op = if exclusive { LOCK_EX } else { LOCK_SH } | LOCK_NB;
    loop {
        // SAFETY: flock only takes the descriptor and the operation.
        if unsafe { flock(file.as_raw_fd(), op) } == 0 {
            return true;
        }
        if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    fn open(path: &std::path::Path) -> File {
        OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path).unwrap()
    }

    #[test]
    fn ranges_conflict_between_handles() {
        let path = std::env::temp_dir().join(format!("rhb_flock_{}.tmp", std::process::id()));
        let a = open(&path);
        let b = open(&path);
        assert!(lock(&a, 1_000_000_001, 1, LockMode::EXCLUSIVE));
        // The same handle may lock another range; another handle may not
        // take the locked one.
        assert!(lock(&a, 1_000_000_002, 1, LockMode::EXCLUSIVE));
        assert!(!lock(&b, 1_000_000_001, 1, LockMode::EXCLUSIVE));
        assert!(lock(&b, 1_000_000_003, 1, LockMode::EXCLUSIVE));
        assert!(unlock(&a, 1_000_000_001, 1));
        assert!(lock(&b, 1_000_000_001, 1, LockMode::EXCLUSIVE));
        // Shared locks of two handles live together.
        assert!(lock(&a, 10, 1, LockMode::SHARED_WAIT));
        assert!(lock(&b, 10, 1, LockMode::SHARED_WAIT));
        assert!(!lock(&b, 10, 1, LockMode::EXCLUSIVE));
        drop((a, b));
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn share_locks_conflict_between_handles() {
        let path = std::env::temp_dir().join(format!("rhb_share_{}.tmp", std::process::id()));
        let a = open(&path);
        let b = open(&path);
        assert!(share_lock(&a, false));
        assert!(share_lock(&b, false));
        let c = open(&path);
        assert!(!share_lock(&c, true));
        drop((a, b));
        assert!(share_lock(&c, true));
        let _ = std::fs::remove_file(&path);
    }
}
