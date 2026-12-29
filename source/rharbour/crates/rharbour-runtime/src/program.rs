//! The running program: its command line and its file
//! (`source/vm/cmdarg.c`).

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// Variables with more switches, as in Clipper; the first one that is set
/// and not empty counts.
const VARIABLES: [&str; 2] = ["HARBOUR", "CLIPPER"];

#[derive(Clone, Debug, Default)]
pub struct Program {
    /// The command line; item 0 is the program as it was started.
    pub args: Vec<OsString>,
    /// The full path of the program file.
    pub file: PathBuf,
}

/// Whether an argument is a switch of the runtime (`//NAME:value`), which
/// the program does not get as a parameter of its first function.
pub fn is_internal(arg: &OsStr) -> bool {
    arg.as_encoded_bytes().starts_with(b"//")
}

/// The value of switch `name` in `text` (without the `//`): the rest of
/// the text after the name and an optional colon. Names match by their
/// beginning, as in xHarbour (`//F40` is switch `F`).
fn value(text: &str, name: &str) -> Option<String> {
    let head = text.get(..name.len())?;
    let rest = &text[name.len()..];
    head.eq_ignore_ascii_case(name)
        .then(|| rest.strip_prefix(':').unwrap_or(rest).to_string())
}

impl Program {
    /// Arguments for the first function of the program.
    pub fn parameters(&self) -> impl Iterator<Item = &OsString> {
        self.args.iter().skip(1).filter(|arg| !is_internal(arg))
    }

    /// `hb_cmdargString()`: the value of a switch from the command line,
    /// else from the environment; `None` when it is not given.
    pub fn switch(&self, name: &str) -> Option<String> {
        let line = self.args.iter().skip(1).filter(|arg| is_internal(arg));
        for arg in line {
            if let Some(found) = value(&arg.to_string_lossy()[2..], name) {
                return Some(found);
            }
        }
        let variable = VARIABLES
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|text| !text.is_empty())?;
        variable
            .split([' ', ';', ',', '\t'])
            .find_map(|item| value(item.strip_prefix("//").unwrap_or(item), name))
    }

    /// The folder of the program file with a separator at the end.
    pub fn folder(&self) -> OsString {
        let mut folder = self
            .file
            .parent()
            .map(|p| p.as_os_str().to_os_string())
            .unwrap_or_default();
        if !folder.is_empty() && !folder.to_string_lossy().ends_with(std::path::is_separator) {
            folder.push(std::path::MAIN_SEPARATOR_STR);
        }
        folder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(args: &[&str]) -> Program {
        Program {
            args: args.iter().map(OsString::from).collect(),
            file: PathBuf::from("/opt/app/demo"),
        }
    }

    #[test]
    fn switches_are_not_parameters() {
        let program = program(&["demo", "one", "//GT:cgi", "/x", "//F40"]);
        let parameters: Vec<_> = program.parameters().collect();
        assert_eq!(parameters, ["one", "/x"]);
        assert_eq!(program.switch("gt").as_deref(), Some("cgi"));
        assert_eq!(program.switch("F").as_deref(), Some("40"));
    }

    #[test]
    fn switch_text_may_be_short_or_not_ascii() {
        assert_eq!(value("G", "GT"), None);
        assert_eq!(value("\u{159}x", "GT"), None);
        assert_eq!(value("gt", "GT").as_deref(), Some(""));
    }

    #[cfg(unix)]
    #[test]
    fn folder_ends_with_a_separator() {
        assert_eq!(program(&[]).folder(), "/opt/app/");
    }
}
