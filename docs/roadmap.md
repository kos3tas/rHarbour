# Roadmap

Milestones of the new core. This is not a time commitment; a milestone is closed when its golden tests pass on both Windows and Linux. Details are in [architecture/core.md](architecture/core.md).

| Milestone | Contents | Status |
| --- | --- | --- |
| M0 Foundations | Git, archiving the original code, `docs/`, xHarbour references, workspace, diagnostics, golden test harness, CI | done |
| M1 Hello world done right | source, lexer, parser with AST and spans, semantics of locals, IR, bytecode, VM, `QOut()`; `FUNCTION/PROCEDURE`, `LOCAL`, expressions, `IF`, `DO WHILE`, `FOR`, `RETURN` | done (to be reviewed) |
| M2 Values and memory | value model, heap with GC, arrays, byte strings with a code page, numbers with a width, `Str()` | done (to be reviewed) |
| M3 Variables and code blocks | `STATIC`, `PRIVATE/PUBLIC`, `MEMVAR`, `PARAMETERS`, code blocks, passing by reference, `Eval()`, `AEval()`, `AScan()`, `ASort()`, `PCount()`, `ProcName()`, `ProcLine()` | done (to be reviewed) |
| M4 Preprocessor | `#define`, `#include`, `#if`, `#command/#translate`, `std.ch` | done (to be reviewed) |
| M5 Errors and macros | `Error`, `ErrorBlock()`, `BEGIN SEQUENCE`, `TRY/CATCH/FINALLY`, `Break()`, `Throw()`, `&`, `Type()`, `QUIT`; described in [errors-and-macros.md](errors-and-macros.md) | done (to be reviewed) |
| M6 RTL | strings, numbers, date and time, arrays, hashes, files; described in [rtl.md](rtl.md) | done: strings, numbers, date and time (type `T`), `Transform()`, arrays, hashes, files, `FOR EACH` |
| M7 Databases | RDD, DBF with memos, locking, NTX, CDX; described in [rdd.md](rdd.md) | M7a done: work areas, aliases, `FIELD`, DBF, commands `USE`/`REPLACE`/`LOCATE`…; M7b done: DBT and FPT memos; M7c done: locking through the OS; M7d1 done: NTX indexes (`INDEX ON`, `SET INDEX/ORDER`, `SEEK`, key maintenance, `REINDEX`); M7d2 done: several tags in a file (CTX), scopes, `OrdKeyGoto`/`OrdKeyRelPos`/`OrdWildSeek`, custom and temporary indexes, `DbOrderInfo`; M7e1 done: CDX indexes (file, `INDEX ON`, `SEEK`, key maintenance, structural index on `USE`, `SET AUTOPEN/AUTORDER`); M7e2 done: the rest of `Ord*` for CDX (user uniqueness, counts and positions with a filter, `DbOrderInfo`) |
| M8 Terminal | `SetPos`, `@ SAY/GET`, `READ`, `Inkey`, colours, `AChoice`; described in [terminal.md](terminal.md) | M8a done: terminal core, drivers CGI/DUMP/TRM/WIN, `?`, `@ SAY`, `Scroll()`, `DispBox()`, `SaveScreen()`, colours, cursor, `Inkey()`, `KEYBOARD`, `ACCEPT`/`INPUT`, console SETs; M8b done: `SET KEY`, `WAIT`, `MENU TO`, `AChoice()`, `Alert()`, `Inkey()` blocks, Alt+C; M8c1 done: class `Get`; M8c2 done: `@ GET`, `READ`, `ReadModal()`, return register; M8d1 done: `TBrowse`, `TBColumn`, `TBrowseDB()`; M8d2 done: `Browse()`, `DbEdit()`; M8d3 done: mouse, `HitTest()`; M8e1 done: CT windows; M8e2 done: `Alert()` in a CT window; M8d4 done: mouse in `MENU TO`, `AChoice()` and READ; M8c3a done: `CHECKBOX`, `PUSHBUTTON`, `RADIOGROUP`, `ScrollBar`; M8c3b done: `LISTBOX`, `@ GET TBROWSE`; M8c3c done: menus `TopBarMenu`, `PopUpMenu`, `MenuModal()`, `READ MENU` |
| M9 Objects | class engine, `CLASS` through `hbclass.ch`; described in [classes.md](classes.md) | M9a done: class engine in the VM, PRG library `HBClass`/`HBObject`, `hbclass.ch`, `::`, `@Function()`, objects as arrays; M9b done: scopes, `DESTRUCTOR`, operators, constructor `Class( args )`, `...`, further `__obj*`; then M8c `GET`/`READ` |

## Functions and libraries for older applications

What larger Clipper and Harbour applications need, in the order in which it was added:

