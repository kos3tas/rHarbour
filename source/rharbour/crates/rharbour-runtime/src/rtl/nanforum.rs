//! Text files read and changed by lines (`FT_F*()`) and `FT_GetE()` of
//! the Nanforum library.
//!
//! After the documentation of Nanforum and the behaviour of Harbour
//! (`contrib/hbnf`, `fttext.c`): `FT_FUse()` gives a handle and changes go
//! to the file at once. The functions that only xHarbour has
//! (`contrib/libnf`) work on the same files.

use std::cell::RefCell;

use super::files::{int, num, path, text};
use crate::{Builtin, Ctx, RtError, Value};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("FT_GETE", get_environment),
    ("FT_FUSE", use_file),
    ("FT_FNEW", new_file),
    ("FT_FCLOSE", close),
    ("FT_FCLOSEALL", close_all),
    ("FT_FSELECT", select),
    ("FT_FACTIVE", active),
    ("FT_FALIAS", alias),
    ("FT_FFILENAME", file_name),
    ("FT_FWRITEENABLE", write_enabled),
    ("FT_FCHANGED", changed),
    ("FT_FFLUSH", flush),
    ("FT_FERROR", last_error),
    ("FT_FBUFFERSIZE", buffer_size),
    ("FT_FSETNEWLINE", set_new_line),
    ("FT_FOFFSET", offset),
    ("FT_FRECNO", record),
    ("FT_FLASTREC", last_record),
    ("FT_FLASTRE", last_record),
    ("FT_FBOF", is_bof),
    ("FT_FEOF", is_eof),
    ("FT_FGOTOP", go_top),
    ("FT_FGOBOTTOM", go_bottom),
    ("FT_FGOBOT", go_bottom),
    ("FT_FGOTO", go_to),
    ("FT_FSKIP", skip),
    ("FT_FSEEK", seek),
    ("FT_FRSEEK", seek_back),
    ("FT_FREADLN", read_line),
    ("FT_FREADLN_EX", read_line_skip),
    ("FT_FARRAY", array),
    ("FT_FWRITELN", write_line),
    ("FT_FWRITEL", write_line),
    ("FT_FAPPEND", append),
    ("FT_FINSERT", insert),
    ("FT_FDELETE", delete),
    ("FT_FDELETED", deleted),
    ("FT_FRECALL", deleted),
];

/// `FO_READWRITE + FO_SHARED`
const DEFAULT_MODE: i64 = 0x42;
const AREAS: usize = 255;

/// An open text file.
struct TextFile {
    handle: i64,
    name: Vec<u8>,
    alias: Vec<u8>,
    writable: bool,
    /// Number of the current line and where it begins.
    record: i64,
    offset: i64,
    bof: bool,
    eof: bool,
    /// The last line once it was looked for; forgotten after a change.
    last: Option<(i64, i64)>,
    changed: bool,
}

#[derive(Default)]
struct State {
    files: Vec<Option<TextFile>>,
    /// The current area, from 0.
    area: usize,
    error: i64,
    buffer: usize,
    new_line: Option<Vec<u8>>,
}

static STATE: crate::threads::Table<RefCell<State>> = crate::threads::Table::new("nanforum", || {
    RefCell::new(State { buffer: 4096, ..State::default() })
});

