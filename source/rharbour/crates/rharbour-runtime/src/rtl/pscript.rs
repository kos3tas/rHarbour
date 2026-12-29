//! Natives of the PageScript-compatible printing (`lib/pscript.prg`): the
//! settings and the drawing of the engine of `crate::pscript`. The PS*
//! functions and the class TPageScript are PRG code over these.

use crate::codepage;
use crate::error::RtError;
use crate::pscript::{self, color, color_number, given, Engine, Font, Shape};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("__PSSET", ps_set),
    ("__PSBEGINDOC", ps_begindoc),
    ("__PSNEWPAGE", ps_newpage),
    ("__PSENDDOC", ps_enddoc),
    ("__PSABORT", ps_abort),
    ("__PSISDOC", ps_isdoc),
    ("__PSTEXTOUT", ps_textout),
    ("__PSTEXTBOX", ps_textbox),
    ("__PSFRAME", ps_frame),
    ("__PSELLIPSE", ps_ellipse),
    ("__PSLINE", ps_line),
    ("__PSTEXTWIDTH", ps_textwidth),
    ("__PSTEXTHEIGHT", ps_textheight),
    ("__PSPRINTERS", ps_printers),
    ("__PSDEFPRINTER", ps_defprinter),
    ("__PSCAPS", ps_caps),
    ("__PSPAGE", ps_page),
    ("__PSFONTS", ps_fonts),
    ("__PSPAPERS", ps_papers),
    ("__PSBINS", ps_bins),
    ("__PSBITMAP", ps_bitmap),
    ("__PSBARCODE", ps_barcode),
    ("__PSQRCODE", ps_qrcode),
    ("__PSPRINTDIALOG", ps_printdialog),
];

fn num(args: &[Value], i: usize) -> Option<f64> {
    given(args.get(i).and_then(Value::as_f64))
}

fn int(args: &[Value], i: usize) -> Option<i64> {
    num(args, i).map(|v| v as i64)
}

fn bytes(args: &[Value], i: usize) -> Option<&[u8]> {
    match args.get(i) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

fn number(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Value::int_put(v as i64)
    } else {
        Value::double((v * 10000.0).round() / 10000.0, 4)
    }
}

/// The Windows ANSI code page of the system, for texts that are already
/// ANSI (`PSSetAsciiToAnsi(.F.)`).
#[cfg(windows)]
fn ansi_charset() -> Option<&'static codepage::UniTable> {
    extern "system" {
        fn GetACP() -> u32;
    }
    codepage::charset(&format!("cp{}", unsafe { GetACP() }))
}

/// A text of the program as Unicode. With `PSSetAsciiToAnsi(.T.)` the text
/// is in the code page of the program (`HB_SetCodepage()`), without it in
/// the ANSI code page of Windows (elsewhere also the code page of the
/// program).
fn decode(ctx: &Ctx<'_>, engine: &Engine, text: &[u8]) -> String {
    #[cfg(windows)]
    if !engine.ascii_to_ansi {
        if let Some(table) = ansi_charset() {
            return text
                .iter()
                .map(|&b| {
                    if b < 0x20 {
                        char::from(b)
                    } else {
                        char::from_u32(u32::from(table.codes[b as usize])).unwrap_or('\u{FFFD}')
                    }
                })
                .collect();
        }
    }
    let _ = engine;
    String::from_utf8_lossy(&codepage::to_utf8(ctx.settings.codepage, text)).into_owned()
}

fn encode(ctx: &Ctx<'_>, text: &str) -> Value {
    Value::string(codepage::from_utf8(ctx.settings.codepage, text.as_bytes()))
}

fn engine(ctx: &Ctx<'_>) -> pscript::Handle {
    ctx.settings.pscript.clone()
}

/// The font of a call: the current font with the given attributes.
fn font_of(ctx: &Ctx<'_>, e: &Engine, args: &[Value], at: usize) -> Font {
    let mut font = e.font.clone();
    if let Some(name) = bytes(args, at).filter(|n| !n.is_empty()) {
        font.name = decode(ctx, e, name).trim().to_string();
    }
    if let Some(size) = num(args, at + 1).filter(|&s| s > 0.0) {
        font.size = size;
    }
    if let Some(style) = int(args, at + 2).filter(|&s| s >= 0) {
        font.style = style;
    }
    if let Some(fg) = int(args, at + 3) {
        font.fg = color(fg);
    }
    if let Some(bg) = int(args, at + 4) {
        font.bg = color(bg);
    }
    if let Some(angle) = num(args, at + 5) {
        font.angle = angle;
    }
    font
}

