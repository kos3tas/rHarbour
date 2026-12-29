//! Golden tests: every `tests/golden/*.prg` in the repository root is run with
//! `rharbour run` and its standard output is compared with the `.out` file next
//! to it. Each program runs in an empty scratch directory, where it may create
//! files. A program whose first line is `// rharbour-test: pending` is skipped;
//! `// rharbour-test: windows` skips it on other systems.
//! A leading comment line `// rharbour-test: exit N` sets the expected exit
//! status (default 0) and `// rharbour-test: args …` adds command line
//! arguments after the file name; a `*.prg` argument is a module to link,
//! found relative to the program (modules live in `tests/golden/modules/`).
//! The environment variable `GOLDEN` limits the run to the programs whose
//! names contain its text (`GOLDEN=nf_screen`).

use std::path::{Path, PathBuf};
use std::process::Command;

const PENDING_MARKER: &str = "// rharbour-test: pending";
const WINDOWS_MARKER: &str = "// rharbour-test: windows";
const EXIT_MARKER: &str = "// rharbour-test: exit ";
const ARGS_MARKER: &str = "// rharbour-test: args ";

/// Extra command line arguments from a `// rharbour-test: args …` line.
fn extra_args(source: &str) -> Vec<String> {
    source
        .lines()
        .take_while(|line| line.trim_start().starts_with("//"))
        .find_map(|line| line.trim().strip_prefix(ARGS_MARKER))
        .map_or_else(Vec::new, |args| {
            args.split_whitespace().map(str::to_string).collect()
        })
}

fn expected_exit(source: &str) -> i32 {
    source
        .lines()
        .take_while(|line| line.trim_start().starts_with("//"))
        .find_map(|line| line.trim().strip_prefix(EXIT_MARKER))
        .map_or(0, |code| {
            code.trim().parse().expect("exit marker needs a number")
        })
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/golden")
}

/// Output bytes with CR LF as LF. Outputs are compared as bytes: a
/// screen snapshot holds box characters of the code page, not UTF-8.
fn normalize(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for (i, &b) in text.iter().enumerate() {
        if !(b == b'\r' && text.get(i + 1) == Some(&b'\n')) {
            out.push(b);
        }
    }
    out
}

/// The lines that differ, from the first to the last one, at most
/// `MAX_DIFF_LINES` of each text.
fn difference(expected: &[u8], actual: &[u8]) -> String {
    const MAX_DIFF_LINES: usize = 20;
    let (expected, actual) = (normalize(expected), normalize(actual));
    let expected: Vec<&[u8]> = expected.split(|&b| b == b'\n').collect();
    let actual: Vec<&[u8]> = actual.split(|&b| b == b'\n').collect();
    let pairs = || expected.iter().zip(&actual);
    let start = pairs().take_while(|(a, b)| a == b).count();
    let end = expected[start..]
        .iter()
        .rev()
        .zip(actual[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let show = |lines: &[&[u8]]| {
        let mut text = String::new();
        for line in lines.iter().take(MAX_DIFF_LINES) {
            text += &format!("{}\n", String::from_utf8_lossy(line));
        }
        if lines.len() > MAX_DIFF_LINES {
            text += &format!("... {} more lines\n", lines.len() - MAX_DIFF_LINES);
        }
        text
    };
    format!(
        "from line {}\n--- expected\n{}--- actual\n{}",
        start + 1,
        show(&expected[start..expected.len() - end]),
        show(&actual[start..actual.len() - end])
    )
}

#[test]
fn difference_shows_only_other_lines() {
    assert_eq!(
        difference(b"a\r\nb\nc\n", b"a\nx\ny\nc\n"),
        "from line 2\n--- expected\nb\n--- actual\nx\ny\n"
    );
    assert_eq!(
        difference(b"a\na\n", b"a\n"),
        "from line 2\n--- expected\na\n--- actual\n"
    );
}

#[test]
fn golden_programs() {
    let dir = golden_dir();
    let mut programs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("prg"))
        })
        .collect();
    programs.sort();
    if let Ok(filter) = std::env::var("GOLDEN") {
        programs.retain(|path| {
            path.file_stem()
                .is_some_and(|name| name.to_string_lossy().contains(&filter))
        });
        assert!(!programs.is_empty(), "no golden program matches {filter}");
    }

    let mut failures = Vec::new();
    let (mut passed, mut pending) = (0, 0);
    for program in &programs {
        // Sources may be in another code page (`--source-codepage`); only
        // the ASCII marker lines matter here.
        let source = String::from_utf8_lossy(&std::fs::read(program).unwrap()).into_owned();
        let first = source.lines().next().map(str::trim);
        if first == Some(PENDING_MARKER) || (first == Some(WINDOWS_MARKER) && !cfg!(windows)) {
            pending += 1;
            continue;
        }
        let expected_path = program.with_extension("out");
        let Ok(expected) = std::fs::read(&expected_path) else {
            failures.push(format!(
                "{}: missing {}",
                program.display(),
                expected_path.display()
            ));
            continue;
        };
        // Each program runs in an empty directory of its own, where it may
        // create files.
        let scratch = std::env::temp_dir().join(format!(
            "rharbour-golden-{}-{}",
            std::process::id(),
            program.file_stem().unwrap().to_string_lossy()
        ));
        std::fs::create_dir_all(&scratch).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_rharbour"))
            .arg("run")
            .arg(program)
            // Modules (`*.prg`) are found next to the program.
            .args(extra_args(&source).into_iter().map(|arg| {
                if arg.ends_with(".prg") {
                    program.parent().unwrap().join(arg).into_os_string()
                } else {
                    arg.into()
                }
            }))
            .current_dir(&scratch)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&scratch);
        let actual = &output.stdout;
        if output.status.code() != Some(expected_exit(&source)) {
            failures.push(format!(
                "{}: exit status {} (expected {})\n{}{}",
                program.display(),
                output.status,
                expected_exit(&source),
                String::from_utf8_lossy(actual),
                String::from_utf8_lossy(&output.stderr)
            ));
        } else if normalize(actual) != normalize(&expected) {
            failures.push(format!(
                "{}: output differs {}",
                program.display(),
                difference(&expected, actual)
            ));
        } else {
            passed += 1;
        }
    }
    eprintln!(
        "golden: {passed} passed, {pending} pending, {} failed",
        failures.len()
    );
    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}
