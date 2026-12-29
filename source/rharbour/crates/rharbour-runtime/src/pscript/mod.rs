//! Printing compatible with PageScript 32 (`PScript.dll` of Pagescript32.com
//! with its Harbour wrapper `TPScript.prg`): documents with text, lines,
//! frames and ellipses, measured in millimetres, inches, text rows and
//! columns or other units, printed on a Windows printer or written as a
//! PDF file.
//!
//! The engine keeps the settings of the DLL and the open document. The
//! drawing goes to a [`Backend`]: [`pdf`] everywhere, `gdi` for Windows
//! printers. The PS* functions themselves are PRG code of the library
//! (`lib/pscript.prg`) over the natives of `rtl/pscript.rs`.
//!
//! Written for rHarbour after the interface of the wrapper (names,
//! parameters, constants of `PScript.ch`); the DLL's code is not known.

pub mod afm;
pub mod barcode;
pub mod crypt;
pub mod deflate;
pub mod image;
#[cfg(windows)]
mod gdi;
pub mod metrics;
pub mod papers;
pub mod qr;
pub mod pdf;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// `APS_DEFAULT`: "use the current setting".
pub const DEFAULT: f64 = -999.0;

/// Devices of `PSSetDevice()`.
pub const DEV_PRINTER: i64 = 1;
pub const DEV_PREVIEW: i64 = 2;
pub const DEV_PDFFILE: i64 = 3;

/// Units of `PSSetUnit()`.
pub const APS_TEXT: i64 = 0;
pub const APS_MILL: i64 = 1;
pub const APS_CENT: i64 = 2;
pub const APS_INCH: i64 = 3;
pub const APS_PIXEL: i64 = 4;
pub const APS_PICA: i64 = 5;
pub const APS_POINT: i64 = 6;
pub const APS_TWIPS: i64 = 7;
pub const APS_CLIP: i64 = 8;

/// Text justification.
pub const APS_LEFT: i64 = 0;
pub const APS_RIGHT: i64 = 1;
pub const APS_CENTER: i64 = 2;
pub const APS_DECIMAL: i64 = 3;

/// Fill patterns.
pub const APS_SOLID: i64 = 0;
pub const APS_CLEAR: i64 = 1;

/// Coordinate systems.
pub const APS_LEFTTOP: i64 = 0;
pub const APS_TOPLEFT: i64 = 1;

/// `APS_NONE`: no color.
pub const APS_NONE: i64 = -255;

/// Version that `PSGetVersion()` reports: the last version of the DLL, so
/// that programs that check it go on.
pub const VERSION: &str = "3.0.4.178";

/// A color as red, green and blue.
pub type Rgb = (u8, u8, u8);

/// The colors that the negative numbers `APS_BLACK` (-1) to `APS_WHITE`
/// (-16) name, as PDF files of PageScript 32 show them (the "bright"
/// blue is the darker one).
const PALETTE: [Rgb; 16] = [
    (0, 0, 0),
    (0, 0, 255),
    (0, 128, 0),
    (0, 128, 128),
    (255, 0, 0),
    (128, 0, 128),
    (128, 0, 0),
    (192, 192, 192),
    (128, 128, 128),
    (0, 0, 128),
    (0, 255, 0),
    (0, 255, 255),
    (255, 0, 0),
    (255, 0, 255),
    (255, 255, 0),
    (255, 255, 255),
];

/// The color of a PageScript color number: a palette color, `RGB()`
/// (red + green * 256 + blue * 65536), or none.
pub fn color(n: i64) -> Option<Rgb> {
    match n {
        -16..=-1 => Some(PALETTE[(-n - 1) as usize]),
        n if n >= 0 => Some(((n & 0xFF) as u8, ((n >> 8) & 0xFF) as u8, ((n >> 16) & 0xFF) as u8)),
        _ => None,
    }
}

/// The number of a color, as `PSGetFontFColor()` and the like return it.
pub fn color_number(c: Option<Rgb>) -> i64 {
    match c {
        Some((r, g, b)) => i64::from(r) | i64::from(g) << 8 | i64::from(b) << 16,
        None => APS_NONE,
    }
}