/// Runs `f` with the state; `f` must not run code of the program.
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// Runs `f` with the current file, if there is one, and keeps the error.
fn with_file<T>(
    ctx: &mut Ctx<'_>,
    none: T,
    f: impl FnOnce(&mut TextFile, &mut Ctx<'_>, usize, &[u8]) -> T,
) -> T {
    with(|state| {
        let new_line = state.new_line.clone().unwrap_or_else(system_new_line);
        let (area, size) = (state.area, state.buffer);
        match state.files.get_mut(area) {
            Some(Some(file)) => {
                ctx.files.error = 0;
                let result = f(file, ctx, size, &new_line);
                state.error = i64::from(ctx.files.error);
                result
            }
            _ => none,
        }
    })
}

fn system_new_line() -> Vec<u8> {
    if cfg!(windows) { b"\r\n".to_vec() } else { b"\n".to_vec() }
}

/// A line in the file: how long its text is and how long its end; 0 when
/// the file ends without one.
struct Line {
    text: i64,
    end: i64,
}

impl TextFile {
    fn read_at(&self, ctx: &mut Ctx<'_>, offset: i64, length: usize) -> Vec<u8> {
        let mut data = vec![0; length];
        ctx.files.seek(self.handle, offset, 0);
        let read = ctx.files.read(self.handle, &mut data);
        data.truncate(read);
        data
    }

    fn size(&self, ctx: &mut Ctx<'_>) -> i64 {
        ctx.files.seek(self.handle, 0, 2)
    }

    /// The line that begins at `offset`; CR LF, LF and CR end lines.
    fn line_at(&self, ctx: &mut Ctx<'_>, offset: i64, size: usize) -> Line {
        let mut at = offset;
        loop {
            let data = self.read_at(ctx, at, size);
            if let Some(i) = data.iter().position(|&b| b == b'\n' || b == b'\r') {
                let next = match data.get(i + 1) {
                    Some(&b) => Some(b),
                    None => self.read_at(ctx, at + i as i64 + 1, 1).first().copied(),
                };
                let pair = data[i] == b'\r' && next == Some(b'\n');
                return Line { text: at + i as i64 - offset, end: if pair { 2 } else { 1 } };
            }
            at += data.len() as i64;
            if data.len() < size {
                return Line { text: at - offset, end: 0 };
            }
        }
    }

    /// Where the line after the one at `offset` begins, if there is one.
    fn next(&self, ctx: &mut Ctx<'_>, offset: i64, size: usize, length: i64) -> Option<i64> {
        let line = self.line_at(ctx, offset, size);
        let next = offset + line.text + line.end;
        (line.end > 0 && next < length).then_some(next)
    }

    /// Moves by up to `count` lines; returns by how many it did.
    fn skip(&mut self, ctx: &mut Ctx<'_>, count: i64, size: usize) -> i64 {
        self.bof = false;
        self.eof = false;
        let mut done = 0;
        if count >= 0 {
            let length = self.size(ctx);
            while done < count {
                let Some(next) = self.next(ctx, self.offset, size, length) else {
                    self.eof = true;
                    self.last = Some((self.record, self.offset));
                    break;
                };
                self.offset = next;
                self.record += 1;
                done += 1;
            }
            return done;
        }
        while done < -count {
            if self.record <= 1 || self.offset == 0 {
                self.bof = true;
                self.record = 1;
                self.offset = 0;
                break;
            }
            self.offset = self.previous(ctx, size);
            self.record -= 1;
            done += 1;
        }
        done
    }

    /// Where the line before the current one begins.
    fn previous(&self, ctx: &mut Ctx<'_>, size: usize) -> i64 {
        // The end of that line is just before the current one.
        let tail = self.read_at(ctx, (self.offset - 2).max(0), 2.min(self.offset) as usize);
        let mut end = self.offset - if tail == b"\r\n" { 2 } else { 1 };
        while end > 0 {
            let from = (end - size as i64).max(0);
            let data = self.read_at(ctx, from, (end - from) as usize);
            if let Some(i) = data.iter().rposition(|&b| b == b'\n' || b == b'\r') {
                return from + i as i64 + 1;
            }
            end = from;
        }
        0
    }

    fn go(&mut self, record: i64, offset: i64) {
        self.record = record;
        self.offset = offset;
        self.bof = false;
        self.eof = false;
    }

    /// Goes to a line by its number; stops at the last one.
    fn go_to(&mut self, ctx: &mut Ctx<'_>, record: i64, size: usize) {
        if record < self.record / 2 {
            self.go(1, 0);
        }
        let count = record - self.record;
        self.skip(ctx, count, size);
    }

    fn last(&mut self, ctx: &mut Ctx<'_>, size: usize) -> (i64, i64) {
        if let Some(last) = self.last {
            return last;
        }
        let length = self.size(ctx);
        let (mut record, mut offset) = (self.record, self.offset);
        if offset >= length {
            (record, offset) = (1, 0);
        }
        while let Some(next) = self.next(ctx, offset, size, length) {
            offset = next;
            record += 1;
        }
        self.last = Some((record, offset));
        (record, offset)
    }

    fn text(&self, ctx: &mut Ctx<'_>, offset: i64, size: usize) -> Vec<u8> {
        let line = self.line_at(ctx, offset, size);
        self.read_at(ctx, offset, line.text as usize)
    }

    /// Puts `data` in place of `old` bytes at `offset`; the rest of the
    /// file moves.
    fn replace(&mut self, ctx: &mut Ctx<'_>, offset: i64, old: i64, data: &[u8]) -> bool {
        let new = data.len() as i64;
        let length = self.size(ctx);
        let old = old.min((length - offset).max(0));
        self.last = None;
        self.changed = true;
        const BLOCK: i64 = 1 << 16;
        if new > old {
            // From the end, so that nothing is lost.
            let mut at = length;
            while at > offset + old {
                let from = (at - BLOCK).max(offset + old);
                let block = self.read_at(ctx, from, (at - from) as usize);
                if !self.write_at(ctx, from + new - old, &block) {
                    return false;
                }
                at = from;
            }
        } else if new < old {
            let mut at = offset + old;
            while at < length {
                let block = self.read_at(ctx, at, BLOCK.min(length - at) as usize);
                if block.is_empty() || !self.write_at(ctx, at + new - old, &block) {
                    return false;
                }
                at += block.len() as i64;
            }
            ctx.files.seek(self.handle, length + new - old, 0);
            ctx.files.write(self.handle, &[], ctx.out);
            if ctx.files.error != 0 {
                return false;
            }
        }
        data.is_empty() || self.write_at(ctx, offset, data)
    }

    fn write_at(&self, ctx: &mut Ctx<'_>, offset: i64, data: &[u8]) -> bool {
        ctx.files.seek(self.handle, offset, 0);
        ctx.files.write(self.handle, data, ctx.out) == data.len()
    }
}

/// The area named by argument `n` (its number or alias), else the current
/// one.
fn area_of(state: &State, args: &[Value], n: usize) -> Option<usize> {
    if let Some(name) = text(args, n) {
        return state.files.iter().position(|file| {
            file.as_ref().is_some_and(|f| f.alias.eq_ignore_ascii_case(name))
        });
    }
    match num(args, n) {
        Some(area) => usize::try_from(area - 1).ok(),
        None => Some(state.area),
    }
}

fn file_of<'a>(state: &'a State, args: &[Value]) -> Option<&'a TextFile> {
    state.files.get(area_of(state, args, 0)?)?.as_ref()
}

