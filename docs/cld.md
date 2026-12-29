# The terminal debugger (CLD)

A full-screen debugger directly in the terminal, like `CLD` in Clipper and the debugger linked with the `-b` option in xHarbour. It does not need an editor and also works in a finished EXE at a customer's site. Debugging in VS Code is described in [debugging.md](debugging.md); both share the same core.

## Starting it

```text
rharbour cld program.prg                      stops on the first line
rharbour cld samples\stock.hbp                the same for a project
rharbour run -b program.prg                   runs until something stops it
rharbour build -b program.prg                 an EXE with the debugger
```

- `rharbour cld` accepts the same options as `rharbour run`; program arguments go after `--`.
- A program with the `-b` option runs normally and the debugger opens at `AltD()`, after Alt+D, at a breakpoint from `init.cld` and at an unhandled error. If it should stop right at the start, turn on `Options NoRunAtStartup` (in the Options menu switch off Run at startup and save the settings).
- In an `.hbp` project the debugger is turned on with a line `-b`; `-b-` turns it off.
- Alt+D works while the program waits for a key (`READ`, `Inkey()`, `MemoEdit()`), unless the program turned it off for that part with `AltD( 0 )`.
- The debugger needs a real screen. A program with `-b` also runs without one (redirected output, `--gt CGI`), only without the debugger.
- Sources in CP852 need `--source-codepage CS852`; an EXE remembers the code page.
- An EXE with `-b` contains the names of variables and the paths of the sources, not their text. A source is looked for where it was compiled, then by name in the current folder, next to the EXE, in the path from Options/Path for files and in the environment variable `HB_DBG_PATH`. Without the source the debugger works, it just does not show the program text.
- Build a program for delivery without `-b`, it runs faster.

## Keys

| Key | What it does |
| --- | --- |
| F1 | help |
| F2 | zooms the window to the whole screen and back |
| F3 | repeats the last command |
| F4 | the program screen |
| F5 | lets the program run on |
| Ctrl+F5 | to the start of the next called function |
| F6 | work areas (tables) |
| F7 | to the line with the cursor |
| F8 | step, also into functions |
| F9 | breakpoint on the line with the cursor |
| F10 | step over called functions |
| Tab, Shift+Tab | next and previous window |
| Alt+letter | menu |
| Alt+U, Alt+D | larger and smaller Command window |
| Alt+X | ends the program |

Typed characters always go to the command line, whichever window is active, and Enter executes the command. The mouse can select windows, lines, menus and the keys on the bottom bar; a double click sets a breakpoint or opens a value. Some terminals keep some F-keys or Alt for themselves (Windows Terminal, for example, Alt+Enter and F11); you will then find the same thing in the menu or as a command.

## Windows

- **Code**: the source, with the line to be executed next and the breakpoints in colour.
- **Monitor**: variables by kind (the Monitor menu). Enter opens an array, hash or object, and lets you change any other value.
- **Watch**: watched expressions (`wp`) and expressions whose change stops the program (`tp`). Enter edits the expression, Ctrl+Enter shows the value, Del deletes the expression.
- **Calls**: the call stack (View/CallStack). Selecting a call switches both the source and the variables.
- **Command**: commands and replies.

## Commands

A command can be shortened to the beginning of the word; the first one in this order applies (`G` is `GO`, `S` is `SPEED`).

| Command | Meaning |
| --- | --- |
| `? expression`, `?? expression` | prints the value, opens it in a window; `? n := 5` changes a variable |
| `ANIMATE`, `SPEED n` | steps on its own, pause in tenths of a second; any key stops it |
| `BP`, `BP line [file]`, `BP function` | sets or removes a breakpoint |
| `CALLSTACK [ON\|OFF]` | the Calls window |
| `DOS [command]` | the system command line |
| `FIND text`, `NEXT`, `PREV`, `GOTO line` | searching and moving in the source |
| `GO`, `STEP`, `QUIT`, `RESUME` | continue, step, end the program, back to the current line |
| `HELP` | help |
| `INPUT file` | executes commands from a file |
| `MONITOR LOCAL\|PRIVATE\|PUBLIC\|STATIC\|ALL\|SORT` | what the Monitor window shows |
| `NUM [ON\|OFF]` | line numbers |
| `OPTIONS COLORS {…}\|MONO\|NORUNATSTARTUP\|PATH path\|TAB n` | settings |
| `OUTPUT` | the program screen |
| `TP expression`, `WP expression` | stop on a change, watch |
| `VIEW CALLSTACK\|SETS\|WORKAREAS\|file` | windows and another source |
| `WINDOW NEXT\|PREV\|MOVE r c\|SIZE r c\|ZOOM\|TILE` | windows |
| `DELETE ALL [BP\|WP\|TP]`, `DELETE BP\|WP\|TP number`, `LIST BP\|WP\|TP` | deleting and lists |
| `FILE …`, `LOCATE …`, `POINT …`, `RUN …` | items of the menus of the same name |

## The init.cld settings

Options/Save Settings saves colours, windows, breakpoints and watched expressions to the file `init.cld` in the current folder. It is loaded automatically when a program with the debugger starts. It is a text file with commands; the format is the same as in xHarbour. Lines starting with `*` or `//` are comments.

```text
Options Path D:\sources;D:\sources\lib
Options NoRunAtStartup
Monitor Local
BP 120 stock.prg
TP nTotal
```

## Differences from xHarbour

- An unhandled run-time error opens the debugger at the place of the error, so the variables can be examined. In xHarbour the program ends.
- Alt+D while waiting for a key stops at once, in xHarbour only on the next line of the program.
- The debugger has its own screen and does not touch the program settings (`SetColor()`, `SET KEY`, a `READ` in progress).
- Numbers are printed without leading spaces.
- `TP` does not stop because of an expression that cannot be evaluated in the called function.
- Additional features: the commands `DELETE`, `LIST`, `FILE`, `LOCATE`, `POINT` and `RUN`, a list of breakpoints, moving, sizing and zooming windows, changing table field values in the WorkAreas window and saving `WP` and `TP` to `init.cld`.
- rHarbour has no `GLOBAL` variables, so they are missing from the Monitor menu as well.
- Exchange Screens, swap on Input, Menu Bar and Iconize are in the menu but do nothing, as in xHarbour.
- Preprocessed Code shows the `.ppo` file next to the source if it exists. rHarbour does not create it itself (`rharbour pp` has different line numbering).
- `#define` constants cannot be used on the command line and in expressions.

## How it works

The `-b` option adds debug information to the bytecode (`DebugInfo`, `.rbc` since version 10). The debugger is part of the runtime and is written in Rust, not in PRG. Because of that, debugging does not change the state of the program. While stopped, it takes the device (terminal) from the program screen and then returns it, `Gt::take_device` in `rharbour-runtime/src/gt/mod.rs`.

| Part | Place |
| --- | --- |
| stopping, windows, commands | `crates/rharbour-cld` |
| stepping, variables, expressions (shared with VS Code) | `rharbour-vm/src/debug.rs` |
| tests of screens and keys | `crates/rharbour-cld/tests` |