/// A font with its colors and angle.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub name: String,
    /// `APS_BOLD`, `APS_ITALIC`, `APS_UNDERLINE`, `APS_STRIKEOUT`.
    pub style: i64,
    /// Size in points.
    pub size: f64,
    pub fg: Option<Rgb>,
    /// Background of the text; `None` leaves it transparent.
    pub bg: Option<Rgb>,
    /// Angle in degrees, counter-clockwise.
    pub angle: f64,
}

impl Default for Font {
    fn default() -> Self {
        Font {
            name: "Arial".to_string(),
            style: 0,
            size: 10.0,
            fg: Some((0, 0, 0)),
            bg: None,
            angle: 0.0,
        }
    }
}

/// Size of the page in points: the paper, where the printable area starts
/// on it and how big it is, and the resolution of the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub paper_w: f64,
    pub paper_h: f64,
    pub off_x: f64,
    pub off_y: f64,
    pub area_w: f64,
    pub area_h: f64,
    pub dpi_x: f64,
    pub dpi_y: f64,
    pub bits: i64,
}

/// A closed shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A rectangle with corners rounded by the radius (points).
    Rect(f64),
    Ellipse,
}

/// The outline of a shape: width in points and color.
pub type Pen = Option<(f64, Rgb)>;

/// The inside of a shape: color and pattern (`APS_SOLID`, hatches).
pub type Brush = Option<(Rgb, i64)>;

/// Where a document is drawn. Coordinates are points from the top left
/// corner of the printable area, y downwards.
pub trait Backend {
    fn geometry(&self) -> Geometry;
    fn begin_page(&mut self);
    fn end_page(&mut self);
    /// Text with the top left corner of its character cell at x, y,
    /// turned by the font's angle around that corner, on the font's
    /// background color if it has one.
    fn text(&mut self, x: f64, y: f64, text: &str, font: &Font);
    fn text_width(&mut self, font: &Font, text: &str) -> f64;
    /// Ascent and descent of the character cell.
    fn cell(&mut self, font: &Font) -> (f64, f64);
    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgb);
    #[allow(clippy::too_many_arguments)]
    fn shape(&mut self, shape: Shape, x1: f64, y1: f64, x2: f64, y2: f64, pen: Pen, brush: Brush);
    /// Black filled rectangles of a barcode or QR code.
    fn bars(&mut self, rects: &[(f64, f64, f64, f64)]) {
        for &(x1, y1, x2, y2) in rects {
            self.shape(Shape::Rect(0.0), x1, y1, x2, y2, None, Some(((0, 0, 0), APS_SOLID)));
        }
    }
    /// A picture stretched to the rectangle; pixels of the transparent
    /// color are left out.
    #[allow(clippy::too_many_arguments)]
    fn image(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, path: &std::path::Path, img: &image::Image, transparent: Option<Rgb>);
    /// Ends the document; the error text when it could not be written.
    fn finish(self: Box<Self>) -> Result<(), String>;
    fn abort(self: Box<Self>);
}

/// What happens with the document when it ends.
enum After {
    Nothing,
    /// Show the PDF file in the viewer of the system.
    Show(PathBuf),
    /// Send the PDF file to the printer (`lpr` outside of Windows).
    #[cfg_attr(windows, allow(dead_code))]
    Print(PathBuf, String),
}

struct Document {
    backend: Box<dyn Backend>,
    after: After,
}

/// Settings of the PageScript engine and its open document.
pub struct Engine {
    pub initialized: bool,
    pub unit: i64,
    pub coor: i64,
    pub cpi: f64,
    pub lpi: f64,
    pub rows: f64,
    pub cols: f64,
    pub font: Font,
    pub justify: i64,
    /// Border of frames, ellipses and lines: width in points, color.
    pub border_width: f64,
    pub border_color: Option<Rgb>,
    pub fill_color: Option<Rgb>,
    pub fill_pattern: i64,
    pub decimal: char,
    pub ascii_to_ansi: bool,
    pub device: i64,
    pub file_name: String,
    pub show_pdf: bool,
    /// Printer number from 0; -1 for the default printer.
    pub printer: i64,
    pub title: String,
    pub orientation: i64,
    pub copies: i64,
    pub page_size: i64,
    pub duplex: i64,
    pub paper_bin: i64,
    pub use_dib: bool,
    pub xerox: bool,
    pub direct_print: bool,
    /// PDF settings that are kept but not used yet.
    pub pdf_charset: i64,
    pub pdf_encoding: i64,
    pub pdf_version: i64,
    pub pdf_embedded: i64,
    pub pdf_password: String,
    /// Password to open the PDF file (an extension of rHarbour).
    pub pdf_user_password: String,
    /// Where text without coordinates continues: x and y in points.
    next_x: f64,
    last_y: f64,
    doc: Option<Document>,
}

