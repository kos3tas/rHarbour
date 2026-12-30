//! Programs that run beside this one: hb_processOpen() and what belongs
//! to it (`src/rtl/hbprocfn.c`, `philes.c` of Harbour; `HB_OpenProcess()`
//! of xHarbour), and links in the file system.

use super::hb::command;
use super::param_errors;
use crate::codepage;
use crate::error::RtError;
use crate::fs::dos;
use crate::threads;
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::process::{Child, Stdio};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_PROCESSOPEN", hb_process_open),
    ("HB_OPENPROCESS", hb_open_process),
    ("HB_PROCESSVALUE", hb_process_value),
    ("HB_PROCESSCLOSE", hb_process_close),
    ("HB_CLOSEPROCESS", hb_close_process),
    ("HB_PREAD", hb_pread),
    ("HB_PWRITE", hb_pwrite),
    ("HB_FISDEVICE", hb_f_is_device),
    ("HB_FSETDEVMODE", hb_f_set_dev_mode),
    ("FSETDEVMOD", f_set_dev_mod),
    ("HB_FLINK", hb_f_link),
    ("HB_VFLINK", hb_f_link),
    ("HB_VFLINKSYM", hb_f_link_sym),
    ("HB_VFLINKREAD", hb_f_link_read),
    ("HB_FLINKSYM", hb_f_link_sym),
    ("HB_FLINKREAD", hb_f_link_read),
];

/// Programs started by hb_processOpen() whose end was not read yet.
static RUNNING: threads::Table<RefCell<HashMap<i64, Child>>> =
    threads::Table::new("process", RefCell::default);

fn int(n: i64) -> Value {
    Value::int_push(n)
}

fn num(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).and_then(Value::param_num).map(|n| n as i64)
}

fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

fn is_nil(args: &[Value], index: usize) -> bool {
    matches!(args.get(index), None | Some(Value::Nil))
}

/// The variable passed by reference.
fn reference<'a>(ctx: &'a Ctx<'_>, index: usize) -> Option<&'a Value> {
    ctx.refs.get(index).filter(|v| matches!(v, Value::Ref(_)))
}

/// Whether two arguments are the same variable.
fn same(ctx: &Ctx<'_>, a: usize, b: usize) -> bool {
    match (reference(ctx, a), reference(ctx, b)) {
        (Some(Value::Ref(a)), Some(Value::Ref(b))) => a == b,
        _ => false,
    }
}

/// hb_processOpen( cCommand, [@nStdIn], [@nStdOut], [@nStdErr],
/// [lDetach], [@nPID] ): starts a program without waiting for it; its
/// handle, or -1. The variables by reference receive the ends of the pipes
/// to its streams, one pipe when the output and the errors have the same
/// variable. Streams without a variable stay those of this program; those
/// of a detached one are empty.
fn hb_process_open(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let stream = |i: usize| reference(ctx, i).is_some() || is_nil(args, i);
    let valid = text(args, 0).is_some()
        && [1, 2, 3, 5].iter().all(|&i| stream(i))
        && (is_nil(args, 4) || matches!(args.get(4), Some(Value::Logical(_))))
        && !same(ctx, 1, 2)
        && !same(ctx, 1, 3);
    if !valid {
        return Err(RtError::arg(4001, "HB_PROCESSOPEN", &param_errors(args, args.len())));
    }
    open(ctx, args)
}

/// HB_OpenProcess(): hb_processOpen() of xHarbour.
fn hb_open_process(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() || same(ctx, 1, 2) || same(ctx, 1, 3) {
        return Err(RtError::arg(4001, "HB_OPENPROCESS", &param_errors(args, 6)));
    }
    open(ctx, args)
}

/// The two ends of a pipe: for this program and for the other one.
fn stream(input: bool) -> std::io::Result<(File, File)> {
    let (read, write) = crate::pipe::pair()?;
    Ok(if input { (write, read) } else { (read, write) })
}

