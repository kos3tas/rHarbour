//! Console and screen functions (`source/rtl/console.c`, `setpos.c`,
//! `maxrow.c`, `scroll.c`, `box.c`, `oldbox.c`, `setcolor.c`,
//! `colorind.c`, `setcurs.c`, `saverest.c`, `xsavescr.c`, `gt.c`, `gx.c`,
//! `shadow.c`, `gtfunc.c`, `inkey.c`, `accept.c`, `devoutp.prg`).

use crate::error::{gen, RtError};
use crate::gt::{self, Gt};
use crate::value::Value;
use crate::{Builtin, Ctx, EOL};
use std::io::Write;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("QOUT", qout),
    ("QQOUT", qqout),
    ("OUTSTD", out_std),
    ("OUTERR", out_err),
    ("DEVPOS", dev_pos),
    ("PROW", prow),
    ("PCOL", pcol),
    ("SETPRC", set_prc),
    ("__EJECT", eject),
    ("DEVOUT", dev_out),
    ("DEVOUTPICT", dev_out_pict),
    ("DISPOUT", disp_out),
    ("DISPOUTAT", disp_out_at),
    ("HB_DISPOUTAT", hb_disp_out_at),
    ("HB_DISPOUTATBOX", hb_disp_out_at),
    ("SETPOS", set_pos),
    ("SETPOSBS", set_pos_bs),
    ("ROW", row),
    ("COL", col),
    ("MAXROW", max_row),
    ("HB_SCRMAXROW", |ctx, _| max_row(ctx, &[])),
    ("HB_SCRMAXCOL", |ctx, _| max_col(ctx, &[])),
    ("HB_GTINFO", hb_gtinfo),
    ("MAXCOL", max_col),
    ("SCROLL", scroll),
    ("SCROLLFIXED", scroll_fixed),
    ("HB_SCROLL", hb_scroll),
    ("DISPBOX", disp_box),
    ("HB_DISPBOX", hb_disp_box),
    ("__BOX", old_box),
    ("__BOXD", old_box_double),
    ("__BOXS", old_box_single),
    ("SETCOLOR", set_color),
    ("COLORSELECT", color_select),
    ("SETBLINK", set_blink),
    ("HB_COLORTON", hb_color_to_n),
    ("HB_NTOCOLOR", hb_n_to_color),
    ("HB_COLORINDEX", hb_color_index),
    ("SETCURSOR", set_cursor),
    ("ISCOLOR", is_color),
    ("NOSNOW", no_snow),
    ("SETMODE", set_mode),
    ("SAVESCREEN", save_screen),
    ("RESTSCREEN", rest_screen),
    ("__XSAVESCREEN", x_save_screen),
    ("__XRESTSCREEN", x_rest_screen),
    ("DISPBEGIN", disp_begin),
    ("DISPEND", disp_end),
    ("DISPCOUNT", disp_count),
    ("HB_SHADOW", hb_shadow),
    ("DBGSHADOW", hb_shadow),
    ("HB_CLRAREA", hb_clr_area),
    ("NEXTKEY", next_key),
    ("LASTKEY", last_key),
    ("HB_SETLASTKEY", hb_set_last_key),
    ("HB_KEYSETLAST", hb_set_last_key),
    ("HB_KEYNEXT", next_key),
    ("__KEYBOARD", keyboard),
    ("HB_KEYPUT", hb_key_put),
    ("__ACCEPT", accept),
    ("__ACCEPTSTR", accept_str),
    ("HB_GTVERSION", hb_gt_version),
    ("TONE", tone),
    ("ALERT", alert),
    ("HB_GTALERT", hb_gt_alert),
    ("HB_OSNEWLINE", hb_os_new_line),
    ("HB_EOL", hb_eol),
    ("MPRESENT", m_present),
    ("MHIDE", m_hide),
    ("MSHOW", m_show),
    ("MSETCURSOR", m_set_cursor),
    ("MROW", m_row),
    ("MCOL", m_col),
    ("MSETPOS", m_set_pos),
    ("MLEFTDOWN", m_left_down),
    ("MRIGHTDOWN", m_right_down),
    ("MMIDDLEDOWN", m_middle_down),
    ("HB_MMIDDLEDOWN", m_middle_down),
    ("HB_MGETBOUNDS", m_get_bounds),
    ("MDBLCLK", m_dbl_clk),
    ("MSAVESTATE", m_save_state),
    ("MRESTSTATE", m_rest_state),
    ("MSETBOUNDS", m_set_bounds),
    ("NUMBUTTONS", num_buttons),
    ("SETMOUSE", set_mouse),
];

/// The terminal and the output stream, with the code pages of the
/// runtime.
pub(super) fn term<'b>(ctx: &'b mut Ctx<'_>) -> (&'b mut Gt, &'b mut dyn Write) {
    ctx.gt.page = ctx.settings.codepage;
    ctx.gt.display = ctx.settings.display;
    ctx.gt.cancel = ctx.settings.term.cancel;
    (&mut *ctx.gt, &mut *ctx.out)
}

fn io_error(e: std::io::Error) -> RtError {
    RtError::base(gen::WRITE, 0, format!("console: {e}"), &[])
}

/// `hb_parni()`: a number truncated, 0 for any other type.
pub(super) fn int(args: &[Value], index: usize) -> i32 {
    args.get(index)
        .and_then(Value::as_f64)
        .map_or(0, |n| n as i64 as i32)
}

