//! PDF documents of the PageScript-compatible printing: pages of text,
//! lines and shapes in the standard fonts, written when the document ends.

use super::image::{Image, Pixels};
use super::metrics::{self, MISSING};
use super::crypt::{self, Security};
use super::deflate;
use super::{Backend, Brush, Font, Geometry, Pen, Rgb, Shape, APS_SOLID};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Hatch patterns (`APS_BDIAGONAL` … `APS_VERTICAL`).
const BDIAGONAL: i64 = 2;
const FDIAGONAL: i64 = 3;
const CROSS: i64 = 4;
const DIAGCROSS: i64 = 5;
const HORIZONTAL: i64 = 6;
const VERTICAL: i64 = 7;

/// Distance of hatch lines in points.
const HATCH: f64 = 3.0;

/// Bézier factor of a quarter circle.
const KAPPA: f64 = 0.552_284_75;

/// Characters a face shows, as codes of its encoding.
#[derive(Default)]
struct FontUse {
    /// Characters of the codes 128 to 255 and 1 to 31, in the order they
    /// came.
    extra: Vec<usize>,
}

impl FontUse {
    /// The code of a glyph of [`metrics::GLYPHS`].
    fn code(&mut self, glyph: usize, ch: char) -> Option<u8> {
        if (' '..='~').contains(&ch) {
            return Some(ch as u8);
        }
        if let Some(i) = self.extra.iter().position(|&g| g == glyph) {
            return Some(Self::code_of(i));
        }
        if self.extra.len() >= 128 + 31 {
            return None;
        }
        self.extra.push(glyph);
        Some(Self::code_of(self.extra.len() - 1))
    }

    fn code_of(i: usize) -> u8 {
        if i < 128 {
            128 + i as u8
        } else {
            (i - 128 + 1) as u8
        }
    }
}

/// A PDF document being drawn.
pub struct Pdf {
    path: PathBuf,
    geometry: Geometry,
    title: String,
    pages: Vec<Vec<u8>>,
    page: Option<String>,
    fonts: BTreeMap<usize, FontUse>,
    /// Image objects: dictionary, data, soft mask, and the file and
    /// transparent color they came from.
    images: Vec<PdfImage>,
    /// Encryption when a password was set.
    security: Option<Security>,
}

struct PdfImage {
    key: (std::path::PathBuf, Option<Rgb>),
    dict: String,
    data: Vec<u8>,
    smask: Option<Vec<u8>>,
    width: u32,
    height: u32,
}

impl Pdf {
    pub fn new(path: PathBuf, geometry: Geometry, title: &str) -> Self {
        Pdf {
            path,
            geometry,
            title: title.to_string(),
            pages: Vec::new(),
            page: None,
            fonts: BTreeMap::new(),
            images: Vec::new(),
            security: None,
        }
    }

    /// Encrypts the file: the owner password is needed for changes, the
    /// user password (may be empty) to open it.
    pub fn encrypt(&mut self, owner: &[u8], user: &[u8]) {
        let mut seed = self.path.to_string_lossy().as_bytes().to_vec();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        seed.extend_from_slice(&now.to_le_bytes());
        seed.extend_from_slice(owner);
        self.security = Some(Security::new(owner, user, crypt::md5(&seed)));
    }

    /// A stream object with the next number.
    fn stream(&self, objects: &mut Vec<Vec<u8>>, dict: &str, data: &[u8]) {
        let data = match &self.security {
            Some(security) => security.encrypt(objects.len() + 1, data),
            None => data.to_vec(),
        };
        let mut object = format!("<< {dict}/Length {} >>\nstream\n", data.len()).into_bytes();
        object.extend_from_slice(&data);
        object.extend_from_slice(b"\nendstream");
        objects.push(object);
    }

