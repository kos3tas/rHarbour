# Writing programs in the editor

`rharbour lsp` is a language server: the editor asks it about the meaning of the source text through the [Language Server Protocol](https://microsoft.github.io/language-server-protocol/). This guide is for VS Code. Debugging is described in [debugging.md](debugging.md).

It offers:

- **compiler errors and warnings** while you type, without saving the file,
- **a warning about an unknown function** (W0004), that is, a typo that would otherwise show up only at run time,
- **completion** of program and built-in functions, variables, `#define` constants, commands including your own from `#command`, fields after an alias, methods and variables of an object after a colon, and files in `#include`,
- **function parameters** while you type a call, and a **description** under the mouse; for your own functions it shows the comment above them,
- **go to definition** of a function, method, class, variable, constant, command and included file,
- **finding all uses** and highlighting the same name in a file,
- **the file outline** and searching for a function in the whole project.

## Enabling it in VS Code

1. Build rHarbour: in the folder `source\rharbour`, run `cargo build --release`.
2. In VS Code press Ctrl+Shift+P, type `Install Extension from Location` and run **Developer: Install Extension from Location...**. Choose the folder `tools\editors\vscode` of this project. The extension is used directly from there, so nothing is copied.
3. Open the settings (Ctrl+,), find `rharbour.path` and enter the full path without quotes, for example
   `C:\rHarbour\source\rharbour\target\release\rharbour.exe`. If `rharbour` is on the `PATH`, this is not needed.
4. With **File | Open Folder...** open the folder with your program, and a `.prg` file in it. The server starts by itself.

The same extension also provides colours and [debugging](debugging.md). After a change of settings the server restarts by itself. After a change of the extension itself, run **Developer: Reload Window**.

If you want a `.vsix` package, for example for another computer, create it in the folder `tools\editors\vscode` with `npx @vscode/vsce package` and install it with **Extensions: Install from VSIX...**.

### Usage

| What | How (default keys on Windows) |
| --- | --- |
| completion | by itself while typing, or Ctrl+Space |
| function parameters | by themselves after the parenthesis, or Ctrl+Shift+Space |
| function description | mouse over the name |
| go to definition | F12, or Ctrl+click; back with Alt+Left |
| all uses | Shift+F12 |
| file outline | Ctrl+Shift+O |
| find a function in the project | Ctrl+T |
| list of errors | Ctrl+Shift+M |

If the server does not respond, its messages are in the **Output** window, item **rHarbour**.

## Projects and single files

The server goes through the open folder and its subfolders (except `target`, `node_modules` and folders starting with a dot).

- **A file from an `.hbp` project** is checked with the paths, definitions and code page of the project, the same as in `rharbour build`. Functions are looked up in the project files and its libraries.
- **Other files** follow the editor settings. Everything in the same folder and below it is taken as one program.

Settings for files outside a project:

| Setting | Meaning |
| --- | --- |
| `rharbour.includePaths` | folders for `#include`, relative to the open folder, for example `["include"]` |
| `rharbour.defines` | preprocessor definitions, for example `["TEST", "VERSION=2"]` |
| `rharbour.sourceCodepage` | code page of the sources, for example `CS852`; empty means UTF-8 |
| `rharbour.unknownFunctions` | `false` turns off the warning about unknown functions, also in projects |

For sources in CP852 the encoding must also be set in the editor, and only for PRG:

```json
"[rharbour]": { "files.encoding": "cp852" }
```

Do not set the global `files.encoding` to `cp852`. Search in a folder (Ctrl+Shift+F) would take it over as well, does not know CP852 and ends with the error `Unknown encoding: cp852`. A complete setup for a whole application is described in [vscode.md](vscode.md).

## Details

- **An error in an included file** is shown on the `#include` line that reads it, with a link to the actual place. The `.ch` file itself is not compiled, because it makes no sense without a program.
- **An unknown function** is only a warning and only in the editor; `rharbour run` and `build` do not change. Calls through a macro and `Do( cName )` are not checked.
- **Methods after a colon**: the server guesses the class of a variable from assignments (`o := TBrowse():New()`, `o := CreateList()`). If it cannot tell, it offers the methods of all classes in the program.
- **Fields after an alias** are offered according to what is already in the program (`customer->name`). Table structures are not read.
- **Definitions of built-in functions** have no place to go to; only their description is shown.
- **A new build of rHarbour**: Windows does not allow `rharbour.exe` to be overwritten while the language server runs from it. That is why the setup in [vscode.md](vscode.md) uses a copy in the `bin` folder for the editor.