/// `ISNUM()`.
pub(super) fn num(args: &[Value], index: usize) -> Option<i32> {
    args.get(index)
        .and_then(Value::as_f64)
        .map(|n| n as i64 as i32)
}

/// `hb_parc()`: a string argument.
pub(super) fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

pub(super) fn logical(args: &[Value], index: usize) -> bool {
    matches!(args.get(index), Some(Value::Logical(true)))
}

/// `hb_conOut()` text of console output: logical values as `.T.`.
fn con_text(ctx: &Ctx<'_>, value: &Value) -> Vec<u8> {
    match value {
        Value::Logical(true) => b".T.".to_vec(),
        Value::Logical(false) => b".F.".to_vec(),
        _ => value.to_display_bytes(ctx.settings),
    }
}

/// `hb_itemStringCon()`: device output shows logical values as one
/// letter.
fn dev_text(ctx: &Ctx<'_>, value: &Value) -> Vec<u8> {
    value.to_display_bytes(ctx.settings)
}

/// `hb_conOutAlt()`: the screen when SET CONSOLE is on, the alternate
/// and the extra file.
pub(crate) fn out_alt(ctx: &mut Ctx<'_>, bytes: &[u8]) -> Result<(), RtError> {
    if ctx.settings.term.console {
        let (gt, out) = term(ctx);
        gt.write_con(out, bytes).map_err(io_error)?;
    }
    if ctx.settings.term.alternate {
        if let Some(file) = &mut ctx.gt.alt_file {
            let _ = file.write_all(bytes);
        }
    }
    if let Some(file) = &mut ctx.gt.extra_file {
        let _ = file.write_all(bytes);
    }
    if ctx.settings.term.printer {
        ctx.gt.printer.write(bytes);
    }
    Ok(())
}

/// QQOut(): values separated by one space.
fn qqout(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    for (i, arg) in args.iter().enumerate() {
        let bytes = con_text(ctx, arg);
        if !bytes.is_empty() {
            out_alt(ctx, &bytes)?;
        }
        if i + 1 < args.len() {
            out_alt(ctx, b" ")?;
        }
    }
    Ok(Value::Nil)
}

/// QOut(): a line break, then the same as QQOut().
/// With SET PRINTER the printer goes to the next row and the column of
/// SET MARGIN.
fn qout(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    out_alt(ctx, EOL.as_bytes())?;
    if ctx.settings.term.printer && ctx.gt.printer.is_open() {
        let margin = ctx.settings.term.margin.clamp(0, i64::from(u16::MAX)) as u16;
        let printer = &mut ctx.gt.printer;
        printer.row = printer.row.wrapping_add(1);
        printer.col = margin;
        printer.write_raw(&vec![b' '; usize::from(margin)]);
    }
    qqout(ctx, args)
}

/// OutStd(): standard output, past SET CONSOLE and the screen.
fn out_std(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut bytes = Vec::new();
    for (i, arg) in args.iter().enumerate() {
        bytes.extend(con_text(ctx, arg));
        if i + 1 < args.len() {
            bytes.push(b' ');
        }
    }
    let (gt, out) = term(ctx);
    gt.out_std(out, &bytes).map_err(io_error)?;
    Ok(Value::Nil)
}

/// OutErr(): standard error.
fn out_err(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut bytes = Vec::new();
    for (i, arg) in args.iter().enumerate() {
        bytes.extend(con_text(ctx, arg));
        if i + 1 < args.len() {
            bytes.push(b' ');
        }
    }
    let (gt, out) = term(ctx);
    gt.out_err(out, &bytes).map_err(io_error)?;
    Ok(Value::Nil)
}

/// The device output goes to the printer (SET DEVICE TO PRINTER and an
/// open device).
fn to_printer(ctx: &Ctx<'_>) -> bool {
    ctx.gt.printer.is_open() && super::set::device_is_printer(ctx)
}

/// Moves to a position of the screen or of the printer (`hb_conDevPos()`).
/// The printer gets line ends, a form feed when the row is above the
/// current one, a carriage return when the column is left of it, and
/// spaces; SET MARGIN shifts the column.
fn dev_pos_to(ctx: &mut Ctx<'_>, row: i32, col: i32) {
    if !to_printer(ctx) {
        let (gt, out) = term(ctx);
        gt.set_pos(out, row, col);
        return;
    }
    let margin = ctx.settings.term.margin as u16;
    let p = &mut ctx.gt.printer;
    let row = row as u16;
    let col = (col as u16).wrapping_add(margin);
    if p.row == row && p.col == col {
        return;
    }
    let mut buf = Vec::new();
    if p.row != row {
        p.row = p.row.wrapping_add(1);
        if p.row > row {
            buf.extend_from_slice(b"\x0C\r");
            p.row = 0;
        } else {
            buf.extend_from_slice(EOL.as_bytes());
        }
        while p.row < row {
            buf.extend_from_slice(EOL.as_bytes());
            p.row += 1;
        }
        p.col = 0;
    } else if p.col > col {
        buf.push(b'\r');
        p.col = 0;
    }
    if p.col < col {
        buf.resize(buf.len() + usize::from(col - p.col), b' ');
        p.col = col;
    }
    p.write_raw(&buf);
}

