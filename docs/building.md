# Building a program into an EXE

`rharbour build` creates a single executable. It contains the rHarbour runtime, the compiled program and the PRG library (`TBrowse`, `Get`, classes…). Neither rHarbour nor the source files are needed on the target computer.

```text
rharbour build samples\stock.prg --source-codepage CS852          creates samples\stock.exe
rharbour build program.prg module1.prg module2.prg -o app.exe     several modules, your own name
rharbour build program.rbc                                        from finished bytecode
rharbour build program.prg -o program.rbc                         bytecode only
```

- Without `-o` the file is created next to the source: `program.exe` on Windows, `program` on Linux. Up to version M8 it was `program.rbc`; that is now requested with the extension in `-o`.
- The options `-I`, `-D`, `--codepage` and `--source-codepage` work as in `run`.
- The option `-b` adds the terminal debugger to the program, see [cld.md](cld.md).
- `.rbc` and `.rbl` files from an older version of rHarbour report an unsupported format version; just build them again.
- The result is a program for the system and architecture of the `rharbour` that built it.
- The runtime is a copy of the `rharbour` that executed the command. For delivering a program therefore use a release build (`cargo build --release`); a debug build is considerably slower.
- The build on Windows (MSVC) links the C library statically (`source/rharbour/.cargo/config.toml`), so the EXE does not need `VCRUNTIME140.dll`. The environment variable `RUSTFLAGS` overrides this setting.
- The program is in the EXE as bytecode, not as machine code. Native compilation is on the [roadmap](roadmap.md).

## .hbp projects

A program made of several sources is described by a project in the format of `hbmk2` (the Harbour tool). A project is a text file with a list of sources and options:

```text
# shop.hbp – a line starting with # is a comment
-obin/shop
-iinclude
-DVERSION="1.0"
-w3 -es2
-gtcgi{linux}
main.prg
src/*.prg
-3rd=rharbour_source_codepage=CS852
```

```text
rharbour build shop.hbp               builds the program
rharbour build shop                   the same, if shop.hbp exists
rharbour run shop.hbp -- p1 p2        compiles and runs without creating an EXE
rharbour build shop.hbp -DTEST -o t   options on the command line add to the project
```

A sample is `samples/stock.hbp`. The code is in `crates/rharbour-cli/src/project.rs`; the model was `utils/hbmk2/hbmk2.prg` of Harbour (branch `master`, 22 December 2026).

### What a project contains

| Notation | Meaning |
| --- | --- |
| `file.prg`, `src/*.prg`, `file` | sources; the first one is the main module, a name without an extension means `.prg`, files from `*` go in alphabetical order |
| `-o<name>`, `-o<folder>/` | output; without it the name comes from the first source; a missing folder is created |
| `-i<path>`, `-incpath=<path>` | folders for `#include`, several paths are separated by `;`; the project folder is always searched |
| `-D<name>[=<value>]`, `-undef:<name>` | preprocessor definitions |
| `file.ch`, `-u+<file>` | a header read before every source |
| `-main=<function>` | start function |
| `-b` | a program with the terminal debugger ([cld.md](cld.md)), `-b-` turns it off |
| `-gtcgi`, `-gtstd` | a program without a screen; `-gtwin` and `-gttrm` are the default drivers of the system, rHarbour has no others and warns about them |
| `-hblib` | creates a library `<name>.rbl` instead of a program |
| `-gh` | creates a [module](modules.md) `<name>.hrb` of each source instead of a program |
| `-l<name>`, `-L<folder>` | attaches the library `<name>.rbl`; it is looked for in the `-L` folders, then next to the project |
| `other.hbp` | subproject: it is built first, each one only once |
| `-hbcontainer` | a project that only builds its subprojects |
| `options.hbm`, `@options` | inserts options from another file |
| `package.hbc` | a package: `sources=`, `headers=`, `incpaths=`, `libs=`, `libpaths=`, `prgflags=`, `hbcs=`, `gt=`, `version=`, `env=`, `echo=`, `skip=`, `stop=`…; sources can test `HBMK_HAS_<NAME>` |
| `-run`, `-runflag=<argument>` | runs the program after building it |
| `-env:<name>=<value>`, `-echo=`, `-stop`, `-skip` | an environment variable for macros, printing, ending without a build, skipping the rest of the file |
| `-3rd=rharbour_codepage=<ID>` | the same as `--codepage`; `hbmk2` skips `-3rd=` options, so the project stays usable for it too |
| `-3rd=rharbour_source_codepage=<ID>` | the same as `--source-codepage` |

