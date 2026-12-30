# Debugging programs in the editor

`rharbour dap` is a debugger that talks to the editor through the [Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/). This guide is for VS Code. Completion and errors while typing are described in [editor.md](editor.md). Debugging without an editor, directly in the terminal or in a finished EXE, is described in [cld.md](cld.md).

It offers:

- breakpoints on a line and on a function name, with a condition, with a hit count and with printing a message instead of stopping,
- step over, into and out, pausing a running program,
- the call stack including code blocks and methods (`PERSON:GREET`),
- `LOCAL`, `STATIC`, `PRIVATE` and `PUBLIC` variables, fields of the current table and the list of work areas; arrays, hashes and objects can be expanded and values changed,
- evaluation of any expression including function calls,
- stopping at a run-time error before the program ends.

## Debugging in VS Code

Set up the rHarbour extension and the path `rharbour.path` as described in [editor.md](editor.md).

1. Open the folder with your program, and a `.prg` file in it.
2. Click to the left of a line number to add a breakpoint (or press F9).
3. Press F5. If VS Code asks for a debugger, choose **rHarbour**. The file open in the editor is started.
4. The program runs in the VS Code terminal and stops at the breakpoint. Variables, the stack and watched expressions are in the **Run and Debug** panel (Ctrl+Shift+D); expressions can also be typed in the **Debug Console**.

| Key | What it does |
| --- | --- |
| F5 | starts the program, or continues |
| F10 | step over |
| F11, Shift+F11 | step into, step out |
| F6 | pauses the running program |
| Shift+F5 | ends debugging |

A program made of several files, arguments or a separate console window need a `launch.json` file: in the **Run and Debug** panel click **create a launch.json file** and choose **rHarbour**.

## Launch parameters

They are written in the file `.vscode\launch.json`, in the `configurations` array.

```json
{
  "type": "rharbour",
  "request": "launch",
  "name": "Stock",
  "program": "${workspaceFolder}/samples/stock.prg",
  "args": ["argument"],
  "sourceCodepage": "CS852",
  "console": "integratedTerminal"
}
```

| Parameter | Meaning |
| --- | --- |
| `program` | a `.prg` file or an `.hbp` project (required) |
| `args` | arguments for `Main()` |
| `console` | `integratedTerminal` (default), `externalTerminal`, `internalConsole` |
| `cwd` | working folder; the default is the folder of the program |
| `env` | environment variables |
| `stopOnEntry` | `true` stops on the first line |
| `codepage`, `sourceCodepage`, `gt` | the same as the options `--codepage`, `--source-codepage` and `--gt` of `rharbour run` |
| `options` | further options of `rharbour run`, for example `["-I", "include", "-D", "TEST"]` |

Sources in CP852 need `sourceCodepage`, otherwise accented texts are printed wrongly. The encoding for displaying the file is set separately in the editor (`files.encoding` for `[rharbour]`, see [editor.md](editor.md)).

## Details

- **Expressions** are evaluated in the context of the selected function on the stack. They see its local and static variables, and a change (`n := 5`) takes effect in the program. A function call in the expression window is really executed, including writes to a table. The preview under the mouse therefore calls neither functions nor methods.
- **A breakpoint condition** must return a logical value, otherwise the program stops and the debugger says why.
- **Hit count**: `5` stops on the fifth hit; `>= 5`, `> 5`, `< 5`, `== 5` and `% 5` (every fifth) also work.
- **Printing instead of stopping** (logpoint): text with expressions in braces, for example `i={i} total={Str( n, 8, 2 )}`.
- **A breakpoint on a line without a statement** (an empty line, a comment, `NEXT`) moves to the next statement.
- **Run-time errors**: by default the program stops at an error that would end it. The option "All runtime errors" also stops at errors that the program handles itself (`TRY`, `BEGIN SEQUENCE`).
- **Pausing** also works while the program waits for a key (`READ`, `Inkey()`, `MemoEdit()`). Library functions without a source file are then at the top of the stack. Your own code is below them.
- **Threads**: a breakpoint stops the whole program in the thread that reaches it, steps stay in that thread. The list of threads shows the calls and variables of each one.
- **`AltD()`** in the program stops on the next line. `AltD( 0 )` and `AltD( 1 )` turn this off and on. Alt+D has the same effect while the program waits for a key. Without a debugger `AltD()` does nothing, as in xHarbour without the debugger linked in.
- A change of the source takes effect only after a new start.
- While `rharbour.exe` is running from debugging, `cargo build` cannot overwrite it on Windows. End debugging first.

## Not available yet

- attaching VS Code to a running program or to a finished EXE (an EXE can be debugged with the [terminal debugger](cld.md)),
- `#define` constants in expressions,
- statements from included files (`#include`) belong to the line of the main file,
- stopping when a variable changes (in the terminal, the `TP` command).

## How it works

The editor starts `rharbour dap` and talks to it over standard input and output. It starts the program with `rharbour run` and the hidden option `--debug-connect`. The program connects back over TCP only to `127.0.0.1` and identifies itself with a random key. This way the program runs in a real terminal and debugger messages do not mix with its screen.

| Part | Place |
| --- | --- |
| debug information (variable names, files) | `rharbour-compiler`, `rharbour-bytecode` (`DebugInfo`) |
| stopping, variables, expressions | `rharbour-vm/src/debug.rs` |
| protocol, breakpoints, stepping | `rharbour-dap` |
| VS Code extension and grammar | `tools/editors/vscode` |
| tests | `rharbour-cli/tests/dap.rs` |