/// DevPos( nRow, nCol ): the position of the screen or the printer.
fn dev_pos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let (Some(row), Some(col)) = (num(args, 0), num(args, 1)) {
        dev_pos_to(ctx, row, col);
    }
    Ok(Value::Nil)
}

/// PRow(): row of the printer.
fn prow(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(i64::from(ctx.gt.printer.row)))
}

/// PCol(): column of the printer.
fn pcol(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(i64::from(ctx.gt.printer.col)))
}

/// SetPrc( nRow, nCol ): sets the printer position without printing.
fn set_prc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() == 2 {
        if let (Some(row), Some(col)) = (num(args, 0), num(args, 1)) {
            ctx.gt.printer.row = row as u16;
            ctx.gt.printer.col = col as u16;
        }
    }
    Ok(Value::Nil)
}

/// __Eject() (EJECT): a form feed to the printer, then row and column 0.
fn eject(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    if super::set::printer_start(ctx)? {
        ctx.gt.printer.write_raw(b"\x0C\r");
        super::set::printer_stop(ctx);
    }
    ctx.gt.printer.row = 0;
    ctx.gt.printer.col = 0;
    Ok(Value::Nil)
}

/// Runs `f` with the color string `color`, then restores the colors.
fn with_color(
    ctx: &mut Ctx<'_>,
    color: Option<&[u8]>,
    f: impl FnOnce(&mut Ctx<'_>) -> Result<(), RtError>,
) -> Result<(), RtError> {
    let Some(color) = color else {
        return f(ctx);
    };
    let old = ctx.gt.color_str();
    ctx.gt.set_color_str(color);
    let result = f(ctx);
    ctx.gt.set_color_str(&old);
    result
}

/// DevOut( xValue, [cColor], [nRow], [nCol] ).
fn dev_out(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let (Some(row), Some(col)) = (num(args, 2), num(args, 3)) {
        dev_pos_to(ctx, row, col);
    }
    if args.is_empty() {
        return Ok(Value::Nil);
    }
    if to_printer(ctx) {
        let bytes = dev_text(ctx, &args[0]);
        ctx.gt.printer.write(&bytes);
        return Ok(Value::Nil);
    }
    let color = text(args, 1).map(<[u8]>::to_vec);
    with_color(ctx, color.as_deref(), |ctx| {
        let bytes = dev_text(ctx, &args[0]);
        if bytes.is_empty() {
            return Ok(());
        }
        let (gt, out) = term(ctx);
        gt.write(out, &bytes).map_err(io_error)
    })?;
    Ok(Value::Nil)
}

/// DevOutPict( xValue, cPicture, [cColor], [nRow], [nCol] )
/// (`devoutp.prg`): DevOut() of Transform() for strings, numbers, dates
/// and logical values.
fn dev_out_pict(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = args.first().cloned().unwrap_or(Value::Nil);
    if matches!(value.type_letter(), 'C' | 'M' | 'N' | 'D' | 'L') {
        let picture = args.get(1).cloned().unwrap_or(Value::Nil);
        let shown = super::transform::transform(ctx, &[value, picture])?;
        let mut dev_args = vec![shown];
        dev_args.extend(args.iter().skip(2).cloned());
        dev_out(ctx, &dev_args)?;
    }
    Ok(Value::Nil)
}

/// DispOut( xValue, [cColor] ): the screen, past SET DEVICE.
fn disp_out(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.is_empty() {
        return Ok(Value::Nil);
    }
    let color = text(args, 1).map(<[u8]>::to_vec);
    with_color(ctx, color.as_deref(), |ctx| {
        let bytes = dev_text(ctx, &args[0]);
        let (gt, out) = term(ctx);
        gt.write(out, &bytes).map_err(io_error)
    })?;
    Ok(Value::Nil)
}

/// DispOutAt( nRow, nCol, xValue, [cColor] ).
fn disp_out_at(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() < 3 && text(args, 3).is_none() {
        return Ok(Value::Nil);
    }
    let (row, col) = (int(args, 0), int(args, 1));
    let value = args.get(2).cloned().unwrap_or(Value::Nil);
    let color = text(args, 3).map(<[u8]>::to_vec);
    with_color(ctx, color.as_deref(), |ctx| {
        let bytes = dev_text(ctx, &value);
        let (gt, out) = term(ctx);
        gt.write_at(out, row, col, &bytes).map_err(io_error)
    })?;
    Ok(Value::Nil)
}

/// A color argument: a color string or a number; `None` for the current
/// color.
fn color_arg(args: &[Value], index: usize) -> Option<u8> {
    match text(args, index) {
        Some(color) => Some(gt::color_to_n(color)),
        None => num(args, index),
    }
    .filter(|&c| c != -1)
    .map(|c| c as u8)
}

/// HB_DispOutAt( nRow, nCol, xValue, [cColor|nColor] ): the cursor stays.
fn hb_disp_out_at(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() >= 3 {
        let bytes = dev_text(ctx, &args[2]);
        let color = color_arg(args, 3);
        let (row, col) = (int(args, 0), int(args, 1));
        let (gt, out) = term(ctx);
        gt.put_text_color(out, row, col, &bytes, color);
    }
    Ok(Value::Nil)
}

/// SetPos( nRow, nCol ).
fn set_pos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    dev_pos(ctx, args)
}

