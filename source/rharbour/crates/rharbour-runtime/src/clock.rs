//! Local wall-clock time from the operating system; it uses the C library on Unix and
//! the Win32 API on Windows, without extra crates.

/// Local date and time: year, month, day, and milliseconds since midnight.
pub fn local_now() -> (i64, i64, i64, i64) {
    imp::local_now()
}

/// Local date and time of a moment given in seconds since 1970-01-01
/// UTC: year, month, day, and seconds since midnight. Used for file
/// times.
pub fn local_time(unix_secs: i64) -> (i64, i64, i64, i64) {
    imp::local_time(unix_secs)
}

/// Seconds since 1970-01-01 UTC of a local date and time (`mktime()`),
/// the reverse of [`local_time`]. Used to set file times.
pub fn unix_secs(year: i64, month: i64, day: i64, secs: i64) -> Option<i64> {
    imp::unix_secs(year, month, day, secs)
}

/// Seconds of processor time of the program, its own and the system's for
/// it; `children` adds the ended child processes (Unix only).
pub fn cpu_secs(children: bool) -> (f64, f64) {
    imp::cpu_secs(children)
}

#[cfg(windows)]
mod imp {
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
        milliseconds: u16,
    }

    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn GetProcessTimes(
            process: *mut std::ffi::c_void,
            create: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn FileTimeToLocalFileTime(utc: *const FileTime, local: *mut FileTime) -> i32;
        fn FileTimeToSystemTime(time: *const FileTime, system: *mut SystemTime) -> i32;
        fn SystemTimeToFileTime(system: *const SystemTime, time: *mut FileTime) -> i32;
        fn LocalFileTimeToFileTime(local: *const FileTime, utc: *mut FileTime) -> i32;
    }

    pub fn unix_secs(year: i64, month: i64, day: i64, secs: i64) -> Option<i64> {
        let t = SystemTime {
            year: u16::try_from(year).ok()?,
            month: u16::try_from(month).ok()?,
            day_of_week: 0,
            day: u16::try_from(day).ok()?,
            hour: (secs / 3600) as u16,
            minute: (secs / 60 % 60) as u16,
            second: (secs % 60) as u16,
            milliseconds: 0,
        };
        let mut local = FileTime::default();
        let mut utc = FileTime::default();
        // SAFETY: both calls only read and write the structures given.
        let ok = unsafe {
            SystemTimeToFileTime(&t, &mut local) != 0 && LocalFileTimeToFileTime(&local, &mut utc) != 0
        };
        if !ok {
            return None;
        }
        let ticks = (u64::from(utc.high) << 32) | u64::from(utc.low);
        Some((ticks / 10_000_000) as i64 - 11_644_473_600)
    }

    pub fn local_time(unix_secs: i64) -> (i64, i64, i64, i64) {
        // FILETIME counts 100 ns intervals since 1601-01-01.
        let ticks = (unix_secs + 11_644_473_600).max(0) as u64 * 10_000_000;
        let utc = FileTime {
            low: ticks as u32,
            high: (ticks >> 32) as u32,
        };
        let mut local = FileTime::default();
        let mut t = SystemTime::default();
        // SAFETY: both calls only read and write the structures given.
        let ok = unsafe {
            FileTimeToLocalFileTime(&utc, &mut local) != 0
                && FileTimeToSystemTime(&local, &mut t) != 0
        };
        if !ok {
            return (0, 0, 0, 0);
        }
        let secs = (i64::from(t.hour) * 60 + i64::from(t.minute)) * 60 + i64::from(t.second);
        (
            i64::from(t.year),
            i64::from(t.month),
            i64::from(t.day),
            secs,
        )
    }

    pub fn cpu_secs(_children: bool) -> (f64, f64) {
        let [mut create, mut exit, mut kernel, mut user] = [(); 4].map(|()| FileTime::default());
        // SAFETY: the pseudo handle of the process is always valid and the
        // function only fills the four structures.
        let ok = unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut create,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        };
        if ok == 0 {
            return (0.0, 0.0);
        }
        let secs = |t: &FileTime| (f64::from(t.high) * 4_294_967_296.0 + f64::from(t.low)) / 1e7;
        (secs(&user), secs(&kernel))
    }

    pub fn local_now() -> (i64, i64, i64, i64) {
        let mut t = SystemTime::default();
        // SAFETY: GetLocalTime only writes the structure it is given.
        unsafe { GetLocalTime(&mut t) };
        let millis = ((i64::from(t.hour) * 60 + i64::from(t.minute)) * 60 + i64::from(t.second))
            * 1000
            + i64::from(t.milliseconds);
        (
            i64::from(t.year),
            i64::from(t.month),
            i64::from(t.day),
            millis,
        )
    }
}

#[cfg(unix)]
mod imp {
    use std::os::raw::{c_int, c_long};