fn put(state: &mut State, area: usize, file: Option<TextFile>) {
    if state.files.len() <= area {
        state.files.resize_with(area + 1, || None);
    }
    state.files[area] = file;
}

/// Closes the file of an area; whether there was one.
fn close_area(ctx: &mut Ctx<'_>, state: &mut State, area: usize) -> bool {
    match state.files.get_mut(area).and_then(Option::take) {
        Some(file) => {
            ctx.files.close(file.handle);
            true
        }
        None => false,
    }
}

/// FT_FUse( [cFile], [nMode], [cAlias] ): opens a file in the current area
/// in place of the one there: its handle, -1 after an error and 0 without
/// a name.
fn use_file(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with(|state| {
        close_area(ctx, state, state.area);
        state.error = 0;
        let Some(name) = text(args, 0) else {
            return 0;
        };
        let mode = num(args, 1).unwrap_or(DEFAULT_MODE);
        let path = path(ctx, name);
        let handle = ctx.files.open(path, mode as u32 & 0xFF);
        state.error = i64::from(ctx.files.error);
        if handle >= 0 {
            let alias = text(args, 2).filter(|a| !a.is_empty()).map_or_else(
                || {
                    let start = name.iter().rposition(|b| b"/\\:".contains(b)).map_or(0, |i| i + 1);
                    let base = &name[start..];
                    let end = base.iter().rposition(|&b| b == b'.').filter(|&i| i > 0);
                    base[..end.unwrap_or(base.len())].to_vec()
                },
                <[u8]>::to_vec,
            );
            let file = TextFile {
                handle,
                name: name.to_vec(),
                alias: alias.to_ascii_uppercase(),
                writable: mode & 3 != 0,
                record: 1,
                offset: 0,
                bof: false,
                eof: false,
                last: None,
                changed: false,
            };
            put(state, state.area, Some(file));
        }
        handle
    })))
}

