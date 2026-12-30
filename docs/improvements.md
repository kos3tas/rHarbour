# Possible improvements

A list of places where rHarbour still copies the behaviour of xHarbour (or Clipper) for compatibility, although it could be done better for the user, and of ideas for later changes. Maximum compatibility stays the default rule. An improvement should later be turned on with an option (for example a profile or `SET`), so that old programs work unchanged.

Each item: what happens now, what could be better, where the code is. Delete a finished item and describe it in the documentation of its area.

## Editor and MemoEdit()

- **Extended key codes.** Ctrl+letters have Clipper codes, so Ctrl+End = Ctrl+W (saves) and Ctrl+A = Home. Extended codes like xHarbour's `HB_EXT_INKEY` could be introduced (telling Ctrl+End from Ctrl+W, Shift+arrows). Concerns `gt/keys.rs` and all PRG libraries (`memoedit.prg`, `getsys.prg`, `tbrowse.prg`).
- **Text selection and the clipboard in MemoEdit().** Shift+arrows, Ctrl+C/X/V, `ME_PASTE`. Needs extended key codes and a clipboard in the GT (`HB_GTInfo( HB_GTI_CLIPBOARDDATA )`). `lib/memoedit.prg`.
- **Ctrl+B (reformatting a paragraph)** is missing in MemoEdit().
- **The question "(Abort Edit? Y/N)"** is written firmly to row 0, column 60, even if the editor window is elsewhere. Better at the window or with `Alert()`.
- **Undo** is available neither in MemoEdit() nor in GET.
- **A mouse click** in MemoEdit() moves the cursor only within the current line and after `K_LBUTTONUP` (as in xHarbour). Better to the place of the click and already on pressing.
- **Tab** inserts spaces (Clipper 5.2e: 3 spaces) and tabs in the text are replaced with spaces already on opening.

## Browse() and DbEdit()

- **A memo field in Browse()** is edited in a fixed window in the middle of the browser and is saved only after Ctrl+W. It could also be saved when leaving with a change (after a question) and the window size could adapt.
- **Type T (date and time)** is missing in TBrowse.
- **The golden test runner** (`golden_programs`) runs the programs one after another and takes over 60 s on Windows. They could run in parallel.

## Clipper 5.3 controls

- **The CheckBox mark** is character 251 (√) of CP437. In code page CP852 it is `ű`, so a program in CP852 has to give its own `STYLE` (DBU uses `[X ]`). Better to choose the character by the code page.
- **PushButton:Select()** after the space bar waits in a loop `Inkey( 0.1 )` while the key is held (Clipper). In a terminal without key release events this only causes a delay.
- **ListBox is drawn several times**: already on creation and again after the first `AddItem()` (identical to xHarbour, so that screens match). Drawing only in `Display()` would be enough.
- **A letter in a ListBox** searches only by the first character of an item. Better an incremental search by several typed characters (as in AChoice) and case-insensitively.
- **Menus (TopBarMenu)**: after an item is executed and after Esc the bar item stays highlighted; `MenuModal()` with the same item that stayed current starts without a selected item (`Select()` of the current item deselects it); Alt+letter from READ only selects the bar item and the submenu opens only with the down arrow. `DelItem()` of the bar does not recompute the columns. All according to xHarbour; the behaviour of common menus would be better.
- **Alt+letter in a submenu**: Alt+letters in a submenu are compared through `Chr()` of the low byte of the code (as in xHarbour), so for example Alt+F can select an item with the accelerator `!`.
- **`@ GET … TBROWSE`** does not handle Enter itself (it leaves the GET). There could be an option for leaving Enter to the browser (for example for choosing a row).

## Clipper commands (L10)

