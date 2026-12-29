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

## Compatibility and references

- Behaviour is determined as described in [compatibility.md](compatibility.md): the xHarbour documentation first, then its sources.
- Code from `references/` is brought into `source/` only in exceptional cases. An adopted or adapted part must name the source, the original authors and the license in the file header and belongs in the list in [NOTICE.md](../NOTICE.md).
- A change of the bytecode format or of a public interface needs a description of its impact.

## Git

- The main branch is `master`.
- `target/` and the contents of `references/` are not versioned (except `references/README.md`).
- Commits are small and describe the functional intent.