impl Default for Engine {
    fn default() -> Self {
        Engine {
            initialized: false,
            unit: APS_MILL,
            coor: APS_LEFTTOP,
            cpi: 10.0,
            lpi: 6.0,
            rows: 60.0,
            cols: 80.0,
            font: Font::default(),
            justify: APS_LEFT,
            border_width: 1.0,
            border_color: Some((0, 0, 0)),
            fill_color: None,
            fill_pattern: APS_SOLID,
            decimal: '.',
            ascii_to_ansi: false,
            device: DEV_PRINTER,
            file_name: String::new(),
            show_pdf: false,
            printer: -1,
            title: String::new(),
            orientation: 1,
            copies: 1,
            page_size: 9,
            duplex: 1,
            paper_bin: 0,
            use_dib: false,
            xerox: false,
            direct_print: false,
            pdf_charset: 0,
            pdf_encoding: 0,
            pdf_version: 0,
            pdf_embedded: 0,
            pdf_password: String::new(),
            pdf_user_password: String::new(),
            next_x: 0.0,
            last_y: 0.0,
            doc: None,
        }
    }
}

/// The engine of a program, shared by its settings.
#[derive(Clone, Default)]
pub struct Handle(pub Rc<RefCell<Engine>>);

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PageScript")
    }
}

/// An optional value of a call: `APS_DEFAULT` and NIL mean "the current
/// setting".
pub fn given(v: Option<f64>) -> Option<f64> {
    v.filter(|&v| v != DEFAULT)
}

/// The printers of the system: names and the number of the default one.
pub fn printers() -> (Vec<String>, i64) {
    #[cfg(windows)]
    {
        let names: Vec<String> = crate::printer::printer_names();
        let default = crate::printer::default_printer()
            .and_then(|d| names.iter().position(|n| *n == d))
            .map_or(0, |i| i as i64);
        (names, default)
    }
    #[cfg(not(windows))]
    {
        let names = unix_printers();
        (names, 0)
    }
}

