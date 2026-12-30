//! Files of Harbour's file system interface (`hb_vf*()`,
//! `source/rtl/vfile.c`). rHarbour has no other file systems behind it, so
//! these are the files of [`crate::fs`] with a pointer in place of the
//! number.

use super::files::{int, num, path, text};
use crate::error::{gen, RtError};
use crate::fs::dos;
use crate::pointer::Pointer;
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::rc::Rc;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_VFOPEN", hb_vfopen),
    ("HB_VFTEMPFILE", hb_vftempfile),
    ("HB_VFCLOSE", hb_vfclose),
    ("HB_VFREAD", hb_vfread),
    ("HB_VFREADAT", hb_vfreadat),
    ("HB_VFREADLEN", hb_vfreadlen),
    ("HB_VFWRITE", hb_vfwrite),
    ("HB_VFWRITEAT", hb_vfwriteat),
    ("HB_VFSEEK", hb_vfseek),
    ("HB_VFTRUNC", hb_vftrunc),
    ("HB_VFSIZE", hb_vfsize),
    ("HB_VFEOF", hb_vfeof),
    ("HB_VFFLUSH", hb_vfflush),
    ("HB_VFCOMMIT", hb_vfcommit),
    ("HB_VFLOCK", hb_vflock),
    ("HB_VFUNLOCK", hb_vfunlock),
    ("HB_VFHANDLE", hb_vfhandle),
    ("HB_VFLOAD", hb_vfload),
    ("HB_VFSAVE", hb_vfsave),
    ("HB_VFMOVEFILE", hb_vfmovefile),
    ("HB_VFDIRMAKE", hb_vfdirmake),
    ("HB_VFDIRREMOVE", hb_vfdirremove),
    ("HB_VFISLOCAL", hb_vfislocal),
];

type Result<T> = std::result::Result<T, RtError>;

/// The file behind a pointer; the number is in the resource.
struct Open(i64);

/// The number of an open file behind a pointer.
pub(super) fn number(value: &Value) -> Option<i64> {
    match value {
        Value::Pointer(p) => p.with(|open: &Open| open.0),
        _ => None,
    }
}

/// `hb_fileParam()`: the file of the first argument, else error 2021.
fn handle(args: &[Value], name: &str) -> Result<i64> {
    args.first().and_then(number).ok_or_else(|| RtError::arg(2021, name, args))
}

/// `hb_fileReturn()`.
fn pointer(handle: i64) -> Value {
    if handle < 0 {
        return Value::Nil;
    }
    Value::Pointer(Rc::new(Pointer::owning(handle as usize + 1, Open(handle))))
}

/// hb_vfOpen( [@]cFile, [nMode] ): a pointer, or NIL.
fn hb_vfopen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    // FO_READWRITE + FO_DENYNONE
    const DEFAULT: i64 = 2 + 64;
    // The access and sharing bits, FO_CREAT, FO_TRUNC and FO_EXCL.
    const KNOWN: i64 = 0x7FF;
    let Some(name) = text(args, 0) else {
        ctx.files.error = 0;
        return Err(RtError::base(gen::ARG, 2021, "HB_VFOPEN", args));
    };
    let mode = num(args, 1).unwrap_or(DEFAULT) & KNOWN;
    let path = path(ctx, name);
    Ok(pointer(ctx.files.open(path, mode as u32)))
}

/// hb_vfTempFile( @cFile, [cDir], [cPrefix], [cExt], [nAttr] ).
fn hb_vftempfile(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = super::paths::hb_ftempcreateex(ctx, args)?;
    Ok(pointer(handle.param_num().map_or(-1, |n| n as i64)))
}

/// hb_vfClose( pFile ).
fn hb_vfclose(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFCLOSE")?;
    if let Some(Value::Pointer(p)) = args.first() {
        p.release();
    }
    ctx.files.close(handle);
    Ok(Value::Logical(true))
}

/// Reads up to `limit` bytes, in blocks, so that a huge number does not
/// take the memory. Nothing is read after an error.
fn read(ctx: &mut Ctx<'_>, handle: i64, limit: usize) -> Vec<u8> {
    const BLOCK: usize = 1 << 16;
    let mut data = Vec::new();
    while data.len() < limit {
        let start = data.len();
        let block = (limit - start).min(BLOCK);
        data.resize(start + block, 0);
        let read = ctx.files.read(handle, &mut data[start..]);
        data.truncate(start + read);
        if read < block {
            break;
        }
    }
    data
}

