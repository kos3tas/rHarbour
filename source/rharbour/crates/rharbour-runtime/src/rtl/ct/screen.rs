//! Screen effects of CT (`source/ct/screen2.c` of xHarbour): text that is
//! written character by character with a pause between them.

use super::{long, num, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SAYDOWN", saydown),
    ("SAYMOVEIN", saymovein),
];

/// The pause (argument 2, 4 milliseconds by default) and the position
/// (arguments 3 and 4, the cursor by default); `None` off the screen.
fn place(ctx: &Ctx<'_>, args: &[Value]) -> Option<(u64, i32, i32)> {
    let delay = if num(args, 1).is_some() { long(args, 1) } else { 4 };
    let (row, col) = ctx.gt.pos();
    let row = num(args, 2).map_or(row, |n| n as i64 as i32);
    let col = num(args, 3).map_or(col, |n| n as i64 as i32);
    let on_screen =
        row >= 0 && col >= 0 && row <= ctx.gt.max_row() && col <= ctx.gt.max_col();
    on_screen.then_some((delay.max(0) as u64, row, col))
}

pub(super) fn pause(ms: u64) {
    if ms > 0 {
        crate::threads::sleep(std::time::Duration::from_millis(ms));
    }
}

/// SayDown( cText, [nDelay], [nRow], [nCol] ): the text from top to
/// bottom, cut at the last row; "".
fn saydown(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = text(args, 0).unwrap_or(b"");
    if line.is_empty() {
        return Ok(Value::string(""));
    }
    if let Some((delay, row, col)) = place(ctx, args) {
        let rows = (ctx.gt.max_row() - row + 1) as usize;
        for (i, &c) in line.iter().take(rows).enumerate() {
            ctx.gt.put_text_color(ctx.out, row + i as i32, col, &[c], None);
            pause(delay);
        }
    }
    Ok(Value::string(""))
}

/// SayMoveIn( cText, [nDelay], [nRow], [nCol], [lBack] ): the text slides
/// in from the right edge of its place (from the left with lBack); the
/// cursor goes after it. "".
fn saymovein(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = text(args, 0).unwrap_or(b"");
    if line.is_empty() {
        return Ok(Value::string(""));
    }
    let back = matches!(args.get(4), Some(Value::Logical(true)));
    let Some((delay, row, start_col)) = place(ctx, args) else {
        return Ok(Value::string(""));
    };
    let max_col = ctx.gt.max_col();
    let len = line.len() as i32;
    // Each step shows `shown` characters; the text moves one column.
    let mut col = if back { start_col + len - 1 } else { start_col };
    let mut first = if back { 0 } else { line.len() - 1 };
    let mut shown = 1usize;
    for _ in 0..line.len() {
        if !back || col <= max_col {
            let end = (first + shown).min(line.len());
            ctx.gt.put_text_color(ctx.out, row, col, &line[first..end], None);
        }
        if back {
            col -= 1;
        } else {
            first = first.saturating_sub(1);
        }
        if shown as i32 + col <= max_col {
            shown += 1;
        }
        pause(delay);
    }
    ctx.gt.set_pos(ctx.out, row, start_col + len);
    Ok(Value::string(""))
}