- **`SET FILECASE`, `SET DIRCASE`, `SET DIRSEPARATOR`, `SET TRIMFILENAME`** are only remembered; file names do not change according to them. `rharbour-runtime/src/rtl/set.rs`.
- **A semicolon in `REPORT FORM`** changes to `hb_eol()`, not always to CR LF as in xHarbour. On Windows the result is the same, on Linux no CR character stays in the report line. `rharbour-compiler/lib/frmlbl.prg`.
- **`SET EOL`** changes only `hb_eol()`; `?`, `MemoWrit()` and others write the line ending of the system.
- **`SET ERRORLOG`, `SET TRACE`, `SET BACKGROUND TASKS`, `SET OPTIMIZE`, `SET STRICTREAD`, `SET AUTOSHARE`** are remembered without effect.
- **`Memory()`** always returns 9999 KB; it could return the real free memory.
- **`LIST` without expressions** does not print the fields (like Harbour and xHarbour); dBASE prints all fields, which could be an option.
- **The mask of `SAVE ALL LIKE`** takes `?` as exactly one character (Clipper); xHarbour as at most one.
- **`TEXT` in a string or after `//` with `/*`** can confuse the search for `TEXT` blocks in the preprocessor (`rharbour-pp/src/lib.rs`, `text_blocks`); comment blocks `/* */` are skipped.

## Harbour and xHarbour functions (L11)

- **`hb_regexReplace()`** replaces nothing if the expression has groups (an xHarbour bug). `hb_regexStrTran()` supports groups. `rtl/regex.rs`.
- **Case-insensitive regular expressions** know only ASCII letters; the case could be taken from the code page. `regex.rs`.
- **`ASplice()` with values** does not shorten the array when more elements are removed than inserted and leaves NIL at the end. Better to shorten the array. `rtl/array.rs`.
- **INI files**: `include file` and `[section]` are recognised also in the middle of a line, and separators are regular expressions (as in Harbour). `lib/ini.prg`.
- **`FParseLine()`**: a quote in the middle of a field replaces the character before it (as in xHarbour). `rtl/paths.rs`.
- **`hb_ntoc( n, 0 )`** truncates the number, with any other number of decimals it rounds it.
- **`hb_UnzipFile()` without `lWithPath`** leaves out files whose folder does not exist and still returns `.T.` (as in Harbour). It could return `.F.` or unpack them without the folder (as xHarbour). `lib/ziparc.prg`.
- **ZIP archives**: reading and writing of AES encryption; `hb_ZipFile()` could replace a file of the same name instead of adding it twice. `zip/`.

## Language

- **Types in declarations** (`LOCAL n AS NUMERIC`) are accepted and ignored. The editor could use them for the members of an object, and an option could check the values.

## Terminal

- **`hb_gtInfo()` in the Windows console**: the font (`HB_GTI_FONTNAME`, `HB_GTI_FONTSIZE`) and the close button (`HB_GTI_CLOSABLE`) could really be set (`SetCurrentConsoleFontEx`, removing `SC_CLOSE`); now they are only remembered.

- **WMove()/WCenter()** redraw the screen at once (xHarbour waits). Kept as an improvement; it could be switched if an exact match is required.
- **An unhandled error in CGI**: xHarbour prints a line with "(Quit)" (Alert in a stream). rHarbour does not.
- **The line ending in MemoLine() and related functions** is only that of the system (an xHarbour build without HB_EXTENSION). Better to accept both CR LF and LF regardless of the system.

## Compiler and language

- **Constant folding at compile time** is missing (xHarbour: `10/2` = integer 5, rHarbour 5.00 like a computation at run time).
- **Detached local variables passed by reference** (`@nPos` captured in a block): xHarbour holds a copy of the value, rHarbour a reference. We need to decide which behaviour we want.
- **An array element by reference** (`@a[i]`) is a copy in and out around the call for now. A real reference to the element (like xHarbour) would also see changes of the array during the call.

- **The order of the bit operators** (`&`, `|`, `^^`, `<<`, `>>`) is that of xHarbour, where `a = b & c` means `( a = b ) & c` and `a >> b << c` means `a >> ( b << c )`. A warning for such expressions without parentheses would help.

## CT functions

- **`AtRepl()` with a wildcard** (`SetAtLike( 1 )`) does not try the last possible position, the same as `ct_at_wildcard_forward` of xHarbour (`AtRepl( "c?", "abcd", "#" )` replaces nothing). Copied for compatibility.
- **Numbers from text**: `Sin( "a" )`, `Floor( "a" )` and other functions take the code of the first character, like xHarbour. Harbour reports a wrong argument, which is more sensible.
- **`Rate()`** finds the interest rate by successive attempts like xHarbour and gives only several digits. Newton's method would be more precise.
- **`Token( cText, cSeparator, -1 )`** returns the last token (Harbour), xHarbour an empty text.
- **`SetPrec()`** does not change the precision of computations, `GetPrec()` only returns it. xHarbour does the same.
- **`InvertAttr()`** keeps the intensity with the background colour like xHarbour (31 gives 241), Harbour returns 121.
- **`SetFAttr()` outside Windows** returns -1 like xHarbour. At least read-only could be set through file permissions.
- **`FileSeek( cMask, nAttr )`** ignores the attribute (so does xHarbour on Windows). Harbour filters by it, for example only directories (16).
- **`SetTime()` outside Windows** does not change the clock (xHarbour on Linux does, it needs administrator rights).
- **`GetSecret()`** is a simple input of our own; it supports neither `SetKey()` nor the mouse as GET does.
- **Error codes** of `DeleteFile()`, `DirMake()`, `FileMove()` are system codes, so they differ between Windows and Unix. Better uniform DOS codes like `FError()`.