fn open(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = String::from_utf8_lossy(&codepage::to_utf8(ctx.settings.codepage, text(args, 0).unwrap_or(b""))).into_owned();
    let detach = matches!(args.get(4), Some(Value::Logical(true)));
    let merged = same(ctx, 2, 3);
    let wanted = [1, 2, 3].map(|i| reference(ctx, i).is_some() && !(i == 3 && merged));
    let _ = ctx.out.flush();
    let started = command(&line).ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound)).and_then(|mut cmd| {
        let mut ours: [Option<File>; 3] = [None, None, None];
        for (i, wanted) in wanted.into_iter().enumerate() {
            let theirs: Stdio = if wanted {
                let (mine, theirs) = stream(i == 0)?;
                if i == 1 && merged {
                    cmd.stderr(theirs.try_clone()?);
                }
                ours[i] = Some(mine);
                theirs.into()
            } else if i == 2 && merged {
                continue;
            } else if detach {
                Stdio::null()
            } else {
                Stdio::inherit()
            };
            match i {
                0 => cmd.stdin(theirs),
                1 => cmd.stdout(theirs),
                _ => cmd.stderr(theirs),
            };
        }
        #[cfg(windows)]
        if detach {
            use std::os::windows::process::CommandExt;
            // DETACHED_PROCESS
            cmd.creation_flags(0x8);
        }
        Ok((cmd.spawn()?, ours))
    });
    let Some((child, ours)) = ctx.files.run(started) else {
        return Ok(int(-1));
    };
    for (i, end) in ours.into_iter().enumerate() {
        if let Some(end) = end {
            let handle = ctx.files.add_pipe(end);
            ctx.set_ref(i + 1, int(handle));
        }
    }
    let id = i64::from(child.id());
    ctx.set_ref(5, int(id));
    #[cfg(windows)]
    let handle = std::os::windows::io::AsRawHandle::as_raw_handle(&child) as usize as i64;
    #[cfg(not(windows))]
    let handle = id;
    RUNNING.with(|r| r.borrow_mut().insert(handle, child));
    Ok(int(handle))
}

/// The process of the first argument and the optional logical second one,
/// .T. by default.
fn process(name: &'static str, args: &[Value], sub: Option<usize>) -> Result<(i64, bool), RtError> {
    match (num(args, 0), args.get(1)) {
        (Some(h), None) if h != 0 && h != -1 => Ok((h, true)),
        (Some(h), Some(Value::Logical(flag))) if h != 0 && h != -1 => Ok((h, *flag)),
        _ => Err(RtError::arg(4001, name, &param_errors(args, sub.unwrap_or(args.len())))),
    }
}

/// hb_processValue( nHandle, [lWait] ): the exit code of a program, waiting
/// for its end unless `lWait` is .F.; -1 while it runs, -2 for an unknown
/// handle. The end is read only once.
fn hb_process_value(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (handle, wait) = process("HB_PROCESSVALUE", args, None)?;
    let result = RUNNING.with(|r| {
        // Other threads run while this one waits for the end.
        while wait && threads::threaded() && !threads::interrupted() {
            let running = r.borrow_mut().get_mut(&handle).map(Child::try_wait);
            if !matches!(running, Some(Ok(None))) {
                break;
            }
            threads::sleep(std::time::Duration::from_millis(10));
        }
        let mut running = r.borrow_mut();
        let child = running.get_mut(&handle)?;
        let status = if wait && !threads::interrupted() { child.wait().map(Some) } else { child.try_wait() };
        if !matches!(status, Ok(None)) {
            running.remove(&handle);
        }
        Some(status)
    });
    Ok(int(match result {
        None => {
            ctx.files.error = dos::INVALID_HANDLE;
            -2
        }
        Some(status) => match ctx.files.run(status) {
            None => -2,
            Some(None) => -1,
            // A program ended by a signal has no code of its own.
            Some(Some(status)) => i64::from(status.code().unwrap_or(0)),
        },
    }))
}

/// hb_processClose( nHandle, [lGentle] ): ends a program, by force with
/// .F.; hb_processValue() reads its end then.
fn hb_process_close(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (handle, gentle) = process("HB_PROCESSCLOSE", args, None)?;
    Ok(close(ctx, handle, gentle))
}

/// HB_CloseProcess(): hb_processClose() of xHarbour.
fn hb_close_process(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (handle, gentle) = process("HB_CLOSEPROCESS", args, Some(2))?;
    Ok(close(ctx, handle, gentle))
}

fn close(ctx: &mut Ctx<'_>, handle: i64, gentle: bool) -> Value {
    let result = RUNNING.with(|r| r.borrow_mut().get_mut(&handle).map(|child| end(child, gentle)));
    Value::Logical(match result {
        Some(result) => ctx.files.run(result).is_some(),
        None => {
            ctx.files.error = dos::INVALID_HANDLE;
            false
        }
    })
}