    /// PDF coordinates (y upwards from the bottom of the paper) of a point.
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        (self.geometry.off_x + x, self.geometry.paper_h - self.geometry.off_y - y)
    }

    fn out(&mut self) -> &mut String {
        self.page.get_or_insert_with(String::new)
    }

    /// The bytes of a text in the encoding of its face.
    fn encode(&mut self, face: usize, text: &str) -> Vec<u8> {
        let missing = metrics::glyph(MISSING).unwrap_or(0);
        let fonts = self.fonts.entry(face).or_default();
        text.chars()
            .map(|c| {
                let glyph = metrics::glyph(c);
                glyph
                    .and_then(|g| fonts.code(g, c))
                    .unwrap_or_else(|| fonts.code(missing, MISSING).unwrap_or(b'?'))
            })
            .collect()
    }

    /// The outline of a shape as a path.
    fn path(&mut self, shape: Shape, x1: f64, y1: f64, x2: f64, y2: f64) {
        let (l, t) = self.at(x1, y1);
        let (r, b) = self.at(x2, y2);
        let (w, h) = (r - l, t - b);
        match shape {
            Shape::Rect(radius) if radius > 0.0 => {
                let rad = radius.min(w / 2.0).min(h / 2.0);
                let k = rad * KAPPA;
                let s = format!(
                    "{} {} m {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c h\n",
                    n(l + rad), n(b),
                    n(r - rad), n(b),
                    n(r - rad + k), n(b), n(r), n(b + rad - k), n(r), n(b + rad),
                    n(r), n(t - rad),
                    n(r), n(t - rad + k), n(r - rad + k), n(t), n(r - rad), n(t),
                    n(l + rad), n(t),
                    n(l + rad - k), n(t), n(l), n(t - rad + k), n(l), n(t - rad),
                    n(l), n(b + rad),
                    n(l), n(b + rad - k), n(l + rad - k), n(b), n(l + rad), n(b),
                );
                self.out().push_str(&s);
            }
            Shape::Rect(_) => {
                let s = format!("{} {} {} {} re\n", n(l), n(b), n(w), n(h));
                self.out().push_str(&s);
            }
            Shape::Ellipse => {
                let (cx, cy, rx, ry) = ((l + r) / 2.0, (t + b) / 2.0, w / 2.0, h / 2.0);
                let (kx, ky) = (rx * KAPPA, ry * KAPPA);
                let s = format!(
                    "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c h\n",
                    n(cx + rx), n(cy),
                    n(cx + rx), n(cy + ky), n(cx + kx), n(cy + ry), n(cx), n(cy + ry),
                    n(cx - kx), n(cy + ry), n(cx - rx), n(cy + ky), n(cx - rx), n(cy),
                    n(cx - rx), n(cy - ky), n(cx - kx), n(cy - ry), n(cx), n(cy - ry),
                    n(cx + kx), n(cy - ry), n(cx + rx), n(cy - ky), n(cx + rx), n(cy),
                );
                self.out().push_str(&s);
            }
        }
    }

    /// Hatch lines over the box of a shape, clipped to it by the caller.
    fn hatch(&mut self, pattern: i64, x1: f64, y1: f64, x2: f64, y2: f64) {
        let (l, t) = self.at(x1, y1);
        let (r, b) = self.at(x2, y2);
        let mut s = String::new();
        let horizontal = matches!(pattern, HORIZONTAL | CROSS);
        let vertical = matches!(pattern, VERTICAL | CROSS);
        let down = matches!(pattern, BDIAGONAL | DIAGCROSS);
        let up = matches!(pattern, FDIAGONAL | DIAGCROSS);
        if horizontal {
            let mut y = b;
            while y <= t {
                let _ = write!(s, "{} {} m {} {} l ", n(l), n(y), n(r), n(y));
                y += HATCH;
            }
        }
        if vertical {
            let mut x = l;
            while x <= r {
                let _ = write!(s, "{} {} m {} {} l ", n(x), n(b), n(x), n(t));
                x += HATCH;
            }
        }
        let h = t - b;
        if down || up {
            let mut x = l - h;
            while x <= r {
                if down {
                    // "\\": from the top left to the bottom right.
                    let _ = write!(s, "{} {} m {} {} l ", n(x), n(t), n(x + h), n(b));
                }
                if up {
                    let _ = write!(s, "{} {} m {} {} l ", n(x), n(b), n(x + h), n(t));
                }
                x += HATCH;
            }
        }
        s.push_str("S\n");
        self.out().push_str(&s);
    }

    fn write_file(&mut self) -> std::io::Result<()> {
        let mut objects: Vec<Vec<u8>> = Vec::new();
        // 1 catalog, 2 pages, 3 info, then fonts, then pages and contents.
        let font_ids: Vec<(usize, usize)> = self
            .fonts
            .keys()
            .enumerate()
            .map(|(i, &face)| (face, 4 + i))
            .collect();
        // Each image takes two objects: itself and its soft mask (an
        // empty object when it has none).
        let first_image = 4 + font_ids.len();
        let first_page = first_image + 2 * self.images.len();
        let xobjects: String = (0..self.images.len())
            .map(|i| format!("/Im{i} {} 0 R ", first_image + 2 * i))
            .collect();
        let font_dict: String = font_ids
            .iter()
            .map(|(face, id)| format!("/F{face} {id} 0 R "))
            .collect();
        let kids: String = (0..self.pages.len())
            .map(|i| format!("{} 0 R ", first_page + 2 * i))
            .collect();
        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(
            format!(
                "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 {} {}] >>",
                self.pages.len(),
                n(self.geometry.paper_w),
                n(self.geometry.paper_h)
            )
            .into_bytes(),
        );
        let mut info = b"<< /Producer (rHarbour) /Title ".to_vec();
        let title = utf16_text(&self.title);
        info.extend(literal(&match &self.security {
            Some(security) => security.encrypt(3, &title),
            None => title,
        }));
        info.extend_from_slice(b" >>");
        objects.push(info);
        for (face, _) in &font_ids {
            objects.push(self.font_object(*face).into_bytes());
        }
        for (i, img) in self.images.iter().enumerate() {
            let mask_id = first_image + 2 * i + 1;
            let mut dict = img.dict.clone();
            if img.smask.is_some() {
                let _ = write!(dict, " /SMask {mask_id} 0 R");
            }
            dict.push(' ');
            self.stream(&mut objects, &dict, &img.data);
            match &img.smask {
                Some(mask) => {
                    let dict = format!(
                        "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode ",
                        img.width, img.height
                    );
                    self.stream(&mut objects, &dict, mask);
                }
                None => objects.push(b"null".to_vec()),
            }
        }
        for (i, content) in self.pages.iter().enumerate() {
            let contents = first_page + 2 * i + 1;
            objects.push(
                format!("<< /Type /Page /Parent 2 0 R /Resources << /Font << {font_dict}>> /XObject << {xobjects}>> >> /Contents {contents} 0 R >>")
                    .into_bytes(),
            );
            self.stream(&mut objects, "", content);
        }
        let encrypt = self.security.as_ref().map(|security| {
            objects.push(security.dictionary().into_bytes());
            let id = crypt::hex(&security.id);
            format!(" /Encrypt {} 0 R /ID [<{id}> <{id}>]", objects.len())
        });
        let mut file = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(file.len());
            file.extend(format!("{} 0 obj\n", i + 1).into_bytes());
            file.extend_from_slice(object);
            file.extend_from_slice(b"\nendobj\n");
        }
        let xref = file.len();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for offset in offsets {
            let _ = writeln!(table, "{offset:010} 00000 n ");
        }
        let _ = write!(
            table,
            "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R{} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1,
            encrypt.unwrap_or_default()
        );
        file.extend(table.into_bytes());
        std::fs::write(&self.path, file)
    }

    /// The dictionary of a standard font with the encoding of its use.
    fn font_object(&self, face: usize) -> String {
        let used = &self.fonts[&face];
        let mut widths = vec![0u16; 256];
        for c in 32u8..=126 {
            if let Some(g) = metrics::glyph(c as char) {
                widths[c as usize] = metrics::glyph_width(face, g) as u16;
            }
        }
        let mut differences = String::new();
        let mut last = None;
        for (i, &g) in used.extra.iter().enumerate() {
            let code = FontUse::code_of(i);
            widths[code as usize] = metrics::glyph_width(face, g) as u16;
            if last.map(|l: u8| l + 1) != Some(code) {
                let _ = write!(differences, "{code} ");
            }
            let _ = write!(differences, "/{} ", metrics::glyph_name(g));
            last = Some(code);
        }
        let widths: String = widths[1..].iter().map(|w| format!("{w} ")).collect();
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [{differences}] >> /FirstChar 1 /LastChar 255 /Widths [{widths}] >>",
            metrics::face_name(face)
        )
    }
}