/// SetPosBS(): one column to the right, without any check.
fn set_pos_bs(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    let (row, col) = gt.pos();
    gt.set_pos(out, row, col + 1);
    Ok(Value::Nil)
}

fn row(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.pos().0 as i16)))
}

fn col(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.pos().1 as i16)))
}

fn max_row(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.max_row())))
}

fn max_col(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.max_col())))
}

/// The area of Scroll(): limited to the screen; `None` when the bottom
/// or right is before the top or left (`scroll.c`).
fn scroll_area(gt: &Gt, args: &[Value], strict: bool) -> Option<(i32, i32, i32, i32)> {
    let (max_row, max_col) = (gt.max_row(), gt.max_col());
    let top = int(args, 0).clamp(0, max_row);
    let left = int(args, 1).clamp(0, max_col);
    let bottom = match num(args, 2) {
        Some(b) if strict && b < top => return None,
        Some(b) => b.clamp(0, max_row),
        None => max_row,
    };
    let right = match num(args, 3) {
        Some(r) if strict && r < left => return None,
        Some(r) => r.clamp(0, max_col),
        None => max_col,
    };
    Some((top, left, bottom, right))
}

/// Scroll( [nTop], [nLeft], [nBottom], [nRight], [nVert], [nHoriz] ).
fn scroll(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    if let Some((top, left, bottom, right)) = scroll_area(gt, args, true) {
        gt.scroll(
            out,
            top,
            left,
            bottom,
            right,
            int(args, 4),
            int(args, 5),
            None,
            None,
        );
    }
    Ok(Value::Nil)
}

/// HB_Scroll( …, [nColor|cColor], [nChar|cChar] ).
fn hb_scroll(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let color = color_arg(args, 6);
    let fill = match text(args, 7) {
        Some(ch) => Some(ch.first().copied().unwrap_or(0)),
        None => num(args, 7).map(|n| n as u8),
    };
    let (gt, out) = term(ctx);
    // hb_gtScrollEx(): the clear character by default.
    let fill = fill.or(Some(gt.clear_char()));
    if let Some((top, left, bottom, right)) = scroll_area(gt, args, false) {
        gt.scroll(
            out,
            top,
            left,
            bottom,
            right,
            int(args, 4),
            int(args, 5),
            color,
            fill,
        );
    }
    Ok(Value::Nil)
}

/// The four corners as numbers, or `None` when one is not numeric.
fn corners(args: &[Value]) -> Option<(i32, i32, i32, i32)> {
    Some((num(args, 0)?, num(args, 1)?, num(args, 2)?, num(args, 3)?))
}

/// DispBox( nTop, nLeft, nBottom, nRight, [cFrame|nType], [cColor] ):
/// the cursor goes inside the box.
fn disp_box(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some((top, left, bottom, right)) = corners(args) else {
        return Ok(Value::Nil);
    };
    let frame: Vec<u8> = match args.get(4) {
        Some(Value::String(s, _)) if s.is_empty() => b"         ".to_vec(),
        Some(Value::String(s, _)) => s.to_vec(),
        Some(v) if v.as_f64() == Some(2.0) => gt::B_DOUBLE.to_vec(),
        _ => gt::B_SINGLE.to_vec(),
    };
    let color = text(args, 5).map(<[u8]>::to_vec);
    with_color(ctx, color.as_deref(), |ctx| {
        let (gt, out) = term(ctx);
        gt.frame(out, [top, left, bottom, right], &frame, None, true);
        Ok(())
    })?;
    Ok(Value::Nil)
}

/// HB_DispBox( nTop, nLeft, nBottom, nRight, [cFrame], [cColor|nColor] ):
/// the cursor stays.
fn hb_disp_box(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some((top, left, bottom, right)) = corners(args) else {
        return Ok(Value::Nil);
    };
    let frame = match text(args, 4) {
        Some(s) if !s.is_empty() => s.to_vec(),
        _ => b"         ".to_vec(),
    };
    let color = color_arg(args, 5);
    let (gt, out) = term(ctx);
    gt.frame(out, [top, left, bottom, right], &frame, color, false);
    Ok(Value::Nil)
}

/// __Box( nTop, nLeft, nBottom, nRight, cFrame ) (`oldbox.c`).
fn old_box(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some((top, left, bottom, right)), Some(frame)) = (corners(args), text(args, 4)) else {
        return Ok(Value::Nil);
    };
    let frame = if frame.is_empty() {
        b"         ".to_vec()
    } else {
        frame.to_vec()
    };
    let (gt, out) = term(ctx);
    gt.frame(out, [top, left, bottom, right], &frame, None, true);
    Ok(Value::Nil)
}

fn old_box_double(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some((top, left, bottom, right)) = corners(args) {
        let (gt, out) = term(ctx);
        gt.frame(out, [top, left, bottom, right], gt::B_DOUBLE, None, true);
    }
    Ok(Value::Nil)
}

fn old_box_single(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some((top, left, bottom, right)) = corners(args) {
        let (gt, out) = term(ctx);
        gt.frame(out, [top, left, bottom, right], gt::B_SINGLE, None, true);
    }
    Ok(Value::Nil)
}

/// SetColor( [cColor] ): returns the colors before.
pub(crate) fn set_color(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = ctx.gt.color_str();
    if let Some(color) = text(args, 0) {
        ctx.gt.set_color_str(color);
    }
    Ok(Value::string(old))
}

