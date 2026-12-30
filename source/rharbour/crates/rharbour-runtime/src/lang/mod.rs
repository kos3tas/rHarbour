//! The languages of `hb_LangSelect()`: names of days and months, the
//! messages of `NationMsg()`, descriptions of errors.
//!
//! The texts in `data.rs` are generated from Harbour's language modules by
//! `tools/gen_languages.py`. They are in Unicode; a selected [`Language`]
//! gives them in one character set, as Harbour's `src/rtl/langcomp.prg` and
//! `langapi.c` do. The code is rHarbour's own.

mod data;

use crate::codepage::{self, Codepage, UniTable};
use crate::error::description;

/// Number of texts of a language (`HB_LANG_ITEM_MAX_`).
pub const ITEMS: usize = 118;
type Texts = [&'static str; ITEMS];

/// The first text of each group (`hblang.ch`).
pub mod item {
    pub const NAME: usize = 1;
    pub const NATIVE_NAME: usize = 2;
    pub const CODEPAGE: usize = 4;
    pub const MONTH: usize = 6;
    pub const DAY: usize = 18;
    pub const NATMSG: usize = 25;
    pub const ERRDESC: usize = 38;
    pub const ERRINTR: usize = 89;
}

/// Number of the message with the letters of yes and no in `NationMsg()`.
const YES_NO: usize = item::NATMSG + 11;

/// Operations of errors that are texts of the language, with their
/// `EG_*` codes.
const OPERATIONS: [(&str, u16); 4] = [
    ("array access", 46),
    ("array assign", 47),
    ("array dimension", 48),
    ("conditional", 50),
];

/// Language IDs that also name a code page: those of xHarbour and of older
/// Harbour. The third item is a code page or a character set; UTF-8 stands
/// for the Chinese and Korean sets, which rHarbour does not have.
const WITH_PAGE: &[(&str, &str, &str)] = &[
    ("BE866", "be", "cp866"),
    ("BEWIN", "be", "cp1251"),
    ("BG866", "bg", "BG866"),
    ("BGISO", "bg", "BGISO"),
    ("BGMIK", "bg", "BGMIK"),
    ("BGWIN", "bg", "BGWIN"),
    ("BY866", "be", "cp866"),
    ("BYWIN", "be", "cp1251"),
    ("CS852", "cs", "CS852"),
    ("CSISO", "cs", "CSISO"),
    ("CSKAM", "cs", "CSKAM"),
    ("CSWIN", "cs", "CSWIN"),
    ("DEWIN", "de", "DEWIN"),
    ("ELWIN", "el", "ELWIN"),
    ("ESWIN", "es", "ESWIN"),
    ("HE862", "he", "cp862"),
    ("HEWIN", "he", "cp1255"),
    ("HR1250", "hr", "HRWIN"),
    ("HR437", "hr", "HR437"),
    ("HR646", "hr", YU),
    ("HR852", "hr", "HR852"),
    ("HRISO", "hr", "iso8859-2"),
    ("HRWIN", "hr", "HRWIN"),
    ("HU852", "hu", "HU852"),
    ("HUCWI", "hu", "cp437"),
    ("HUISO", "hu", "HUISO"),
    ("HUWIN", "hu", "HUWIN"),
    ("IS850", "is", "cp850"),
    ("LTWIN", "lt", "LTWIN"),
    ("PL852", "pl", "PL852"),
    ("PLISO", "pl", "PLISO"),
    ("PLMAZ", "pl", "PLMAZ"),
    ("PLWIN", "pl", "PLWIN"),
    ("PTISO", "pt", "PTISO"),
    ("RU866", "ru", "RU866"),
    ("RUKOI8", "ru", "RUKOI8"),
    ("RUWIN", "ru", "RUWIN"),
    ("SK852", "sk", "SK852"),
    ("SKISO", "sk", "SKISO"),
    ("SKKAM", "sk", "SKKAM"),
    ("SKWIN", "sk", "SKWIN"),
    ("SL646", "sl", YU),
    ("SL852", "sl", "SL852"),
    ("SLISO", "sl", "SLISO"),
    ("SLWIN", "sl", "SLWIN"),
    ("SR852", "sr_lat", "SL852"),
    ("SRISO", "sr_lat", "SLISO"),
    ("SRWIN", "sr_cyr", "SRWIN"),
    ("SVWIN", "sv", "SVWIN"),
    ("TR857", "tr", "TR857"),
    ("TRWIN", "tr", "TRWIN"),
    ("UA1125", "uk", "UA1125"),
    ("UA866", "uk", "UA866"),
    ("UADOS", "uk", "UA1125"),
    ("UAKOI8", "uk", "UAKOI8"),
    ("UAWIN", "uk", "UA1251"),
    ("ZHB5", "zh", UTF8),
    ("ZHGB", "zh_sim", UTF8),
];

/// IDs of xHarbour with a fixed code page. Only in capitals: in small
/// letters they are the languages of Harbour, in the page of the program.
const CAPITALS: &[(&str, &str, &str)] = &[
    ("CA", "ca", "DE850"),
    ("DE", "de", "DE850"),
    ("EL", "el", "EL737"),
    ("EO", "eo", "DE850"),
    ("ES", "es", "DE850"),
    ("EU", "eu", "DE850"),
    ("FR", "fr", "DE850"),
    ("GL", "gl", "DE850"),
    ("ID", "id", "EN"),
    ("IT", "it", "DE850"),
    ("KO", "ko", UTF8),
    ("NL", "nl", "EN"),
    ("PT", "pt", "DE850"),
    ("RO", "ro", "CS852"),
    ("SV", "sv", "DE850"),
];

const UTF8: &str = "UTF8";

/// The seven-bit set of Yugoslavia (ISO 646-YU) with national letters in
/// the places of brackets.
const YU: &str = "646";
const YU_LETTERS: [(char, u8); 10] = [
    ('Ž', b'@'),
    ('Š', b'['),
    ('Đ', b'\\'),
    ('Ć', b']'),
    ('Č', b'^'),
    ('ž', b'`'),
    ('š', b'{'),
    ('đ', b'|'),
    ('ć', b'}'),
    ('č', b'~'),
];

/// The character set of the texts: its name in `hb_langMessage( 4 )` and
/// its table, none for UTF-8 and ISO 646-YU.
#[derive(Clone, Copy)]
struct Charset {
    id: &'static str,
    table: Option<&'static UniTable>,
}

impl Charset {
    const UTF8: Charset = Charset { id: UTF8, table: None };

    /// A code page or a character set by its ID.
    fn find(id: &str) -> Option<Charset> {
        if id.eq_ignore_ascii_case(UTF8) || id.eq_ignore_ascii_case("UTF8EX") || id.eq_ignore_ascii_case("UTF-8") {
            return Some(Self::UTF8);
        }
        if ["HR646", "SL646", YU].iter().any(|yu| id.eq_ignore_ascii_case(yu)) {
            return Some(Self { id: YU, table: None });
        }
        match codepage::find(id) {
            Some(page) => Some(Self { id: page.id, table: Some(page.unicode) }),
            None => codepage::charset(id).map(|table| Self { id: table.id, table: Some(table) }),
        }
    }

    /// The set of the strings of a program that runs in `page`. In the
    /// default page `EN` they are the UTF-8 of the source.
    fn of_program(page: &'static Codepage) -> Charset {
        if page == codepage::default_page() {
            Self::UTF8
        } else {
            Self { id: page.id, table: Some(page.unicode) }
        }
    }

    fn encode(self, text: &str) -> Vec<u8> {
        if self.id == UTF8 {
            return text.as_bytes().to_vec();
        }
        text.chars()
            .map(|c| match u8::try_from(c) {
                Ok(byte) if byte < 0x80 => byte,
                _ => self.byte_of(c).unwrap_or_else(|| plain(c)),
            })
            .collect()
    }

    /// The byte of a character that is not ASCII.
    fn byte_of(self, c: char) -> Option<u8> {
        match self.table {
            Some(table) => {
                let code = u32::from(c);
                (0x80..=0xFFu8).find(|&b| u32::from(table.codes[usize::from(b)]) == code)
            }
            None => YU_LETTERS.iter().find(|(letter, _)| *letter == c).map(|&(_, byte)| byte),
        }
    }
}

/// A letter that the character set lacks: without its accent, or `?`.
fn plain(c: char) -> u8 {
    match data::PLAIN.binary_search_by_key(&c, |&(accented, _)| accented) {
        Ok(at) => data::PLAIN[at].1,
        Err(_) => b'?',
    }
}

/// A language in one character set.
#[derive(Clone)]
pub struct Language {
    id: String,
    texts: &'static Texts,
    charset: Charset,
}

impl Default for Language {
    fn default() -> Self {
        Self { id: "EN".to_string(), texts: &data::LANGUAGES[0], charset: Charset::UTF8 }
    }
}

impl std::fmt::Debug for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Language({}, {})", self.id, self.charset.id)
    }
}

