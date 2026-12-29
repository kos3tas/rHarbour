//! CT screen functions (`source/ct/screen1.c`, `screen2.c`, `screen3.prg`,
//! `cursor.c` of xHarbour).

use super::screen::pause;
use super::{int, logical, long, num, text};
use crate::error::RtError;
use crate::gt::{self, Cell};
use crate::value::Value;
use crate::{date, Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SCREENATTR", screen_attr),
    ("SCREENMIX", screen_mix),
    ("SAYSCREEN", say_screen),
    ("CLEARWIN", clear_win),
    ("CLWIN", cl_win),
    ("CLEAREOL", clear_eol),
    ("CLEOL", cl_eol),
    ("INVERTWIN", invert_win),
    ("UNTEXTWIN", untext_win),
    ("CHARWIN", char_win),
    ("COLORWIN", color_win),
    ("COLORREPL", color_repl),
    ("SCREENTEXT", screen_text),
    ("SCREENSTR", screen_str),
    ("STRSCREEN", str_screen),
    ("SAYSPREAD", say_spread),
    ("CLEARSLOW", clear_slow),
    ("SAVECURSOR", save_cursor),
    ("RESTCURSOR", rest_cursor),
    ("_HB_CTDSPTIME", display_time),
    ("__HBCT_DSPTIME", display_time),
    ("HBCT_MAXROW", max_row),
    ("HBCT_MAXCOL", max_col),
];

type Outcome = Result<Value, RtError>;

/// `hb_parni()`.
fn int_arg(args: &[Value], index: usize, default: i32) -> i32 {
    num(args, index).map_or(default, |_| long(args, index) as i32)
}

fn nothing() -> Outcome {
    Ok(Value::string(""))
}

/// A color argument: a number or a color string (black for one that is
/// not a color), the color of `SetClearA()` by default.
fn color(ctx: &Ctx<'_>, args: &[Value], index: usize) -> u8 {
    given_color(args, index).unwrap_or_else(|| ctx.gt.clear_color())
}

fn given_color(args: &[Value], index: usize) -> Option<u8> {
    match text(args, index) {
        Some(s) => Some(gt::color_to_n(s).max(0) as u8),
        None => num(args, index).map(|_| long(args, index) as u8),
    }
}

/// A character argument: a code or a string.
fn given_char(args: &[Value], index: usize) -> Option<u8> {
    match text(args, index) {
        Some(s) => s.first().copied(),
        None => num(args, index).map(|_| long(args, index) as u8),
    }
}

/// A character argument, the one of `SetClearB()` by default; an empty
/// string is Chr( 0 ).
fn char_or_clear(ctx: &Ctx<'_>, args: &[Value], index: usize) -> u8 {
    match text(args, index) {
        Some(s) => s.first().copied().unwrap_or(0),
        None => given_char(args, index).unwrap_or_else(|| ctx.gt.clear_char()),
    }
}

/// The position in arguments `index` and `index + 1`, the cursor by
/// default; `None` off the screen.
fn position(ctx: &Ctx<'_>, args: &[Value], index: usize) -> Option<(i32, i32)> {
    let (row, col) = ctx.gt.pos();
    let (row, col) = (int_arg(args, index, row), int_arg(args, index + 1, col));
    let on_screen = row >= 0 && col >= 0 && row <= ctx.gt.max_row() && col <= ctx.gt.max_col();
    on_screen.then_some((row, col))
}

/// The window in arguments 1 to 4: from the cursor to the end of the
/// screen by default. `None` when it is empty or begins off the screen.
fn area(ctx: &Ctx<'_>, args: &[Value]) -> Option<[i32; 4]> {
    let (row, col) = ctx.gt.pos();
    let (max_row, max_col) = (ctx.gt.max_row(), ctx.gt.max_col());
    let top = int_arg(args, 0, row);
    let left = int_arg(args, 1, col);
    let bottom = int_arg(args, 2, max_row).min(max_row);
    let right = int_arg(args, 3, max_col).min(max_col);
    (top >= 0 && left >= 0 && top <= bottom && left <= right).then_some([top, left, bottom, right])
}