## Printing

- **Choosing a printer by name**: `SET PRINTER TO` with the name of a Windows printer could send the job directly to it; now the name is taken as a file.
- **End of a job**: a raw job for Windows is sent only when the printer is closed (`SET PRINTER TO`, end of the program). `EJECT` could optionally send the page at once.

- **Serial ports `COM_*`**: `COM_Read( , , lNoDelete )`, `COM_Event()`/`COM_Key()` (events and keys from a port in the background), `COM_ErrChr()`, `COM_Remote()` are missing as in Harbour. Also add Harbour functions `hb_com*()` and ports on FreeBSD.
- **PS\* (PageScript)**: embedding TrueType fonts in PDF (now the standard PDF fonts), compression of page contents, AES encryption, a preview in its own window instead of a PDF viewer (then also `PSSetPW*()`). A frame with the colour `APS_NONE` is drawn without an outline, PageScript (according to a PDF of the trial version) draws it black. A QR code with a selectable correction level and an ECI mark for UTF-8, more bar codes (EAN-13, Code 128 sets A/C, Interleaved 2 of 5).

## Networking

- **Windows certificates**: TLS takes Mozilla's root certificates compiled into `rharbour.exe`. A company certification authority from the Windows store is not recognised; it could be loaded (crate rustls-native-certs), or there could be an option with a certificate file.
- **The ring cryptography**: rustls calls it obsolete only because it has no post-quantum key exchange. The replacement aws-lc-rs needs CMake/NASM for building; switch once that is easy.
- **Certificate verification** is on, Harbour (hbssl) does not have it. If it bothers old programs, calling `hb_inetTLSVerify()` once at the start is enough.
- **A socket as a pointer** (type "P") would be more faithful to Harbour than a number; rHarbour already has a pointer type, sockets are not converted to it.
- **`hb_inetPeriodCallback()`** and `hb_inetIfInfo()` are missing; so is active FTP mode (`PORT`).

## Databases

- **SIx encryption** is weak (a 16-bit stream derived from 8 bytes of the password). It serves only for compatibility with SIx and Harbour files; for real data protection a new encryption (for example AES) with its own mark in the header would be better.
- **A table created without a password** and opened with one has encrypted records, but the header says "not encrypted" (the same as in Harbour). It could be marked at the first write.
- **`Sx_SetTag()`** compares with `ordNumber()`; xHarbour compares with the result of `ordSetFocus()` (a name) and crashes. There is no point in copying the bug.

- **SORT** compares the bytes of a field, so it sorts negative numbers wrongly and does not know national alphabets. Better by value and code page. `db/transfer.rs`.
- **COPY … DELIMITED** does not double quotes in a text, leaves out memo and `T` fields and does not write the separator after an empty first field without quotes. Better real CSV (DBU can do it, `tools/dbu/dbucore.prg`), possibly as a new command. `rharbour-rdd/src/dbf/text.rs`.
- **`DbInfo( DBI_TABLEEXT )`** returns NIL for DBFNTX.
- **Autoincrement** and other field types (`+`, `^`, `V`, `0`) are not supported by `DbCreate()`.

## Building and projects

- **Output without `-o`** is created in the project folder, `hbmk2` uses the current folder. Kept as an improvement. `rharbour-cli/src/project.rs`.
- **Missing functions** are a warning of `rharbour build` (W0004). An option could make them an error, as a linker does.
- **Two public functions of the same name** are only a warning and the first one applies. A linker would report an error; an option could turn that on.
- **Code pages in a project** are written through `-3rd=rharbour_…`, so that the file stays valid for `hbmk2`. rHarbour's own project format could have a more readable notation.
- **An icon, version information and a program without a console** (`-icon=`, `.rc`, `-gui`) only print a warning for now.
- **Copying files after a build** (`-instfile=`, `-instpath=`) and a header with the build time (`-tshead=`) are missing.
- **Compiling modules** runs one after another; it could be divided among several cores.

