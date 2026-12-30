//! Source files, file identifiers and byte spans.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// The absolute path of a file without `.` and `..` parts; the file does
/// not have to exist and links are not followed.
pub fn absolute_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            part => clean.push(part),
        }
    }
    clean
}

/// A path in a form that is equal for all spellings of one file: absolute
/// and, on Windows, in lower case.
pub fn path_key(path: &Path) -> PathBuf {
    let path = absolute_path(path);
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    } else {
        path
    }
}

/// Identifier of a file registered in a [`SourceMap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(u32);

impl FileId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Half-open byte range `start..end` inside one source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub file: FileId,
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(file: FileId, start: u32, end: u32) -> Self {
        debug_assert!(start <= end);
        Self { file, start, end }
    }

    /// Smallest span covering both spans. Spans of different files (possible
    /// after preprocessing) give `self`.
    pub fn to(self, other: Span) -> Span {
        if self.file != other.file {
            return self;
        }
        Span::new(
            self.file,
            self.start.min(other.start),
            self.end.max(other.end),
        )
    }

    pub fn len(self) -> u32 {
        self.end - self.start
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// One-based line and character column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCol {
    pub line: u32,
    pub column: u32,
}

impl fmt::Display for LineCol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// A loaded source file with a precomputed line index.
#[derive(Debug)]
pub struct SourceFile {
    path: PathBuf,
    text: String,
    line_starts: Vec<u32>,
}

impl SourceFile {
    fn new(path: PathBuf, text: String) -> Self {
        let mut line_starts = vec![0];
        line_starts.extend(
            text.bytes()
                .enumerate()
                .filter(|&(_, b)| b == b'\n')
                .map(|(i, _)| (i + 1) as u32),
        );
        Self {
            path,
            text,
            line_starts,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Converts a byte offset to a one-based line and character column.
    pub fn line_col(&self, offset: u32) -> LineCol {
        let offset = offset.min(self.text.len() as u32);
        let line_index = match self.line_starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index - 1,
        };
        let line_start = self.line_starts[line_index] as usize;
        let column = self.text[line_start..offset as usize].chars().count() as u32 + 1;
        LineCol {
            line: line_index as u32 + 1,
            column,
        }
    }

    /// Text of a one-based line without its line terminator.
    pub fn line_text(&self, line: u32) -> &str {
        let index = (line as usize).saturating_sub(1);
        let Some(&start) = self.line_starts.get(index) else {
            return "";
        };
        let end = self
            .line_starts
            .get(index + 1)
            .map(|&e| e as usize)
            .unwrap_or(self.text.len());
        self.text[start as usize..end].trim_end_matches(['\n', '\r'])
    }
}

/// Error raised while loading a source file.
#[derive(Debug)]
pub enum SourceError {
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    InvalidEncoding {
        path: PathBuf,
        offset: usize,
    },
    TooLarge {
        path: PathBuf,
    },
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            SourceError::InvalidEncoding { path, offset } => write!(
                f,
                "{}: invalid UTF-8 at byte {offset}; use --source-codepage for other code pages",
                path.display()
            ),
            SourceError::TooLarge { path } => {
                write!(f, "{}: file is larger than 4 GiB", path.display())
            }
        }
    }
}

impl std::error::Error for SourceError {}

/// Character set of source files that are not UTF-8: the characters of the
/// bytes 0x80..=0xFF. Bytes below 0x80 are ASCII.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceEncoding {
    high: [char; 128],
}

impl SourceEncoding {
    /// `high[i]` is the character of byte `0x80 + i`.
    pub fn new(high: [char; 128]) -> Self {
        Self { high }
    }

    pub fn decode(&self, bytes: &[u8]) -> String {
        bytes
            .iter()
            .map(|&b| {
                if b < 0x80 {
                    char::from(b)
                } else {
                    self.high[usize::from(b - 0x80)]
                }
            })
            .collect()
    }
}

