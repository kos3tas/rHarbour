//! Extended key codes of Harbour (`HB_INKEY_EXT`): the key, character or
//! mouse event with its Shift, Ctrl and Alt flags, and their translation
//! to the codes of Clipper's `inkey.ch`.

use super::keys::inkey as k;
use crate::codepage::Codepage;

/// Flags of the modifiers (`HB_KF_*`).
const SHIFT: i32 = 1;
const CTRL: i32 = 2;
const ALT: i32 = 4;
const KEYPAD: i32 = 8;

/// `HB_BREAK_FLAG`, Ctrl+Pause.
const BREAK: i32 = 256;
const CTRL_2: i32 = 259;
const CTRL_QUESTION: i32 = 309;
const CTRL_PRTSCR: i32 = 379;
const PAD_CTRL_5: i32 = 399;

/// What an extended code describes.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Key,
    Char,
    Unicode,
    MousePos,
    Other,
}

fn kind(key: i32) -> Kind {
    if key as u32 & 0xF800_0000 != 0x4000_0000 {
        return Kind::Plain;
    }
    match key as u32 & 0xFF00_0000 {
        0x4100_0000 => Kind::Key,
        0x4200_0000 => Kind::Char,
        0x4300_0000 => Kind::Unicode,
        0x4500_0000 => Kind::MousePos,
        _ => Kind::Other,
    }
}

/// The extended code of a character.
pub fn unicode(code: u16) -> i32 {
    0x4300_0000 | i32::from(code)
}

/// `hb_keyMod()`: the modifiers of an extended code.
pub fn modifiers(key: i32) -> i32 {
    match kind(key) {
        Kind::Plain | Kind::MousePos => 0,
        _ => key >> 16 & 0xFF,
    }
}

/// `hb_keyVal()`: the key or character of an extended code.
pub fn value(key: i32) -> i32 {
    match kind(key) {
        Kind::Plain | Kind::MousePos => 0,
        _ => key & 0xFFFF,
    }
}

/// `hb_keyExt()`: `HB_KX_*` of a function or cursor key.
pub fn function_key(key: i32) -> i32 {
    match key & 0xFFFF {
        n @ 1..=29 if kind(key) == Kind::Key => n,
        _ => 0,
    }
}

/// The codes of a key alone and with Alt, Ctrl and Shift; 0 where the
/// modifier changes nothing.
type Codes = (i32, i32, i32, i32);

/// Function and cursor keys (`HB_KX_*`, from 1).
fn function_codes(n: i32) -> Codes {
    const REST: [Codes; 17] = [
        (k::UP, k::ALT_UP, k::CTRL_UP, k::UP),
        (k::DOWN, k::ALT_DOWN, k::CTRL_DOWN, k::DOWN),
        (k::LEFT, k::ALT_LEFT, k::CTRL_LEFT, k::LEFT),
        (k::RIGHT, k::ALT_RIGHT, k::CTRL_RIGHT, k::RIGHT),
        (k::HOME, k::ALT_HOME, k::CTRL_HOME, k::HOME),
        (k::END, k::ALT_END, k::CTRL_END, k::END),
        (k::PGUP, k::ALT_PGUP, k::CTRL_PGUP, k::PGUP),
        (k::PGDN, k::ALT_PGDN, k::CTRL_PGDN, k::PGDN),
        (k::INS, k::ALT_INS, k::CTRL_INS, k::INS),
        (k::DEL, k::ALT_DEL, k::CTRL_DEL, k::DEL),
        (k::BS, k::ALT_BS, k::CTRL_BS, 423),
        (k::TAB, k::ALT_TAB, k::CTRL_TAB, k::SH_TAB),
        (k::ESC, k::ALT_ESC, k::ESC, 0),
        (k::ENTER, k::ALT_ENTER, k::CTRL_ENTER, k::ENTER),
        (332, 0, PAD_CTRL_5, b'5' as i32),
        (0, 0, CTRL_PRTSCR, 0),
        (0, 0, BREAK, 0),
    ];
    let i = (n - 1) as usize;
    if i < 12 {
        (k::F[i], k::ALT_F[i], k::CTRL_F[i], k::SH_F[i])
    } else {
        REST[i - 12]
    }
}