| Part | Contents | Status |
| --- | --- | --- |
| L1 Compilation | sources in CP852 (`--source-codepage`), `DO CASE`, shortened keywords, Harbour code pages with Clipper collation (`CS852C`), `SWITCH` | L1a done; `SWITCH` done |
| | 10-character function names of Clipper (`DbSelectAr`), language module CS (`HB_LangSelect`), Harbour functions `hb_*` | |
| L2 SIx | built-in `hbsix.ch` (`INDEX ON … OPTION … STEP`, `PASSWORD`), functions `Sx_*`, SIx encryption and compression | functions `Sx_*` and compression (L5), encryption (L9, `USE … PASSWORD`) |
| L3 CT without windows | dates, strings, `Crypt`, `IsBit`, files and disk | |
| M8 + M9 | terminal, CT windows, TBrowse, Get, `READ`, `AChoice`, `MENU TO`, `MemoEdit`, `Alert` | `MemoEdit()` and memos in `Browse()` done (without selection, clipboard and Ctrl+B) |
| L4 Printing | `SET PRINTER/DEVICE`, PageScript32 (our own replacement, [pscript.md](pscript.md)) | part 1, part 2 (images, codes), part 3 (print dialog, PDF encryption) |
| L5 Networking | hbtip and SSL (SMTP, POP, HTTP, FTP), Windows functions, serial port `COM_*` | serial port `COM_*` (L7); sockets `hb_inet*`, TLS and TIP (L8, [network.md](network.md)) |
| L6 XML | XML and electronic signatures on top of L5 (HTTPS) | |
| L10 Clipper | commands and functions of Clipper 5 that were missing: `SET DEFAULT/PATH`, `SAVE/RESTORE`, `RELEASE`, `TEXT`, files, `LIST`, `REPORT/LABEL FORM`, `DO … WITH`; described in [rtl.md](rtl.md) | done |
| L11 Harbour | common functions of the Harbour and xHarbour core: regular expressions, JSON, date and time, UTF-8, serialisation, paths and folders, INI, compression, `hb_StrFormat()`, `HB_ExecFromArray()`; described in [rtl.md](rtl.md) | done |
| L12 CT | the rest of the Clipper Tools library: strings, mathematics and finance, screen, keyboard, GET, files, network, headers `ct*.ch`; described in [rtl.md](rtl.md) | done |
| L13 the rest | functions of Clipper 5.3, the rest of `Sx_*`, `hb_com*`, `hb_process*`, `hb_key*`, `hb_SetKey()`, ciphers, `hb_dbExists()`, short function names; described in [rtl.md](rtl.md) | done |
| L14 DLL and OLE | calling library functions (`hb_DynCall()`, `DllCall()`, `hbdll.ch`), OLE (`win_oleCreateObject()`, `CreateObject()`), `FOR EACH` over objects; described in [dll-ole.md](dll-ole.md) | done |
| L15 Nanforum | the whole `FT_*` library (dates, arrays, texts, text files, screen, menus, viewers, mouse, calculator) except functions for DOS and Novell, header `ftmenuto.ch`; described in [rtl.md](rtl.md) | to be reviewed |
| L16 xhb | the `xhb` library as real functions: values and texts, log, background tasks, streams, `HBTable` tables, HTML and CGI, registry, printers, clipboard, `Inet*`, headers `html.ch`, `hblog.ch`, `ttable.ch` and others; without XML; described in [rtl.md](rtl.md) | to be reviewed |

After M9 come the native backend, GUI, MVC and web according to [architecture/overview.md](architecture/overview.md).

## Further plan (after CT windows)

The nearest step is to finish M8: CT windows (M8e1 and M8e2 done) and the mouse in `AChoice()`, `MENU TO` and GET (M8d4).

| Part | Contents | Status |
| --- | --- | --- |
| N1 Build | `rharbour build`: a single executable (runtime + bytecode); later native compilation (Cranelift or LLVM); described in [building.md](building.md) | EXE done; native compilation later |
| N2 Projects | a manager of `.hbp` projects like hbmk2 (list of sources, options, libraries, dependencies); described in [building.md](building.md) | done (to be reviewed) |
| N3 DBU | a table manager written in PRG (like DBU/DBX): browsing and editing, structure, indexes and tags, filters, `PACK`/`ZAP`, CSV/SDF import and export, code page conversion; described in [dbu.md](dbu.md) | done |
| N3a Relations | `SET RELATION` and the functions `Db*Relation()`; described in [rdd.md](rdd.md) | done |
| N3b rTab | a successor of DBU in the terminal; part 1: several tables on the screen, relations, columns, views, error descriptions and the log; part 2: undoing changes, duplicates, statistics, command line, batches; part 3: printing and exports; described in [rtab.md](rtab.md) | parts 1 and 2 done, part 3 to be reviewed |
| N4 Debugger | `rharbour dap`, the DAP protocol for VS Code (breakpoints, stepping, variables, stack, expressions); described in [debugging.md](debugging.md); a terminal debugger like CLD (`rharbour cld`, option `-b` also for an EXE), described in [cld.md](cld.md) | done |
| N5 Editor | TextMate grammar for PRG and `.ch`, language server `rharbour lsp` (completion, go to definition, compile errors, function parameters and descriptions) for VS Code; described in [editor.md](editor.md) | done |
| N6 Tools | linter, formatter of PRG sources, profiler | |
| N7 First public version | the list of [what is supported](support.md), HTML help, packages for Windows and Linux; the syntax that was missing for programs of Clipper, Harbour and xHarbour (`INIT`/`EXIT PROCEDURE`, `WITH OBJECT`, `AS` types, `...`, code blocks with statements, `GLOBAL` and others in [support.md](support.md)) | done, to be reviewed |

Long-term ideas (in no particular order):

- A graphical form of the table manager [rTab](rtab.md), once there is a GUI.
- A network terminal: a GT NET driver and a Windows client, file transfer and printing on the client side.
- A thin client for Android and iOS.
- Point of sale and restaurants: offline mode, peripherals (receipt printer, cash drawer, scale, scanner), touch forms.
- A graphical window as a GT (our own window instead of the console) and a web terminal in the browser.
- SQL RDD (access to SQL databases through commands and Db* functions).
- XML and electronic signatures (see L5 and L6).
- Printing to PDF.
- AES encryption of [ZIP archives](zip.md): opening archives with a password made by 7-Zip and WinZip, and making archives whose password really protects the data (the old ZIP password is weak).