/// `path` with every component matched ignoring ASCII letter case, for
/// DOS sources on a case-sensitive file system (rule of rHarbour: `SET.CH`
/// finds `set.ch`). An existing exact path is returned as it is.
pub fn find_ignoring_case(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        let std::path::Component::Normal(name) = component else {
            current.push(component);
            continue;
        };
        let exact = current.join(name);
        if exact.exists() {
            current = exact;
            continue;
        }
        let wanted = name.to_str()?;
        let dir = if current.as_os_str().is_empty() {
            Path::new(".")
        } else {
            current.as_path()
        };
        let found = std::fs::read_dir(dir)
            .ok()?
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
            })?;
        current.push(found.file_name());
    }
    current.is_file().then_some(current)
}

/// Registry of all source files taking part in one compilation.
#[derive(Debug, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
    encoding: Option<SourceEncoding>,
    overlay: HashMap<PathBuf, String>,
    lossy: bool,
}

impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers in-memory text, for tests and generated sources.
    pub fn add(&mut self, path: impl Into<PathBuf>, text: impl Into<String>) -> FileId {
        let id = FileId(self.files.len() as u32);
        self.files.push(SourceFile::new(path.into(), text.into()));
        id
    }

    /// Character set of the files loaded from now on; `None` is UTF-8. A
    /// file that starts with the UTF-8 byte order mark is UTF-8 either way.
    pub fn set_encoding(&mut self, encoding: Option<SourceEncoding>) {
        self.encoding = encoding;
    }

    /// Texts that replace files on the disk, by [`path_key`]: an editor's
    /// files that are not saved yet.
    pub fn set_overlay(&mut self, texts: HashMap<PathBuf, String>) {
        self.overlay = texts;
    }

    /// Lets files with bytes that are not UTF-8 load, with a replacement
    /// character for them, when no source encoding is set.
    pub fn set_lossy(&mut self, lossy: bool) {
        self.lossy = lossy;
    }

    /// Registers a file read from disk. A Ctrl+Z (0x1A) ends a line as in
    /// Clipper and xHarbour (`hb_pp_readLine`), so the end-of-file mark of
    /// DOS editors is harmless.
    fn add_loaded(&mut self, path: PathBuf, text: String) -> FileId {
        let text = if text.contains('\u{1a}') {
            text.replace('\u{1a}', "\n")
        } else {
            text
        };
        self.add(path, text)
    }

    /// Loads a file from disk and converts it from the source encoding (UTF-8
    /// unless [`SourceMap::set_encoding`] chose another).
    pub fn load(&mut self, path: impl AsRef<Path>) -> Result<FileId, SourceError> {
        let path = path.as_ref().to_path_buf();
        if !self.overlay.is_empty() {
            if let Some(text) = self.overlay.get(&path_key(&path)).cloned() {
                return Ok(self.add_loaded(path, text));
            }
        }
        let path = if path.exists() {
            path
        } else {
            find_ignoring_case(&path).unwrap_or(path)
        };
        let bytes = std::fs::read(&path).map_err(|error| SourceError::Io {
            path: path.clone(),
            error,
        })?;
        if bytes.len() > u32::MAX as usize {
            return Err(SourceError::TooLarge { path });
        }
        if let Some(encoding) = &self.encoding {
            if !bytes.starts_with(b"\xEF\xBB\xBF") {
                let text = encoding.decode(&bytes);
                return Ok(self.add_loaded(path, text));
            }
        }
        if self.lossy && std::str::from_utf8(&bytes).is_err() {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            return Ok(self.add_loaded(path, text));
        }
        let text = String::from_utf8(bytes).map_err(|e| SourceError::InvalidEncoding {
            path: path.clone(),
            offset: e.utf8_error().valid_up_to(),
        })?;
        let text = text
            .strip_prefix('\u{feff}')
            .map(str::to_owned)
            .unwrap_or(text);
        Ok(self.add_loaded(path, text))
    }

    pub fn file(&self, id: FileId) -> &SourceFile {
        &self.files[id.index()]
    }

    pub fn snippet(&self, span: Span) -> &str {
        &self.file(span.file).text()[span.start as usize..span.end as usize]
    }

    /// Like [`SourceMap::snippet`], but `None` for a span outside the file.
    pub fn snippet_checked(&self, span: Span) -> Option<&str> {
        self.files
            .get(span.file.index())?
            .text()
            .get(span.start as usize..span.end as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_counts_characters_from_one() {
        let mut map = SourceMap::new();
        let id = map.add("a.prg", "? 1\nčau := 2\r\nx");
        let file = map.file(id);
        assert_eq!(file.line_col(0), LineCol { line: 1, column: 1 });
        assert_eq!(file.line_col(4), LineCol { line: 2, column: 1 });
        // "ča" is three bytes, so offset 7 is the third character.
        assert_eq!(file.line_col(7), LineCol { line: 2, column: 3 });
        assert_eq!(
            file.line_col(file.text().len() as u32),
            LineCol { line: 3, column: 2 }
        );
    }

    #[test]
    fn line_text_strips_terminators() {
        let mut map = SourceMap::new();
        let id = map.add("a.prg", "first\r\nsecond\n");
        let file = map.file(id);
        assert_eq!(file.line_text(1), "first");
        assert_eq!(file.line_text(2), "second");
        assert_eq!(file.line_text(3), "");
        assert_eq!(file.line_text(9), "");
    }

    #[test]
    fn spans_join_and_slice() {
        let mut map = SourceMap::new();
        let id = map.add("a.prg", "LOCAL x := 1");
        let a = Span::new(id, 0, 5);
        let b = Span::new(id, 6, 7);
        assert_eq!(map.snippet(a.to(b)), "LOCAL x");
        assert_eq!(a.len(), 5);
        assert!(!a.is_empty());
    }

    #[test]
    fn load_decodes_the_source_encoding() {
        let dir = std::env::temp_dir().join("rharbour-source-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cp.prg");
        std::fs::write(&path, [b'?', b' ', 0x80, 0xff]).unwrap();
        let bom = dir.join("bom.prg");
        std::fs::write(&bom, "\u{feff}? \"č\"").unwrap();
        let mut high = ['?'; 128];
        high[0] = 'Ç';
        high[127] = '\u{a0}';
        let mut map = SourceMap::new();
        map.set_encoding(Some(SourceEncoding::new(high)));
        let id = map.load(&path).unwrap();
        assert_eq!(map.file(id).text(), "? Ç\u{a0}");
        // A byte order mark keeps a file in UTF-8.
        let id = map.load(&bom).unwrap();
        assert_eq!(map.file(id).text(), "? \"č\"");
    }

    #[test]
    fn overlay_and_lossy_loading() {
        let dir = std::env::temp_dir().join("rharbour-source-overlay-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.prg");
        std::fs::write(&path, [b'?', b' ', 0xff]).unwrap();
        let mut map = SourceMap::new();
        map.set_lossy(true);
        let id = map.load(&path).unwrap();
        assert_eq!(map.file(id).text(), "? \u{fffd}");
        let texts = [(path_key(&path), "? 1".to_string())];
        map.set_overlay(texts.into_iter().collect());
        let id = map.load(dir.join("x").join("..").join("a.prg")).unwrap();
        assert_eq!(map.file(id).text(), "? 1");
    }

    #[test]
    fn load_rejects_invalid_utf8() {
        let dir = std::env::temp_dir().join("rharbour-source-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.prg");
        std::fs::write(&path, [b'?', b' ', 0xff]).unwrap();
        let mut map = SourceMap::new();
        let error = map.load(&path).unwrap_err();
        assert!(matches!(
            error,
            SourceError::InvalidEncoding { offset: 2, .. }
        ));
    }
}