fn corners(args: &[Value]) -> Option<(f64, f64, f64, f64)> {
    Some((num(args, 0)?, num(args, 1)?, num(args, 2)?, num(args, 3)?))
}

/// `__PSSet(cName [, xValue])`: the setting, changed when a value is
/// given (a value of a wrong type leaves it unchanged).
fn ps_set(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = bytes(args, 0) else {
        return Ok(Value::Nil);
    };
    let name = String::from_utf8_lossy(name).to_ascii_uppercase();
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let new = args.get(1);
    let n = new.and_then(Value::as_f64);
    let l = match new {
        Some(Value::Logical(b)) => Some(*b),
        _ => None,
    };
    let s = bytes(args, 1).map(|b| decode(ctx, &e, b));
    macro_rules! number_setting {
        ($field:expr, $conv:expr) => {{
            let old = $field;
            if let Some(v) = n {
                $field = $conv(v);
            }
            old
        }};
    }
    let old: Value = match name.as_str() {
        "INIT" => {
            let old = e.initialized;
            if let Some(v) = l {
                e.initialized = v;
            }
            Value::Logical(old)
        }
        "UNIT" => Value::int_put(number_setting!(e.unit, |v: f64| v as i64)),
        "COOR" => Value::int_put(number_setting!(e.coor, |v: f64| v as i64)),
        "CPI" => number(number_setting!(e.cpi, |v: f64| if v > 0.0 { v } else { 10.0 })),
        "LPI" => number(number_setting!(e.lpi, |v: f64| if v > 0.0 { v } else { 6.0 })),
        "ROWS" => number(number_setting!(e.rows, |v: f64| v.max(1.0))),
        "COLS" => number(number_setting!(e.cols, |v: f64| v.max(1.0))),
        "JUSTIFY" => Value::int_put(number_setting!(e.justify, |v: f64| v as i64)),
        "FONTSIZE" => number(number_setting!(e.font.size, |v: f64| if v > 0.0 { v } else { 10.0 })),
        "FONTSTYLE" => Value::int_put(number_setting!(e.font.style, |v: f64| v as i64)),
        "FONTANGLE" => number(number_setting!(e.font.angle, |v: f64| v)),
        "FONTFCOLOR" => Value::int_put(color_number(number_setting!(e.font.fg, |v: f64| color(v as i64)))),
        "FONTBCOLOR" => Value::int_put(color_number(number_setting!(e.font.bg, |v: f64| color(v as i64)))),
        "BORDERWIDTH" => number(number_setting!(e.border_width, |v: f64| v.max(0.0))),
        "BORDERCOLOR" => Value::int_put(color_number(number_setting!(e.border_color, |v: f64| color(v as i64)))),
        "FILLCOLOR" => Value::int_put(color_number(number_setting!(e.fill_color, |v: f64| color(v as i64)))),
        "FILLPATTERN" => Value::int_put(number_setting!(e.fill_pattern, |v: f64| v as i64)),
        "DEVICE" => Value::int_put(number_setting!(e.device, |v: f64| v as i64)),
        "PRINTER" => Value::int_put(number_setting!(e.printer, |v: f64| v as i64)),
        "ORIENTATION" => Value::int_put(number_setting!(e.orientation, |v: f64| v as i64)),
        "COPIES" => Value::int_put(number_setting!(e.copies, |v: f64| (v as i64).max(1))),
        "PAGESIZE" => Value::int_put(number_setting!(e.page_size, |v: f64| v as i64)),
        "DUPLEX" => Value::int_put(number_setting!(e.duplex, |v: f64| v as i64)),
        "BIN" => Value::int_put(number_setting!(e.paper_bin, |v: f64| v as i64)),
        "PDFCHARSET" => Value::int_put(number_setting!(e.pdf_charset, |v: f64| v as i64)),
        "PDFENCODING" => Value::int_put(number_setting!(e.pdf_encoding, |v: f64| v as i64)),
        "PDFVERSION" => Value::int_put(number_setting!(e.pdf_version, |v: f64| v as i64)),
        "PDFEMBEDDED" => Value::int_put(number_setting!(e.pdf_embedded, |v: f64| v as i64)),
        "DECIMAL" => {
            let old = e.decimal;
            if let Some(c) = s.as_ref().and_then(|s| s.chars().next()) {
                e.decimal = c;
            }
            encode(ctx, &old.to_string())
        }
        "FONTNAME" | "FILENAME" | "TITLE" | "PDFPASSWORD" | "PDFUSERPASSWORD" => {
            let field = match name.as_str() {
                "FONTNAME" => &mut e.font.name,
                "FILENAME" => &mut e.file_name,
                "TITLE" => &mut e.title,
                "PDFUSERPASSWORD" => &mut e.pdf_user_password,
                _ => &mut e.pdf_password,
            };
            let old = field.clone();
            if let Some(v) = s {
                *field = v.trim_end().to_string();
            }
            encode(ctx, &old)
        }
        "ASCIITOANSI" | "SHOWPDF" | "USEDIB" | "XEROX" | "DIRECTPRINT" => {
            let field = match name.as_str() {
                "ASCIITOANSI" => &mut e.ascii_to_ansi,
                "SHOWPDF" => &mut e.show_pdf,
                "USEDIB" => &mut e.use_dib,
                "XEROX" => &mut e.xerox,
                _ => &mut e.direct_print,
            };
            let old = *field;
            if let Some(v) = l {
                *field = v;
            }
            Value::Logical(old)
        }
        "VERSION" => Value::string(pscript::VERSION),
        _ => Value::Nil,
    };
    Ok(old)
}

