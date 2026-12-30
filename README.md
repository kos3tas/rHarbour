# rHarbour

**A new compiler, runtime and application platform inspired by the CA-Clipper language and its successors Harbour and xHarbour, implemented in Rust.**

rHarbour is not a mechanical port of xHarbour. Its behaviour follows the xHarbour sources and part of the library is based on them (see [NOTICE.md](NOTICE.md)), but the compiler and the runtime are written from scratch in Rust. The goal is an independent implementation that can be maintained for a long time, keeps historical compatibility and allows gradual modernisation.

**Version:** `0.3.0` · **Status:** early version, compiles and runs programs written for Clipper and Harbour · **Platforms:** Windows and Linux

rHarbour compiles programs written for CA-Clipper, Harbour and xHarbour into a single executable for Windows or Linux. What is ready:

- the language including the preprocessor, macros, code blocks and classes,
- DBF databases with DBT and FPT memos, NTX and CDX indexes, locking and relations,
- screens and forms: `@ SAY/GET`, `READ`, `TBrowse`, `MemoEdit()`, Clipper Tools windows, mouse,
- printing to a printer and to PDF, networking (HTTP, FTP, mail, TLS), serial ports, DLL calls and OLE,
- threads, modules loaded at run time (`.hrb`), ZIP archives, messages in 39 languages,
- functions of the Clipper Tools, SIx Driver, Nanforum and xhb libraries,
- tools: `.hbp` projects, a debugger, VS Code support, the table managers DBU and rTab.

What works and what is missing for programs from Clipper, Harbour and xHarbour is listed in [What rHarbour supports](docs/support.md), details are in [compatibility](docs/compatibility.md) and in the [library documentation](docs/rtl.md).

## Download

Ready-made packages for Windows and Linux are on the page [Releases](https://github.com/kos3tas/rHarbour/releases). Unpack the archive and run `rharbour --help`; the help is in `help/index.html`. The first steps are in [Getting started](docs/getting-started.md).

## Goals

- xHarbour as the primary language profile, compatibility profiles for CA-Clipper 5.3c and 5.2e.
- Behaviour is checked against the xHarbour documentation and sources (`references/xharbour/`).
- A shared compiler core (preprocessor, parser, semantics, IR), bytecode with a VM and later a native backend.
- Our own runtime in Rust with a tracing GC, DBF/DBT/FPT, NTX and CDX through RDD.
- Windows and Linux.

## Layout

```text
rHarbour/
├── docs/               documentation
├── source/rharbour/    Cargo workspace
├── tests/golden/       golden tests: .prg + expected output .out
├── tests/compat/       cases verified against xHarbour
├── testData/           small test data
├── tools/              DBU, rTab, editor support and helper tools
├── samples/            sample programs
└── references/         external sources (not in Git, described in README.md)
```

## Building and testing

```text
cd source/rharbour
cargo build
cargo test
cargo run -- --version
```

## Running a program

```text
cd source/rharbour
cargo run -- run ../../tests/golden/hello.prg          compiles and runs
cargo run -- build ../../tests/golden/hello.prg -o hello.rbc
cargo run -- run hello.rbc                             runs the bytecode
cargo run --release -- build ../../samples/stock.prg --source-codepage CS852
                                                       creates a single EXE
```

Building an EXE, `.hbp` projects and program arguments are described in [docs/building.md](docs/building.md). Paths for `#include` and preprocessor definitions are given with `-I directory` and `-D NAME[=value]`; `cargo run -- pp program.prg` prints the preprocessor output. Details are in [docs/preprocessor.md](docs/preprocessor.md).

A program written for a national code page is compiled with `--codepage`, for example `cargo run -- run program.prg --codepage CSKAM`. Details are in [docs/code-pages.md](docs/code-pages.md).

Compile errors go to standard error with their position in the file and the exit code is 1. An unhandled run-time error is printed the way the default `errorsys.prg` of xHarbour does it and the program ends with code 1.

## Documentation

- [Getting started](docs/getting-started.md), [command line](docs/command-line.md), [language overview](docs/language.md)
- [What rHarbour supports](docs/support.md), [what is new](docs/changes.md)
- [Documentation overview](docs/README.md)
- [Design of the new core](docs/architecture/core.md)
- [Roadmap](docs/roadmap.md)
- [Compatibility with xHarbour](docs/compatibility.md)
- [Building a program into an EXE](docs/building.md)
- [Writing programs in VS Code](docs/editor.md)
- [Setting up VS Code for rHarbour and for applications](docs/vscode.md)
- [Debugging in VS Code](docs/debugging.md)
- [Preprocessor](docs/preprocessor.md)
- [Development rules](docs/development.md)

The HTML help with all commands, functions and classes and with a search is made by this command in the root of the repository:

```text
source/rharbour/target/release/rharbour run tools/help/help.hbp
```

Then open `help/index.html` in a browser.

## License

rHarbour is free software under the GNU GPL version 2 or (at your option) any later version, with an exception that allows programs created with rHarbour to be distributed under your own license, including a commercial one. Details are in [docs/license.md](docs/license.md).

- [LICENSE](LICENSE): text of the GPL version 2
- [LICENSE-EXCEPTION](LICENSE-EXCEPTION): wording of the exception
- [NOTICE.md](NOTICE.md): parts based on Harbour and xHarbour, and their authors
- [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt): licenses of the libraries used