/// FT_FNew( cFile ) of xHarbour: creates an empty file and uses it.
fn new_file(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0).filter(|n| !n.is_empty()) else {
        return Ok(Value::Logical(false));
    };
    let path = path(ctx, name);
    let handle = ctx.files.create(path, 0, 0);
    if handle < 0 {
        with(|state| state.error = i64::from(ctx.files.error));
        return Ok(Value::Logical(false));
    }
    ctx.files.close(handle);
    let opened = use_file(ctx, &args[..1])?;
    Ok(Value::Logical(opened.as_f64().is_some_and(|n| n >= 0.0)))
}

/// FT_FClose( [nArea | cAlias] ) of xHarbour.
fn close(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with(|state| {
        area_of(state, args, 0).is_some_and(|area| close_area(ctx, state, area))
    })))
}

/// FT_FCloseAll() of xHarbour.
fn close_all(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    with(|state| {
        for area in 0..state.files.len() {
            close_area(ctx, state, area);
        }
        state.area = 0;
    });
    Ok(Value::Nil)
}

/// FT_FSelect( [nArea | cAlias] ) -> the old area; 0 selects a free one.
fn select(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with(|state| {
        let old = state.area as i64 + 1;
        let free = || {
            let used = |area: usize| matches!(state.files.get(area), Some(Some(_)));
            (0..AREAS).find(|&area| !used(area)).unwrap_or(state.area)
        };
        let new = if num(args, 0) == Some(0) {
            free()
        } else {
            match area_of(state, args, 0) {
                Some(area) => area,
                None if text(args, 0).is_some() => free(),
                None => state.area,
            }
        };
        if new < AREAS {
            state.area = new;
        }
        old
    })))
}

fn active(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with(|state| file_of(state, &[]).is_some())))
}

fn alias(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(with(|state| {
        file_of(state, args).map(|file| file.alias.clone()).unwrap_or_default()
    })))
}

fn file_name(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(with(|state| {
        file_of(state, args).map(|file| file.name.clone()).unwrap_or_default()
    })))
}

fn write_enabled(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with(|state| file_of(state, args).is_some_and(|file| file.writable))))
}

/// FT_FChanged( [nArea] ): whether the file changed since it was opened or
/// since FT_FFlush().
fn changed(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with(|state| file_of(state, args).is_some_and(|file| file.changed))))
}

/// FT_FFlush(): makes the system write the changes to the disk.
fn flush(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with_file(ctx, false, |file, ctx, _, _| {
        let changed = std::mem::take(&mut file.changed);
        if changed {
            ctx.files.commit(file.handle);
        }
        changed && ctx.files.error == 0
    })))
}

fn last_error(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with(|state| state.error)))
}

/// FT_FBufferSize( [nBytes] ) -> the old size: how much is read at once.
fn buffer_size(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with(|state| {
        let old = state.buffer;
        if let Some(size) = num(args, 0).filter(|&n| n > 0) {
            state.buffer = size.min(1 << 24) as usize;
        }
        old as i64
    })))
}

/// FT_FSetNewLine( [cNewLine] ) -> the old one: how written lines end.
fn set_new_line(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(with(|state| {
        let old = state.new_line.clone().unwrap_or_else(system_new_line);
        if let Some(new) = text(args, 0) {
            state.new_line = Some(new.to_vec());
        }
        old
    })))
}

fn offset(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with_file(ctx, 0, |file, _, _, _| file.offset)))
}

fn record(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with_file(ctx, 0, |file, _, _, _| file.record)))
}

fn last_record(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(int(with_file(ctx, 0, |file, ctx, size, _| file.last(ctx, size).0)))
}

fn is_bof(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with_file(ctx, false, |file, _, _, _| file.bof)))
}

/// FT_FEof(): .T. after a step behind the last line; without a file too,
/// so that a loop ends.
fn is_eof(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(with_file(ctx, true, |file, _, _, _| file.eof)))
}

fn go_top(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    with_file(ctx, (), |file, _, _, _| file.go(1, 0));
    Ok(Value::Nil)
}

fn go_bottom(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    with_file(ctx, (), |file, ctx, size, _| {
        let (record, offset) = file.last(ctx, size);
        file.go(record, offset);
    });
    Ok(Value::Nil)
}