fn ps_begindoc(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let code = engine(ctx).0.borrow_mut().begin_doc();
    Ok(Value::int_put(code))
}

fn ps_newpage(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    engine(ctx).0.borrow_mut().new_page();
    Ok(Value::Nil)
}

fn ps_enddoc(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let ok = engine(ctx).0.borrow_mut().end_doc();
    Ok(Value::Logical(ok))
}

fn ps_abort(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    engine(ctx).0.borrow_mut().abort();
    Ok(Value::Nil)
}

fn ps_isdoc(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(engine(ctx).0.borrow().has_document()))
}

/// `__PSTextOut(nTop, nLeft, cText, nJustify, cFont, nSize, nStyle,
/// nFColor, nBColor, nAngle)`; NIL and `APS_DEFAULT` keep the setting,
/// a missing place continues after the last text.
fn ps_textout(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let text = decode(ctx, &e, bytes(args, 2).unwrap_or_default());
    let font = font_of(ctx, &e, args, 4);
    e.text_out(num(args, 0), num(args, 1), &text, int(args, 3), &font);
    Ok(Value::Nil)
}

/// `__PSTextBox(nTop, nLeft, nBottom, nRight, cText, nJustify, cFont,
/// nSize, nStyle, nFColor, nBColor, nThick)`: the background color
/// fills the box.
fn ps_textbox(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(c) = corners(args) else {
        return Ok(Value::Nil);
    };
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let text = decode(ctx, &e, bytes(args, 4).unwrap_or_default());
    let mut font = font_of(ctx, &e, args, 6);
    font.angle = 0.0;
    let fill = font.bg.take();
    e.text_box(c, &text, int(args, 5), &font, fill, num(args, 11));
    Ok(Value::Nil)
}

/// `__PSFrame(nTop, nLeft, nBottom, nRight, nThick, nBorder, nFill,
/// nPattern, nRadius)`.
fn ps_frame(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(c) = corners(args) {
        let handle = engine(ctx);
        let mut e = handle.0.borrow_mut();
        let radius = num(args, 8).map_or(0.0, |r| e.to_points(r, false));
        e.shape(Shape::Rect(radius.max(0.0)), c, num(args, 4), int(args, 5), int(args, 6), int(args, 7));
    }
    Ok(Value::Nil)
}

fn ps_ellipse(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(c) = corners(args) {
        engine(ctx).0.borrow_mut().shape(Shape::Ellipse, c, num(args, 4), int(args, 5), int(args, 6), int(args, 7));
    }
    Ok(Value::Nil)
}

fn ps_line(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(c) = corners(args) {
        engine(ctx).0.borrow_mut().line(c, num(args, 4), int(args, 5));
    }
    Ok(Value::Nil)
}

/// `__PSTextWidth(cText [, cFont, nSize, nStyle])` in the current unit.
fn ps_textwidth(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let text = decode(ctx, &e, bytes(args, 0).unwrap_or_default());
    let font = font_of(ctx, &e, args, 1);
    let saved = std::mem::replace(&mut e.font, font);
    let w = e.text_width(&text);
    e.font = saved;
    Ok(number(w))
}

fn ps_textheight(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let font = font_of(ctx, &e, args, 1);
    let saved = std::mem::replace(&mut e.font, font);
    let h = e.text_height();
    e.font = saved;
    Ok(number(h))
}

/// `__PSPrinters()`: the names of the printers.
fn ps_printers(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let (names, _) = pscript::printers();
    let items = names.iter().map(|n| encode(ctx, n)).collect();
    Ok(ctx.heap.array(items))
}

/// `__PSDefPrinter()`: the number of the default printer from 0.
fn ps_defprinter(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(pscript::printers().1))
}