#[cfg(unix)]
fn end(child: &mut Child, gentle: bool) -> std::io::Result<()> {
    extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    if !gentle {
        return child.kill();
    }
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    // SAFETY: the process is a child whose end was not read, so its number
    // belongs to no other one; 15 is SIGTERM.
    match unsafe { kill(child.id() as i32, 15) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// Windows knows only the end by force; the exit code tells which one it
/// was: 0 for the gentle one, else 1.
#[cfg(windows)]
fn end(child: &mut Child, gentle: bool) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
    }
    // SAFETY: the handle belongs to the child.
    match unsafe { TerminateProcess(child.as_raw_handle(), u32::from(!gentle)) } {
        0 => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

#[cfg(not(any(unix, windows)))]
fn end(child: &mut Child, _gentle: bool) -> std::io::Result<()> {
    child.kill()
}

/// hb_PRead( nPipe, @cBuffer, [nBytes], [nTimeout] ): reads what waits in
/// a pipe into the buffer, whose length does not change; the bytes read, 0
/// when nothing came in `nTimeout` milliseconds (0 by default, negative
/// waits for ever), -1 at the end of the pipe.
fn hb_pread(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = num(args, 0).filter(|&h| h != -1);
    let (Some(handle), Some(buffer), true) = (handle, text(args, 1), reference(ctx, 1).is_some()) else {
        return Err(RtError::arg(4001, "HB_PREAD", &param_errors(args, args.len())));
    };
    let mut buffer = buffer.to_vec();
    let len = num(args, 2).filter(|&n| n >= 0).map_or(buffer.len(), |n| buffer.len().min(n as usize));
    if len == 0 {
        ctx.files.error = 0;
        return Ok(int(0));
    }
    let read = ctx.files.read_pipe(handle, &mut buffer[..len], num(args, 3).unwrap_or(0));
    if read.is_some_and(|n| n > 0) {
        ctx.set_ref(1, Value::string(buffer));
    }
    Ok(int(read.map_or(-1, |n| n as i64)))
}

/// hb_PWrite( nPipe, cData, [nBytes], [nTimeout] ): the bytes written to a
/// pipe, or -1. rHarbour waits until the other program takes the data.
fn hb_pwrite(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = num(args, 0).filter(|&h| h != -1);
    let (Some(handle), Some(data)) = (handle, text(args, 1)) else {
        return Err(RtError::arg(4001, "HB_PWRITE", &param_errors(args, args.len())));
    };
    let len = num(args, 2).filter(|&n| n >= 0).map_or(data.len(), |n| data.len().min(n as usize));
    if len == 0 {
        ctx.files.error = 0;
        return Ok(int(0));
    }
    let written = ctx.files.write(handle, &data[..len], &mut *ctx.out);
    Ok(int(if written == 0 { -1 } else { written as i64 }))
}

/// hb_FIsDevice( nHandle ): whether a file is a terminal or another
/// device of characters.
fn hb_f_is_device(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let device = ctx.files.is_device(num(args, 0).unwrap_or(0));
    Ok(Value::Logical(device))
}

/// hb_FSetDevMode( nHandle, nMode ): files have only the binary mode, so
/// nothing changes; -1 without a handle, otherwise the binary mode.
fn hb_f_set_dev_mode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(_) => {
            // FD_TEXT (2) is refused.
            ctx.files.error = if num(args, 1) == Some(2) { 0xFFFF } else { 0 };
            Ok(int(1))
        }
        None => {
            ctx.files.error = dos::INVALID_HANDLE;
            Ok(int(-1))
        }
    }
}

/// FSetDevMod( nHandle, nMode ) of xHarbour.
fn f_set_dev_mod(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Nil)
}

// ----- links ---------------------------------------------------------------

fn path(ctx: &Ctx<'_>, args: &[Value], index: usize) -> Option<PathBuf> {
    text(args, index).map(|name| crate::fs::os_path(name, ctx.settings.codepage))
}

/// Runs an operation on two names; FError() 2 without them.
fn link(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    make: impl FnOnce(PathBuf, PathBuf) -> std::io::Result<()>,
) -> Result<Value, RtError> {
    let (Some(target), Some(name)) = (path(ctx, args, 0), path(ctx, args, 1)) else {
        ctx.files.error = 2;
        return Ok(int(-1));
    };
    Ok(int(ctx.files.run(make(target, name)).map_or(-1, |()| 0)))
}

/// hb_FLink( cExisting, cNew ): a hard link, another name of a file; 0,
/// or -1.
fn hb_f_link(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    link(ctx, args, std::fs::hard_link)
}

/// hb_FLinkSym( cTarget, cNew ): a symbolic link; 0, or -1.
fn hb_f_link_sym(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    link(ctx, args, |target, new| {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(target, new);
        #[cfg(windows)]
        {
            let folder = new.parent().map_or_else(|| target.clone(), |p| p.join(&target)).is_dir();
            if folder {
                std::os::windows::fs::symlink_dir(target, new)
            } else {
                std::os::windows::fs::symlink_file(target, new)
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (target, new);
            Err(std::io::ErrorKind::Unsupported.into())
        }
    })
}

/// hb_FLinkRead( cName ): what a symbolic link leads to, or "".
fn hb_f_link_read(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = path(ctx, args, 0) else {
        ctx.files.error = 2;
        return Ok(Value::string(""));
    };
    let target = ctx.files.run(std::fs::read_link(name)).unwrap_or_default();
    Ok(Value::string(codepage::from_utf8(ctx.settings.codepage, target.to_string_lossy().as_bytes())))
}
