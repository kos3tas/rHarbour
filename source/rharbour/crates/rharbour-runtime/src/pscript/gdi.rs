//! Windows printers of the PageScript-compatible printing, drawn with GDI.

use super::image::{Image, Pixels};
use super::{Backend, Brush, Font, Geometry, Job, Pen, Rgb, Shape, APS_SOLID};
use std::ffi::c_void;

type Hdc = *mut c_void;
type Handle = *mut c_void;

#[repr(C)]
struct DocInfo {
    size: i32,
    doc_name: *const u16,
    output: *const u16,
    datatype: *const u16,
    kind: u32,
}

#[repr(C)]
struct LogFont {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strike_out: u8,
    charset: u8,
    out_precision: u8,
    clip_precision: u8,
    quality: u8,
    pitch_and_family: u8,
    face_name: [u16; 32],
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateDCW(driver: *const u16, device: *const u16, port: *const u16, mode: *const c_void) -> Hdc;
    fn CreateICW(driver: *const u16, device: *const u16, port: *const u16, mode: *const c_void) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> i32;
    fn GetDeviceCaps(hdc: Hdc, index: i32) -> i32;
    fn StartDocW(hdc: Hdc, info: *const DocInfo) -> i32;
    fn EndDoc(hdc: Hdc) -> i32;
    fn AbortDoc(hdc: Hdc) -> i32;
    fn StartPage(hdc: Hdc) -> i32;
    fn EndPage(hdc: Hdc) -> i32;
    fn CreateFontIndirectW(font: *const LogFont) -> Handle;
    fn SelectObject(hdc: Hdc, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn GetStockObject(index: i32) -> Handle;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    fn SetBkColor(hdc: Hdc, color: u32) -> u32;
    fn SetTextAlign(hdc: Hdc, align: u32) -> u32;
    fn TextOutW(hdc: Hdc, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: Hdc, text: *const u16, len: i32, size: *mut Size) -> i32;
    fn GetTextMetricsW(hdc: Hdc, metrics: *mut i32) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> Handle;
    fn CreateSolidBrush(color: u32) -> Handle;
    fn CreateHatchBrush(style: i32, color: u32) -> Handle;
    fn Rectangle(hdc: Hdc, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn RoundRect(hdc: Hdc, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    fn Ellipse(hdc: Hdc, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn MoveToEx(hdc: Hdc, x: i32, y: i32, old: *mut Point) -> i32;
    fn LineTo(hdc: Hdc, x: i32, y: i32) -> i32;
}

#[link(name = "winspool")]
extern "system" {
    fn OpenPrinterW(name: *const u16, handle: *mut Handle, defaults: *const c_void) -> i32;
    fn ClosePrinter(handle: Handle) -> i32;
    fn DocumentPropertiesW(hwnd: Handle, printer: Handle, name: *const u16, out: *mut u8, input: *const u8, mode: u32) -> i32;
}

const TRANSPARENT: i32 = 1;
const OPAQUE: i32 = 2;
const NULL_BRUSH: i32 = 5;
const NULL_PEN: i32 = 8;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn colorref((r, g, b): Rgb) -> u32 {
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16
}

/// The DEVMODE of a printer with the settings of the job.
fn devmode(name: &str, job: &Job) -> Option<Vec<u8>> {
    const DM_OUT_BUFFER: u32 = 2;
    const DM_IN_BUFFER: u32 = 8;
    let wname = wide(name);
    let mut printer: Handle = std::ptr::null_mut();
    if unsafe { OpenPrinterW(wname.as_ptr(), &mut printer, std::ptr::null()) } == 0 || printer.is_null() {
        return None;
    }
    let null = std::ptr::null_mut();
    let size = unsafe { DocumentPropertiesW(null, printer, wname.as_ptr(), std::ptr::null_mut(), std::ptr::null(), 0) };
    let mut result = None;
    if size > 0 {
        let mut mode = vec![0u8; size as usize];
        let got = unsafe { DocumentPropertiesW(null, printer, wname.as_ptr(), mode.as_mut_ptr(), std::ptr::null(), DM_OUT_BUFFER) };
        if got >= 0 && mode.len() >= 96 {
            let mut fields = u32::from_le_bytes([mode[72], mode[73], mode[74], mode[75]]);
            let mut set = |offset: usize, flag: u32, value: i64| {
                if value > 0 {
                    mode[offset..offset + 2].copy_from_slice(&(value as i16).to_le_bytes());
                    fields |= flag;
                }
            };
            set(76, 0x1, job.orientation);
            set(78, 0x2, job.paper);
            set(86, 0x100, job.copies);
            set(88, 0x200, job.bin);
            set(94, 0x1000, job.duplex);
            mode[72..76].copy_from_slice(&fields.to_le_bytes());
            let input = mode.clone();
            let ok = unsafe {
                DocumentPropertiesW(null, printer, wname.as_ptr(), mode.as_mut_ptr(), input.as_ptr(), DM_IN_BUFFER | DM_OUT_BUFFER)
            };
            result = Some(if ok >= 0 { mode } else { input });
        }
    }
    unsafe { ClosePrinter(printer) };
    result
}

fn geometry_of(hdc: Hdc) -> Geometry {
    let cap = |i| f64::from(unsafe { GetDeviceCaps(hdc, i) });
    let (dx, dy) = (cap(88).max(1.0), cap(90).max(1.0));
    let (px, py) = (72.0 / dx, 72.0 / dy);
    let (area_w, area_h) = (cap(8) * px, cap(10) * py);
    let (paper_w, paper_h) = (cap(110) * px, cap(111) * py);
    Geometry {
        paper_w: if paper_w > 0.0 { paper_w } else { area_w },
        paper_h: if paper_h > 0.0 { paper_h } else { area_h },
        off_x: cap(112) * px,
        off_y: cap(113) * py,
        area_w,
        area_h,
        dpi_x: dx,
        dpi_y: dy,
        bits: (cap(12) * cap(14)) as i64,
    }
}

/// The page of a printer with the settings of a job, without printing.
pub fn query(name: &str, job: &Job) -> Option<Geometry> {
    if name.is_empty() {
        return None;
    }
    let mode = devmode(name, job);
    let wname = wide(name);
    let hdc = unsafe {
        CreateICW(std::ptr::null(), wname.as_ptr(), std::ptr::null(), mode.as_ref().map_or(std::ptr::null(), |m| m.as_ptr().cast()))
    };
    if hdc.is_null() {
        return None;
    }
    let g = geometry_of(hdc);
    unsafe { DeleteDC(hdc) };
    Some(g)
}

/// A document printed on a Windows printer.
pub struct Printer {
    hdc: Hdc,
    geometry: Geometry,
    in_page: bool,
    /// Token of GDI+ once a picture was drawn.
    gdiplus: Option<usize>,
}

impl Printer {
    pub fn open(name: &str, job: &Job) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let mode = devmode(name, job);
        let wname = wide(name);
        let hdc = unsafe {
            CreateDCW(std::ptr::null(), wname.as_ptr(), std::ptr::null(), mode.as_ref().map_or(std::ptr::null(), |m| m.as_ptr().cast()))
        };
        if hdc.is_null() {
            return None;
        }
        let title = wide(&job.title);
        let info = DocInfo {
            size: std::mem::size_of::<DocInfo>() as i32,
            doc_name: title.as_ptr(),
            output: std::ptr::null(),
            datatype: std::ptr::null(),
            kind: 0,
        };
        if unsafe { StartDocW(hdc, &info) } <= 0 {
            unsafe { DeleteDC(hdc) };
            return None;
        }
        unsafe {
            SetBkMode(hdc, TRANSPARENT);
            SetTextAlign(hdc, 0);
        }
        let geometry = geometry_of(hdc);
        Some(Printer { hdc, geometry, in_page: false, gdiplus: None })
    }

    fn x(&self, v: f64) -> i32 {
        (v * self.geometry.dpi_x / 72.0).round() as i32
    }

    fn y(&self, v: f64) -> i32 {
        (v * self.geometry.dpi_y / 72.0).round() as i32
    }

    /// Selects the font into the device for the time of `f`.
    fn with_font<T>(&self, font: &Font, f: impl FnOnce(Hdc) -> T) -> T {
        let mut face = [0u16; 32];
        for (i, u) in font.name.encode_utf16().take(31).enumerate() {
            face[i] = u;
        }
        let lf = LogFont {
            height: -((font.size * self.geometry.dpi_y / 72.0).round() as i32).max(1),
            width: 0,
            escapement: (font.angle * 10.0).round() as i32,
            orientation: (font.angle * 10.0).round() as i32,
            weight: if font.style & 1 != 0 { 700 } else { 400 },
            italic: u8::from(font.style & 2 != 0),
            underline: u8::from(font.style & 4 != 0),
            strike_out: u8::from(font.style & 8 != 0),
            charset: 1,
            out_precision: 0,
            clip_precision: 0,
            quality: 0,
            pitch_and_family: 0,
            face_name: face,
        };
        unsafe {
            let handle = CreateFontIndirectW(&lf);
            let old = SelectObject(self.hdc, handle);
            let result = f(self.hdc);
            SelectObject(self.hdc, old);
            DeleteObject(handle);
            result
        }
    }

    /// Draws with a pen and a brush selected.
    fn with_tools(&self, pen: Pen, brush: Brush, f: impl FnOnce(Hdc)) {
        unsafe {
            let pen_handle = match pen {
                Some((width, color)) => CreatePen(0, self.x(width).max(1), colorref(color)),
                None => std::ptr::null_mut(),
            };
            let brush_handle = match brush {
                Some((color, APS_SOLID)) => CreateSolidBrush(colorref(color)),
                Some((color, pattern)) => {
                    let style = match pattern {
                        6 => 0,
                        7 => 1,
                        p => (p as i32).clamp(2, 5),
                    };
                    CreateHatchBrush(style, colorref(color))
                }
                None => std::ptr::null_mut(),
            };
            let old_pen = SelectObject(self.hdc, if pen_handle.is_null() { GetStockObject(NULL_PEN) } else { pen_handle });
            let old_brush = SelectObject(self.hdc, if brush_handle.is_null() { GetStockObject(NULL_BRUSH) } else { brush_handle });
            f(self.hdc);
            SelectObject(self.hdc, old_pen);
            SelectObject(self.hdc, old_brush);
            if !pen_handle.is_null() {
                DeleteObject(pen_handle);
            }
            if !brush_handle.is_null() {
                DeleteObject(brush_handle);
            }
        }
    }
}

impl Backend for Printer {
    fn geometry(&self) -> Geometry {
        self.geometry
    }

    fn begin_page(&mut self) {
        if !self.in_page {
            unsafe {
                StartPage(self.hdc);
                SetBkMode(self.hdc, TRANSPARENT);
                SetTextAlign(self.hdc, 0);
            }
            self.in_page = true;
        }
    }

    fn end_page(&mut self) {
        if self.in_page {
            unsafe { EndPage(self.hdc) };
            self.in_page = false;
        }
    }

    fn text(&mut self, x: f64, y: f64, text: &str, font: &Font) {
        let w: Vec<u16> = text.encode_utf16().collect();
        let (px, py) = (self.x(x), self.y(y));
        let color = colorref(font.fg.unwrap_or((0, 0, 0)));
        let bg = font.bg.map(colorref);
        self.with_font(font, |hdc| unsafe {
            SetTextColor(hdc, color);
            if let Some(bg) = bg {
                SetBkMode(hdc, OPAQUE);
                SetBkColor(hdc, bg);
            }
            TextOutW(hdc, px, py, w.as_ptr(), w.len() as i32);
            SetBkMode(hdc, TRANSPARENT);
        });
    }

    fn text_width(&mut self, font: &Font, text: &str) -> f64 {
        let w: Vec<u16> = text.encode_utf16().collect();
        let mut size = Size { cx: 0, cy: 0 };
        self.with_font(font, |hdc| unsafe { GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut size) });
        f64::from(size.cx) * 72.0 / self.geometry.dpi_x
    }

    fn cell(&mut self, font: &Font) -> (f64, f64) {
        let mut tm = [0i32; 16];
        self.with_font(font, |hdc| unsafe { GetTextMetricsW(hdc, tm.as_mut_ptr()) });
        let k = 72.0 / self.geometry.dpi_y;
        (f64::from(tm[1]) * k, f64::from(tm[2]) * k)
    }

    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgb) {
        let (a, b, c, d) = (self.x(x1), self.y(y1), self.x(x2), self.y(y2));
        self.with_tools(Some((width, color)), None, |hdc| unsafe {
            MoveToEx(hdc, a, b, std::ptr::null_mut());
            LineTo(hdc, c, d);
        });
    }

    fn shape(&mut self, shape: Shape, x1: f64, y1: f64, x2: f64, y2: f64, pen: Pen, brush: Brush) {
        let (l, t, r, b) = (self.x(x1), self.y(y1), self.x(x2), self.y(y2));
        let (rw, rh) = match shape {
            Shape::Rect(radius) => (self.x(radius * 2.0), self.y(radius * 2.0)),
            Shape::Ellipse => (0, 0),
        };
        // Without a pen GDI leaves out the right and bottom edge.
        let extra = i32::from(pen.is_none());
        self.with_tools(pen, brush, |hdc| unsafe {
            match shape {
                Shape::Rect(_) if rw > 0 => RoundRect(hdc, l, t, r + extra, b + extra, rw, rh),
                Shape::Rect(_) => Rectangle(hdc, l, t, r + extra, b + extra),
                Shape::Ellipse => Ellipse(hdc, l, t, r + extra, b + extra),
            };
        });
    }

    fn image(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, path: &std::path::Path, img: &Image, transparent: Option<Rgb>) {
        let (l, t, r, b) = (self.x(x1), self.y(y1), self.x(x2), self.y(y2));
        if !self.image_gdiplus(l, t, r - l, b - t, path, transparent) {
            self.image_dib(l, t, r - l, b - t, img);
        }
    }

    fn finish(mut self: Box<Self>) -> Result<(), String> {
        self.end_page();
        self.stop_gdiplus();
        let ok = unsafe { EndDoc(self.hdc) } > 0;
        unsafe { DeleteDC(self.hdc) };
        if ok {
            Ok(())
        } else {
            Err("EndDoc failed".to_string())
        }
    }

    fn abort(mut self: Box<Self>) {
        self.stop_gdiplus();
        unsafe {
            AbortDoc(self.hdc);
            DeleteDC(self.hdc);
        }
    }
}

#[link(name = "gdi32")]
extern "system" {
    fn EnumFontFamiliesExW(
        hdc: Hdc,
        font: *const LogFont,
        callback: extern "system" fn(*const LogFont, *const c_void, u32, isize) -> i32,
        param: isize,
        flags: u32,
    ) -> i32;
}

#[link(name = "winspool")]
extern "system" {
    fn DeviceCapabilitiesW(device: *const u16, port: *const u16, capability: u16, output: *mut u16, mode: *const c_void) -> i32;
}

extern "system" fn font_found(font: *const LogFont, _metrics: *const c_void, _kind: u32, param: isize) -> i32 {
    let names = unsafe { &mut *(param as *mut Vec<String>) };
    let face = unsafe { &(*font).face_name };
    let len = face.iter().position(|&c| c == 0).unwrap_or(face.len());
    let name = String::from_utf16_lossy(&face[..len]);
    if !name.starts_with('@') && !names.contains(&name) {
        names.push(name);
    }
    1
}

/// Names of the fonts of the system, sorted.
pub fn fonts() -> Vec<String> {
    let display = wide("DISPLAY");
    let hdc = unsafe { CreateDCW(display.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null()) };
    if hdc.is_null() {
        return Vec::new();
    }
    let lf = LogFont {
        height: 0,
        width: 0,
        escapement: 0,
        orientation: 0,
        weight: 0,
        italic: 0,
        underline: 0,
        strike_out: 0,
        charset: 1,
        out_precision: 0,
        clip_precision: 0,
        quality: 0,
        pitch_and_family: 0,
        face_name: [0; 32],
    };
    let mut names: Vec<String> = Vec::new();
    unsafe {
        EnumFontFamiliesExW(hdc, &lf, font_found, (&mut names as *mut Vec<String>) as isize, 0);
        DeleteDC(hdc);
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// Numbers and names of a printer's list (`DeviceCapabilitiesW()`):
/// papers or bins.
fn capability_list(printer: &str, numbers: u16, names: u16, name_len: usize) -> Vec<(i64, String)> {
    let device = wide(printer);
    let count = unsafe { DeviceCapabilitiesW(device.as_ptr(), std::ptr::null(), numbers, std::ptr::null_mut(), std::ptr::null()) };
    if count <= 0 {
        return Vec::new();
    }
    let count = count as usize;
    let mut nums = vec![0u16; count];
    let mut text = vec![0u16; count * name_len];
    unsafe {
        DeviceCapabilitiesW(device.as_ptr(), std::ptr::null(), numbers, nums.as_mut_ptr(), std::ptr::null());
        DeviceCapabilitiesW(device.as_ptr(), std::ptr::null(), names, text.as_mut_ptr(), std::ptr::null());
    }
    (0..count)
        .map(|i| {
            let name = &text[i * name_len..(i + 1) * name_len];
            let len = name.iter().position(|&c| c == 0).unwrap_or(name_len);
            (i64::from(nums[i]), String::from_utf16_lossy(&name[..len]))
        })
        .collect()
}

/// Paper sizes of a printer: `DMPAPER_*` numbers and names.
pub fn papers(printer: &str) -> Vec<(i64, String)> {
    const DC_PAPERS: u16 = 2;
    const DC_PAPERNAMES: u16 = 16;
    capability_list(printer, DC_PAPERS, DC_PAPERNAMES, 64)
}

/// Paper bins of a printer: `DMBIN_*` numbers and names.
pub fn bins(printer: &str) -> Vec<(i64, String)> {
    const DC_BINS: u16 = 6;
    const DC_BINNAMES: u16 = 12;
    capability_list(printer, DC_BINS, DC_BINNAMES, 24)
}

#[repr(C)]
struct GdiplusStartupInput {
    version: u32,
    callback: *const c_void,
    suppress_thread: i32,
    suppress_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipLoadImageFromFile(file: *const u16, image: *mut Handle) -> i32;
    fn GdipDisposeImage(image: Handle) -> i32;
    fn GdipGetImageWidth(image: Handle, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: Handle, height: *mut u32) -> i32;
    fn GdipCreateFromHDC(hdc: Hdc, graphics: *mut Handle) -> i32;
    fn GdipDeleteGraphics(graphics: Handle) -> i32;
    fn GdipSetPageUnit(graphics: Handle, unit: i32) -> i32;
    fn GdipCreateImageAttributes(attributes: *mut Handle) -> i32;
    fn GdipDisposeImageAttributes(attributes: Handle) -> i32;
    fn GdipSetImageAttributesColorKeys(attributes: Handle, kind: i32, enable: i32, low: u32, high: u32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn GdipDrawImageRectRectI(
        graphics: Handle,
        image: Handle,
        dx: i32,
        dy: i32,
        dw: i32,
        dh: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        unit: i32,
        attributes: Handle,
        callback: *const c_void,
        data: *const c_void,
    ) -> i32;
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
}

#[link(name = "gdi32")]
extern "system" {
    #[allow(clippy::too_many_arguments)]
    fn StretchDIBits(
        hdc: Hdc,
        dx: i32,
        dy: i32,
        dw: i32,
        dh: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        bits: *const c_void,
        info: *const BitmapInfoHeader,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn SetStretchBltMode(hdc: Hdc, mode: i32) -> i32;
}

const UNIT_PIXEL: i32 = 2;

impl Printer {
    fn start_gdiplus(&mut self) -> bool {
        if self.gdiplus.is_none() {
            let input = GdiplusStartupInput { version: 1, callback: std::ptr::null(), suppress_thread: 0, suppress_codecs: 0 };
            let mut token = 0usize;
            if unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) } == 0 {
                self.gdiplus = Some(token);
            }
        }
        self.gdiplus.is_some()
    }

    fn stop_gdiplus(&mut self) {
        if let Some(token) = self.gdiplus.take() {
            unsafe { GdiplusShutdown(token) };
        }
    }

    /// Draws a picture file with GDI+ (BMP, GIF, JPEG, PNG, TIFF…).
    #[allow(clippy::too_many_arguments)]
    fn image_gdiplus(&mut self, x: i32, y: i32, w: i32, h: i32, path: &std::path::Path, transparent: Option<Rgb>) -> bool {
        if !self.start_gdiplus() {
            return false;
        }
        let name: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let mut image: Handle = std::ptr::null_mut();
        if unsafe { GdipLoadImageFromFile(name.as_ptr(), &mut image) } != 0 || image.is_null() {
            return false;
        }
        let (mut iw, mut ih) = (0u32, 0u32);
        let mut graphics: Handle = std::ptr::null_mut();
        let mut attributes: Handle = std::ptr::null_mut();
        let mut ok = false;
        unsafe {
            GdipGetImageWidth(image, &mut iw);
            GdipGetImageHeight(image, &mut ih);
            if GdipCreateFromHDC(self.hdc, &mut graphics) == 0 {
                GdipSetPageUnit(graphics, UNIT_PIXEL);
                if let Some((r, g, b)) = transparent {
                    if GdipCreateImageAttributes(&mut attributes) == 0 {
                        let key = 0xFF00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
                        GdipSetImageAttributesColorKeys(attributes, 0, 1, key, key);
                    }
                }
                ok = GdipDrawImageRectRectI(
                    graphics,
                    image,
                    x,
                    y,
                    w,
                    h,
                    0,
                    0,
                    iw as i32,
                    ih as i32,
                    UNIT_PIXEL,
                    attributes,
                    std::ptr::null(),
                    std::ptr::null(),
                ) == 0;
                if !attributes.is_null() {
                    GdipDisposeImageAttributes(attributes);
                }
                GdipDeleteGraphics(graphics);
            }
            GdipDisposeImage(image);
        }
        ok
    }

    /// Draws decoded pixels as a DIB when GDI+ is not there.
    fn image_dib(&mut self, x: i32, y: i32, w: i32, h: i32, img: &Image) {
        let Pixels::Rgb { rgb, .. } = &img.pixels else {
            return;
        };
        let (iw, ih) = (img.width as usize, img.height as usize);
        let stride = (iw * 3).div_ceil(4) * 4;
        let mut bits = vec![0u8; stride * ih];
        for row in 0..ih {
            for col in 0..iw {
                let s = (row * iw + col) * 3;
                let d = row * stride + col * 3;
                bits[d] = rgb[s + 2];
                bits[d + 1] = rgb[s + 1];
                bits[d + 2] = rgb[s];
            }
        }
        let info = BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width: iw as i32,
            height: -(ih as i32),
            planes: 1,
            bit_count: 24,
            compression: 0,
            size_image: 0,
            x_ppm: 0,
            y_ppm: 0,
            clr_used: 0,
            clr_important: 0,
        };
        unsafe {
            SetStretchBltMode(self.hdc, 4);
            StretchDIBits(self.hdc, x, y, w, h, 0, 0, iw as i32, ih as i32, bits.as_ptr().cast(), &info, 0, 0x00CC_0020);
        }
    }
}

/// PRINTDLGW: packed on 32 bits, natural alignment on 64 bits.
#[cfg_attr(target_pointer_width = "32", repr(C, packed(1)))]
#[cfg_attr(not(target_pointer_width = "32"), repr(C))]
struct PrintDlg {
    size: u32,
    owner: Handle,
    dev_mode: Handle,
    dev_names: Handle,
    hdc: Hdc,
    flags: u32,
    from_page: u16,
    to_page: u16,
    min_page: u16,
    max_page: u16,
    copies: u16,
    instance: Handle,
    cust_data: isize,
    print_hook: *const c_void,
    setup_hook: *const c_void,
    print_template: *const u16,
    setup_template: *const u16,
    print_template_handle: Handle,
    setup_template_handle: Handle,
}

#[link(name = "comdlg32")]
extern "system" {
    fn PrintDlgW(dialog: *mut PrintDlg) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalLock(memory: Handle) -> *mut u8;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalFree(memory: Handle) -> Handle;
    fn GlobalSize(memory: Handle) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> Handle;
}

/// Global memory with a copy of bytes.
fn global(bytes: &[u8]) -> Handle {
    unsafe {
        let memory = GlobalAlloc(2, bytes.len());
        if !memory.is_null() {
            let p = GlobalLock(memory);
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            }
            GlobalUnlock(memory);
        }
        memory
    }
}

/// The bytes of global memory.
fn global_bytes(memory: Handle) -> Vec<u8> {
    if memory.is_null() {
        return Vec::new();
    }
    unsafe {
        let size = GlobalSize(memory);
        let p = GlobalLock(memory);
        let bytes = if p.is_null() { Vec::new() } else { std::slice::from_raw_parts(p, size).to_vec() };
        GlobalUnlock(memory);
        bytes
    }
}

/// What the print dialog chose.
pub struct Choice {
    pub printer: String,
    pub orientation: i64,
    pub paper: i64,
    pub copies: i64,
    pub bin: i64,
    pub duplex: i64,
}

/// The print dialog of Windows over the printer and settings of a job;
/// None when it was cancelled.
pub fn print_dialog(name: &str, job: &Job) -> Option<Choice> {
    const PD_NOSELECTION: u32 = 0x4;
    const PD_NOPAGENUMS: u32 = 0x8;
    const PD_USEDEVMODECOPIESANDCOLLATE: u32 = 0x4_0000;
    const PD_HIDEPRINTTOFILE: u32 = 0x10_0000;
    // DEVNAMES: offsets in characters of the driver, device and port,
    // then the texts.
    let device: Vec<u16> = name.encode_utf16().collect();
    let mut names: Vec<u16> = vec![4, 5, 6 + device.len() as u16, 0, 0];
    names.extend_from_slice(&device);
    names.extend_from_slice(&[0, 0]);
    let names: Vec<u8> = names.iter().flat_map(|c| c.to_le_bytes()).collect();
    let mode = devmode(name, job).unwrap_or_default();
    let mut dialog = PrintDlg {
        size: std::mem::size_of::<PrintDlg>() as u32,
        owner: unsafe { GetForegroundWindow() },
        dev_mode: if mode.is_empty() { std::ptr::null_mut() } else { global(&mode) },
        dev_names: if name.is_empty() { std::ptr::null_mut() } else { global(&names) },
        hdc: std::ptr::null_mut(),
        flags: PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE | PD_HIDEPRINTTOFILE,
        from_page: 0,
        to_page: 0,
        min_page: 0,
        max_page: 0,
        copies: 1,
        instance: std::ptr::null_mut(),
        cust_data: 0,
        print_hook: std::ptr::null(),
        setup_hook: std::ptr::null(),
        print_template: std::ptr::null(),
        setup_template: std::ptr::null(),
        print_template_handle: std::ptr::null_mut(),
        setup_template_handle: std::ptr::null_mut(),
    };
    let ok = unsafe { PrintDlgW(&mut dialog) } != 0;
    let mode = global_bytes(dialog.dev_mode);
    let names = global_bytes(dialog.dev_names);
    unsafe {
        if !dialog.dev_mode.is_null() {
            GlobalFree(dialog.dev_mode);
        }
        if !dialog.dev_names.is_null() {
            GlobalFree(dialog.dev_names);
        }
    }
    if !ok {
        return None;
    }
    let chars: Vec<u16> = names.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let printer = chars
        .get(1)
        .map(|&at| {
            let rest = chars.get(at as usize..).unwrap_or(&[]);
            let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
            String::from_utf16_lossy(&rest[..end])
        })
        .unwrap_or_else(|| name.to_string());
    let field = |offset: usize, flag: u32| -> i64 {
        if mode.len() < 96 || u32::from_le_bytes([mode[72], mode[73], mode[74], mode[75]]) & flag == 0 {
            return 0;
        }
        i64::from(i16::from_le_bytes([mode[offset], mode[offset + 1]]))
    };
    Some(Choice {
        printer,
        orientation: field(76, 0x1),
        paper: field(78, 0x2),
        copies: field(86, 0x100),
        bin: field(88, 0x200),
        duplex: field(94, 0x1000),
    })
}