/// `__PSCaps()`: `PSGetPrinterCaps()` in pixels of the device: paper
/// width and height, printable width and height, top and left margin,
/// pixels per inch across and down, bits per pixel.
fn ps_caps(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let g = engine(ctx).0.borrow().geometry();
    let (kx, ky) = (g.dpi_x / 72.0, g.dpi_y / 72.0);
    let px = |v: f64, k: f64| Value::int_put((v * k).round() as i64);
    let items = vec![
        px(g.paper_w, kx),
        px(g.paper_h, ky),
        px(g.area_w, kx),
        px(g.area_h, ky),
        px(g.off_y, ky),
        px(g.off_x, kx),
        Value::int_put(g.dpi_x.round() as i64),
        Value::int_put(g.dpi_y.round() as i64),
        Value::int_put(g.bits),
    ];
    Ok(ctx.heap.array(items))
}

/// `__PSPage()`: width and height of the printable area in the current
/// unit.
fn ps_page(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let handle = engine(ctx);
    let e = handle.0.borrow();
    let g = e.geometry();
    let items = vec![number(e.from_points(g.area_w, false)), number(e.from_points(g.area_h, true))];
    drop(e);
    Ok(ctx.heap.array(items))
}

/// `__PSFonts()`: names of the fonts.
fn ps_fonts(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let names = pscript::fonts();
    let items = names.iter().map(|n| encode(ctx, n)).collect();
    Ok(ctx.heap.array(items))
}

/// `__PSPapers()`: `{ {nNumber, cName}, … }` of the selected printer.
fn ps_papers(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let list = engine(ctx).0.borrow().papers();
    pairs(ctx, list)
}

/// `__PSBins()`: `{ {nNumber, cName}, … }` of the selected printer.
fn ps_bins(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let list = engine(ctx).0.borrow().bins();
    pairs(ctx, list)
}

fn pairs(ctx: &mut Ctx<'_>, list: Vec<(i64, String)>) -> Result<Value, RtError> {
    let mut items = Vec::with_capacity(list.len());
    for (n, name) in list {
        let name = encode(ctx, &name);
        items.push(ctx.heap.array(vec![Value::int_put(n), name]));
    }
    Ok(ctx.heap.array(items))
}


/// `__PSBitmap(nTop, nLeft, nBottom, nRight, cFile, nTransColor,
/// lKeepRatio)`.
fn ps_bitmap(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a1), Some(b1), Some(file)) = (num(args, 0), num(args, 1), bytes(args, 4)) else {
        return Ok(Value::Nil);
    };
    let path = crate::fs::os_path(file, ctx.settings.codepage);
    let transparent = int(args, 5).and_then(color);
    let keep = matches!(args.get(6), Some(Value::Logical(true)));
    let (a2, b2) = (num(args, 2).unwrap_or(0.0), num(args, 3).unwrap_or(0.0));
    engine(ctx).0.borrow_mut().bitmap(a1, b1, a2, b2, &path, transparent, keep);
    Ok(Value::Nil)
}

/// `__PSBarCode(nTop, nLeft, cCode, nHeight, nThick, lPrintText, nType,
/// lVertical)`: `APS_BC39` (1) or `APS_BC128` (2).
fn ps_barcode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a), Some(b), Some(code)) = (num(args, 0), num(args, 1), bytes(args, 2)) else {
        return Ok(Value::Nil);
    };
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let code = decode(ctx, &e, code);
    let flag = |i: usize, default: bool| match args.get(i) {
        Some(Value::Logical(v)) => *v,
        _ => default,
    };
    e.barcode(
        a,
        b,
        &code,
        num(args, 3).unwrap_or(36.0),
        num(args, 4).unwrap_or(1.0),
        flag(5, true),
        int(args, 6) == Some(1),
        flag(7, false),
    );
    Ok(Value::Nil)
}

/// `__PSQRCode(nTop, nLeft, cCode, nVersion, nSize)`: the text goes into
/// the code as UTF-8.
fn ps_qrcode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a), Some(b), Some(code)) = (num(args, 0), num(args, 1), bytes(args, 2)) else {
        return Ok(Value::Nil);
    };
    let handle = engine(ctx);
    let mut e = handle.0.borrow_mut();
    let text = decode(ctx, &e, code);
    let version = int(args, 3).unwrap_or(1).clamp(1, 40) as usize;
    e.qrcode(a, b, text.as_bytes(), version, num(args, 4).unwrap_or(100.0));
    Ok(Value::Nil)
}

/// `__PSPrintDialog() -> lPrint`.
fn ps_printdialog(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let handle = engine(ctx);
    let ok = handle.0.borrow_mut().print_dialog();
    Ok(Value::Logical(ok))
}