fn color_select(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(index) = num(args, 0) {
        ctx.gt.color_select(index);
    }
    Ok(Value::Nil)
}

fn set_blink(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = ctx.gt.blink();
    if let Some(Value::Logical(blink)) = args.first() {
        ctx.gt.set_blink(*blink);
    }
    Ok(Value::Logical(old))
}

fn hb_color_to_n(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let n = text(args, 0).map_or(0, gt::color_to_n);
    Ok(Value::int_push(i64::from(n)))
}

fn hb_n_to_color(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(match num(args, 0) {
        Some(n) => gt::n_to_color(n),
        None => b"N/N".to_vec(),
    }))
}

fn hb_color_index(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(match (text(args, 0), num(args, 1)) {
        (Some(color), Some(index)) => gt::color_index(color, index),
        _ => Vec::new(),
    }))
}

/// SetCursor( [nStyle] ): returns the style before.
pub(crate) fn set_cursor(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = ctx.gt.cursor_style();
    if let Some(style) = num(args, 0) {
        let (gt, out) = term(ctx);
        gt.set_cursor_style(out, style);
    }
    Ok(Value::int_push(i64::from(old)))
}

fn is_color(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.is_color()))
}

fn no_snow(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Nil)
}

/// SetMode( nRows, nCols ).
fn set_mode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let rows = num(args, 0).unwrap_or(ctx.gt.max_row() + 1);
    let cols = num(args, 1).unwrap_or(ctx.gt.max_col() + 1);
    Ok(Value::Logical(ctx.gt.set_mode(rows, cols)))
}

/// `hb_getScreenRange()`: limited to the screen unless `no_check`, the
/// smaller value first.
fn screen_range(args: &[Value], max: i32, from: usize, to: usize, no_check: bool) -> (i32, i32) {
    let limit = |v: i32| {
        if v < 0 {
            0
        } else if v > max && !no_check {
            max
        } else {
            v
        }
    };
    let first = limit(int(args, from));
    let last = limit(num(args, to).unwrap_or(max));
    (first.min(last), first.max(last))
}

/// SaveScreen( [nTop], [nLeft], [nBottom], [nRight], [lNoCheck] ).
fn save_screen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let no_check = logical(args, 4);
    let (top, bottom) = screen_range(args, ctx.gt.max_row(), 0, 2, no_check);
    let (left, right) = screen_range(args, ctx.gt.max_col(), 1, 3, no_check);
    Ok(Value::string(ctx.gt.save(top, left, bottom, right)))
}

/// RestScreen( [nTop], [nLeft], [nBottom], [nRight], cScreen, [lNoCheck] ).
fn rest_screen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(screen) = text(args, 4) {
        let screen = screen.to_vec();
        let no_check = logical(args, 5);
        let (top, bottom) = screen_range(args, ctx.gt.max_row(), 0, 2, no_check);
        let (left, right) = screen_range(args, ctx.gt.max_col(), 1, 3, no_check);
        let (gt, out) = term(ctx);
        gt.rest(out, top, left, bottom, right, &screen);
    }
    Ok(Value::Nil)
}

/// __XSaveScreen() (SAVE SCREEN).
fn x_save_screen(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let gt = &mut *ctx.gt;
    let (row, col) = gt.pos();
    let screen = gt.save(0, 0, gt.max_row(), gt.max_col());
    gt.saved = Some((screen, row, col));
    Ok(Value::Nil)
}

/// __XRestScreen() (RESTORE SCREEN).
fn x_rest_screen(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    if let Some((screen, row, col)) = gt.saved.take() {
        let (max_row, max_col) = (gt.max_row(), gt.max_col());
        gt.rest(out, 0, 0, max_row, max_col, &screen);
        gt.set_pos(out, row, col);
    }
    Ok(Value::Nil)
}

fn disp_begin(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    ctx.gt.disp_begin();
    Ok(Value::Nil)
}

fn disp_end(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    gt.disp_end(out);
    Ok(Value::Nil)
}

fn disp_count(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.disp_count())))
}

/// HB_Shadow( nTop, nLeft, nBottom, nRight, [nAttr] ).
fn hb_shadow(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() >= 4 {
        let color = num(args, 4).map_or(7, |n| n as u8);
        let (t, l, b, r) = (int(args, 0), int(args, 1), int(args, 2), int(args, 3));
        let (gt, out) = term(ctx);
        gt.draw_shadow(out, t, l, b, r, color);
    }
    Ok(Value::Nil)
}

/// HB_ClrArea( nTop, nLeft, nBottom, nRight, nAttr ).
fn hb_clr_area(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() > 4 {
        let (t, l, b, r) = (int(args, 0), int(args, 1), int(args, 2), int(args, 3));
        let color = int(args, 4) as u8;
        let (gt, out) = term(ctx);
        gt.set_attribute(out, t, l, b, r, color);
    }
    Ok(Value::Nil)
}

/// NextKey( [nEventMask] ).
fn next_key(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mask = num(args, 0).unwrap_or(ctx.settings.term.event_mask as i32);
    let typeahead = ctx.settings.term.typeahead;
    let (gt, out) = term(ctx);
    Ok(Value::int_push(i64::from(
        gt.inkey_next(out, mask, typeahead),
    )))
}

