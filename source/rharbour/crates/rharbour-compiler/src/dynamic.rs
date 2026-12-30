//! The compiler for running programs: `hb_compile()`, `hb_compileBuf()` and
//! `hb_compileFromBuf()`.
//!
//! The sources are bytes in the code page of the program and their string
//! literals have to keep them. The compiler works with characters, so each
//! byte above 0x7F becomes a character of the private use area and turns
//! back into the byte in the literals and messages.

use rharbour_bytecode::{CompileMessage, CompileRequest, Compiled, CompiledSource, Module};
use rharbour_diagnostics::{Diagnostic, Diagnostics, Severity};
use rharbour_source::{FileId, SourceEncoding, SourceMap};
use std::path::PathBuf;

/// The character of byte 0x80; the others follow.
const FIRST: u32 = 0xF780;

/// The name Harbour gives to a source text without a file.
const NAMELESS: &str = "{SOURCE}.prg";

fn encoding() -> SourceEncoding {
    let mut high = ['\u{FFFD}'; 128];
    for (ch, code) in high.iter_mut().zip(FIRST..) {
        *ch = char::from_u32(code).unwrap_or('\u{FFFD}');
    }
    SourceEncoding::new(high)
}

/// The bytes as characters, without a byte order mark.
fn to_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    // As in the files of old editors, Ctrl+Z ends a line.
    encoding().decode(bytes).replace('\u{1a}', "\n")
}

fn to_bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for ch in text.chars() {
        match u32::from(ch).checked_sub(FIRST) {
            Some(byte @ 0..=127) => bytes.push(0x80 + byte as u8),
            _ => bytes.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes
}

/// The options that matter; the others change nothing in rHarbour.
#[derive(Default)]
struct Options {
    pp: rharbour_pp::Options,
    files: Vec<PathBuf>,
    result: Compiled,
}

fn options(request: &CompileRequest) -> Options {
    let mut options = Options::default();
    for argument in &request.arguments {
        let option = match argument.strip_prefix('-') {
            Some(option) => option,
            None if cfg!(windows) && argument.starts_with('/') => &argument[1..],
            None => {
                let mut path = PathBuf::from(argument);
                if path.extension().is_none() {
                    path.set_extension("prg");
                }
                options.files.push(path);
                continue;
            }
        };
        let lower = option.to_ascii_lowercase();
        let after = |name: &str| lower.starts_with(name).then(|| &option[name.len()..]);
        if let Some(name) = after("undef:") {
            options.pp.defines.retain(|(defined, _)| defined != name);
        } else if let Some(definition) = after("d").filter(|d| !d.is_empty()) {
            let (name, value) = match definition.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (definition, None),
            };
            options.pp.defines.retain(|(defined, _)| defined != name);
            options.pp.defines.push((name.to_string(), value));
        } else if let Some(folder) = after("i").filter(|i| !matches!(*i, "" | "+" | "-")) {
            options.pp.include_paths.push(PathBuf::from(folder));
        } else if let Some(header) = after("u+").filter(|h| !h.is_empty()) {
            options.pp.headers.push(PathBuf::from(header));
        } else if let Some(target) = after("o") {
            options.result.target = Some(target.to_string()).filter(|t| !t.is_empty());
        } else if lower.starts_with("gh") {
            options.result.writes_modules = true;
        } else if lower == "s" {
            options.result.syntax_only = true;
        } else if lower == "q2" {
            options.result.silent = true;
        }
    }
    let headers = request.headers.iter();
    options.pp.texts = headers.map(|(name, text)| (name.clone(), to_text(text))).collect();
    options
}

