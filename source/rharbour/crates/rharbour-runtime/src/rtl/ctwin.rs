//! CT window functions (`source/ct/ctwfunc.c` of xHarbour). The windows
//! themselves are in `gt/ctwin.rs`.

use super::console::{int, logical, num, term, text};
use crate::error::RtError;
use crate::gt;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("CTWINIT", ctw_init),
    ("GETCLEARA", get_clear_a),
    ("SETCLEARA", set_clear_a),
    ("SETCLEARB", set_clear_b),
    ("GETCLEARB", get_clear_b),
    ("WSETSHADOW", w_set_shadow),
    ("WSETMOVE", w_set_move),
    ("WSTEP", w_step),
    ("WMODE", w_mode),
    ("WBOARD", w_board),
    ("WOPEN", w_open),
    ("WCLOSE", w_close),
    ("WACLOSE", w_a_close),
    ("WSELECT", w_select),
    ("WNUM", w_num),
    ("WBOX", w_box),
    ("WFORMAT", w_format),
    ("WROW", w_row),
    ("WCOL", w_col),
    ("WLASTROW", w_last_row),
    ("WLASTCOL", w_last_col),
    ("WFROW", w_f_row),
    ("WFCOL", w_f_col),
    ("WFLASTROW", w_f_last_row),
    ("WFLASTCOL", w_f_last_col),
    ("WCENTER", w_center),
    ("WMOVE", w_move),
    ("CTWLASTKEY", ctw_last_key),
    ("WALIAS", w_alias),
    ("WLIST", w_list),
    ("_WSTACK", w_list),
    ("WHIDE", w_hide),
    ("WSHOW", w_show),
    ("WSHADOW", w_shadow),
    ("WLEVEL", w_level),
];

fn n(value: i32) -> Value {
    Value::int_push(i64::from(value))
}

/// `hb_ctColorParam()`: a color number or a color string.
fn color_param(args: &[Value], index: usize, default: i32) -> i32 {
    if let Some(color) = num(args, index) {
        return color;
    }
    match text(args, index) {
        Some(s) if !s.is_empty() => gt::color_to_n(s),
        _ => default,
    }
}

/// `ISLOG()`.
fn flag(args: &[Value], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(Value::Logical(b)) => Some(*b),
        _ => None,
    }
}

fn ctw_init(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.ctw_start()))
}

fn get_clear_a(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(n(i32::from(ctx.gt.clear_color())))
}

fn set_clear_a(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let color = color_param(args, 0, -1);
    if color >= 0 {
        ctx.gt.set_clear_color((color & 0xff) as u8);
    }
    Ok(Value::string(Vec::new()))
}

fn set_clear_b(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let ch = match (num(args, 0), text(args, 0)) {
        (Some(n), _) => n,
        (None, Some(s)) => i32::from(s.first().copied().unwrap_or(0)),
        _ => 255,
    };
    ctx.gt.set_clear_char((ch & 0xff) as u8);
    Ok(Value::string(Vec::new()))
}

fn get_clear_b(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(n(i32::from(ctx.gt.clear_char())))
}

fn w_set_shadow(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_set_shadow(color_param(args, 0, -2))))
}

fn w_set_move(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.gt.ctw_set_move(flag(args, 0))))
}

fn w_step(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(match (num(args, 0), num(args, 1)) {
        (Some(v), Some(h)) => ctx.gt.ctw_set_step(v, h),
        _ => -1,
    }))
}

fn w_mode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let sides = [flag(args, 0), flag(args, 1), flag(args, 2), flag(args, 3)];
    Ok(n(ctx.gt.ctw_set_border(sides)))
}

fn w_board(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    let bottom = num(args, 2).unwrap_or_else(|| gt.max_row());
    let right = num(args, 3).unwrap_or_else(|| gt.max_col());
    let area = [int(args, 0), int(args, 1), bottom, right];
    Ok(n(gt.ctw_set_board(out, area)))
}

/// WOpen( nTop, nLeft, nBottom, nRight, [lClear], [nColor|cColor] ).
fn w_open(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let color = color_param(args, 5, 0);
    let area = [int(args, 0), int(args, 1), int(args, 2), int(args, 3)];
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_open(out, area, logical(args, 4), color)))
}

fn w_close(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_close(out)))
}

fn w_a_close(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_close_all(out)))
}

fn w_select(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = num(args, 0);
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_select(out, handle)))
}

fn w_num(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_max_window()))
}

/// WBox( [nFrame|cFrame], [nColor|cColor] ).
fn w_box(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let frame = match text(args, 0) {
        Some(s) => s.to_vec(),
        None => gt::wbox_frame(int(args, 0), ctx.gt.clear_char()),
    };
    let color = color_param(args, 1, 0);
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_box(out, &frame, color)))
}

fn w_format(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let margins = (!args.is_empty())
        .then(|| [int(args, 0), int(args, 1), int(args, 2), int(args, 3)]);
    Ok(n(ctx.gt.ctw_format(margins)))
}

fn w_row(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_coords(logical(args, 0))[0]))
}

fn w_col(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_coords(logical(args, 0))[1]))
}

fn w_last_row(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_coords(logical(args, 0))[2]))
}

fn w_last_col(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_coords(logical(args, 0))[3]))
}

fn w_f_row(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_format_coords(logical(args, 0))[0]))
}

fn w_f_col(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_format_coords(logical(args, 0))[1]))
}

fn w_f_last_row(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_format_coords(logical(args, 0))[2]))
}

fn w_f_last_col(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_format_coords(logical(args, 0))[3]))
}

fn w_center(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_center(out, logical(args, 0))))
}

fn w_move(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_move(out, int(args, 0), int(args, 1))))
}

fn ctw_last_key(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_last_key()))
}

/// WAlias( nHandle ): a new handle for the current window.
fn w_alias(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(n(ctx.gt.ctw_alias(num(args, 0).unwrap_or(-1))))
}

fn w_list(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(ctx.gt.ctw_list()))
}

/// WHide( [nWindow] ): takes a window from the screen; it stays open.
fn w_hide(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    gt.ctw_set_hidden(out, num(args, 0), true);
    Ok(Value::Nil)
}

/// WShow( [nWindow] ): shows a hidden window again.
fn w_show(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    gt.ctw_set_hidden(out, num(args, 0), false);
    Ok(Value::Nil)
}

/// WShadow( [nColor] ): the shadow of the current window; returns the old
/// one.
fn w_shadow(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_window_shadow(out, num(args, 0))))
}

/// WLevel( [nLevel] ): 0 below other windows, 1 as they are, 2 above
/// them; returns the old level of the current window.
fn w_level(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (gt, out) = term(ctx);
    Ok(n(gt.ctw_window_level(out, num(args, 0))))
}