/// Names of the fonts: those of Windows, elsewhere the families that PDF
/// documents have.
pub fn fonts() -> Vec<String> {
    #[cfg(windows)]
    {
        let fonts = gdi::fonts();
        if !fonts.is_empty() {
            return fonts;
        }
    }
    ["Arial", "Courier New", "Helvetica", "Times New Roman", "Verdana"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Printers of CUPS (`lpstat -e`), outside of Windows.
#[cfg(not(windows))]
fn unix_printers() -> Vec<String> {
    std::process::Command::new("lpstat")
        .arg("-e")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

impl Engine {
    /// Name of the selected printer, "" for none.
    pub fn printer_name(&self) -> String {
        let (names, default) = printers();
        let index = if self.printer < 0 { default } else { self.printer };
        usize::try_from(index)
            .ok()
            .and_then(|i| names.get(i).cloned())
            .unwrap_or_default()
    }

    /// Paper sizes of the selected printer (PDF: the common ones).
    pub fn papers(&self) -> Vec<(i64, String)> {
        #[cfg(windows)]
        if self.uses_gdi() {
            return gdi::papers(&self.printer_name());
        }
        papers::PDF_PAPERS.iter().map(|&(n, s)| (n, s.to_string())).collect()
    }

    /// Paper bins of the selected printer (none for PDF).
    pub fn bins(&self) -> Vec<(i64, String)> {
        #[cfg(windows)]
        if self.uses_gdi() {
            return gdi::bins(&self.printer_name());
        }
        Vec::new()
    }

    /// Whether the output goes to a Windows printer through GDI.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn uses_gdi(&self) -> bool {
        cfg!(windows) && self.device == DEV_PRINTER
    }

    /// Page size of a PDF document.
    fn pdf_geometry(&self) -> Geometry {
        let (w, h) = papers::size_mm(self.page_size).unwrap_or((210.0, 297.0));
        let (w, h) = (w * 72.0 / 25.4, h * 72.0 / 25.4);
        let (w, h) = if self.orientation == 2 { (h, w) } else { (w, h) };
        Geometry {
            paper_w: w,
            paper_h: h,
            off_x: 0.0,
            off_y: 0.0,
            area_w: w,
            area_h: h,
            dpi_x: 300.0,
            dpi_y: 300.0,
            bits: 24,
        }
    }

    /// The page of the open document, or the one a new document would get.
    pub fn geometry(&self) -> Geometry {
        if let Some(doc) = &self.doc {
            return doc.backend.geometry();
        }
        #[cfg(windows)]
        if self.uses_gdi() {
            if let Some(g) = gdi::query(&self.printer_name(), &self.job()) {
                return g;
            }
        }
        self.pdf_geometry()
    }

    /// The job settings a printer gets.
    fn job(&self) -> Job {
        Job {
            title: if self.title.is_empty() { "rHarbour".to_string() } else { self.title.clone() },
            orientation: self.orientation,
            copies: self.copies.max(1),
            paper: self.page_size,
            duplex: self.duplex,
            bin: self.paper_bin,
        }
    }

    /// PSPrintDialog(): the print dialog of Windows chooses the printer,
    /// orientation, paper, bin, duplex and copies; false when cancelled.
    /// Outside Windows there is no dialog and the settings stay.
    pub fn print_dialog(&mut self) -> bool {
        #[cfg(windows)]
        {
            let Some(choice) = gdi::print_dialog(&self.printer_name(), &self.job()) else {
                return false;
            };
            let (names, _) = printers();
            if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(&choice.printer)) {
                self.printer = i as i64;
            }
            let set = |target: &mut i64, value: i64| {
                if value > 0 {
                    *target = value;
                }
            };
            set(&mut self.orientation, choice.orientation);
            set(&mut self.page_size, choice.paper);
            set(&mut self.copies, choice.copies);
            set(&mut self.paper_bin, choice.bin);
            set(&mut self.duplex, choice.duplex);
            true
        }
        #[cfg(not(windows))]
        true
    }

    pub fn has_document(&self) -> bool {
        self.doc.is_some()
    }

    /// PSBeginDoc(): starts a document on the device; 0, or an error code
    /// (1: no printer).
    pub fn begin_doc(&mut self) -> i64 {
        if self.doc.is_some() {
            self.end_doc();
        }
        let job = self.job();
        let temp_pdf = || {
            let mut path = std::env::temp_dir();
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            path.push(format!("rharbour-ps-{}-{stamp}.pdf", std::process::id()));
            path
        };
        let (backend, after): (Box<dyn Backend>, After) = match self.device {
            #[cfg(windows)]
            DEV_PRINTER => match gdi::Printer::open(&self.printer_name(), &job) {
                Some(p) => (Box::new(p), After::Nothing),
                None => return 1,
            },
            #[cfg(not(windows))]
            DEV_PRINTER => {
                let path = temp_pdf();
                let pdf = pdf::Pdf::new(path.clone(), self.pdf_geometry(), &job.title);
                (Box::new(pdf), After::Print(path, self.printer_name()))
            }
            DEV_PDFFILE => {
                let name = if self.file_name.is_empty() {
                    format!("{}.pdf", job.title)
                } else {
                    self.file_name.clone()
                };
                let path = PathBuf::from(name);
                let mut pdf = pdf::Pdf::new(path.clone(), self.pdf_geometry(), &job.title);
                if !self.pdf_password.is_empty() || !self.pdf_user_password.is_empty() {
                    // Passwords of PDF are Latin-1 text.
                    let latin1 = |s: &str| -> Vec<u8> { s.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect() };
                    pdf.encrypt(&latin1(&self.pdf_password), &latin1(&self.pdf_user_password));
                }
                let after = if self.show_pdf { After::Show(path) } else { After::Nothing };
                (Box::new(pdf), after)
            }
            _ => {
                // The preview and the EMF files are a PDF file shown in
                // the viewer of the system.
                let path = temp_pdf();
                let pdf = pdf::Pdf::new(path.clone(), self.pdf_geometry(), &job.title);
                (Box::new(pdf), After::Show(path))
            }
        };
        let mut doc = Document { backend, after };
        doc.backend.begin_page();
        self.doc = Some(doc);
        self.next_x = 0.0;
        self.last_y = 0.0;
        0
    }

    /// PSNewPage().
    pub fn new_page(&mut self) {
        if let Some(doc) = &mut self.doc {
            doc.backend.end_page();
            doc.backend.begin_page();
            self.next_x = 0.0;
            self.last_y = 0.0;
        }
    }

    /// PSEndDoc(): prints or writes the document.
    pub fn end_doc(&mut self) -> bool {
        let Some(mut doc) = self.doc.take() else {
            return false;
        };
        doc.backend.end_page();
        if doc.backend.finish().is_err() {
            return false;
        }
        match doc.after {
            After::Nothing => {}
            After::Show(path) => open_document(&path),
            After::Print(path, printer) => print_pdf(&path, &printer, self.copies),
        }
        true
    }

    /// PSAbort(): drops the document.
    pub fn abort(&mut self) {
        if let Some(doc) = self.doc.take() {
            doc.backend.abort();
        }
    }

    // ----- units ---------------------------------------------------------

    /// Points of a length in the current unit, along x or y.
    pub fn to_points(&self, v: f64, vertical: bool) -> f64 {
        match self.unit {
            APS_TEXT => {
                if vertical {
                    v * 72.0 / self.lpi.max(1.0)
                } else {
                    v * 72.0 / self.cpi.max(1.0)
                }
            }
            APS_CLIP => {
                let g = self.geometry();
                if vertical {
                    v * g.area_h / self.rows.max(1.0)
                } else {
                    v * g.area_w / self.cols.max(1.0)
                }
            }
            APS_CENT => v * 72.0 / 2.54,
            APS_INCH => v * 72.0,
            APS_PIXEL => {
                let g = self.geometry();
                v * 72.0 / if vertical { g.dpi_y } else { g.dpi_x }
            }
            APS_PICA => v * 12.0,
            APS_POINT => v,
            APS_TWIPS => v / 20.0,
            _ => v * 72.0 / 25.4,
        }
    }

    /// A length in points in the current unit.
    pub fn from_points(&self, v: f64, vertical: bool) -> f64 {
        let one = self.to_points(1.0, vertical);
        if one == 0.0 {
            0.0
        } else {
            v / one
        }
    }

    /// x and y in points of a coordinate pair of a call: (top, left) in
    /// the top/left system, (left, top) in the left/top one.
    fn point(&self, a: f64, b: f64) -> (f64, f64) {
        let (top, left) = if self.coor == APS_TOPLEFT { (a, b) } else { (b, a) };
        (self.to_points(left, false), self.to_points(top, true))
    }

    /// Two corners as left, top, right, bottom in points.
    fn rect(&self, a1: f64, b1: f64, a2: f64, b2: f64) -> (f64, f64, f64, f64) {
        let (x1, y1) = self.point(a1, b1);
        let (x2, y2) = self.point(a2, b2);
        (x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2))
    }

    // ----- text ----------------------------------------------------------

    /// Width of a text in the current unit.
    pub fn text_width(&mut self, text: &str) -> f64 {
        let font = self.font.clone();
        let points = match &mut self.doc {
            Some(doc) => doc.backend.text_width(&font, text),
            None => metrics::text_width(&font, text),
        };
        self.from_points(points, false)
    }

    /// Height of a text line in the current unit.
    pub fn text_height(&mut self) -> f64 {
        let font = self.font.clone();
        let (a, d) = match &mut self.doc {
            Some(doc) => doc.backend.cell(&font),
            None => metrics::cell(&font),
        };
        self.from_points(a + d, true)
    }

    /// PSTextOut(): text at a place (`None` continues after the last
    /// text), justified at it, in a font changed for this text only.
    pub fn text_out(&mut self, a: Option<f64>, b: Option<f64>, text: &str, justify: Option<i64>, font: &Font) {
        let (top, left) = if self.coor == APS_TOPLEFT { (a, b) } else { (b, a) };
        let y = top.map_or(self.last_y, |t| self.to_points(t, true));
        let x = left.map_or(self.next_x, |l| self.to_points(l, false));
        let justify = justify.unwrap_or(self.justify);
        let decimal = self.decimal;
        let Some(doc) = &mut self.doc else {
            return;
        };
        let width = doc.backend.text_width(font, text);
        let x0 = match justify {
            APS_RIGHT => x - width,
            APS_CENTER => x - width / 2.0,
            APS_DECIMAL => {
                let before = text.find(decimal).map_or(text, |p| &text[..p]);
                x - doc.backend.text_width(font, before)
            }
            _ => x,
        };
        doc.backend.text(x0, y, text, font);
        self.next_x = x0 + width;
        self.last_y = y;
    }

    /// PSTextBox(): text wrapped in a box, with a background and a border.
    #[allow(clippy::too_many_arguments)]
    pub fn text_box(
        &mut self,
        corners: (f64, f64, f64, f64),
        text: &str,
        justify: Option<i64>,
        font: &Font,
        fill: Option<Rgb>,
        border: Option<f64>,
    ) {
        let (left, top, right, bottom) = self.rect(corners.0, corners.1, corners.2, corners.3);
        let justify = justify.unwrap_or(self.justify);
        let width = border.unwrap_or(self.border_width);
        let pen = (width > 0.0).then_some(()).and(self.border_color).map(|c| (width, c));
        let Some(doc) = &mut self.doc else {
            return;
        };
        if fill.is_some() || pen.is_some() {
            doc.backend.shape(Shape::Rect(0.0), left, top, right, bottom, pen, fill.map(|c| (c, APS_SOLID)));
        }
        let (ascent, descent) = doc.backend.cell(font);
        let line_h = ascent + descent;
        let pad = width.max(0.0) + font.size * 0.15;
        let inner = (right - left - 2.0 * pad).max(1.0);
        let mut plain = font.clone();
        plain.bg = None;
        let lines = wrap(text, inner, &mut |s| doc.backend.text_width(&plain, s));
        let mut y = top + pad.min((bottom - top) / 4.0);
        for line in lines {
            if y + line_h > bottom + 0.01 {
                break;
            }
            let w = doc.backend.text_width(&plain, &line);
            let x = match justify {
                APS_RIGHT => right - pad - w,
                APS_CENTER => left + (right - left - w) / 2.0,
                _ => left + pad,
            };
            doc.backend.text(x, y, &line, &plain);
            y += line_h;
        }
    }

    // ----- shapes --------------------------------------------------------

    /// The pen and brush of a shape from the arguments of a call (`None`
    /// takes the current settings).
    fn pen_brush(&self, width: Option<f64>, border: Option<i64>, fill: Option<i64>, pattern: Option<i64>) -> (Pen, Brush) {
        let width = width.unwrap_or(self.border_width);
        let border = border.map_or(self.border_color, color);
        let fill = fill.map_or(self.fill_color, color);
        let pattern = pattern.unwrap_or(self.fill_pattern);
        let pen = (width > 0.0).then_some(()).and(border).map(|c| (width, c));
        // As PageScript 32 draws them: APS_CLEAR fills like APS_SOLID, a
        // hatch is drawn in the border color over a transparent inside,
        // and without a fill color there is neither.
        let brush = match (pattern, fill) {
            (_, None) => None,
            (APS_SOLID | APS_CLEAR, Some(c)) => Some((c, APS_SOLID)),
            (p, Some(c)) => Some((border.unwrap_or(c), p)),
        };
        (pen, brush)
    }

    /// PSFrame() and PSEllipse().
    #[allow(clippy::too_many_arguments)]
    pub fn shape(
        &mut self,
        kind: Shape,
        corners: (f64, f64, f64, f64),
        width: Option<f64>,
        border: Option<i64>,
        fill: Option<i64>,
        pattern: Option<i64>,
    ) {
        let (x1, y1, x2, y2) = self.rect(corners.0, corners.1, corners.2, corners.3);
        let (pen, brush) = self.pen_brush(width, border, fill, pattern);
        if let Some(doc) = &mut self.doc {
            doc.backend.shape(kind, x1, y1, x2, y2, pen, brush);
        }
    }

    /// PSLine().
    pub fn line(&mut self, corners: (f64, f64, f64, f64), width: Option<f64>, border: Option<i64>) {
        let (x1, y1) = self.point(corners.0, corners.1);
        let (x2, y2) = self.point(corners.2, corners.3);
        let width = width.unwrap_or(self.border_width);
        let color = border.map_or(self.border_color, color);
        if let (Some(doc), Some(c)) = (&mut self.doc, color) {
            // A line of no width is the thinnest line of the device.
            doc.backend.line(x1, y1, x2, y2, if width > 0.0 { width } else { 0.1 }, c);
        }
    }
}