/// Reads into the variable of argument 2, at most its length.
fn read_buffer(ctx: &mut Ctx<'_>, args: &[Value], handle: i64) -> Value {
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    let (Some(buffer), true) = (text(args, 1), by_ref) else {
        ctx.files.error = 0;
        return int(0);
    };
    let limit = num(args, 2).map_or(buffer.len(), |n| buffer.len().min(n.max(0) as usize));
    ctx.files.error = 0;
    let data = read(ctx, handle, limit);
    if data.is_empty() && ctx.files.error != 0 {
        return int(-1);
    }
    let mut new = buffer.to_vec();
    new[..data.len()].copy_from_slice(&data);
    ctx.set_ref(1, Value::string(new));
    int(data.len() as i64)
}

/// hb_vfRead( pFile, @cBuffer, [nBytes], [nTimeout] ): the bytes read.
fn hb_vfread(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFREAD")?;
    Ok(read_buffer(ctx, args, handle))
}

/// Runs `action` at the offset of argument 4; the position of the file
/// stays as it was.
fn at_offset(ctx: &mut Ctx<'_>, args: &[Value], handle: i64, action: impl FnOnce(&mut Ctx<'_>) -> Value) -> Value {
    let Some(offset @ 0..) = num(args, 3) else {
        ctx.files.error = dos::INVALID_PARAMETER;
        return int(-1);
    };
    let old = ctx.files.seek(handle, 0, 1);
    if old < 0 || ctx.files.seek(handle, offset, 0) < 0 {
        return int(-1);
    }
    let result = action(ctx);
    let error = ctx.files.error;
    ctx.files.seek(handle, old, 0);
    ctx.files.error = error;
    result
}

/// hb_vfReadAt( pFile, @cBuffer, [nBytes], nOffset ).
fn hb_vfreadat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFREADAT")?;
    Ok(at_offset(ctx, args, handle, |ctx| read_buffer(ctx, args, handle)))
}

/// hb_vfReadLen( pFile, nBytes, [nTimeout] ): the bytes themselves.
fn hb_vfreadlen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFREADLEN")?;
    let Some(count) = num(args, 1) else {
        return Ok(Value::Nil);
    };
    ctx.files.error = 0;
    Ok(Value::string(read(ctx, handle, count.max(0) as usize)))
}

fn write(ctx: &mut Ctx<'_>, args: &[Value], handle: i64) -> Value {
    let Some(data) = text(args, 1) else {
        ctx.files.error = 0;
        return int(0);
    };
    let count = num(args, 2).map_or(data.len(), |n| data.len().min(n.max(0) as usize));
    let written = ctx.files.write(handle, &data[..count], ctx.out);
    if written == 0 && ctx.files.error != 0 {
        return int(-1);
    }
    int(written as i64)
}

/// hb_vfWrite( pFile, cData, [nBytes], [nTimeout] ): the bytes written.
fn hb_vfwrite(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFWRITE")?;
    Ok(write(ctx, args, handle))
}

/// hb_vfWriteAt( pFile, cData, [nBytes], nOffset ).
fn hb_vfwriteat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFWRITEAT")?;
    Ok(at_offset(ctx, args, handle, |ctx| write(ctx, args, handle)))
}

/// hb_vfSeek( pFile, nOffset, [nOrigin] ): the new position.
fn hb_vfseek(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFSEEK")?;
    let Some(offset) = num(args, 1) else {
        ctx.files.error = 0;
        return Ok(int(0));
    };
    Ok(int(ctx.files.seek(handle, offset, num(args, 2).unwrap_or(0) as u32)))
}

/// hb_vfTrunc( pFile, [nOffset] ): ends the file at the offset.
fn hb_vftrunc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFTRUNC")?;
    let size = num(args, 1).unwrap_or(0).max(0) as u64;
    Ok(Value::Logical(ctx.files.truncate(handle, size)))
}