/// The image object of a picture: JPEG files as they are, other
/// pictures compressed; the transparent color is a color key mask.
fn image_object(key: (std::path::PathBuf, Option<Rgb>), img: &Image) -> PdfImage {
    let mask = key.1.map_or(String::new(), |(r, g, b)| format!(" /Mask [{r} {r} {g} {g} {b} {b}]"));
    let (dict, data, smask) = match &img.pixels {
        Pixels::Jpeg { data, components, inverted } => {
            let space = match components {
                1 => "/DeviceGray",
                4 => "/DeviceCMYK",
                _ => "/DeviceRGB",
            };
            let decode = if *inverted { " /Decode [1 0 1 0 1 0 1 0]" } else { "" };
            let mask = if *components == 3 { mask.as_str() } else { "" };
            (format!("/Filter /DCTDecode /ColorSpace {space}{decode}{mask}"), data.clone(), None)
        }
        Pixels::Rgb { rgb, alpha } => (
            format!("/Filter /FlateDecode /ColorSpace /DeviceRGB{mask}"),
            deflate::compress_zlib(rgb),
            alpha.as_ref().map(|a| deflate::compress_zlib(a)),
        ),
    };
    PdfImage {
        dict: format!("/Type /XObject /Subtype /Image /Width {} /Height {} /BitsPerComponent 8 {dict}", img.width, img.height),
        key,
        data,
        smask,
        width: img.width,
        height: img.height,
    }
}