impl Engine {
    /// PSBitmap(): a picture file at the top left corner, stretched to the
    /// other corner. A bottom or right of 0 keeps the proportions, both 0
    /// give the size of the picture in pixels of the device; `keep_ratio`
    /// fits the picture into the rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn bitmap(&mut self, a1: f64, b1: f64, a2: f64, b2: f64, path: &std::path::Path, transparent: Option<Rgb>, keep_ratio: bool) {
        if self.doc.is_none() {
            return;
        }
        let Some(img) = image::load(path) else {
            return;
        };
        let g = self.geometry();
        let (x, y) = self.point(a1, b1);
        let (bottom, right) = if self.coor == APS_TOPLEFT { (a2, b2) } else { (b2, a2) };
        let ratio = f64::from(img.width) / f64::from(img.height);
        let natural = (f64::from(img.width) * 72.0 / g.dpi_x, f64::from(img.height) * 72.0 / g.dpi_y);
        let (mut w, mut h) = match (right == 0.0, bottom == 0.0) {
            (true, true) => natural,
            (true, false) => {
                let h = self.to_points(bottom, true) - y;
                (h * ratio, h)
            }
            (false, true) => {
                let w = self.to_points(right, false) - x;
                (w, w / ratio)
            }
            (false, false) => (self.to_points(right, false) - x, self.to_points(bottom, true) - y),
        };
        if keep_ratio && right != 0.0 && bottom != 0.0 {
            if w / h > ratio {
                w = h * ratio;
            } else {
                h = w / ratio;
            }
        }
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if let Some(doc) = &mut self.doc {
            doc.backend.image(x, y, x + w, y + h, path, &img, transparent);
        }
    }

    /// Black rectangles of a barcode or QR code.
    fn bars(&mut self, rects: &[(f64, f64, f64, f64)]) {
        if let Some(doc) = &mut self.doc {
            doc.backend.bars(rects);
        }
    }

    /// PSBarCode(): Code 128 (set B) or Code 39 with bars `height` points
    /// high and modules `thick` points wide, the text under them in Arial
    /// of 8 points; `vertical` turns it so that it reads downwards.
    #[allow(clippy::too_many_arguments)]
    pub fn barcode(&mut self, a: f64, b: f64, code: &str, height: f64, thick: f64, print_text: bool, code39: bool, vertical: bool) {
        if self.doc.is_none() || code.is_empty() {
            return;
        }
        let (x, y) = self.point(a, b);
        let widths = if code39 { barcode::code39(code) } else { barcode::code128(code) };
        let module = if thick > 0.0 { thick } else { 1.0 };
        let mut rects = Vec::new();
        let mut pos = 0.0;
        for (i, &w) in widths.iter().enumerate() {
            let len = f64::from(w) * module;
            if i % 2 == 0 {
                rects.push(if vertical {
                    (x, y + pos, x + height, y + pos + len)
                } else {
                    (x + pos, y, x + pos + len, y + height)
                });
            }
            pos += len;
        }
        self.bars(&rects);
        if print_text {
            let text = if code39 { barcode::text39(code) } else { code.to_string() };
            let mut font = Font { name: "Arial".to_string(), size: 8.0, ..Font::default() };
            let Some(doc) = &mut self.doc else {
                return;
            };
            let tw = doc.backend.text_width(&font, &text);
            if vertical {
                let (a, d) = doc.backend.cell(&font);
                font.angle = 270.0;
                doc.backend.text(x + height + a + d, y + (pos - tw) / 2.0, &text, &font);
            } else {
                doc.backend.text(x + (pos - tw) / 2.0, y + height, &text, &font);
            }
        }
    }

    /// PSQRCode(): the QR code of the bytes, `size` pixels of 1/96 inch
    /// wide, in the smallest version from `version` that holds them.
    pub fn qrcode(&mut self, a: f64, b: f64, data: &[u8], version: usize, size: f64) {
        if self.doc.is_none() || data.is_empty() {
            return;
        }
        let Some(qr) = qr::encode(data, version) else {
            return;
        };
        let (x, y) = self.point(a, b);
        let side = if size > 0.0 { size * 0.75 } else { 75.0 };
        let m = side / qr.size as f64;
        let mut rects = Vec::new();
        for row in 0..qr.size {
            let mut col = 0;
            while col < qr.size {
                if qr.dark(col, row) {
                    let start = col;
                    while col < qr.size && qr.dark(col, row) {
                        col += 1;
                    }
                    let (x1, y1) = (x + start as f64 * m, y + row as f64 * m);
                    rects.push((x1, y1, x + col as f64 * m, y1 + m));
                } else {
                    col += 1;
                }
            }
        }
        self.bars(&rects);
    }
}

