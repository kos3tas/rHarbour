# Command line

```text
rharbour <command> <file> [more files] [options] [-- program arguments]
```

## Commands

| Command | What it does |
| --- | --- |
| `rharbour run <file.prg>` | compiles the program in memory and runs it |
| `rharbour run <file.rbc>` | runs finished bytecode |
| `rharbour run <file.hrb>` | runs a [module](modules.md) |
| `rharbour build <file.prg>` | creates an executable next to the source |
| `rharbour build <project.hbp>` | builds a project of `hbmk2`, see [Building and projects](building.md) |
| `rharbour cld <file.prg>` | runs the program in the [terminal debugger](cld.md) |
| `rharbour pp <file.prg>` | prints the source after the preprocessor |
| `rharbour dap` | debugger for editors, see [Debugging](debugging.md) |
| `rharbour lsp` | language server for editors, see [Writing programs in the editor](editor.md) |
| `rharbour --version` | prints the version |
| `rharbour --help` | prints a short help |

Several `.prg` files after the first one are linked to the program: `rharbour build main.prg forms.prg`.

## Options

| Option | Meaning |
| --- | --- |
| `-o <file>` | name of the result of `build`; with the extension `.rbc` only bytecode is written, with `.hrb` a [module](modules.md) |
| `-gh` | `build` makes a [module](modules.md) `<name>.hrb` of each source instead of a program; `-o` names the file, or the folder for several sources |
| `-I <folder>` | also search this folder for `#include` files, may be repeated |
| `-D <name>[=<value>]` | defines a name for the preprocessor, may be repeated |
| `-b` | adds the terminal debugger to the program; `AltD()` or Alt+D opens it |
| `--codepage <id>` | code page of the program, for example `CSWIN`, `CS852`, `DEWIN` |
| `--source-codepage <id>` | code page of the source files, UTF-8 without it |
| `--gt <name>` | screen driver for `run`: `CGI` (plain output), `DUMP` (prints the screen at the end), `TRM` (Linux terminal), `WIN` (Windows console) |
| `-- <arguments>` | everything after `--` goes to the program |

## Examples

```text
rharbour run report.prg -- 2026 12
rharbour build main.prg orders.prg -o bin/shop.exe
rharbour build shop.hbp -DTEST
rharbour build old.prg --source-codepage CS852 --codepage CS852C
rharbour run page.prg --gt CGI > page.html
```

## Switches of a finished program

A finished program accepts switches starting with `//`. They are not passed to `Main()`. They can also be given in the environment variable `HARBOUR` or `CLIPPER`.

```text
shop.exe //GT:CGI
```

## Exit code

`rharbour build` returns 0 after success and 1 after a compile error. `rharbour run` returns the exit code of the program, set with `ErrorLevel()`; an unhandled run-time error gives 1.