## Editor (language server)

- **Renaming** a function or variable in the whole project is missing. Beware of macros and names in strings.
- **Fields after an alias** according to the real table structure (`.dbf` in the project), not only according to use in the program.
- **Going to the built-in library** written in PRG (`TBrowse`, `MemoEdit()`): the source is inside `rharbour.exe`, it could be shown to the editor read-only.
- **Checks beyond the compiler**, for example unused and undeclared variables, a method without an implementation or the number of call parameters, belong to the linter (N6).
- **Folding of functions and formatting** of the source (a formatter is also in N6).

## Debugger

- **`#define` constants** cannot be used in debugger expressions, the preprocessor replaces them before compilation.
- **Attaching VS Code to a running program and to an EXE**: an EXE with the `-b` option already has the debug information, the extension lacks the `attach` request.
- **Statements from included files** (`#include`) have the line of the main file, so it is not possible to stop in them.
- **Stopping when a variable changes in VS Code**: available in the terminal (`TP`), the DAP protocol has `dataBreakpoints` for it.
- **Conditional breakpoints in the terminal** (`BP line IF expression`) and a hit count; VS Code has them, neither CLD nor xHarbour does.
- **A `.ppo` file**: an option `-p`, so that Preprocessed Code in the debugger shows the lines after the preprocessor.

## Speed

- **Large hashes**: 200,000 different keys in random order take about 2 s, because new keys are inserted into the middle of a sorted index. Deleting a pair moves all the pairs after it (0.6 ms in such a hash). rTab computes duplicates and frequencies by sorting an array, which takes about 1 s.
- **Appending to a string that two variables hold** (`cOld := cText` and then `cText += "x"`) copies the whole text each time, as in Harbour. Appending to a text held by one variable is fast.
- **Calls of functions, methods and codeblocks** take about two to three times as long as in Harbour, because each call sets up a large `Frame` (`Vm::enter()`); 5 million calls take 0.8 s, in Harbour 0.3 s. Most of its fields are seldom used (extra arguments, `Self`, message, data of blocks and scopes, names for the call stack). They could be in a separate part that is created only when it is needed; an estimate is about 1.5 times the time of Harbour.

## Serial port

- **Flow control separately for input and output** and `hb_comDiscardChar()`: `hb_comFlowControl()` now turns on both directions together (`com.rs`, `rtl/hbcom.rs`).

## Libraries and OLE

- **`cstruct.ch` structures** for library calls. Now the program assembles them itself into a string (`I2Bin()`, `L2Bin()`).
- **Callbacks**: passing the address of a PRG function to a library (`EnumWindows()` and similar).
- **OLE events** (`win_axInit()`, `__hSink`): the class `win_oleAuto` has the variable, nothing happens with it.
- **Releasing OLE objects at once**, not only during memory cleanup (`State::due()` in `rharbour-vm/src/ole.rs`). References could be counted only for values with a pointer.
- **Checking parameter types** in the commands from `hbdll.ch`: the types are written in the command but not taken into account.

## HTML pages (the xhb library)

- **Conversion of the characters `<`, `>` and `&`** in data: `HtmlBrowse()`, `Say()` and field values now write them as they are, like xHarbour. An option that converts them would be suitable.
- **The character set of the page** according to the code page of the program when the program does not give one (`CHARSET`).
- **Modern HTML**: browsers accept the tags `<FONT>`, `<MARQUEE>` and `<CENTER>` only because of old pages.
- **Classes of basic types** (`ENABLE TYPE CLASS`, `EXTEND CLASS CHARACTER WITH METHOD …`) of xHarbour are missing.

## Threads

- **PRG code on several processors at once.** Threads now take turns ([threads.md](threads.md)); values are counted without atomic operations and share one memory, which keeps programs without threads fast. Real parallel work would need separate memories that exchange copies.
- **Long native operations** (`INDEX ON`, `PACK`, `ASort()`) could let the other threads run now and then.
- **A console for each thread** (`hb_gtReload()`).
