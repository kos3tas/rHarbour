# What rHarbour supports

This page answers one question: will my Clipper, Harbour or xHarbour program work? It lists what is ready, what behaves differently and what is missing. Details of the behaviour are in the other pages, linked from the tables.

State of version `0.3.0`, 30 December 2026. What is new in it is in [What is new](changes.md).

## At a glance

| Coming from | What to expect |
| --- | --- |
| CA-Clipper 5.2, 5.3 | Commands, functions, `@ … GET`, `TBrowse`, `MemoEdit()`, NTX indexes, reports and labels work. The graphic mode of 5.3 is missing. Code written in C or assembler and `.obj`/`.lib` libraries cannot be linked. |
| xHarbour | The primary profile, behaviour is checked against its sources. Missing: XML and C code in PRG. |
| Harbour 3.2 | The common functions of the core are ready, 80 % by name. Missing: `hb_socket*()` and C code in PRG. |

A missing function is not an error: `rharbour build` lists it with the place where it is called and the editor underlines it (warning W0004), but the program ends with "Undefined function" only when it calls the function. Before moving an application, [try it](#how-to-find-out-quickly).

## Libraries

Public names in the original library that rHarbour knows. It says that the function exists, not that every detail of it is the same.

| Library | Available | Note |
| --- | --- | --- |
| xHarbour core | 751 of 763 (98 %) | without functions starting with `_`, code page and driver modules |
| Harbour core | 1027 of 1287 (80 %) | the rest is listed [below](#functions) |
| Clipper Tools (`hbct`) | 387 of 387 | complete, including windows; [details](rtl.md) |
| Nanforum (`hbnf`) | 195 of 216 | without DOS interrupts and Novell NetWare |
| xHarbour in Harbour (`xhb`) | 370 of 470 | without XML, C structures and Windows services |
| SIx Driver (`hbsix`) | `Sx_*` functions | orders, scopes, encryption, compression, triggers; the SMT memo is only [converted](smt2fpt.md) |
| Internet (`hbtip`) | clients SMTP, POP, HTTP, FTP with TLS | without the HTML parser and the CGI class of Harbour; [details](network.md) |
| ZIP archives (`hbziparc`, `hbmzip`; `hbzip` of xHarbour) | 41 of 41 | without AES encryption; [details](zip.md) |
| PageScript 32 | our own replacement | `PS*` functions, printer and PDF; [details](pscript.md) |
| Windows (`hbwin`) | OLE, raw printing, DLL calls | 27 of 421; `win_prn*`, `win_reg*` and `wapi_*` are missing, the registry is available under the names of xHarbour (`GetRegistry()`) |
| Xbase++ (`hbxpp`) | 12 of 48 | |
| Others | none | `hbcurl`, `hbssl`, `hbhpdf`, `hbmysql`, `hbpgsql`, `hbsqlit3`, `rddads`, `rddsql`, `hbmisc`, `gtwvg`, `gtqtc`, HMG and others |

## Language

| Ready | Page |
| --- | --- |
| `FUNCTION`, `PROCEDURE`, `LOCAL`, `STATIC`, `PRIVATE`, `PUBLIC`, `MEMVAR`, `FIELD`, `PARAMETERS`, passing by reference | [Language](language.md) |
| `IF`, `DO CASE`, `SWITCH` (also with strings), `DO WHILE`, `FOR`, `FOR EACH` | [Language](language.md) |
| `BEGIN SEQUENCE`, `TRY … CATCH … FINALLY`, `ErrorBlock()`, `ErrorSys()` | [Errors and macros](errors-and-macros.md) |
| code blocks, macros `&`, arrays, hashes, date with time | [Language](language.md) |
| `CLASS` with inheritance, access, `ACCESS`/`ASSIGN`, operators, destructors | [Classes](classes.md) |
| preprocessor with `#command`, `#translate`, `#define` | [Preprocessor](preprocessor.md) |
| abbreviated keywords, sources in national code pages | [Code pages](code-pages.md) |
| names of days and months, messages and errors in 39 languages: `hb_langSelect()` | [Languages of messages](languages.md) |
| modules loaded at run time (`.hrb`) and the compiler inside a program: `hb_hrbLoad()`, `hb_compileFromBuf()`; files made by Harbour itself cannot be loaded | [Modules](modules.md) |

### Syntax of Harbour and xHarbour

All of this works in one program, whichever compiler it comes from:

| Ready | Origin | Page |
| --- | --- | --- |
| `INIT PROCEDURE`, `EXIT PROCEDURE`, `ANNOUNCE` | Clipper 5 | [Language](language.md#start-and-end-of-a-program) |
| types in declarations: `LOCAL n AS NUMERIC`, `FUNCTION f( c AS CHARACTER )` | Harbour, xHarbour | [Language](language.md#variables) |
| `f( a, ... )`, `{ ... }`, `a[ ... ]`, `{\|a, ...\| … }` | Harbour | [Language](language.md#functions) |
| code blocks with statements | Harbour | [Language](language.md#code-blocks-and-macros) |
| `WITH OBJECT … END` | Harbour, xHarbour | [Language](language.md#classes) |
| `FOR EACH x, y IN a, b` | Harbour, xHarbour | [Language](language.md#loops) |
| `BEGIN SEQUENCE … ALWAYS` | Harbour | [Language](language.md#errors) |
| literals `0d20261231`, `d"2026-12-31"`, `t"2026-12-31 14:30"`, `e"…\n"` | Harbour, `e"…"` also xHarbour | [Language](language.md#values) |
| macros in an alias `&cAlias->field`, `alias->&cField`, as a message `o:&cName` and as a list `f( &cList )` | Clipper, Harbour, xHarbour | [Errors and macros](errors-and-macros.md#macros) |
| `GLOBAL`, `GLOBAL EXTERNAL`, `THREAD STATIC` | xHarbour, Harbour | [Language](language.md#variables) |
| `FRIEND CLASS`, `FRIEND FUNCTION`, `METHOD PROCEDURE` | Harbour, xHarbour | [Classes](classes.md) |
| operators `&`, `\|`, `^^`, `<<`, `>>` on bits; `$` and `IN` with an array or a hash | xHarbour | [Language](language.md#operators) |
| binary numbers `0b1010`, `CASE hb_keyCode( "+" )` | Harbour | [Language](language.md#values) |
| `DECLARE Name( … ) AS type` and `DECLARE Class …` are read, the types are not checked | Harbour, xHarbour | |
| `@o:nVal`, `@&cName` as arguments, `{ @nVar }` as an array item, `o:&cName++` | Harbour, xHarbour | [Language](language.md#operators) |
| `OPERATOR "+" ARG x INLINE …`, `OPERATOR "+" FUNCTION Name` | Harbour, xHarbour | [Classes](classes.md) |
| `#pragma __text`, `__stream`, `__cstream`, `__streaminclude`, `__cstreaminclude`, `__binarystreaminclude`: blocks of text and whole files | Harbour | [Preprocessor](preprocessor.md#blocks-of-text) |
| function names shortened to four or more letters: `SUBS()`, `REPL()`, `TRAN()` | Clipper, Harbour | [Language](language.md#functions) |
| functions in the value of a `STATIC`: `STATIC cEol := Chr( 13 ) + Chr( 10 )` | Harbour | [Language](language.md#variables) |
| `CLASS Name … FUNCTION MakeName`, `MESSAGE x EXTERN Name`, `MESSAGE x BLOCK {…}` | Harbour, xHarbour | [Classes](classes.md#hbclassch) |
| `#uncommand`, `#untranslate` and their `x` and `y` forms | Harbour, xHarbour | [Preprocessor](preprocessor.md) |

### Missing syntax

| Missing | Origin | What to do now |
| --- | --- | --- |
| C code: `#pragma BEGINDUMP`, `HB_INLINE()`, `.c` files | Harbour, xHarbour | a DLL called from the program, see [DLL and OLE](dll-ole.md) |
| `NAMESPACE`, `ENUMERATION`, `DIVERT TO` | xHarbour | names with a prefix, `#define` |
| `ENABLE TYPE CLASS`, `ASSOCIATE CLASS`: methods of numbers, strings and arrays | Harbour, xHarbour | functions |
| `{ @o:nVal }`, `{ @a[ 1 ] }`, `{ @&cName }`: references as array items; `{ @name }` works | xHarbour | keep the object, the array or the name and assign through it |
| C structures `cstruct.ch`, headers of missing libraries (`hbgfx.ch`, `hbmath.ch`, `harupdf.ch`…) | Harbour, xHarbour | |

## Functions

What is missing from the core of Harbour and xHarbour:

| Group | Names |
| --- | --- |
| Low-level sockets | `hb_socket*()`; `hb_inet*()` and TIP are available |
| Virtual file system | file systems other than the disk (`mem:`, `net:`), `hb_vfConfig()`, `hb_vfLockTest()`, `hb_vfCopyFileEx()`; the other `hb_vf*()` are available |
| Compressed files | `hb_gz*()` on files; compression in memory and [ZIP archives](zip.md) are available |
| Translations of programs | `.hbl` files: `hb_i18n_Set()`, `hb_i18n_Check()`, `hb_i18n_RestoreTable()` and others; `hb_i18n_gettext()` returns the original text |
| Several screens | `hb_gtCreate()`, `hb_gtSelect()`, graphics `hb_gfx*()` |
| Printer port | `hb_lpp*()` |
| Text search files | `cfts*()`, `hs_*()` |
| Tracing and profiler | `hb_trace*()`, `HBProfile*()` |
| BLOB files | `BlobGet()`, `BlobDirectPut()` and others from Clipper 5.3 |
| Graphic mode | `gBmpDisp()`, `gLine()`, `gFrame()` and others from Clipper 5.3 |

What is available is in the function reference of the HTML help and, by source file, in [Runtime library](rtl.md).

## Databases

| Ready | Not ready |
| --- | --- |
| DBF tables, shared access, record and file locks compatible with Clipper, FoxPro and Harbour (`SET DBFLOCKSCHEME`) | field types autoincrement `+`, `^`, `V`, `Q`, `0` |
| memos DBT and FPT, arrays in FPT memos | SMT memos (a converter is available), BLOB files |
| indexes NTX and CDX, several tags, scopes, conditions, custom keys | NSX, IDX, MDX |
| relations, filters, `COPY`, `APPEND`, `SORT`, `TOTAL`, `JOIN`, SDF and delimited text | SQL databases, ADS, your own RDD in PRG |

Details are in [Databases](rdd.md).

## Screen, keyboard, printing

| Ready | Not ready |
| --- | --- |
| text screen in the Windows console and Linux terminals, colours, mouse, windows of Clipper Tools | a window of its own (GTWVT, GTWVG), changing the size of the window at run time |
| `@ … SAY`, `@ … GET`, `READ`, controls of Clipper 5.3, `MENU TO`, `AChoice()` | GET template `@L` |
| `TBrowse`, `Browse()`, `DbEdit()`, `MemoEdit()` | selecting text and the clipboard in `MemoEdit()`, Ctrl+B |
| printing to a printer, a file and PDF, `REPORT FORM`, `LABEL FORM` | a preview window |

Details are in [Screen and keyboard](terminal.md) and [Printing](pscript.md).

## Platforms

| Platform | State |
| --- | --- |
| Windows, 64-bit | tested |
| Linux x86-64 | tested |
| 32-bit Windows, ARM, macOS | not tried |

The result of `rharbour build` is one executable for the system on which it was built. It contains bytecode and the runtime, not machine code. It has no icon and always opens a console.

## How to find out quickly

1. Compile the program: `rharbour build program.prg` or `rharbour build project.hbp`. Unsupported syntax is reported with the file, line and a mark under the place. Sources in a DOS or Windows code page need `--source-codepage`, for example `CS852`.
2. Open the folder in VS Code with the rHarbour extension. Calls of functions that nobody defines are underlined (W0004), see [Writing programs in the editor](editor.md).
3. Look up a function in the search box of the HTML help. If it is not there, it is not available.

If something you need is missing or behaves differently from the original, report it with a short program that shows it.