/// Changes the cells of an area.
fn change(ctx: &mut Ctx<'_>, [top, left, bottom, right]: [i32; 4], f: impl Fn(Cell) -> Cell) {
    ctx.gt.disp_begin();
    for row in top..=bottom {
        for col in left..=right {
            if let Some(cell) = ctx.gt.cell(row, col) {
                ctx.gt.put(ctx.out, row, col, f(cell));
            }
        }
    }
    ctx.gt.disp_end(ctx.out);
}

/// ScreenAttr( [nRow], [nCol] ): the color of a character on the screen.
fn screen_attr(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let (row, col) = ctx.gt.pos();
    let cell = ctx.gt.cell(int_arg(args, 0, row), int_arg(args, 1, col));
    Ok(int(cell.map_or(0, |c| i64::from(c.color))))
}

/// Writes characters in a block: a line that reaches the right edge goes
/// on in the next row at the same column, up to the last row.
fn block(ctx: &mut Ctx<'_>, start: (i32, i32), chars: &[u8], f: impl Fn(usize, Cell) -> Cell) {
    let (mut row, mut col) = start;
    ctx.gt.disp_begin();
    let mut i = 0;
    while i < chars.len() {
        match ctx.gt.cell(row, col).filter(|_| col <= ctx.gt.max_col()) {
            Some(cell) => {
                ctx.gt.put(ctx.out, row, col, f(i, Cell { ch: chars[i], ..cell }));
                i += 1;
                col += 1;
            }
            None => {
                row += 1;
                col = start.1;
                if row > ctx.gt.max_row() {
                    break;
                }
            }
        }
    }
    ctx.gt.disp_end(ctx.out);
}

/// ScreenMix( cText, cAttributes, [nRow], [nCol] ): characters with their
/// colors, the colors repeated.
fn screen_mix(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let chars = text(args, 0).unwrap_or(b"");
    let colors = text(args, 1).filter(|s| !s.is_empty()).unwrap_or(b" ");
    if let Some(start) = position(ctx, args, 2) {
        block(ctx, start, chars, |i, cell| Cell {
            color: colors[i % colors.len()],
            attr: 0,
            ..cell
        });
    }
    nothing()
}

/// SayScreen( cText, [nRow], [nCol] ): characters in the colors that are
/// on the screen.
fn say_screen(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let chars = text(args, 0).unwrap_or(b"");
    if let Some(start) = position(ctx, args, 1) {
        block(ctx, start, chars, |_, cell| cell);
    }
    nothing()
}

fn clear(ctx: &mut Ctx<'_>, area: Option<[i32; 4]>, color: u8, ch: u8) -> Outcome {
    if let Some([top, left, bottom, right]) = area {
        ctx.gt.scroll(ctx.out, top, left, bottom, right, 0, 0, Some(color), Some(ch));
    }
    nothing()
}

/// ClearWin( [nTop], [nLeft], [nBottom], [nRight], [cnColor], [cnChar] ).
fn clear_win(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let (color, ch) = (color(ctx, args, 4), char_or_clear(ctx, args, 5));
    clear(ctx, area(ctx, args), color, ch)
}

/// ClWin( [nRow], [nCol] ): clears to the end of the screen in "W/N".
fn cl_win(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let args = &args[..args.len().min(2)];
    clear(ctx, area(ctx, args), 7, b' ')
}

/// The rest of a row for ClearEol() and ClEol().
fn end_of_line(ctx: &Ctx<'_>, args: &[Value]) -> Option<[i32; 4]> {
    let row = Value::int_push(i64::from(int_arg(args, 0, ctx.gt.pos().0)));
    let col = args.get(1).cloned().unwrap_or(Value::Nil);
    area(ctx, &[row.clone(), col, row])
}

/// ClearEol( [nRow], [nCol], [cnColor], [cnChar] ).
fn clear_eol(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let (color, ch) = (color(ctx, args, 2), char_or_clear(ctx, args, 3));
    clear(ctx, end_of_line(ctx, args), color, ch)
}

/// ClEol( [nRow], [nCol] ): in "W/N".
fn cl_eol(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    clear(ctx, end_of_line(ctx, args), 7, b' ')
}

/// InvertWin( [nTop], [nLeft], [nBottom], [nRight] ): exchanges the
/// foreground and the background, not the intensity and blinking.
fn invert_win(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    if let Some(area) = area(ctx, args) {
        change(ctx, area, |cell| Cell {
            color: cell.color & 0x88 | (cell.color & 0x07) << 4 | cell.color >> 4 & 0x07,
            ..cell
        });
    }
    nothing()
}

