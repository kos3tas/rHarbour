//! Fonts of PDF documents: the family that stands for a Windows font, the
//! widths of its characters and the height of its character cell.
//!
//! A PDF document uses the standard fonts that every PDF reader has
//! (Helvetica, Times, Courier). They have the widths of Arial, Times New
//! Roman and Courier New, so text keeps its place; other fonts are shown as
//! the nearest of the three.

use super::afm::{FONTS, GLYPHS, WIDTHS};
use super::Font;

/// The standard families.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Helvetica,
    Times,
    Courier,
}

/// Bits of the style (`APS_BOLD`, `APS_ITALIC`…).
pub const BOLD: i64 = 1;
pub const ITALIC: i64 = 2;
pub const UNDERLINE: i64 = 4;
pub const STRIKEOUT: i64 = 8;

/// The family that stands for a font name.
pub fn family(name: &str) -> Family {
    let name = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if has(&["courier", "mono", "consol", "lucida console", "fixedsys", "terminal", "system"]) {
        Family::Courier
    } else if has(&["times", "roman", "serif", "georgia", "garamond", "cambria", "book"])
        && !name.contains("sans")
    {
        Family::Times
    } else {
        Family::Helvetica
    }
}

/// Index of the face in [`FONTS`]: family, then bold and italic.
pub fn face(font: &Font) -> usize {
    let base = match family(&font.name) {
        Family::Helvetica => 0,
        Family::Times => 4,
        Family::Courier => 8,
    };
    let bold = usize::from(font.style & BOLD != 0);
    let italic = usize::from(font.style & ITALIC != 0);
    base + bold + 2 * italic
}

/// PostScript name of a face.
pub fn face_name(face: usize) -> &'static str {
    FONTS[face]
}

/// Position of a character in [`GLYPHS`].
pub fn glyph(c: char) -> Option<usize> {
    let code = u16::try_from(u32::from(c)).ok()?;
    GLYPHS.binary_search_by_key(&code, |g| g.0).ok()
}

/// Glyph name of a position in [`GLYPHS`].
pub fn glyph_name(index: usize) -> &'static str {
    GLYPHS[index].1
}

/// The character a PDF font shows for another one it does not have.
pub const MISSING: char = '?';

/// Width of a glyph in 1/1000 of the font size.
pub fn glyph_width(face: usize, index: usize) -> f64 {
    f64::from(WIDTHS[face][index])
}

/// Width of a text in points.
pub fn text_width(font: &Font, text: &str) -> f64 {
    let face = face(font);
    let missing = glyph(MISSING).unwrap_or(0);
    let units: f64 = text
        .chars()
        .map(|c| glyph_width(face, glyph(c).unwrap_or(missing)))
        .sum();
    units * font.size / 1000.0
}

/// Ascent and descent of the character cell in points, as Windows gives
/// them for Arial, Times New Roman and Courier New, so that text stands
/// where a printer puts it.
pub fn cell(font: &Font) -> (f64, f64) {
    let (ascent, descent) = match family(&font.name) {
        Family::Helvetica => (0.905, 0.212),
        Family::Times => (0.891, 0.216),
        Family::Courier => (0.833, 0.300),
    };
    (ascent * font.size, descent * font.size)
}