/// LastKey( [nEventMask] ).
fn last_key(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mask = num(args, 0).unwrap_or(gt::key::INKEY_ALL);
    let key = ctx.gt.keys.last;
    Ok(Value::int_push(i64::from(if gt::key_passes(key, mask) {
        key
    } else {
        0
    })))
}

/// HB_SetLastKey( nKey ): returns the key before.
fn hb_set_last_key(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(key) => {
            let old = std::mem::replace(&mut ctx.gt.keys.last, key);
            Ok(Value::int_push(i64::from(old)))
        }
        None => Ok(Value::Nil),
    }
}

/// __Keyboard( [cText|nKey|aKeys], [lNoClear] ) (KEYBOARD).
fn keyboard(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if !logical(args, 1) {
        ctx.gt.keys.reset(ctx.settings.term.typeahead);
    }
    match args.first() {
        Some(Value::String(s, _)) => ctx.gt.keys.put_text(s),
        Some(v) if v.is_numeric() => {
            let key = v.as_f64().unwrap_or(0.0) as i64 as i32;
            if key != 0 {
                ctx.gt.keys.put_code(key);
            }
        }
        Some(Value::Array(array)) => {
            for item in ctx.heap.items(*array).to_vec() {
                match item {
                    Value::String(s, _) => ctx.gt.keys.put_text(&s),
                    v if v.is_numeric() => {
                        let key = v.as_f64().unwrap_or(0.0) as i64 as i32;
                        if key != 0 {
                            ctx.gt.keys.put_code(key);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    Ok(Value::Nil)
}

/// HB_KeyPut( nKey|cText|aKeys ): into the keyboard buffer as typed.
fn hb_key_put(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(Value::String(s, _)) => {
            for &b in s.iter() {
                ctx.gt.keys.put(i32::from(b));
            }
        }
        Some(v) if v.is_numeric() => ctx.gt.keys.put(int(args, 0)),
        Some(Value::Array(array)) => {
            for item in ctx.heap.items(*array).to_vec() {
                if let Some(n) = item.as_f64() {
                    ctx.gt.keys.put(n as i64 as i32);
                }
            }
        }
        _ => {}
    }
    Ok(Value::Nil)
}

/// Longest ACCEPT input (`ACCEPT_BUFFER_LEN` - 1).
const ACCEPT_MAX: usize = 255;

/// __Accept( [cPrompt] ) (ACCEPT): a line typed on the console.
fn accept(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if !args.is_empty() {
        qout(ctx, args)?;
    }
    let mut input: Vec<u8> = Vec::new();
    loop {
        let key = {
            let (gt, out) = term(ctx);
            gt.inkey(out, true, 0.0, gt::key::INKEY_KEYBOARD)
        };
        match key {
            // Alt+C: the program ends.
            _ if ctx.gt.cancel_request || crate::threads::interrupted() => break,
            gt::key::ENTER => break,
            gt::key::BS | gt::key::LEFT => {
                if input.pop().is_some() {
                    out_alt(ctx, b"\x08")?;
                }
            }
            32..=255 if input.len() < ACCEPT_MAX => {
                input.push(key as u8);
                out_alt(ctx, &[key as u8])?;
            }
            _ => {}
        }
    }
    ctx.gt.accepted = input.clone();
    Ok(Value::string(input))
}

/// __AcceptStr(): the last ACCEPT input (INPUT).
fn accept_str(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(&ctx.gt.accepted))
}

fn hb_gt_version(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(ctx.gt.version(int(args, 0))))
}

/// HB_OSNewLine(): the line end of the system.
fn hb_os_new_line(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(EOL))
}

/// hb_eol(): the line end of Set( _SET_EOL ).
fn hb_eol(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(ctx.settings.more.eol.clone()))
}

/// Tone( nFrequency, nDuration ): waits the duration in clock ticks of
/// 1/18.2 second (`hb_gt_def_Tone()`).
fn tone(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(ticks) = args.get(1).and_then(Value::as_f64) {
        if ticks > 0.0 {
            crate::threads::sleep(std::time::Duration::from_secs_f64(ticks / 18.2));
        }
    }
    Ok(Value::Nil)
}

/// ScrollFixed( nTop, nLeft, nBottom, nRight, [nRows], [nCols] ): Scroll()
/// without fitting the area to the screen.
fn scroll_fixed(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    let [top, left, bottom, right, rows, cols] = std::array::from_fn(|i| int(args, i));
    gt.scroll(out, top, left, bottom, right, rows, cols, None, None);
    Ok(Value::Nil)
}

/// The text of Alert()'s message (`alert.prg` with HB_EXTENSION): lines
/// of an array of strings, `;` breaks a line, other types as text.
fn alert_text(ctx: &mut Ctx<'_>, message: &Value) -> Result<Vec<u8>, RtError> {
    Ok(match message {
        Value::Array(array) => {
            let mut text = Vec::new();
            let mut first = true;
            for item in ctx.heap.items(*array).to_vec() {
                if let Value::String(line, _) = item {
                    if !first {
                        text.push(b'\n');
                    }
                    text.extend_from_slice(&line);
                    first = false;
                }
            }
            text
        }
        Value::String(text, _) => text
            .iter()
            .map(|&c| if c == b';' { b'\n' } else { c })
            .collect(),
        v if v.is_numeric() => {
            let text = super::str(ctx, std::slice::from_ref(v))?;
            match text {
                Value::String(s, _) => s.iter().copied().skip_while(|&c| c == b' ').collect(),
                _ => Vec::new(),
            }
        }
        Value::Date(_) => message.to_display_bytes(ctx.settings),
        Value::Logical(true) => b".T.".to_vec(),
        Value::Logical(false) => b".F.".to_vec(),
        Value::Object(object) => {
            format!("{} Object", ctx.heap.class_name(*object)).into_bytes()
        }
        Value::Block(_) => b"{||...}".to_vec(),
        _ => b"NIL".to_vec(),
    })
}

/// Alert( xMessage, [aOptions], [cColor], [nDelay] ): a dialog with
/// buttons; the chosen button, 0 for Esc, NIL without arguments.
fn alert(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(message) = args.first() else {
        return Ok(Value::Nil);
    };
    let message = alert_text(ctx, message)?;
    let mut options: Vec<Vec<u8>> = match args.get(1) {
        Some(Value::Array(array)) => ctx
            .heap
            .items(*array)
            .iter()
            .filter_map(|v| match v {
                Value::String(s, _) if s.iter().any(|c| !b" \t\r\n".contains(c)) => {
                    Some(s.to_vec())
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if options.is_empty() {
        options.push(b"Ok".to_vec());
    }
    // The box color, and the buttons in its reverse without + and *, or
    // the second color of the argument.
    let (box_color, button_color) = match text(args, 2).filter(|c| c.iter().any(|ch| !b" \t\r\n".contains(ch))) {
        None => (b"W+/R".to_vec(), b"W+/B".to_vec()),
        Some(color) => match color.iter().position(|&c| c == b',') {
            Some(comma) => (color[..comma].to_vec(), color[comma + 1..].to_vec()),
            None => {
                let button = match color.iter().position(|&c| c == b'/') {
                    Some(slash) => {
                        let mut b = color[slash + 1..].to_vec();
                        b.push(b'/');
                        b.extend_from_slice(&color[..slash]);
                        b.retain(|&c| c != b'+' && c != b'*');
                        b
                    }
                    None => b"W+/B".to_vec(),
                };
                (color.to_vec(), button)
            }
        },
    };
    let delay = args.get(3).and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
    let norm = gt::color_to_n(&box_color);
    let high = gt::color_to_n(&button_color);
    let (gt, out) = term(ctx);
    let chosen = gt.alert(out, &message, &options, norm as u8, high as u8, delay);
    Ok(Value::int_push(i64::from(chosen)))
}

/// HB_GtAlert( cMessage, aOptions, [cColorNorm|nColor],
/// [cColorHigh|nColor], [nDelay] ).
fn hb_gt_alert(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let color = |i: usize| match text(args, i) {
        Some(c) => gt::color_to_n(c),
        None => int(args, i),
    };
    let (norm, high) = (color(2), color(3));
    let delay = args.get(4).and_then(Value::as_f64).unwrap_or(0.0);
    let (Some(Value::String(message, _)), Some(Value::Array(array))) = (args.first(), args.get(1))
    else {
        return Ok(Value::int_push(0));
    };
    let options: Vec<Vec<u8>> = ctx
        .heap
        .items(*array)
        .iter()
        .map(|v| match v {
            Value::String(s, _) => s.to_vec(),
            _ => Vec::new(),
        })
        .collect();
    let message = message.to_vec();
    let (gt, out) = term(ctx);
    let chosen = gt.alert(out, &message, &options, norm as u8, high as u8, delay);
    Ok(Value::int_push(i64::from(chosen)))
}

// ----- mouse (`source/rtl/mouse53.c`, `mousex.c`) ------------------------

/// MPresent(): .T. when the driver has a mouse (TRM, WIN).
fn m_present(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.mouse_present()))
}

fn m_hide(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    ctx.gt.set_mouse_visible(false);
    Ok(Value::Nil)
}

fn m_show(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    ctx.gt.set_mouse_visible(true);
    Ok(Value::Nil)
}

/// MSetCursor( [lVisible] ) → the visibility before.
fn m_set_cursor(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = ctx.gt.mouse_visible();
    if let Some(Value::Logical(visible)) = args.first() {
        ctx.gt.set_mouse_visible(*visible);
    }
    Ok(Value::Logical(old))
}

/// MRow( [lAbsolute] ): a text screen has no pixel position, both are the
/// row.
fn m_row(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.mouse_pos().0)))
}