/// FT_FGoto( nLine ); 0 looks for the current line again from the top,
/// after another program changed the file.
fn go_to(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let target = num(args, 0).unwrap_or(0);
    with_file(ctx, (), |file, ctx, size, _| {
        if target == 0 {
            let record = file.record;
            file.last = None;
            file.go(1, 0);
            file.skip(ctx, record - 1, size);
        } else {
            file.go_to(ctx, target, size);
        }
    });
    Ok(Value::Nil)
}

/// FT_FSkip( [nLines] ) -> how many lines it really moved.
fn skip(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let count = num(args, 0).unwrap_or(1);
    Ok(int(with_file(ctx, 0, |file, ctx, size, _| {
        if count == 0 { 0 } else { file.skip(ctx, count, size) }
    })))
}

fn find(ctx: &mut Ctx<'_>, args: &[Value], back: bool) -> Result<Value, RtError> {
    let Some(wanted) = text(args, 0) else {
        return Ok(Value::Logical(false));
    };
    Ok(Value::Logical(with_file(ctx, false, |file, ctx, size, _| {
        let (count, _) = file.last(ctx, size);
        file.go(1, 0);
        let mut found = None;
        for step in 0..count {
            if step > 0 {
                file.skip(ctx, 1, size);
            }
            if file.read_at(ctx, file.offset, wanted.len()) == wanted {
                found = Some((file.record, file.offset));
                if !back {
                    break;
                }
            }
        }
        if let Some((record, offset)) = found {
            file.go(record, offset);
        } else {
            file.eof = true;
        }
        found.is_some()
    })))
}

/// FT_FSeek( cText ) of xHarbour: goes to the first line that begins with
/// the text, else to the end.
fn seek(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    find(ctx, args, false)
}

/// FT_FRSeek( cText ) of xHarbour: the last such line.
fn seek_back(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    find(ctx, args, true)
}

/// Runs `f` on the line of argument `n` and comes back.
fn on_line<T>(
    file: &mut TextFile,
    ctx: &mut Ctx<'_>,
    size: usize,
    line: Option<i64>,
    f: impl FnOnce(&mut TextFile, &mut Ctx<'_>) -> T,
) -> Option<T> {
    let Some(line) = line else {
        return Some(f(file, ctx));
    };
    let old = (file.record, file.offset, file.bof, file.eof);
    file.go_to(ctx, line, size);
    let found = line > 0 && file.record == line;
    let result = found.then(|| f(file, ctx));
    if file.changed && line < old.0 {
        // The lines before the old one have moved it.
        file.go(1, 0);
        file.skip(ctx, old.0 - 1, size);
    } else {
        (file.record, file.offset) = (old.0, old.1);
    }
    (file.bof, file.eof) = (old.2, old.3);
    result
}

/// FT_FReadLn( [nLine] ) -> the text of the current line or of another.
fn read_line(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = num(args, 0);
    Ok(Value::string(with_file(ctx, Vec::new(), |file, ctx, size, _| {
        on_line(file, ctx, size, line, |file, ctx| file.text(ctx, file.offset, size))
            .unwrap_or_default()
    })))
}

/// FT_FReadLn_Ex() of xHarbour: reads the line and goes to the next one.
fn read_line_skip(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(with_file(ctx, Vec::new(), |file, ctx, size, _| {
        if file.eof {
            return Vec::new();
        }
        let text = file.text(ctx, file.offset, size);
        file.skip(ctx, 1, size);
        text
    })))
}

/// FT_FArray() of xHarbour -> all lines.
fn array(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let lines = with_file(ctx, None, |file, ctx, size, _| {
        let length = file.size(ctx);
        let mut lines = Vec::new();
        let mut offset = 0;
        while offset < length {
            let line = file.line_at(ctx, offset, size);
            lines.push(Value::string(file.read_at(ctx, offset, line.text as usize)));
            offset += line.text + line.end;
        }
        Some(lines)
    });
    Ok(match lines {
        Some(lines) => ctx.heap.array(lines),
        None => Value::Nil,
    })
}

