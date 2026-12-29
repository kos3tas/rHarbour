//! Characters of the screen cells as Unicode for the drivers.

use crate::codepage::Codepage;

/// The pictures of the control characters 0x00-0x1F on a PC screen
/// (code page 437 glyphs); 0x00 shows as a space.
const CONTROL: [char; 32] = [
    ' ', '☺', '☻', '♥', '♦', '♣', '♠', '•', '◘', '○', '◙', '♂', '♀', '♪', '♫', '☼', '►', '◄', '↕',
    '‼', '¶', '§', '▬', '↨', '↑', '↓', '→', '←', '∟', '↔', '▲', '▼',
];

/// The Unicode character a cell byte shows in code page `page`.
pub fn glyph(byte: u8, page: &Codepage) -> char {
    match byte {
        0x00..=0x1F => CONTROL[usize::from(byte)],
        0x7F => '⌂',
        _ => char::from_u32(u32::from(page.to_unicode(byte)))
            .filter(|&c| c != '\0')
            .unwrap_or('?'),
    }
}

/// The byte of a typed Unicode character in code page `page`, if it has
/// one.
pub fn byte_of(ch: char, page: &Codepage) -> Option<u8> {
    let code = u32::from(ch);
    if code < 0x80 {
        return Some(code as u8);
    }
    page.from_unicode(code)
}
