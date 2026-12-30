# rHarbour documentation

`docs/` is the only place for project documentation. The documentation, the code and the comments in the code are written in English.

The same documents together with a list of all commands, functions and classes and with a search are in the HTML help. It is a part of every package; from the sources it is made by `rharbour run tools/help/help.hbp` in the root of the repository, then open `help/index.html`.

| Document | Contents |
| --- | --- |
| [getting-started.md](getting-started.md) | Installation, the first program, a table, a form, a project. |
| [command-line.md](command-line.md) | All commands and options of `rharbour`. |
| [language.md](language.md) | Overview of the language: values, statements, functions, classes. |
| [support.md](support.md) | What works and what is missing for programs from Clipper, Harbour and xHarbour. |
| [changes.md](changes.md) | What is new in each version. |
| [architecture/overview.md](architecture/overview.md) | Vision and long-term architecture of the platform (language, runtime, GUI, framework). |
| [architecture/core.md](architecture/core.md) | Design of the new core: values, memory, variables, compilation pipeline, bytecode, VM, crates. |
| [roadmap.md](roadmap.md) | Milestones M0–M9 and what they deliver. |
| [compatibility.md](compatibility.md) | How compatibility with xHarbour is verified, and the status of individual features. |
| [preprocessor.md](preprocessor.md) | Preprocessor: directives, `#command`/`#translate`, markers, `std.ch`, `-I`/`-D`. |
| [errors-and-macros.md](errors-and-macros.md) | Error system (`Error`, `ErrorBlock()`, SEQUENCE, TRY/CATCH/FINALLY) and macros `&`, `Type()`. |
| [rtl.md](rtl.md) | Runtime library M6: functions, numeric arguments, dates, hashes, files, verification with hbtest, differences. |
| [terminal.md](terminal.md) | Terminal M8: screen, drivers CGI/DUMP/TRM/WIN, `@ SAY`, colours, `Inkey()`, `KEYBOARD`, console SETs. |
| [classes.md](classes.md) | Classes M9: class engine, `hbclass.ch`, the `HBClass`/`HBObject` library, differences. |
| [rdd.md](rdd.md) | Databases M7: RDD, work areas, aliases, `FIELD`, the DBF format, errors, differences. |
| [pscript.md](pscript.md) | Printing with the `PS*` functions (a PageScript 32 replacement): devices, PDF, units, differences. |
| [modules.md](modules.md) | Modules loaded at run time: `.hrb` files, `hb_hrbLoad()`, `hb_compileFromBuf()`. |
| [zip.md](zip.md) | ZIP archives: `hb_ZipFile()`, `hb_UnzipFile()`, `hb_zip*()`, `hb_unzip*()`, passwords, differences. |
| [threads.md](threads.md) | Threads, mutexes, messages between threads, tables in threads. |
| [network.md](network.md) | `hb_inet*` sockets, TLS encryption and the TIP library (mail, HTTP, FTP). |
| [dll-ole.md](dll-ole.md) | Calling functions in DLL and `.so` libraries, OLE (Excel, Word, ADO), `FOR EACH` over objects, differences. |
| [code-pages.md](code-pages.md) | Code pages: byte strings, `--codepage`, functions, deviations in xHarbour data. |
| [languages.md](languages.md) | Languages of `hb_langSelect()`: names of days and months, messages, errors. |
| [building.md](building.md) | `rharbour build`: a program as a single EXE, `.hbp` projects, `.rbl` libraries, program arguments, `hb_DirBase()`, file format. |
| [editor.md](editor.md) | Writing in VS Code: completion, errors while typing, go to definition, `rharbour lsp` settings. |
| [vscode.md](vscode.md) | Setting up VS Code: developing rHarbour and, separately, PRG applications; tasks, encoding. |
| [debugging.md](debugging.md) | Debugging in VS Code: setup, breakpoints, expressions, `rharbour dap` parameters. |
| [cld.md](cld.md) | A terminal debugger like CLD: `rharbour cld`, the `-b` option, keys, commands, `init.cld`, differences. |
| [dbu.md](dbu.md) | DBU, a table manager written in PRG: starting it, features, keys, backups, sources. |
| [rtab.md](rtab.md) | rTab, a manager for several tables: relations, columns, `.rtv` views, batches, printing, exports, messages and the error log. |
| [smt2fpt.md](smt2fpt.md) | Converting tables with SMT memos (SIXNSX, SIXCDX) to FPT. |
| [improvements.md](improvements.md) | Possible improvements: where rHarbour still copies awkward behaviour for compatibility, and ideas for later. |
| [development.md](development.md) | Conventions, tests, Git and work with the references. |
| [license.md](license.md) | License: GPL version 2 or later with the rHarbour exception, adopted parts, libraries used. |