/// Characters of the main keyboard, 32 to 127.
fn char_codes(ch: u8) -> Codes {
    let (alt, ctrl) = match ch {
        b'a'..=b'z' => (k::ALT_LETTERS[usize::from(ch - b'a')], i32::from(ch - b'a') + 1),
        b'A'..=b'Z' => (k::ALT_LETTERS[usize::from(ch - b'A')], i32::from(ch - b'A') + 1),
        b'\'' => (296, 7),
        b'-' | b'_' => (386, 31),
        b'/' => (CTRL_QUESTION, k::CTRL_BS),
        b'?' => (0, CTRL_QUESTION),
        b'@' => (0, CTRL_2),
        b'^' => (k::ALT_DIGITS[6], 30),
        b'[' | b'{' => (282, 27),
        b'\\' | b'|' => (299, 28),
        b']' | b'}' => (283, 29),
        b'`' | b'~' => (297, 297),
        b'0'..=b'9' => {
            const CTRL: [i32; 10] = [0, 0, CTRL_2, 27, 28, 29, 30, 31, 127, 0];
            let digit = usize::from(ch - b'0');
            (k::ALT_DIGITS[digit], CTRL[digit])
        }
        127 => (k::ALT_BS, k::CTRL_BS),
        _ => (k::alt_char(ch).unwrap_or(0), 0),
    };
    (i32::from(ch), alt, ctrl, 0)
}

/// The keys of the numeric keypad that differ from the main keyboard.
fn keypad(key: i32, alt: bool) -> Option<i32> {
    const DIGITS: [i32; 10] = [
        k::CTRL_INS, k::CTRL_END, k::CTRL_DOWN, k::CTRL_PGDN, k::CTRL_LEFT,
        PAD_CTRL_5, k::CTRL_RIGHT, k::CTRL_HOME, k::CTRL_UP, k::CTRL_PGUP,
    ];
    let pick = |with_alt, with_ctrl| Some(if alt { with_alt } else { with_ctrl });
    match u8::try_from(key).ok()? {
        26 if alt => Some(422),
        b'+' => pick(334, 400),
        b'-' => pick(330, 398),
        b'*' => pick(311, 406),
        b'/' => pick(420, 405),
        c @ b'0'..=b'9' => Some(DIGITS[usize::from(c - b'0')]),
        b'.' | b',' => Some(k::CTRL_DEL),
        _ => None,
    }
}

fn with_modifiers(key: i32, flags: i32, codes: Codes) -> i32 {
    let (alt, ctrl) = (flags & ALT != 0, flags & CTRL != 0);
    // The digits and the decimal point need Ctrl, also beside Alt.
    let needs_ctrl = (b'0' as i32..=b'9' as i32).contains(&key) || key == b'.' as i32 || key == b',' as i32;
    if flags & KEYPAD != 0 && (alt || ctrl) && (ctrl || !needs_ctrl) {
        if let Some(code) = keypad(key, alt) {
            return code;
        }
    }
    match codes {
        (_, code, _, _) if alt && code != 0 => code,
        (_, _, code, _) if ctrl && code != 0 => code,
        (_, _, _, code) if flags & SHIFT != 0 && code != 0 => code,
        (code, ..) => code,
    }
}

fn key_code(key: i32, flags: i32) -> i32 {
    match key {
        1..=29 => with_modifiers(key, flags, function_codes(key)),
        32..=127 => with_modifiers(key, flags, char_codes(key as u8)),
        _ => key,
    }
}

/// `hb_keyStd()`: the code of `inkey.ch` for an extended code; other codes
/// stay as they are.
pub fn standard(key: i32, page: &Codepage) -> i32 {
    let (value, flags) = (key & 0xFFFF, key >> 16 & 0xFF);
    match kind(key) {
        Kind::Plain => key,
        Kind::MousePos => k::K_MOUSEMOVE,
        Kind::Key => key_code(value, flags),
        Kind::Char | Kind::Unicode if (32..=127).contains(&value) && flags & (ALT | CTRL) != 0 => {
            key_code(value, flags)
        }
        Kind::Unicode if value == 0 => 0,
        Kind::Unicode => page.from_unicode(value as u32).filter(|&c| c != 0).map_or(key, i32::from),
        Kind::Char | Kind::Other => value,
    }
}

/// `hb_keyChar()`: the text a key types, in the codepage.
pub fn text(key: i32, page: &Codepage) -> Option<u8> {
    let code = match kind(key) {
        Kind::Unicode => return page.from_unicode((key & 0xFFFF) as u32),
        Kind::Char => key & 0xFFFF,
        Kind::Key => key_code(key & 0xFFFF, key >> 16 & 0xFF),
        _ => key,
    };
    match code {
        127 => None,
        32..=255 => Some(code as u8),
        _ => None,
    }
}
