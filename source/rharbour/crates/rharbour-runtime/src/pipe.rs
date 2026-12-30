//! Pipes to other programs: how much waits in one, and one pipe for both
//! the output and the errors of a program.

use std::fs::File;
use std::time::{Duration, Instant};

/// What a pipe holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Waiting {
    /// Something can be read (or written) without waiting.
    Ready,
    Nothing,
    /// The other side has closed it; the error code of the system.
    Closed(i32),
}

/// Waits up to `timeout` milliseconds (negative: for ever) for data in a
/// pipe.
pub fn wait_data(file: &File, timeout: i64) -> Waiting {
    let start = Instant::now();
    loop {
        match sys::data(file) {
            Waiting::Nothing if timeout < 0 || start.elapsed() < Duration::from_millis(timeout as u64) => {
                crate::threads::sleep(Duration::from_millis(2));
            }
            state => return state,
        }
    }
}

pub use sys::{is_device, pair};

#[cfg(unix)]
mod sys {
    use super::Waiting;
    use std::ffi::{c_int, c_short};
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd};

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: c_short,
        revents: c_short,
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    type Count = std::ffi::c_ulong;
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    type Count = std::ffi::c_uint;

    extern "C" {
        fn poll(fds: *mut PollFd, count: Count, timeout: c_int) -> c_int;
        #[link_name = "pipe"]
        fn c_pipe(fds: *mut c_int) -> c_int;
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        fn isatty(fd: c_int) -> c_int;
    }

    pub fn data(file: &File) -> Waiting {
        let mut fd = PollFd { fd: file.as_raw_fd(), events: 1, revents: 0 };
        // SAFETY: one valid entry, no waiting.
        match unsafe { poll(&mut fd, 1, 0) } {
            0 => Waiting::Nothing,
            // A closed pipe is readable: the read tells its end.
            1.. => Waiting::Ready,
            _ => match io::Error::last_os_error() {
                e if e.kind() == io::ErrorKind::Interrupted => Waiting::Nothing,
                e => Waiting::Closed(e.raw_os_error().unwrap_or(0)),
            },
        }
    }

    /// A pipe: its reading and writing end, not inherited by programs.
    pub fn pair() -> io::Result<(File, File)> {
        let mut fds: [c_int; 2] = [0; 2];
        // SAFETY: pipe() fills the two descriptors, which are then owned
        // by the files; FD_CLOEXEC only changes a flag.
        unsafe {
            if c_pipe(fds.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            for fd in fds {
                fcntl(fd, 2, 1 as c_int);
            }
            Ok((File::from_raw_fd(fds[0]), File::from_raw_fd(fds[1])))
        }
    }

    pub fn is_device(file: &impl AsRawFd) -> bool {
        // SAFETY: isatty() only looks at the descriptor.
        unsafe { isatty(file.as_raw_fd()) != 0 }
    }
}

#[cfg(windows)]
mod sys {
    use super::Waiting;
    use std::ffi::c_void;
    use std::fs::File;
    use std::io;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};

    #[link(name = "kernel32")]
    extern "system" {
        fn PeekNamedPipe(pipe: *mut c_void, buffer: *mut c_void, size: u32, read: *mut u32, available: *mut u32, left: *mut u32) -> i32;
        fn CreatePipe(read: *mut *mut c_void, write: *mut *mut c_void, security: *const c_void, size: u32) -> i32;
        fn GetFileType(handle: *mut c_void) -> u32;
    }

    pub fn data(file: &File) -> Waiting {
        let mut available = 0u32;
        // SAFETY: only the count of waiting bytes is asked for.
        let done = unsafe {
            PeekNamedPipe(
                file.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut available,
                std::ptr::null_mut(),
            )
        };
        match (done, available) {
            (0, _) => Waiting::Closed(io::Error::last_os_error().raw_os_error().unwrap_or(0)),
            (_, 0) => Waiting::Nothing,
            _ => Waiting::Ready,
        }
    }

    /// A pipe: its reading and writing end, not inherited by programs.
    pub fn pair() -> io::Result<(File, File)> {
        let (mut read, mut write) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: CreatePipe() fills the two handles, which are then owned
        // by the files.
        unsafe {
            if CreatePipe(&mut read, &mut write, std::ptr::null(), 0) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok((File::from_raw_handle(read), File::from_raw_handle(write)))
        }
    }

    /// `FILE_TYPE_CHAR`.
    pub fn is_device(file: &impl AsRawHandle) -> bool {
        // SAFETY: GetFileType() only looks at the handle.
        unsafe { GetFileType(file.as_raw_handle()) == 2 }
    }
}

/// Unused on systems without the calls above.
#[cfg(not(any(unix, windows)))]
mod sys {
    use super::Waiting;
    use std::fs::File;
    use std::io;

    pub fn data(_file: &File) -> Waiting {
        Waiting::Ready
    }
    pub fn pair() -> io::Result<(File, File)> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub fn is_device<T>(_file: &T) -> bool {
        false
    }
}
