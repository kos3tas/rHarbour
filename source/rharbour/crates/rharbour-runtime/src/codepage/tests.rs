use super::*;

fn cswin() -> &'static Codepage {
    find("cswin").unwrap()
}

fn cmp(a: &[u8], b: &[u8]) -> Ordering {
    cswin().compare(a, b, false)
}

#[test]
fn registry_has_all_pages() {
    assert_eq!(ids().count(), 85);
    assert_eq!(default_page().id, "EN");
    assert!(!default_page().sorts());
    assert!(find("CSKAM").unwrap().sorts());
    assert!(find("XX").is_none());
    assert_eq!(charset("CP852").unwrap().codes[0xAC], 0x010C);
}

#[test]
fn czech_letters_sort_as_separate_letters() {
    // c < č < d, r < ř < s, h < ch < i (CP1250 bytes).
    assert_eq!(cmp(b"cx", b"\xE8x"), Ordering::Less);
    assert_eq!(cmp(b"\xE8x", b"dx"), Ordering::Less);
    assert_eq!(cmp(b"rx", b"\xF8x"), Ordering::Less);
    assert_eq!(cmp(b"\xF8x", b"sx"), Ordering::Less);
    assert_eq!(cmp(b"hx", b"chx"), Ordering::Less);
    assert_eq!(cmp(b"chx", b"ix"), Ordering::Less);
    // xHarbour quirk kept for index compatibility: after a common prefix
    // a digraph in only one string is compared with a stale weight, so
    // "cz" sorts before "ch…" (hb_cdpcmp).
    assert_eq!(cmp(b"cz", b"chx"), Ordering::Less);
    assert_eq!(cmp(b"bz", b"chx"), Ordering::Less);
    // Upper case sorts before lower case.
    assert_eq!(cmp(b"Z", b"a"), Ordering::Less);
}

#[test]
fn accents_only_break_ties() {
    // á has the weight of a; the accent decides only between equal lengths.
    assert_eq!(cmp(b"ab", b"\xE1b"), Ordering::Less);
    assert_eq!(cmp(b"\xE1c", b"ab"), Ordering::Greater);
    assert_eq!(cmp(b"\xE1bc", b"ab"), Ordering::Equal);
    assert_eq!(cswin().compare(b"\xE1bc", b"ab", true), Ordering::Greater);
}

#[test]
fn case_mapping_follows_the_alphabet() {
    let page = cswin();
    assert_eq!(page.to_upper(0xE8), 0xC8);
    assert_eq!(page.to_lower(0x8A), 0x9A);
    assert_eq!(page.to_upper(b'q'), b'Q');
    assert!(page.is_alpha(0xF8));
    assert_eq!(default_page().to_upper(0xE8), 0xE8);
}

#[test]
fn unicode_conversions() {
    let kam = find("CSKAM").unwrap();
    let utf8 = "Příliš žluťoučký kůň".as_bytes();
    let bytes = from_utf8(kam, utf8);
    assert_eq!(bytes.len(), 20);
    assert_eq!(to_utf8(kam, &bytes), utf8);
    let win = translate(&bytes, kam, cswin());
    assert_eq!(to_utf8(cswin(), &win), utf8);
    assert_eq!(from_utf8(kam, "€\n".as_bytes()), b"?\n");
}

#[test]
fn raw_pages_sort_by_their_tables() {
    // CS852C (Harbour, ntxcz852.obj order): A a Á á Ä ä B b C c Č č D …
    let page = find("cs852c").unwrap();
    assert!(page.sorts() && page.has_alphabet());
    let cmp = |a: &[u8], b: &[u8]| page.compare(a, b, false);
    assert_eq!(cmp(b"A", b"a"), Ordering::Less);
    assert_eq!(cmp(b"a", b"\xB5"), Ordering::Less); // a < Á
    assert_eq!(cmp(b"cx", b"\xACx"), Ordering::Less); // c < Č
    assert_eq!(cmp(b"\x9Fx", b"Dx"), Ordering::Less); // č < D
    assert_eq!(cmp(b"\xFDa", b"Sa"), Ordering::Less); // ř < S
    assert_eq!(cmp(b"Z", b"["), Ordering::Less);
    assert_eq!(cmp(b"chata", b"cz"), Ordering::Less); // no CH digraph
    // Prefix rule of SET EXACT OFF.
    assert_eq!(cmp(b"abc", b"ab"), Ordering::Equal);
    assert_eq!(page.compare(b"abc", b"ab", true), Ordering::Greater);
    assert_eq!(cmp(b"ab", b"abc"), Ordering::Less);
    // Case mapping and classes from the tables.
    assert_eq!(page.to_upper(0x9F), 0xAC);
    assert_eq!(page.to_lower(0xAC), 0x9F);
    assert!(page.is_upper(0xAC) && page.is_lower(0x9F) && page.is_alpha(0xFD));
    assert!(!page.is_alpha(b'1'));
    assert_eq!(to_utf8(page, b"\xAC\xA0p"), "Čáp".as_bytes());
    assert!(find("SK852C").is_some() && find("HU852C").is_some());
}

#[test]
fn printable_bytes_win_over_control_glyphs() {
    // CP852 has § at 0x15 (control glyph) and at 0xF5.
    let page = find("CS852").unwrap();
    assert_eq!(page.from_unicode(0xA7), Some(0xF5));
    assert_eq!(from_utf8(page, "§".as_bytes()), [0xF5]);
    assert_eq!(to_utf8(page, &[0xF5]), "§".as_bytes());
}