/// hb_vfSize( pFile | cFile, [lUseDirEntry] ): the bytes of a file.
fn hb_vfsize(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    if let Some(name) = text(args, 0) {
        let result = std::fs::metadata(path(ctx, name));
        return Ok(int(ctx.files.run(result).map_or(0, |m| m.len() as i64)));
    }
    let handle = handle(args, "HB_VFSIZE")?;
    let old = ctx.files.seek(handle, 0, 1);
    let size = ctx.files.seek(handle, 0, 2);
    ctx.files.seek(handle, old, 0);
    Ok(int(size))
}

/// hb_vfEof( pFile ).
fn hb_vfeof(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFEOF")?;
    Ok(Value::Logical(ctx.files.eof(handle)))
}

/// hb_vfFlush( pFile, [lDirtyOnly] ): writes are not kept in memory, so
/// there is nothing to do.
fn hb_vfflush(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    handle(args, "HB_VFFLUSH")?;
    ctx.files.error = 0;
    Ok(Value::Nil)
}

/// hb_vfCommit( pFile ).
fn hb_vfcommit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFCOMMIT")?;
    ctx.files.commit(handle);
    Ok(Value::Nil)
}

/// The arguments with the number of the file in place of the pointer.
fn with_number(args: &[Value], handle: i64) -> Vec<Value> {
    let mut args = args.to_vec();
    args[0] = int(handle);
    args
}

/// hb_vfLock( pFile, nStart, nLen, [nType] ).
fn hb_vflock(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFLOCK")?;
    super::paths::hb_flock(ctx, &with_number(args, handle))
}

/// hb_vfUnlock( pFile, nStart, nLen ).
fn hb_vfunlock(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let handle = handle(args, "HB_VFUNLOCK")?;
    super::paths::hb_funlock(ctx, &with_number(args, handle))
}

/// hb_vfHandle( pFile ): the number that FRead() and others take.
fn hb_vfhandle(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    Ok(int(handle(args, "HB_VFHANDLE")?))
}

/// hb_vfLoad( cFile, [nMaxSize] ): the whole file, or NIL.
fn hb_vfload(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    use std::io::Read;
    let Some(name) = text(args, 0) else {
        return Err(RtError::arg(2021, "HB_VFLOAD", args));
    };
    let limit = num(args, 1).filter(|&n| n > 0).map_or(u64::MAX, |n| n as u64);
    let result = std::fs::File::open(path(ctx, name)).and_then(|file| {
        let mut data = Vec::new();
        file.take(limit).read_to_end(&mut data).map(|_| data)
    });
    Ok(ctx.files.run(result).map_or(Value::Nil, Value::string))
}

/// hb_vfSave( cFile, cData ).
fn hb_vfsave(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(name), Some(data)) = (text(args, 0), text(args, 1)) else {
        return Err(RtError::arg(2021, "HB_VFSAVE", args));
    };
    let result = std::fs::write(path(ctx, name), data);
    Ok(Value::Logical(ctx.files.run(result).is_some()))
}

/// 0, or -1 and FError().
fn code(ctx: &mut Ctx<'_>, result: std::io::Result<()>) -> Result<Value> {
    Ok(int(ctx.files.run(result).map_or(-1, |()| 0)))
}

/// hb_vfMoveFile( cSource, cTarget ): renames the file, or copies it to
/// another volume.
fn hb_vfmovefile(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(from), Some(to)) = (text(args, 0), text(args, 1)) else {
        ctx.files.error = dos::FILE_NOT_FOUND;
        return Ok(int(-1));
    };
    let (from, to) = (path(ctx, from), path(ctx, to));
    let result = std::fs::rename(&from, &to)
        .or_else(|_| super::paths::copy(&from, &to).and_then(|()| std::fs::remove_file(&from)));
    code(ctx, result)
}

/// hb_vfDirMake( cDir ).
fn hb_vfdirmake(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let result = std::fs::create_dir(path(ctx, text(args, 0).unwrap_or(b"")));
    code(ctx, result)
}

/// hb_vfDirRemove( cDir ).
fn hb_vfdirremove(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let result = std::fs::remove_dir(path(ctx, text(args, 0).unwrap_or(b"")));
    code(ctx, result)
}

/// hb_vfIsLocal( cFile ): always, there are no other file systems.
fn hb_vfislocal(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value> {
    Ok(Value::Logical(true))
}