/// A number for PDF: three decimals, without trailing zeros.
fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn rgb((r, g, b): Rgb) -> String {
    format!("{} {} {}", n(f64::from(r) / 255.0), n(f64::from(g) / 255.0), n(f64::from(b) / 255.0))
}

/// A PDF string literal of bytes.
fn literal(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![b'('];
    for &b in bytes {
        match b {
            b'(' | b')' | b'\\' => {
                out.push(b'\\');
                out.push(b);
            }
            0x20..=0x7E => out.push(b),
            _ => out.extend(format!("\\{b:03o}").into_bytes()),
        }
    }
    out.push(b')');
    out
}

/// A text string of the document information: UTF-16 with a BOM.
fn utf16_text(s: &str) -> Vec<u8> {
    let mut out = vec![0xFE, 0xFF];
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_be_bytes());
    }
    out
}

impl Backend for Pdf {
    fn geometry(&self) -> Geometry {
        self.geometry
    }

    fn begin_page(&mut self) {
        self.page = Some(String::new());
    }

    fn end_page(&mut self) {
        if let Some(page) = self.page.take() {
            self.pages.push(page.into_bytes());
        }
    }

    fn text(&mut self, x: f64, y: f64, text: &str, font: &Font) {
        if text.is_empty() {
            return;
        }
        let face = metrics::face(font);
        let bytes = self.encode(face, text);
        let (ascent, descent) = metrics::cell(font);
        let width = metrics::text_width(font, text);
        let (px, py) = self.at(x, y);
        let (sin, cos) = font.angle.to_radians().sin_cos();
        let color = font.fg.unwrap_or((0, 0, 0));
        // The top left corner of the cell is the origin, turned by the
        // angle.
        let mut s = format!("q {} {} {} {} {} {} cm\n", n(cos), n(sin), n(-sin), n(cos), n(px), n(py));
        if let Some(bg) = font.bg {
            let _ = writeln!(s, "{} rg 0 {} {} {} re f", rgb(bg), n(-(ascent + descent)), n(width), n(ascent + descent));
        }
        let _ = write!(s, "{} rg BT /F{face} {} Tf 0 {} Td ", rgb(color), n(font.size), n(-ascent));
        let mut out = s.into_bytes();
        out.extend(literal(&bytes));
        let mut s = String::from_utf8(out).unwrap_or_default();
        s.push_str(" Tj ET\n");
        // Underline and strikeout as lines along the baseline.
        let mut lines = Vec::new();
        if font.style & metrics::UNDERLINE != 0 {
            lines.push(-ascent - 0.12 * font.size);
        }
        if font.style & metrics::STRIKEOUT != 0 {
            lines.push(-ascent + 0.28 * font.size);
        }
        for y in lines {
            let _ = writeln!(s, "{} RG {} w 0 {} m {} {} l S", rgb(color), n(font.size * 0.06), n(y), n(width), n(y));
        }
        s.push_str("Q\n");
        self.out().push_str(&s);
    }