/// Compiles what the request gives, each source to a module of its own.
pub fn compile_modules(request: &CompileRequest) -> Compiled {
    let Options {
        pp,
        files,
        mut result,
    } = options(request);
    if let Some(source) = &request.source {
        let mut sources = SourceMap::new();
        sources.set_encoding(Some(encoding()));
        let id = sources.add(NAMELESS, to_text(source));
        let module = one(sources, Ok(id), "MAIN", NAMELESS, &pp, &mut result);
        result.sources.push(CompiledSource { path: None, module });
        return result;
    }
    for path in files {
        let mut sources = SourceMap::new();
        sources.set_encoding(Some(encoding()));
        let loaded = sources.load(&path).map_err(|e| e.to_string());
        let part = |part: Option<&std::ffi::OsStr>| {
            part.map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        };
        let (stem, name) = (part(path.file_stem()), part(path.file_name()));
        let module = one(sources, loaded, &stem, &name, &pp, &mut result);
        result.sources.push(CompiledSource {
            path: Some(path),
            module,
        });
    }
    result
}

fn one(
    mut sources: SourceMap,
    loaded: Result<FileId, String>,
    stem: &str,
    name: &str,
    pp: &rharbour_pp::Options,
    result: &mut Compiled,
) -> Option<Module> {
    let mut diagnostics = Diagnostics::new();
    let module = match loaded {
        Ok(id) => {
            let output = rharbour_pp::preprocess(&mut sources, id, pp, &mut diagnostics);
            for message in &output.messages {
                result.output.extend(to_bytes(message));
                result.output.push(b'\n');
            }
            let stream = &output.stream;
            (!diagnostics.has_errors())
                .then(|| crate::compile_tokens(&sources, stream, stem, name, &mut diagnostics))
                .flatten()
        }
        Err(e) => {
            diagnostics.push(Diagnostic::error("E0001", e));
            None
        }
    };
    for item in diagnostics.iter() {
        result.messages.push(CompileMessage {
            is_error: item.severity == Severity::Error,
            code: item.code.trim_start_matches(char::is_alphabetic).parse().unwrap_or(0),
            text: item.message.clone(),
            place: item.span.map(|span| {
                let file = sources.file(span.file);
                let path = file.path().to_string_lossy();
                let file_name = (path != NAMELESS).then(|| path.into_owned());
                (file_name, file.line_col(span.start).line)
            }),
        });
    }
    result.report.extend(to_bytes(&diagnostics.render(&sources)));
    let (mut module, _) = module?;
    for text in &mut module.strings {
        if let Ok(characters) = std::str::from_utf8(text) {
            *text = to_bytes(characters);
        }
    }
    Some(module)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compile(source: &[u8], arguments: &[&str], headers: &[(&str, &str)]) -> Compiled {
        let header = |(name, text): &(&str, &str)| (name.to_string(), text.as_bytes().to_vec());
        compile_modules(&CompileRequest {
            source: Some(source.to_vec()),
            headers: headers.iter().map(header).collect(),
            arguments: arguments.iter().map(|a| a.to_string()).collect(),
        })
    }

    #[test]
    fn literals_keep_their_bytes() {
        let result = compile(b"FUNCTION X()\nRETURN \"\x80\xC5\xBEa\xFF\"\n", &["-n"], &[]);
        let module = result.sources[0].module.as_ref().unwrap();
        assert!(module.strings.contains(&b"\x80\xC5\xBEa\xFF".to_vec()));
    }

    #[test]
    fn headers_and_definitions() {
        let source = b"#include \"My.ch\"\nFUNCTION X()\nRETURN A + B + C\n";
        let headers = [("my.ch", "#define A \"a\""), ("all.ch", "#define C \"c\"")];
        let result = compile(source, &["-DB=\"b\"", "-u+all.ch", "-q0", "-gh"], &headers);
        assert!(result.sources[0].module.is_some(), "{:?}", result.messages);
        assert!(result.writes_modules);
        assert!(compile(source, &["-n"], &[]).sources[0].module.is_none());
    }

    #[test]
    fn errors_have_a_place() {
        let result = compile(b"FUNCTION X()\nRETURN )\n", &[], &[]);
        assert!(result.sources[0].module.is_none());
        let error = result.messages.iter().find(|m| m.is_error).unwrap();
        assert_eq!(error.place, Some((None, 2)));
        assert!(error.code > 0);
    }
}