/// UnTextWin( [nTop], [nLeft], [nBottom], [nRight], [cnReplace],
/// [cnFrom], [cnTo] ): replaces every character outside of a range (the
/// box characters 176 to 223).
fn untext_win(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let replace = char_or_clear(ctx, args, 4);
    let from = given_char(args, 5).unwrap_or(176);
    let to = given_char(args, 6).unwrap_or(223);
    if let Some(area) = area(ctx, args) {
        change(ctx, area, |cell| {
            let outside = if from <= to {
                cell.ch < from || cell.ch > to
            } else {
                cell.ch > to && cell.ch < from
            };
            Cell {
                ch: if outside { replace } else { cell.ch },
                ..cell
            }
        });
    }
    nothing()
}

/// CharWin( [nTop], [nLeft], [nBottom], [nRight], [cnNew], [cnOld] ):
/// replaces a character, every one without cnOld.
fn char_win(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let new = char_or_clear(ctx, args, 4);
    let old = given_char(args, 5);
    if let Some(area) = area(ctx, args) {
        change(ctx, area, |cell| Cell {
            ch: if old.map_or(true, |c| c == cell.ch) { new } else { cell.ch },
            ..cell
        });
    }
    nothing()
}

fn recolor(ctx: &mut Ctx<'_>, area: [i32; 4], new: u8, old: Option<u8>) {
    change(ctx, area, |cell| Cell {
        color: if old.map_or(true, |c| c == cell.color) { new } else { cell.color },
        ..cell
    });
}

/// ColorWin( [nTop], [nLeft], [nBottom], [nRight], [cnNew], [cnOld] ):
/// replaces a color, every one without cnOld.
fn color_win(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let new = color(ctx, args, 4);
    if let Some(area) = area(ctx, args) {
        recolor(ctx, area, new, given_color(args, 5));
    }
    nothing()
}

/// ColorRepl( [cnNew], [cnOld] ): the same on the whole screen.
fn color_repl(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let new = color(ctx, args, 0);
    let area = [0, 0, ctx.gt.max_row(), ctx.gt.max_col()];
    recolor(ctx, area, new, given_color(args, 1));
    nothing()
}

/// ScreenText( [nTop], [nLeft], [nBottom], [nRight] ): the characters of
/// a window without the colors.
fn screen_text(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let Some([top, left, bottom, right]) = area(ctx, args) else {
        return nothing();
    };
    let pairs = ctx.gt.save(top, left, bottom, right);
    Ok(Value::string(pairs.iter().copied().step_by(2).collect::<Vec<u8>>()))
}

/// ScreenStr( [nRow], [nCol], [nCount] ): characters and colors of the
/// block from a position to the end of the screen, at most nCount.
fn screen_str(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let count = num(args, 2).map_or(usize::MAX, |_| long(args, 2) as usize);
    let Some((row, col)) = position(ctx, args, 0) else {
        return nothing();
    };
    let mut pairs = ctx.gt.save(row, col, ctx.gt.max_row(), ctx.gt.max_col());
    pairs.truncate(count.saturating_mul(2));
    Ok(Value::string(pairs))
}

/// StrScreen( cPairs, [nRow], [nCol] ): puts back a string of
/// `ScreenStr()`.
fn str_screen(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let pairs = text(args, 0).unwrap_or(b"");
    if let Some((row, col)) = position(ctx, args, 1).filter(|_| pairs.len() > 1) {
        let (bottom, right) = (ctx.gt.max_row(), ctx.gt.max_col());
        ctx.gt.rest(ctx.out, row, col, bottom, right, pairs);
    }
    nothing()
}

/// SaySpread( cText, [nDelay], [nRow], [nCol] ): a text that opens from
/// its middle at nCol (the middle of the screen).
fn say_spread(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let line = text(args, 0).unwrap_or(b"");
    let delay = if num(args, 1).is_some() { long(args, 1) } else { 4 };
    let (max_row, max_col) = (ctx.gt.max_row(), ctx.gt.max_col());
    let row = int_arg(args, 2, ctx.gt.pos().0);
    let mut col = int_arg(args, 3, max_col >> 1);
    if line.is_empty() || row < 0 || col < 0 || row > max_row || col > max_col {
        return nothing();
    }
    let mut first = line.len() / 2;
    let mut shown = line.len() % 2;
    if shown == 0 {
        shown = 2;
        first -= 1;
    }
    loop {
        let end = first + shown.min((max_col - col + 1) as usize);
        ctx.gt.put_text_color(ctx.out, row, col, &line[first..end], None);
        pause(delay.max(0) as u64);
        if first == 0 || col == 0 {
            break;
        }
        first -= 1;
        col -= 1;
        shown += 2;
    }
    nothing()
}