/// FT_FWriteLn( cText, [lInsert | nLine] ): writes over the current line,
/// before it, or over another one.
fn write_line(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let new = text(args, 0).unwrap_or_default();
    let insert = matches!(args.get(1), Some(Value::Logical(true)));
    let line = num(args, 1).filter(|_| args.get(1).is_some_and(Value::is_numeric));
    Ok(Value::Logical(with_file(ctx, false, |file, ctx, size, new_line| {
        on_line(file, ctx, size, line, |file, ctx| {
            let old = file.line_at(ctx, file.offset, size);
            let mut data = new.to_vec();
            if insert || old.end == 0 {
                data.extend_from_slice(new_line);
            }
            let old = if insert { 0 } else { old.text };
            file.replace(ctx, file.offset, old, &data)
        })
        .unwrap_or(false)
    })))
}

/// FT_FAppend( [nLines], [cText] ): goes to a new line after the last one;
/// the ones before it are blank. The line itself is in the file once
/// FT_FWriteLn() writes it or the text is given (as in xHarbour).
fn append(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let count = num(args, 0).unwrap_or(1).max(0);
    let given = text(args, 1);
    Ok(Value::Logical(with_file(ctx, false, |file, ctx, size, new_line| {
        let (record, offset) = file.last(ctx, size);
        let line = file.line_at(ctx, offset, size);
        let mut end = offset + line.text + line.end;
        let empty = end == 0;
        let mut data = Vec::new();
        if line.end == 0 && !empty {
            data.extend_from_slice(new_line);
        }
        let add = |data: &mut Vec<u8>| {
            data.extend_from_slice(given.unwrap_or_default());
            data.extend_from_slice(new_line);
        };
        for _ in 1..count {
            add(&mut data);
        }
        let start = end + data.len() as i64;
        if given.is_some() && count > 0 {
            add(&mut data);
        }
        let ok = data.is_empty() || file.write_at(ctx, end, &data);
        if !data.is_empty() {
            file.changed = true;
        }
        end = start;
        file.last = None;
        if count > 0 {
            file.go(record + count - i64::from(empty), end);
        }
        ok
    })))
}

/// FT_FInsert( [nLines] ): blank lines before the current one, which is
/// then the first of them.
fn insert(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let count = num(args, 0).unwrap_or(1).max(0) as usize;
    Ok(Value::Logical(with_file(ctx, false, |file, ctx, _, new_line| {
        file.replace(ctx, file.offset, 0, &new_line.repeat(count))
    })))
}

/// FT_FDelete( [nLines] ): takes lines out of the file; the next one is
/// then the current one. Behind the last line FT_FEof() is .T.
fn delete(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let count = num(args, 0).unwrap_or(1);
    Ok(Value::Logical(with_file(ctx, false, |file, ctx, size, _| {
        let length = file.size(ctx);
        let mut end = file.offset;
        for _ in 0..count {
            let line = file.line_at(ctx, end, size);
            end = (end + line.text + line.end).min(length);
        }
        let ok = file.replace(ctx, file.offset, end - file.offset, &[]);
        if end >= length {
            let last = file.last(ctx, size);
            file.go(last.0, last.1);
            file.eof = true;
        }
        ok
    })))
}

/// FT_FDeleted(), FT_FRecall() of xHarbour: it deletes lines when it closes
/// the file; here they are gone at once.
fn deleted(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(false))
}

/// FT_GetE( [@cList | aList] ) -> the number of variables of the
/// environment; they go into the list as "NAME=value", in a string each
/// with CR LF.
fn get_environment(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let page = ctx.settings.codepage;
    let list: Vec<Vec<u8>> = std::env::vars_os()
        .map(|(name, value)| {
            let mut line = crate::fs::name_bytes(&name, page);
            line.push(b'=');
            line.extend(crate::fs::name_bytes(&value, page));
            line
        })
        .collect();
    match args.first() {
        Some(Value::Array(array)) => {
            for (item, line) in ctx.heap.items_mut(*array).iter_mut().zip(&list) {
                *item = Value::string(line.clone());
            }
        }
        Some(Value::String(..)) => {
            let mut all = Vec::new();
            for line in &list {
                all.extend_from_slice(line);
                all.extend_from_slice(b"\r\n");
            }
            ctx.set_ref(0, Value::string(all));
        }
        _ => {}
    }
    Ok(int(list.len() as i64))
}
