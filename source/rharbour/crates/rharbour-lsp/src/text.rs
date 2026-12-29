//! Places in texts: byte offsets of the compiler, lines and UTF-16 columns
//! of the protocol, and `file:` addresses.

use rharbour_dap::json::Json;
use rharbour_dap::object;
use std::path::{Path, PathBuf};

/// Half-open byte range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    pub start: usize,
    pub end: usize,
}

impl Range {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Whether the range holds an offset or ends there.
    pub fn touches(self, offset: usize) -> bool {
        self.start <= offset && offset <= self.end
    }
}

/// The largest character boundary that is not after `offset`.
pub fn boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Starts of lines.
#[derive(Debug, Default)]
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn new(text: &str) -> Self {
        let breaks = text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
        Self(std::iter::once(0).chain(breaks.map(|(i, _)| i + 1)).collect())
    }

    /// Zero-based line of an offset.
    pub fn line(&self, offset: usize) -> usize {
        self.0.partition_point(|start| *start <= offset) - 1
    }

    pub fn start(&self, line: usize) -> Option<usize> {
        self.0.get(line).copied()
    }

    pub fn position(&self, text: &str, offset: usize) -> Json {
        let offset = boundary(text, offset);
        let line = self.line(offset);
        let column = text[self.0[line]..offset].encode_utf16().count();
        object! { "line": line, "character": column }
    }

    pub fn range(&self, text: &str, range: Range) -> Json {
        object! {
            "start": self.position(text, range.start),
            "end": self.position(text, range.end),
        }
    }

    /// The offset of a position; a column past the end of the line is the
    /// end of the line.
    pub fn offset(&self, text: &str, position: &Json) -> usize {
        let line = position.get("line").int().unwrap_or(0).max(0) as usize;
        let mut column = position.get("character").int().unwrap_or(0).max(0) as usize;
        let Some(start) = self.start(line) else {
            return text.len();
        };
        let mut offset = start;
        for ch in text[start..].chars() {
            if column == 0 || matches!(ch, '\n' | '\r') {
                break;
            }
            column = column.saturating_sub(ch.len_utf16());
            offset += ch.len_utf8();
        }
        offset
    }
}

/// The path of a `file:` address; other schemes give `None`.
pub fn uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file:")?;
    let rest = match rest.strip_prefix("//") {
        // `file://server/share` is a network path, `file:///x` a local one.
        Some(rest) if rest.starts_with('/') => rest.to_string(),
        Some(rest) if rest.starts_with("localhost/") => rest["localhost".len()..].to_string(),
        Some(rest) => format!("//{rest}"),
        None => rest.to_string(),
    };
    let mut bytes = Vec::new();
    let mut input = rest.bytes();
    while let Some(b) = input.next() {
        let decoded = (b == b'%').then(|| {
            let mut ahead = input.clone();
            let digits = [ahead.next()?, ahead.next()?];
            let digits = std::str::from_utf8(&digits).ok()?;
            u8::from_str_radix(digits, 16).ok()
        });
        match decoded.flatten() {
            Some(value) => {
                input.nth(1);
                bytes.push(value);
            }
            None => bytes.push(b),
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let drive = path.as_bytes();
    if drive.len() >= 3 && drive[0] == b'/' && drive[1].is_ascii_alphabetic() && drive[2] == b':' {
        return Some(PathBuf::from(&path[1..]));
    }
    Some(PathBuf::from(path))
}

pub fn path_uri(path: &Path) -> String {
    let path = path.to_string_lossy();
    let path = if cfg!(windows) { path.replace('\\', "/") } else { path.into_owned() };
    // Windows' own prefix of long paths.
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    let mut uri = String::from("file:");
    let path = match path.strip_prefix("//") {
        Some(network) => {
            uri.push_str("//");
            network
        }
        None => {
            uri.push_str(if path.starts_with('/') { "//" } else { "///" });
            path
        }
    };
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                uri.push(char::from(b));
            }
            _ => uri.push_str(&format!("%{b:02X}")),
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16() {
        let text = "ab\r\nč😀x\n";
        let lines = Lines::new(text);
        let at = text.find('x').unwrap();
        let position = lines.position(text, at);
        assert_eq!(position.to_string(), r#"{"line":1,"character":3}"#);
        assert_eq!(lines.offset(text, &position), at);
        let past = object! { "line": 0, "character": 99 };
        assert_eq!(lines.offset(text, &past), 2);
        let after = object! { "line": 9, "character": 0 };
        assert_eq!(lines.offset(text, &after), text.len());
    }

    #[test]
    fn addresses() {
        let path = |uri: &str| uri_path(uri).unwrap().to_string_lossy().into_owned();
        assert_eq!(path("file:///d%3A/Pr%20og/%C4%8D.prg"), "d:/Pr og/č.prg");
        assert_eq!(path("file:///home/a%zz.prg"), "/home/a%zz.prg");
        assert_eq!(path("file://server/a.prg"), "//server/a.prg");
        assert_eq!(uri_path("untitled:a"), None);
        assert_eq!(path_uri(Path::new("/a b/č.prg")), "file:///a%20b/%C4%8D.prg");
        assert_eq!(path_uri(Path::new("D:/x.prg")), "file:///D:/x.prg");
    }
}