fn m_col(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.mouse_pos().1)))
}

fn m_set_pos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let (Some(row), Some(col)) = (num(args, 0), num(args, 1)) {
        ctx.gt.mouse_set_pos(row, col);
    }
    Ok(Value::Nil)
}

fn m_left_down(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.mouse_button(0)))
}

fn m_right_down(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.mouse_button(1)))
}

fn m_middle_down(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.mouse_button(2)))
}

/// hb_MGetBounds( @nTop, @nLeft, @nBottom, @nRight ): where the mouse may
/// move, always the whole screen.
fn m_get_bounds(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (bottom, right) = (max_row(ctx, &[])?, max_col(ctx, &[])?);
    ctx.set_ref(0, Value::int_push(0));
    ctx.set_ref(1, Value::int_push(0));
    ctx.set_ref(2, bottom);
    ctx.set_ref(3, right);
    Ok(Value::Nil)
}

/// MDblClk( [nMilliseconds] ) → the double click time before.
fn m_dbl_clk(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = ctx.gt.double_click_ms();
    if let Some(ms) = num(args, 0) {
        ctx.gt.set_double_click_ms(ms);
    }
    Ok(Value::int_push(i64::from(old)))
}

/// MSaveState(): row, column, visibility and bounds as seven 32-bit
/// numbers (the `_HB_MOUSE_STORAGE` of xHarbour).
fn m_save_state(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (row, col) = ctx.gt.mouse_pos();
    let (top, left, bottom, right) = ctx.gt.mouse_bounds();
    let visible = i32::from(ctx.gt.mouse_visible());
    let bytes: Vec<u8> = [row, col, visible, top, left, bottom, right]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .collect();
    Ok(Value::string(bytes))
}