    fn text_width(&mut self, font: &Font, text: &str) -> f64 {
        metrics::text_width(font, text)
    }

    fn cell(&mut self, font: &Font) -> (f64, f64) {
        metrics::cell(font)
    }

    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgb) {
        let (a, b) = self.at(x1, y1);
        let (c, d) = self.at(x2, y2);
        let s = format!("q {} RG {} w {} {} m {} {} l S Q\n", rgb(color), n(width), n(a), n(b), n(c), n(d));
        self.out().push_str(&s);
    }

    fn shape(&mut self, shape: Shape, x1: f64, y1: f64, x2: f64, y2: f64, pen: Pen, brush: Brush) {
        match brush {
            Some((color, APS_SOLID)) => {
                let s = format!("q {} rg\n", rgb(color));
                self.out().push_str(&s);
                self.path(shape, x1, y1, x2, y2);
                self.out().push_str("f Q\n");
            }
            Some((color, pattern)) => {
                self.out().push_str("q\n");
                self.path(shape, x1, y1, x2, y2);
                let s = format!("W n {} RG 0.5 w\n", rgb(color));
                self.out().push_str(&s);
                self.hatch(pattern, x1, y1, x2, y2);
                self.out().push_str("Q\n");
            }
            None => {}
        }
        if let Some((width, color)) = pen {
            let s = format!("q {} RG {} w\n", rgb(color), n(width));
            self.out().push_str(&s);
            self.path(shape, x1, y1, x2, y2);
            self.out().push_str("S Q\n");
        }
    }

    fn bars(&mut self, rects: &[(f64, f64, f64, f64)]) {
        let mut s = String::from("q 0 0 0 rg\n");
        for &(x1, y1, x2, y2) in rects {
            let (l, t) = self.at(x1, y1);
            let (r, b) = self.at(x2, y2);
            let _ = writeln!(s, "{} {} {} {} re", n(l), n(b), n(r - l), n(t - b));
        }
        s.push_str("f Q\n");
        self.out().push_str(&s);
    }

    fn image(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, path: &std::path::Path, img: &Image, transparent: Option<Rgb>) {
        let key = (path.to_path_buf(), transparent);
        let index = match self.images.iter().position(|i| i.key == key) {
            Some(i) => i,
            None => {
                self.images.push(image_object(key, img));
                self.images.len() - 1
            }
        };
        let (l, t) = self.at(x1, y1);
        let (r, b) = self.at(x2, y2);
        let s = format!("q {} 0 0 {} {} {} cm /Im{index} Do Q\n", n(r - l), n(t - b), n(l), n(b));
        self.out().push_str(&s);
    }

    fn finish(mut self: Box<Self>) -> Result<(), String> {
        self.end_page();
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
        }
        self.write_file().map_err(|e| e.to_string())
    }

    fn abort(self: Box<Self>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_literals() {
        assert_eq!(n(1.5), "1.5");
        assert_eq!(n(2.0), "2");
        assert_eq!(n(-0.0001), "0");
        assert_eq!(literal(b"a(b)\\\xE8"), b"(a\\(b\\)\\\\\\350)".to_vec());
    }

    #[test]
    fn encodes_czech_letters() {
        let mut use_ = FontUse::default();
        let c = metrics::glyph('č').unwrap();
        assert_eq!(use_.code(c, 'č'), Some(128));
        assert_eq!(use_.code(c, 'č'), Some(128));
        assert_eq!(use_.code(metrics::glyph('A').unwrap(), 'A'), Some(b'A'));
    }
}
