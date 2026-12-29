# Setting up VS Code

There are two separate VS Code setups. Each is opened on its own and can run in its own window.

| | Developing rHarbour | PRG applications |
| --- | --- | --- |
| Opening | **File > Open Folder...**, the rHarbour folder | **File > Open Workspace from File...**, the `.code-workspace` file in the application folder |
| Settings | `.vscode\` (in Git) | inside the `.code-workspace` file |
| Language | Rust, PRG tests and samples | PRG |
| Encoding | UTF-8 | according to the sources, for example CP852 |
| Line endings of new files | LF | CRLF |
| Indentation | according to the file | 3 spaces, tab displayed as 4 |
| Ctrl+Shift+B | `cargo build` | `rharbour build project.hbp` |

## First time

1. Enable the rHarbour extension as described in [editor.md](editor.md) (steps 1 and 2). In the rHarbour folder the path `rharbour.path` is already set to `bin\rharbour.exe`.
2. Open the rHarbour folder. VS Code offers the recommended extensions (rust-analyzer, C/C++ for debugging Rust, TOML).
3. Run the task **Terminal > Run Task... > rHarbour: prepare for the editor**. It makes a release build and copies it to `bin\rharbour.exe`. The editor uses this copy in both windows, so `cargo build` is never blocked. `build.cmd` in the project root does the same from the command line; `cargo build --release` alone copies nothing to `bin\`.
4. In the window where you work with PRG, run **Developer: Reload Window**.

Repeat steps 3 and 4 whenever the editor should start using a new build of rHarbour. The windows do not have to be closed for that.

If a PRG file is shown as UTF-8 and **rHarbour** is missing from the status bar at the bottom, the window is probably in **Restricted Mode**. Click it, choose **Trust** and run **Developer: Reload Window**. In restricted mode the extension does not start, so the configured encoding does not apply either.

## Developing rHarbour

Tasks (**Terminal > Run Task...**): build, tests, clippy, release build, prepare for the editor.

Debugging (**Run and Debug**): the open PRG, the `stock` sample, or rHarbour itself in Rust running the open PRG.

- Formatting Rust on save is off, because the code is not formatted with `rustfmt`.
- Search leaves out `target` and `references\xharbour`.
- The files `samples\stock.prg` and `tests\golden\cp852c.prg` are in CP852. Before editing them, reopen them with **Reopen with Encoding > CP 852** in the status bar.

## PRG applications

The settings belong in the application folder; nothing of them is in rHarbour. One file, `application.code-workspace`, is enough. An example for sources in CP852:

```json
{
  "folders": [{ "path": "." }],
  "settings": {
    "rharbour.path": "C:\\rHarbour\\bin\\rharbour.exe",
    "[rharbour]": {
      "files.encoding": "cp852",
      "files.eol": "\r\n",
      "editor.insertSpaces": true,
      "editor.tabSize": 3
    }
  },
  "tasks": {
    "version": "2.0.0",
    "tasks": [
      {
        "label": "build",
        "type": "process",
        "command": "C:\\rHarbour\\bin\\rharbour.exe",
        "args": ["build", "project.hbp"],
        "options": { "cwd": "${workspaceFolder}" },
        "group": { "kind": "build", "isDefault": true },
        "problemMatcher": []
      }
    ]
  }
}
```

The code page of the sources is also written in the project, with the line `-3rd=rharbour_source_codepage=CS852` in the `.hbp` (see [building.md](building.md)). If an application has several projects, the folder with the project for rHarbour must come first in the `folders` list; the editor treats the sources according to it.

### Encoding

- Set CP852 only for PRG and `.ch` (`[rharbour]`), not globally. A global setting would break search (Ctrl+Shift+F).
- Search in a folder finds text without accented characters. It finds words with accented characters only in open files; for the others there is the script `tools\editors\search.ps1 -Folder folder -Text text`.
- Saving does not change spaces at the ends of lines or the end of the file; only the edited places change.