const MOUSE_STATE_LEN: usize = 28;

fn m_rest_state(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(state) = text(args, 0).filter(|s| s.len() == MOUSE_STATE_LEN) {
        let n = |i: usize| i32::from_le_bytes(state[i * 4..i * 4 + 4].try_into().unwrap());
        ctx.gt.mouse_set_pos(n(0), n(1));
        ctx.gt.set_mouse_visible(n(2) != 0);
    }
    Ok(Value::Nil)
}

/// MSetBounds(): the drivers keep no bounds.
fn m_set_bounds(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Nil)
}

fn num_buttons(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(ctx.gt.mouse_buttons())))
}

/// SetMouse( [lVisible], [nRow], [nCol] ) → the visibility before
/// (Xbase++).
fn set_mouse(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = ctx.gt.mouse_visible();
    if let Some(Value::Logical(visible)) = args.first() {
        ctx.gt.set_mouse_visible(*visible);
    }
    let (row, col) = (num(args, 1), num(args, 2));
    if row.is_some() || col.is_some() {
        let (old_row, old_col) = ctx.gt.mouse_pos();
        ctx.gt.mouse_set_pos(row.unwrap_or(old_row), col.unwrap_or(old_col));
    }
    Ok(Value::Logical(old))
}

/// hb_gtInfo( nType, [xNewValue] ): information about the terminal
/// (`include/hbgtinfo.ch`). A text terminal is not graphic; the size of
/// the desktop is the screen. Settings it cannot act on, such as the font
/// of a window (`HB_GTI_FONTNAME`) or its close button
/// (`HB_GTI_CLOSABLE`), are kept and given back as the previous value.
fn hb_gtinfo(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    const ISGRAPHIC: i64 = 0;
    const KBDSHIFTS: i64 = 10;
    const CLIPBOARDDATA: i64 = 15;
    const DESKTOPROWS: i64 = 20;
    const DESKTOPCOLS: i64 = 21;
    const VERSION: i64 = 65;
    let Some(kind) = args.first().and_then(Value::param_num).map(|n| n as i64) else {
        return Ok(Value::Nil);
    };
    Ok(match kind {
        ISGRAPHIC => Value::Logical(false),
        KBDSHIFTS => Value::int_put(0),
        DESKTOPROWS => Value::int_put(i64::from(ctx.gt.screen_size().0)),
        DESKTOPCOLS => Value::int_put(i64::from(ctx.gt.screen_size().1)),
        VERSION => Value::string("rHarbour"),
        CLIPBOARDDATA => {
            let old = super::xhb::get_clipboard(ctx, args)?;
            if matches!(args.get(1), Some(Value::String(..))) {
                super::xhb::set_clipboard(ctx, &args[1..])?;
            }
            old
        }
        _ => {
            let info = &mut ctx.gt.info;
            let at = info.iter().position(|(k, _)| *k == kind);
            let old = at.map_or(Value::Nil, |i| info[i].1.clone());
            // Only plain values are kept; arrays and blocks live on the heap.
            if let Some(new @ (Value::String(..) | Value::Logical(_) | Value::Date(_))) = args.get(1) {
                store_info(info, at, kind, new.clone());
            } else if let Some(new) = args.get(1).filter(|v| v.is_numeric()) {
                store_info(info, at, kind, new.clone());
            }
            old
        }
    })
}

fn store_info(info: &mut Vec<(i64, Value)>, at: Option<usize>, kind: i64, value: Value) {
    match at {
        Some(i) => info[i].1 = value,
        None => info.push((kind, value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Heap, Settings};

    fn call(f: Builtin, args: &[Value]) -> (Result<Value, RtError>, String) {
        let mut settings = Settings::default();
        let mut out = Vec::new();
        let mut heap = Heap::new();
        let result = f(
            &mut Ctx {
                settings: &mut settings,
                heap: &mut heap,
                out: &mut out,
                refs: &[],
                files: &mut crate::fs::Files::default(),
                gt: &mut crate::gt::Gt::default(),
            },
            args,
        );
        (result, String::from_utf8(out).unwrap())
    }

    #[test]
    fn qout_and_qqout() {
        let (_, text) = call(
            qout,
            &[
                Value::string("a"),
                Value::int_const(1),
                Value::Logical(true),
                Value::Nil,
            ],
        );
        assert_eq!(text, format!("{EOL}a          1 .T. NIL"));
        let (_, text) = call(qqout, &[]);
        assert_eq!(text, "");
    }
}