- Relative paths are taken from the file in which they are written. The separator can be `/` or `\`. Put a value with a space in quotes.
- **A filter** in braces uses the option only if a condition is met: `{win}`, `{linux|darwin}`, `{win&!gui}`, `{hb_plat='win'}`, `{VARIABLE}`. The word `{rharbour}` is true only in rHarbour, `{!rharbour}` only in `hbmk2`.
- **Macros**: `${hb_name}`, `${hb_dir}`, `${hb_plat}`, `${hb_targetname}` and others as in `hbmk2`; any other name is an environment variable.
- The file `hbmk.hbm` in the current folder is loaded automatically (`-autohbm-` on the command line turns this off).
- Options for the C compiler and the linker (`-cflag=`, `-ldflag=`, `-static`, `-mt`, `-inc`…) and compiler warnings (`-w`, `-es`, `-n`, `-q`) are accepted and do nothing.
- Libraries whose functions rHarbour already contains (`hbct`, `hbnf`, `hbtip`, `hbwin`, `xhb` and the basic Harbour libraries) are accepted silently. The others without an `.rbl` file are listed in one warning, and so are the packages of the Harbour installation `$hb_pkg_*.hbm`.

### Messages

`W0002` points out a part of the project that rHarbour does not support and leaves out, `W0003` a public function defined in two modules (the first one applies), `W0004` functions that the program calls and nobody defines, each with the first place and the number of calls. The EXE is created even so, such a call ends with "Undefined function" at run time; names in macros and in `Do( cName )` cannot be checked. `E0007` is an error in the project, `E0008` means that the program from `-run` cannot be started, `E0009` that the function from `-main=` is missing. Compile errors of all sources are printed at once.

### Several modules in one program

- `STATIC` functions are visible only to their own module and are not available from a macro either, the same as in xHarbour. Earlier, `STATIC` functions of the main module were visible from everywhere.
- A public function of the program takes precedence over a built-in function of the same name, no matter which module it is in. Earlier this applied only to the main module.
- The program starts with the function `MAIN` of any module; without it, with the first function of the main module.

### Differences from hbmk2

- Without `-o` the output is created in the project folder, `hbmk2` puts it in the current folder.
- A filter also applies to references to `.hbp` and `.hbm`.
- Missing: C sources and object files, resources and an icon (`.rc`, `-icon=`), `.po` translations, plugin modules, `-instfile=`/`-instpath=`, `-tshead=`/`-vcshead=`, `-hbdyn`, `-clean`, a command in backquotes, the compiler modes `-a`, `-k`, `-u`, `-v`, `-z`.
- There is no incremental build (`-inc`): 200 modules with 300 thousand lines were built in about 2 seconds on the test computer.

## Program arguments

The command-line arguments are passed to the first function of the program (`PROCEDURE Main( cFirst, cSecond )`) as strings. Arguments starting with `//` are runtime switches and are not passed to `Main()`, the same as in xHarbour (`source/vm/cmdarg.c`, program start in `source/vm/hvm.c`). A switch can also be given in the environment variable `HARBOUR` or `CLIPPER`.

```text
stock.exe //GT:CGI            terminal driver (CGI, DUMP, WIN or TRM)
rharbour run program.prg -- first second    with `run`, arguments follow `--`
```

| Function | Result | Origin |
| --- | --- | --- |
| `hb_argc()` | number of arguments including switches | xHarbour |
| `hb_argv( n )` | argument `n`; 0 is the program as it was started | xHarbour |
| `hb_argcheck( c )`, `hb_argstring( c )` | whether the switch `//c` was given, and its value (`NIL` if it was not) | xHarbour |
| `hb_DirBase()` | the program folder with a separator at the end; with `run`, the folder of the source or `.rbc` | Harbour |
| `hb_ProgName()` | full path of the program | Harbour |
| `ExeName()`, `DosParam()` | path of the program; all arguments in one string | CT |

Program data belong to the program folder, not to the current folder: `USE ( hb_DirBase() + "goods" )`. `__FILE__` is not suitable for this, it is the source name at compile time.

On Windows, arguments are converted to the code page of the program. Arguments for `Main()` are converted before it starts, that is, according to `--codepage`; if the program sets the code page only in `Main()` with `hb_SetCodepage()`, only `hb_argv()` reads accented characters in arguments correctly.

## An error when started from Explorer

If a program on Windows ends with a run-time error and the console window belongs only to it (started with a double click), it waits for a key before closing the window, so that the message can be read.

## File format

Attached data lie after the copy of the runtime: the start function, the terminal driver, the number of the program's own modules, the number of all modules, the modules in `.rbc` format (main, other modules, PRG library) and a footer with the data length, the mark `RHBEXE` and a version. It is described in `crates/rharbour-cli/src/exe.rs`. Damaged data report error `E0006`. A `.rbl` library contains modules in the same form with the header `RHBLIB`; after a change of the `.rbc` version it has to be built again.

An EXE can be signed (`signtool`): the signature is added after the data and the runtime finds the data before it. If `rharbour.exe` itself is signed, `build` does not carry its signature over to the new file. Signing with the real tool has not been tried yet; a unit test on an artificial file guards it.

## Limitations

- The EXE has neither its own icon nor version information (file properties in Windows).
- The program is always a console program; the option `-gui` in a project only prints a warning.
- Additional modules must be `.prg` sources, not `.rbc`.