/// Settings of a print job.
#[derive(Clone, Debug)]
pub struct Job {
    pub title: String,
    pub orientation: i64,
    pub copies: i64,
    pub paper: i64,
    pub duplex: i64,
    pub bin: i64,
}

/// Lines of a text that fit the width: paragraphs end at CR LF or LF,
/// words break at spaces, a word longer than the line is cut.
pub fn wrap(text: &str, width: f64, measure: &mut dyn FnMut(&str) -> f64) -> Vec<String> {
    let mut lines = Vec::new();
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{8D}'], " ");
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(&candidate) <= width || line.is_empty() && measure(word) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A word longer than the line is cut into pieces.
            let mut piece = String::new();
            for c in word.chars() {
                piece.push(c);
                if measure(&piece) > width && piece.chars().count() > 1 {
                    piece.pop();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(c);
                }
            }
            line = piece;
        }
        lines.push(line);
    }
    lines
}

/// Opens a document in the program the system has for it.
pub fn open_document(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .arg("/c")
            .arg("start")
            .arg("")
            .arg(path)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = std::process::Command::new(opener).arg(path).spawn();
    }
}

/// Sends a PDF file to a printer of CUPS (`lpr`).
fn print_pdf(path: &std::path::Path, printer: &str, copies: i64) {
    let mut cmd = std::process::Command::new("lpr");
    if !printer.is_empty() {
        cmd.arg("-P").arg(printer);
    }
    if copies > 1 {
        cmd.arg(format!("-#{copies}"));
    }
    if cmd.arg(path).status().is_ok_and(|s| s.success()) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(color(-1), Some((0, 0, 0)));
        assert_eq!(color(-16), Some((255, 255, 255)));
        assert_eq!(color(255 + 128 * 256), Some((255, 128, 0)));
        assert_eq!(color(APS_NONE), None);
        assert_eq!(color_number(Some((1, 2, 3))), 1 + 2 * 256 + 3 * 65536);
    }

    #[test]
    fn wrapping() {
        let mut m = |s: &str| s.chars().count() as f64;
        assert_eq!(wrap("aa bb cc", 5.0, &mut m), ["aa bb", "cc"]);
        assert_eq!(wrap("abcdefg", 3.0, &mut m), ["abc", "def", "g"]);
        assert_eq!(wrap("a\r\n\r\nb", 3.0, &mut m), ["a", "", "b"]);
    }

    #[test]
    fn units() {
        let mut e = Engine::default();
        assert!((e.to_points(25.4, false) - 72.0).abs() < 1e-9);
        e.unit = APS_TEXT;
        assert!((e.to_points(1.0, true) - 12.0).abs() < 1e-9);
        assert!((e.to_points(1.0, false) - 7.2).abs() < 1e-9);
        assert!((e.from_points(12.0, true) - 1.0).abs() < 1e-9);
    }
}