/// The texts of a language by an ID of Harbour (`cs`, `pt_BR`) or by a
/// standard one with a country (`cs-CZ`).
fn texts(id: &str) -> Option<&'static Texts> {
    let id = id.replace('-', "_");
    let exact = |id: &str| data::LANGUAGES.iter().find(|t| t[0].eq_ignore_ascii_case(id));
    exact(&id).or_else(|| match id.to_ascii_lowercase().as_str() {
        "sr_sp_cyrl" => exact("sr_cyr"),
        "sr_sp_latn" => exact("sr_lat"),
        id => {
            // A two-letter country; a wrong name must not pass.
            let (language, country) = id.split_once('_')?;
            let known = country.len() == 2 && country.bytes().all(|b| b.is_ascii_alphabetic());
            known.then(|| exact(language)).flatten()
        }
    })
}

impl Language {
    /// The language of `hb_langSelect( cLangID, [cCodepage] )` in a program
    /// that runs in `page`; none for an unknown ID or code page.
    pub fn find(id: &str, codepage: Option<&str>, page: &'static Codepage) -> Option<Language> {
        let fixed = |list: &'static [(&str, &str, &str)], same: fn(&str, &str) -> bool| {
            list.iter().find(|(name, ..)| same(name, id))
        };
        let legacy = fixed(WITH_PAGE, |a, b| a.eq_ignore_ascii_case(b)).or_else(|| fixed(CAPITALS, |a, b| a == b));
        // The ID of a language selected with a code page has both.
        let (base, named) = match (codepage, id.split_once('.')) {
            (None, Some((base, page))) => (base, Some(page)),
            _ => (id, codepage),
        };
        let texts = match legacy {
            Some((_, language, _)) => texts(language)?,
            None => texts(base)?,
        };
        let name = if texts[0] == "en" { "EN" } else { texts[0] };
        Some(match (named, legacy) {
            (Some(named), _) => {
                let charset = Charset::find(named)?;
                Self { id: format!("{name}.{}", charset.id), texts, charset }
            }
            (None, Some((id, _, set))) => Self { id: (*id).to_string(), texts, charset: Charset::find(set)? },
            (None, None) => Self { id: name.to_string(), texts, charset: Charset::of_program(page) },
        })
    }

    /// The ID that selects this language again.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// `hb_langName()`.
    pub fn title(&self) -> Vec<u8> {
        let mut text = format!("Harbour Language: {} {} (", self.id, self.texts[item::NAME]).into_bytes();
        text.extend(self.charset.encode(self.texts[item::NATIVE_NAME]));
        text.push(b')');
        text
    }

    /// `hb_langMessage()`: a text by its number, "" for other numbers.
    pub fn text(&self, number: usize) -> Vec<u8> {
        match number {
            0 => self.id.clone().into_bytes(),
            item::CODEPAGE => self.charset.id.into(),
            _ => self.texts.get(number).map_or_else(Vec::new, |t| self.charset.encode(t)),
        }
    }

    /// The name of a month from 1 to 12, "" for others.
    pub fn month(&self, month: i64) -> Vec<u8> {
        self.numbered(item::MONTH, 12, month)
    }

    /// The name of a day from 1 (Sunday) to 7, "" for others.
    pub fn day(&self, day: i64) -> Vec<u8> {
        self.numbered(item::DAY, 7, day)
    }

    /// `NationMsg( 1..13 )`, "" for others.
    pub fn nation_message(&self, number: i64) -> Vec<u8> {
        self.numbered(item::NATMSG, 13, number)
    }

    fn numbered(&self, first: usize, count: i64, number: i64) -> Vec<u8> {
        if (1..=count).contains(&number) {
            self.text(first + number as usize - 1)
        } else {
            Vec::new()
        }
    }

    /// The answers yes and no in capitals ("Y" and "N").
    pub fn yes_no(&self) -> (Vec<u8>, Vec<u8>) {
        let (yes, no) = self.texts[YES_NO].split_once('/').unwrap_or(("Y", "N"));
        (self.charset.encode(yes), self.charset.encode(no))
    }

    /// The description of an `EG_*` code. xHarbour's code 51 and the codes
    /// above are only in English.
    pub fn error(&self, gen_code: u16) -> Vec<u8> {
        let english = std::ptr::eq(self.texts, &data::LANGUAGES[0]);
        match self.texts[item::ERRDESC..item::ERRINTR].get(usize::from(gen_code)) {
            Some(text) if !english => self.charset.encode(text),
            _ => description(gen_code).into(),
        }
    }

    /// The description of an error: a standard English one in this
    /// language, any other unchanged.
    pub fn error_description(&self, gen_code: u16, text: &str) -> Vec<u8> {
        if text == description(gen_code) {
            self.error(gen_code)
        } else {
            text.into()
        }
    }

    /// The operation of an error; "array access" and the like are texts of
    /// the language.
    pub fn error_operation(&self, text: &str) -> Vec<u8> {
        match OPERATIONS.iter().find(|(name, _)| *name == text) {
            Some((_, code)) => self.error(*code),
            None => text.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn select(id: &str, page: &str) -> Language {
        Language::find(id, None, codepage::find(page).unwrap()).unwrap()
    }

    #[test]
    fn english_is_the_language_of_the_errors() {
        let english = Language::default();
        for code in (0..=50).filter(|&c| c != 45) {
            assert_eq!(english.texts[item::ERRDESC + usize::from(code)], description(code));
        }
        assert_eq!(english.error(1), b"Argument error");
        for (name, code) in OPERATIONS {
            assert_eq!(description(code), name);
        }
    }

    #[test]
    fn every_id_with_a_page_is_known() {
        let page = codepage::default_page();
        for (id, ..) in WITH_PAGE.iter().chain(CAPITALS) {
            let language = Language::find(id, None, page).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(language.id(), *id);
        }
    }

    #[test]
    fn languages_select_themselves_again() {
        let page = codepage::find("CS852C").unwrap();
        for (id, named) in [("cs", None), ("DE", None), ("de", None), ("pt-BR", None), ("sk", Some("CSWIN")), ("en", None)] {
            let first = Language::find(id, named, page).unwrap();
            let again = Language::find(first.id(), None, page).unwrap();
            assert_eq!((first.id(), first.title()), (again.id(), again.title()));
            assert_eq!(first.month(3), again.month(3));
        }
        for id in ["", "xx", "CS999", "cs-", "cs-CZE", "cs.XYZ"] {
            assert!(Language::find(id, None, page).is_none(), "{id}");
        }
    }

    #[test]
    fn texts_are_in_the_code_page() {
        assert_eq!(select("cs", "CS852").month(6), b"\x9Ferven");
        assert_eq!(select("CSWIN", "CS852").month(6), b"\xE8erven");
        assert_eq!(select("cs", "EN").month(6), "červen".as_bytes());
        // CP850 has no "č".
        assert_eq!(select("cs", "DE850").month(6), b"cerven");
        assert_eq!(select("ru", "CS852").month(5), b"???");
    }
}
