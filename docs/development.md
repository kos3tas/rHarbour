# Development rules

## Directories and names

- Outer directories use English names in `camelCase` (`testData`, `references`).
- The Rust workspace is in `source/rharbour/`, crates are in `source/rharbour/crates/` with the prefix `rharbour-` and names in `kebab-case`.
- Rust code follows Rust conventions. Identifiers, comments, program texts and the documentation in `docs/` are in English.
- A crate is created only when a milestone needs it.

## Code

- Errors are returned as structured results with a source position; ordinary input must not crash the process.
- Platform-specific code is isolated behind an interface.
- Before a commit: `cargo clippy --all-targets -- -D warnings`, `cargo test`. `cargo fmt` is not used, the code is not formatted with `rustfmt`.

## Tests

- Unit tests live next to their modules, golden tests in `tests/golden/`, compatibility cases in `tests/compat/`, small data in `testData/`.
- A golden test = `name.prg` + `name.out` (expected standard output). The line `// rharbour-test: pending` at the start of the `.prg` skips the test temporarily. The line `// rharbour-test: exit N` in the opening comments sets the expected exit code (default 0), for example in tests of unhandled errors. The line `// rharbour-test: args …` adds command-line arguments (for example `--codepage CSWIN`).
- To run them: `cargo test` in `source/rharbour/` (the harness is `crates/rharbour-cli/tests/golden.rs`).
- To run only some golden tests (by part of the name), in PowerShell: `$env:GOLDEN="nf_screen"; cargo test -p rharbour-cli --test golden; $env:GOLDEN=$null`. Tests must not print anything that depends on the computer (time, Num Lock state, clipboard).

## HTML help

`rharbour run tools/help/help.hbp` in the root of the repository writes the help to the folder `help/` (not versioned). The generator is written in PRG and puts together:

- the documents of `docs/`, in the order of `tools/help/pages.txt`,
- the commands from `tools/help/commands.txt`,
- the built-in functions from `crates/rharbour-lsp/src/functions.txt`,
- the functions and classes of the PRG library, described by the first sentence of the comment above them or by a line of `tools/help/library.txt`.

It ends with an error when a function has no description, a command of `std.ch` is missing, a document or a section is on no page or a link leads nowhere. The test `help` of `rharbour-cli` checks the same, so a new function always needs a description.

## Packages

`cargo build --release` in `source/rharbour` and then `rharbour run tools/release/release.hbp` in the root make the package for the current system in `dist/`: a `.zip` on Windows, a `.tar.gz` on Linux, each with its SHA-256. It contains the compiler, the help, DBU, rTab, smt2fpt, samples, the VS Code extension and the licenses.

On GitHub the workflow `release.yml` does the same for Windows and Linux after a tag such as `v0.2.0` is pushed. The tag has to be the version in `Cargo.toml`. The result is a draft of a release, which is published by hand.

## Compatibility and references

- Behaviour is determined as described in [compatibility.md](compatibility.md): the xHarbour documentation first, then its sources.
- Code from `references/` is brought into `source/` only in exceptional cases. An adopted or adapted part must name the source, the original authors and the license in the file header and belongs in the list in [NOTICE.md](../NOTICE.md).
- A change of the bytecode format or of a public interface needs a description of its impact.

## Git

- The main branch is `master`.
- `target/` and the contents of `references/` are not versioned (except `references/README.md`).
- Commits are small and describe the functional intent.