/// ClearSlow( [nDelay], [nTop], [nLeft], [nBottom], [nRight], [cnChar] ):
/// clears a window from its edges to the middle.
fn clear_slow(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let delay = long(args, 0).max(0) as u64;
    let mut top = int_arg(args, 1, 0);
    let mut left = int_arg(args, 2, 0);
    let mut bottom = int_arg(args, 3, ctx.gt.max_row());
    let mut right = int_arg(args, 4, ctx.gt.max_col());
    let ch = char_or_clear(ctx, args, 5);
    if top < 0 || left < 0 || top > bottom || left > right {
        return nothing();
    }
    // The shorter side moves less often.
    let (rows, cols) = (f64::from(bottom - top + 1), f64::from(right - left + 1));
    let longer = rows.max(cols);
    let (row_step, col_step) = (rows / longer, cols / longer);
    let (mut row_part, mut col_part) = (0.0, 0.0);
    loop {
        ctx.gt.frame(ctx.out, [top, left, bottom, right], &[ch], None, false);
        pause(delay);
        if top >= bottom && left >= right {
            break;
        }
        if top < bottom {
            row_part += row_step;
            if row_part >= 1.0 {
                top += 1;
                if bottom > top {
                    bottom -= 1;
                }
                row_part -= 1.0;
            }
        }
        if left < right {
            // The part is not taken away, as in xHarbour: once the first
            // column moved, each step moves one.
            col_part += col_step;
            if col_part >= 1.0 {
                left += 1;
                if right > left {
                    right -= 1;
                }
            }
        }
    }
    // The cursor stays where DispBox() of the last box leaves it.
    ctx.gt.set_pos(ctx.out, top + 1, left + 1);
    nothing()
}

/// SaveCursor(): the position and the shape of the cursor in a number.
fn save_cursor(ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    let (row, col) = ctx.gt.pos();
    Ok(int(i64::from(col | row << 8 | ctx.gt.cursor_style() << 16)))
}

/// RestCursor( nCursor ).
fn rest_cursor(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let saved = long(args, 0) as i32;
    ctx.gt.set_pos(ctx.out, saved >> 8 & 0xFF, saved & 0xFF);
    ctx.gt.set_cursor_style(ctx.out, saved >> 16 & 0xFF);
    nothing()
}

/// _HB_CtDspTime( nRow, nCol, [lNoSeconds], [cnColor], [l12], [lAmPm] ):
/// the time that `ShowTime()` writes.
fn display_time(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let flag = |index| logical(args, index) == Some(true);
    let seconds = date::seconds_today() as i32;
    let hour = seconds / 3600;
    let shown = match (flag(4), hour) {
        (true, 0) => 12,
        (true, 13..) => hour - 12,
        _ => hour,
    };
    let mut time = format!("{shown:2}:{:02}", seconds / 60 % 60);
    if !flag(2) {
        time.push_str(&format!(":{:02}", seconds % 60));
    }
    if flag(4) && flag(5) {
        time.push(if hour >= 12 { 'p' } else { 'a' });
    }
    let color = color(ctx, args, 3);
    let (row, col) = (long(args, 0) as i32, long(args, 1) as i32);
    ctx.gt.put_text_screen(ctx.out, row, col, time.as_bytes(), color);
    Ok(Value::Nil)
}

/// hbct_MaxRow( [lScreen] ): of the screen, or of the current window.
fn max_row(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let whole = logical(args, 0) == Some(true);
    Ok(int(i64::from(if whole {
        ctx.gt.screen_size().0 - 1
    } else {
        ctx.gt.max_row()
    })))
}

/// hbct_MaxCol( [lScreen] ).
fn max_col(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let whole = logical(args, 0) == Some(true);
    Ok(int(i64::from(if whole {
        ctx.gt.screen_size().1 - 1
    } else {
        ctx.gt.max_col()
    })))
}
