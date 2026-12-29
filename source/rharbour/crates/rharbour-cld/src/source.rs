//! Source files as the debugger shows them.

use rharbour_runtime::codepage::{self, Codepage};
use std::path::{Path, PathBuf};

pub struct Source {
    pub path: PathBuf,
    pub lines: Vec<String>,
}

impl Source {
    /// Reads a file: UTF-8, else a text in `page`.
    pub fn read(path: &Path, page: &Codepage) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => String::from_utf8_lossy(&codepage::to_utf8(page, bytes)).into_owned(),
        };
        Ok(Self {
            path: path.to_path_buf(),
            lines: text.lines().map(str::to_string).collect(),
        })
    }

    /// The next line with `text` from `from` (0 is the first) in the
    /// given direction, that line included.
    pub fn find(&self, text: &str, from: usize, back: bool, match_case: bool) -> Option<usize> {
        let fold = |s: &str| if match_case { s.to_string() } else { s.to_uppercase() };
        let wanted = fold(text);
        let has = |i: &usize| fold(&self.lines[*i]).contains(&wanted);
        if back {
            (0..self.lines.len().min(from + 1)).rev().find(has)
        } else {
            (from..self.lines.len()).find(has)
        }
    }
}

/// Tab characters as spaces.
pub fn expand_tabs(text: &str, width: usize) -> String {
    let mut result = String::new();
    let mut column = 0;
    for ch in text.chars() {
        if ch == '\t' {
            let spaces = width.max(1) - column % width.max(1);
            result.extend(std::iter::repeat(' ').take(spaces));
            column += spaces;
        } else {
            result.push(ch);
            column += 1;
        }
    }
    result
}

/// Name and extension of a path; both `/` and `\` separate folders, as
/// the program may have been built on another system.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Finds a source file: where it was compiled, then by its name in the
/// current folder, beside the program and in `folders`.
pub fn locate(path: &str, folders: &str) -> Option<PathBuf> {
    let name = file_name(path);
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let environment = std::env::var_os("HB_DBG_PATH").unwrap_or_default();
    [PathBuf::from(path), PathBuf::from(name)]
        .into_iter()
        .chain(beside.map(|folder| folder.join(name)))
        .chain(std::env::split_paths(folders).map(|folder| folder.join(name)))
        .chain(std::env::split_paths(&environment).map(|folder| folder.join(name)))
        .find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_and_names() {
        assert_eq!(expand_tabs("\ta\tb", 4), "    a   b");
        assert_eq!(expand_tabs("ab\tc", 3), "ab c");
        assert_eq!(file_name(r"C:\work\a.prg"), "a.prg");
        assert_eq!(file_name("/work/a.prg"), "a.prg");
    }

    #[test]
    fn search_goes_both_ways() {
        let lines = ["One", "two", "ONE"].map(str::to_string).to_vec();
        let source = Source {
            path: PathBuf::new(),
            lines,
        };
        assert_eq!(source.find("one", 1, false, false), Some(2));
        assert_eq!(source.find("one", 1, true, false), Some(0));
        assert_eq!(source.find("one", 0, false, true), None);
        assert_eq!(source.find("one", 9, false, false), None);
    }
}