    /// The leading fields of `struct tm`, common to all Unix systems,
    /// followed by room for the platform-specific rest.
    #[repr(C)]
    struct Tm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        year: c_int,
        wday: c_int,
        yday: c_int,
        isdst: c_int,
        rest: [c_long; 8],
    }

    /// `struct tms`.
    #[repr(C)]
    #[derive(Default)]
    struct Tms {
        user: c_long,
        system: c_long,
        child_user: c_long,
        child_system: c_long,
    }

    /// `_SC_CLK_TCK`.
    const CLK_TCK: c_int = if cfg!(any(target_os = "linux", target_os = "android")) {
        2
    } else {
        3
    };

    extern "C" {
        fn times(buffer: *mut Tms) -> c_long;
        fn sysconf(name: c_int) -> c_long;
        fn localtime_r(time: *const c_long, result: *mut Tm) -> *mut Tm;
        fn mktime(tm: *mut Tm) -> c_long;
    }

    pub fn cpu_secs(children: bool) -> (f64, f64) {
        let mut t = Tms::default();
        // SAFETY: times only fills the structure it is given and sysconf
        // has no pointers.
        let ticks = unsafe {
            times(&mut t);
            sysconf(CLK_TCK)
        };
        let secs = |own: c_long, child: c_long| {
            (own + if children { child } else { 0 }) as f64 / ticks.max(1) as f64
        };
        (
            secs(t.user, t.child_user),
            secs(t.system, t.child_system),
        )
    }

    pub fn unix_secs(year: i64, month: i64, day: i64, secs: i64) -> Option<i64> {
        let mut tm = Tm {
            sec: (secs % 60) as c_int,
            min: (secs / 60 % 60) as c_int,
            hour: (secs / 3600) as c_int,
            mday: c_int::try_from(day).ok()?,
            mon: c_int::try_from(month - 1).ok()?,
            year: c_int::try_from(year - 1900).ok()?,
            wday: 0,
            yday: 0,
            // Let the C library decide whether daylight saving applies.
            isdst: -1,
            rest: [0; 8],
        };
        // SAFETY: mktime reads and normalizes the structure, which is
        // larger than any platform's `struct tm`.
        let t = unsafe { mktime(&mut tm) };
        // `c_long` is 32 bits wide on some systems.
        #[allow(clippy::useless_conversion)]
        (t != -1).then_some(i64::from(t))
    }

    fn local_tm(secs: c_long) -> Option<Tm> {
        let mut tm = Tm {
            sec: 0,
            min: 0,
            hour: 0,
            mday: 1,
            mon: 0,
            year: 70,
            wday: 0,
            yday: 0,
            isdst: 0,
            rest: [0; 8],
        };
        // SAFETY: localtime_r reads the time and fills the structure,
        // which is larger than any platform's `struct tm`.
        let ok = unsafe { !localtime_r(&secs, &mut tm).is_null() };
        ok.then_some(tm)
    }

    pub fn local_time(unix_secs: i64) -> (i64, i64, i64, i64) {
        let Some(tm) = local_tm(unix_secs as c_long) else {
            return (0, 0, 0, 0);
        };
        (
            i64::from(tm.year) + 1900,
            i64::from(tm.mon) + 1,
            i64::from(tm.mday),
            (i64::from(tm.hour) * 60 + i64::from(tm.min)) * 60 + i64::from(tm.sec),
        )
    }

    pub fn local_now() -> (i64, i64, i64, i64) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let Some(tm) = local_tm(now.as_secs() as c_long) else {
            return (1970, 1, 1, 0);
        };
        let millis = ((i64::from(tm.hour) * 60 + i64::from(tm.min)) * 60 + i64::from(tm.sec))
            * 1000
            + i64::from(now.subsec_millis());
        (
            i64::from(tm.year) + 1900,
            i64::from(tm.mon) + 1,
            i64::from(tm.mday),
            millis,
        )
    }
}

#[cfg(not(any(unix, windows)))]
mod imp {
    pub fn cpu_secs(_children: bool) -> (f64, f64) {
        (0.0, 0.0)
    }

    pub fn unix_secs(year: i64, month: i64, day: i64, secs: i64) -> Option<i64> {
        let julian = crate::date::encode(year, month, day);
        Some((i64::from(julian) - 2_440_588) * 86_400 + secs)
    }

    /// Without a known C library the clock is UTC.
    pub fn local_time(unix_secs: i64) -> (i64, i64, i64, i64) {
        let days = unix_secs.div_euclid(86_400);
        let (y, m, d) = crate::date::decode((2_440_588 + days) as i32);
        (
            i64::from(y),
            i64::from(m),
            i64::from(d),
            unix_secs.rem_euclid(86_400),
        )
    }

    pub fn local_now() -> (i64, i64, i64, i64) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        let days = now.div_euclid(86_400_000);
        let (y, m, d) = crate::date::decode((2_440_588 + days) as i32);
        (
            i64::from(y),
            i64::from(m),
            i64::from(d),
            now.rem_euclid(86_400_000),
        )
    }
}
