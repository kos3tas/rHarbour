# Terminal (M8)

A description of the rHarbour terminal layer: screen, colours, cursor, keyboard and the functions that work with them. The model is the GT layer of xHarbour (`source/rtl/hbgtcore.c`, `source/rtl/gtapi.c`) and the console functions in `source/rtl/console.c`.

Milestone M8 is divided into parts:

| Part | Contents | Status |
| --- | --- | --- |
| M8a | terminal core, drivers, `?`, `@ SAY`, `Scroll()`, `DispBox()`, `SaveScreen()`, colours, cursor, `Inkey()`, `KEYBOARD`, `ACCEPT`/`INPUT`, `SET CONSOLE/ALTERNATE/EXTRA` | done |
| M8b | `SetKey()` and `SET KEY`, `SET FUNCTION`, `WAIT`, `MENU TO`/`@ PROMPT`, `ReadVar()`, `AChoice()`, `Alert()`, the blocks `SetInkeyBeforeBlock()`/`SetInkeyAfterBlock()`, `Alt+C` (SET CANCEL) | done |
| M8c1 | class `Get` (PRG library `get.prg`), `GetNew()`, `MemVarBlock()`, `FieldBlock()`, `FieldWBlock()`, `__mvGet()`/`__mvPut()`/`__mvExist()`/`__mvScope()`, `getexit.ch` | done |
| M8c2 | `@ GET`, `READ`, `GetList`, `ReadModal()`, `GetReader()`, VALID/WHEN, RANGE, the VM return register | done |
| M8c3 | Clipper 5.3 controls (`CHECKBOX`, `LISTBOX`, `PUSHBUTTON`, `RADIOGROUP`) | done |
| M8d1 | classes `TBrowse` and `TBColumn` (PRG library `tbrowse.prg`), `TBrowseNew()`, `TBColumnNew()`, `TBrowseDB()`, `tbrowse.ch` | done |
| M8d2 | `Browse()`, `DbEdit()` (PRG library `browse.prg`, `dbedit.prg`), `dbedit.ch`, `common.ch`, `HB_Is*()` | done |
| M8d3 | mouse: drivers TRM and WIN, `MRow()`, `MCol()`, `MPresent()`…, mouse keys, `TBrowse:HitTest()`, `TBMouse()`, `button.ch` | done |
| M8e1 | CT windows: `WOpen()`, `WClose()`, `WSelect()`, `WBox()`, `WMove()`, `WBoard()`, `WFormat()`, `WRow()`…, shadow, `SetClearA/B()` | done |
| M8e2 | `Alert()` as a CT window | done |
| M8d4 | mouse in `MENU TO`, `AChoice()` and READ | done (to be reviewed) |

## Layout

- `rharbour-runtime/src/gt/mod.rs` – the core (`Gt`): the screen in memory (character, colour, attribute per cell), cursor position, colours, cursor shape, `DispBegin()`/`DispEnd()`, console output, boxes, scrolling of regions, saving and restoring regions.
- `gt/color.rs` – colour strings (`W+/B,N/W,…`), the conversions `hb_ColorToN()`, `hb_NToColor()`, `hb_ColorIndex()`.
- `gt/keys.rs` – the keyboard buffer (text from `KEYBOARD` and keys from the device), event mask, codes from `inkey.ch`.
- `gt/trm.rs`, `gt/win.rs` – drivers of a real screen; `gt/glyphs.rs` – characters of cells as Unicode.
- `gt/alert.rs` – the `Alert()` dialog (`hb_gt_def_Alert()`): a box with a wrapped message and buttons, one line on a stream.
- `rharbour-runtime/src/rtl/console.rs` – RTL functions on top of the terminal; `rtl/set.rs` – console and keyboard SETs.
- `rharbour-vm/src/term.rs` – wait states that run blocks and functions of the program and therefore belong to the VM: `Inkey()` with blocks, `SetKey()`, `__SetFunction()`, `__Wait()`, `ReadVar()`, `__AtPrompt()`, `__MenuTo()`, `AChoice()` and ending the program with Alt+C. In xHarbour most of them are in PRG (`menuto.prg`, `achoice.prg`, `wait.prg`, `setfunc.prg`); rHarbour has them in Rust with the same behaviour.
- The terminal belongs to the VM (`Vm::gt`), functions receive it in `Ctx::gt`. At the end of the program the VM calls `Gt::exit()`.

## Drivers

| Driver | Where | Behaviour |
| --- | --- | --- |
| `CGI` | everywhere | A raw stream like GTCGI of xHarbour (`gtcgi.c`): `?`, `DevOut()` and `DispOut()` go straight to standard output and do not change the screen buffer; `DispOutAt()` moves to the position with line breaks and spaces. `Inkey()` without keys in the buffer returns Enter (13), like `ReadKey()` of GTCGI. |
| `DUMP` | everywhere | An rHarbour rule for tests: the screen (25 × 80) stays in memory and is printed line by line without trailing spaces at the end of the program. `OutStd()` goes to the output at once. When a waiting `Inkey()` has no key, it returns Esc (27) so that the program ends. `SetMode()` changes the size. |
| `TRM` | Unix | A terminal through ANSI sequences, characters in UTF-8, input in raw mode (`cfmakeraw`). It recognises arrows, Home/End/PgUp/PgDn/Ins/Del, F1–F12 and their combinations with Shift/Ctrl/Alt (xterm and the Linux console), Alt+letter, Shift+Tab. It clears the screen at the start. |
| `WIN` | Windows | The Windows console: output with `WriteConsoleOutputW()` to the visible window, keys from `ReadConsoleInputW()` by virtual codes. It takes over the contents of the window and the cursor position at the start, like GTWIN. |

Selection: `rharbour run --gt <name>`. Without the option `TRM`/`WIN` is used if both standard input and output are a terminal (console), otherwise `CGI`. That is why golden tests (output to a pipe) run with `CGI` and a screen test selects `--gt dump`.

Colours: a colour byte as in Clipper (bits 0–2 foreground, 3 intensity, 4–6 background, 7 blinking). The drivers `TRM` and `WIN` show bit 7 as a bright background. Characters of cells are bytes in the code page of the program; the drivers convert them to Unicode (control characters 0x00–0x1F as pictures of code page 437, for example the arrows ► ◄ ▲ ▼).

## Functions and commands (M8a)

- Output: `QOut()`, `QQOut()` (`?`, `??`), `OutStd()`, `OutErr()`, `DevPos()`, `DevOut()`, `DevOutPict()`, `DispOut()`, `DispOutAt()`, `HB_DispOutAt()`, `HB_OSNewLine()`.
- Position and size: `SetPos()`, `SetPosBS()`, `Row()`, `Col()`, `MaxRow()`, `MaxCol()`, `SetMode()`.
- Regions: `Scroll()`, `HB_Scroll()`, `DispBox()`, `HB_DispBox()`, `__Box()`, `__BoxD()`, `__BoxS()`, `SaveScreen()`, `RestScreen()`, `__XSaveScreen()`, `__XRestScreen()`, `HB_Shadow()`, `HB_ClrArea()`, `DispBegin()`, `DispEnd()`, `DispCount()`.
- Colours and cursor: `SetColor()`, `ColorSelect()`, `SetBlink()`, `HB_ColorToN()`, `HB_NToColor()`, `HB_ColorIndex()`, `IsColor()`, `NoSnow()`, `SetCursor()`, `HB_GTVersion()`, `Tone()` (only waits).
- Keyboard: `Inkey()`, `NextKey()`, `LastKey()`, `HB_SetLastKey()`, `__Keyboard()`, `HB_KeyPut()`, `__Accept()`, `__AcceptStr()`.
- Commands in `std.ch`: `CLS`, `CLEAR SCREEN`, `CLEAR`, `SAVE/RESTORE SCREEN [TO/FROM]`, `@ … SAY … [PICTURE] [COLOR]`, `@ … CLEAR [TO]`, `@ … TO … [DOUBLE]`, `@ … BOX`, `KEYBOARD`, `CLEAR TYPEAHEAD`, `ACCEPT`, `INPUT`, `SET COLOR/COLOUR TO`, `SET CURSOR`, `SET CONSOLE`, `SET ALTERNATE [TO]`, `CLOSE ALTERNATE`, `SET TYPEAHEAD`, `SET MESSAGE`, `SET DELIMITERS`, `SET BELL/CONFIRM/ESCAPE/INTENSITY/SCOREBOARD/WRAP`, `SET MARGIN`, `SET DEVICE`, `SET EVENTMASK`.
- `Set()`: `_SET_COLOR`, `_SET_CURSOR`, `_SET_CONSOLE`, `_SET_ALTERNATE`, `_SET_ALTFILE`, `_SET_EXTRA`, `_SET_EXTRAFILE`, `_SET_TYPEAHEAD` (0 or 16–4096, setting it empties the buffer), `_SET_EVENTMASK`, `_SET_CANCEL`, `_SET_DEBUG`, `_SET_DEVICE`, `_SET_PRINTER`, `_SET_MARGIN`, `_SET_BELL`, `_SET_CONFIRM`, `_SET_ESCAPE`, `_SET_INSERT`, `_SET_EXIT`, `_SET_INTENSITY`, `_SET_SCOREBOARD`, `_SET_DELIMITERS`, `_SET_DELIMCHARS`, `_SET_WRAP`, `_SET_MESSAGE`, `_SET_MCENTER`, `_SET_SCROLLBREAK`, `_SET_VIDEOMODE`, `_SET_EOF`.
- Headers: `inkey.ch`, `box.ch`, `setcurs.ch`, `color.ch`.

## Functions and commands (M8b)

- `SetKey( nKey, [bAction] )`, `SET KEY <n> TO [<proc>]`, `SET FUNCTION <n> TO [<text>]` (`__SetFunction()`: the key F<n> types the text through `__Keyboard()`).
- `SetInkeyBeforeBlock( [bBlock] )`, `SetInkeyAfterBlock( [bBlock] )`: a block before waiting, and a block that receives the key and returns another one (0 = keep waiting). They apply only to the function `Inkey()` and the wait states that call it (`WAIT`, `MENU TO`, `AChoice()`), not to `Alert()` and `ACCEPT`.
- `WAIT [<msg>] [TO <v>]` (`__Wait()`), `ReadVar( [cName] )` (outside `READ`).
- `@ … PROMPT … [MESSAGE <msg>] [COLOR <clr>]`, `MENU TO <v>` (`__AtPrompt()`, `__MenuTo()`): arrows, Home, End, Enter, PgUp, PgDn, Esc, the first letter of an item, `SET WRAP`, `SET MESSAGE … CENTER`, a message as a block, a nested menu from a SET KEY block.
- `AChoice( nTop, nLeft, nBottom, nRight, acItems, [alSelect|lSelect], [cUserFunc], [nItem], [nRow] )` and `achoice.ch`: unselectable items (a logical value, macro text, a block), scrolling the window, a user function with the modes `AC_IDLE`…`AC_NOITEM` and the replies `AC_ABORT`…`AC_REDRAW`.
- `Alert( xMessage, [aOptions], [cColor], [nDelay] )`, `HB_GtAlert()`; `ScrollFixed()`.
- Alt+C: with `Set( _SET_CANCEL )` on (default) it ends the program; `Cancelled at: <function> (<line>)` and the call stack go to standard error. The key is read from the device while waiting for a key and also in a running program (every 65,536 instructions, like hb_vmExecute()). A key from `KEYBOARD` does not end the program.

## The class Get (M8c1)

`Get` is a class of the rHarbour PRG library (`rharbour-compiler/lib/get.prg`), written from scratch according to the behaviour of `tget.prg` of xHarbour (like `HBClass`, decision of 16 December 2026). The edit buffer is the value formatted by `Transform()` with the picture; the template characters `!ANX9#LY$*` determine the editable positions.

- Variables: `Block`, `Buffer`, `Pos`, `DecPos`, `Type`, `Original`, `Changed`, `Clear`, `Minus`, `Rejected`, `TypeOut`, `BadDate`, `HasFocus`, `ExitState`, `PreBlock`, `PostBlock`, `Reader`, `SubScript`, `Name`, `Row`, `Col`, `Cargo`; from Clipper 5.3 `Caption`, `Message`, `Control`, `CapRow`, `CapCol`. `ColorSpec` and `Picture` as ACCESS/ASSIGN.
- Methods: `New()`, `SetFocus()`, `KillFocus()`, `Display()`, `ColorDisp()`, `Assign()`, `VarGet()`, `VarPut()`, `UnTransform()`, `UpdateBuffer()`, `Reset()`, `Undo()`, `Insert()`, `OverStrike()`, movement (`Left()`, `Right()`, `Home()`, `End()`, `WordLeft()`, `WordRight()`, `ToDecPos()`), deleting (`BackSpace()`, `Delete()`, `DelEnd()`, `DelLeft()`, `DelRight()`, `DelWordLeft()`, `DelWordRight()`), `HitTest()`.
- Picture functions: `@!`, `@A`, `@R`, `@E`, `@D`, `@K`, `@Z`, `@B`, `@X`, `@C`, `@(`, `@)`, `@S<n>` (scrolling in a window), `@P` (password), `@2`/`@4` (year in dates), `@9`; `SET DELIMITERS`, a caption `Caption` with the accelerator `&`.
- Colours as in xHarbour: inactive, active, caption, accelerator; without a string from `SetColor()` (with `SET INTENSITY OFF` only the standard colour).
- Value of the variable: a block `{| x | iif( x == NIL, v, v := x ) }`, for an array element `SubScript`; `GetNew()` with only a name uses `MemVarBlock()`.
- The function `@L` (numbers typed from the right as on a calculator) and the date with time type are missing.

## GET and READ (M8c2)

The library `getsys.prg` (our own PRG implementation according to `getsys.prg`, `tgetlist.prg` and `mssgline.prg` of xHarbour, the Clipper 5.3 variant).

- Commands in `std.ch`: `@ … GET … [PICTURE] [VALID] [WHEN] [RANGE] [COLOR] [SEND] [CAPTION] [MESSAGE]`, `@ … SAY … GET`, `READ [SAVE] [MENU <o>] [MSG AT <r>, <l>, <p> [MSG COLOR <c>]]`, `CLEAR GETS`, `CLEAR` (= `CLEAR SCREEN` + `CLEAR GETS`).
- The compiler changes `_GET_( v, "v", … )` like `harbour.sly`: a declared variable, a field of an area or a message of an object → `__GET( {| _1 | iif( _1 == NIL, v, v := _1 ) }, "v", … )`; an undeclared variable or a macro → `__GET( NIL, "v", … )` (`MemVarBlock()` supplies the block); an array element → `__GETA( {|| a }, "a", …, { indexes } )`.
- The class `HBGetList` and the functions `ReadModal()`, `GetReader()`, `GetApplyKey()`, `GetPreValidate()`, `GetPostValidate()`, `GetDoSetKey()`, `GetActive()`, `ReadVar()`, `ReadKill()`, `ReadUpdated()`, `Updated()`, `ReadExit()`, `ReadInsert()`, `ReadFormat()`, `__KillRead()`, `__SetFormat()`, `RangeCheck()`, `ReadKey()`.
- Keys as in xHarbour (without the mouse): arrows, Enter, Esc, PgUp/PgDn and Ctrl+W end READ, Ins, Home/End, Ctrl+arrows, deleting, Ctrl+U restores the value, Alt+letter jumps to the GET with the accelerator in its caption. `SET CONFIRM`, `SET SCOREBOARD` (row 0, column 60), `SET EXIT`, `SET KEY` inside READ (the block receives the procedure name, line and `ReadVar()`).
- `ReadVar()` is now a function of the library (formerly in Rust); `MENU TO` calls it by name.

### The return register

From a `PROCEDURE` and from a bare `RETURN`, xHarbour returns the contents of the VM return register (`hb_stackReturnItem()`): a call used as a statement (HB_P_DO, sending a message with POP) leaves its result there, a call whose value is used (HB_P_FUNCTION) clears it to NIL. rHarbour imitates this with the instruction `PushReturn` (`.rbc` format version 8). Example: `PROCEDURE P(); Q(); RETURN` returns the result of `Q()`. READ depends on it as well: `SetKey( k, {|| __KillRead() } )` returns .F. (from `KillRead()`), so the key is processed further. Golden test `return_register`.

## TBrowse and TBColumn (M8d1)

Classes of the rHarbour PRG library (`rharbour-compiler/lib/tbrowse.prg`), written from scratch according to the behaviour of `tbrowse.prg`, `tbcolumn.prg` and `browdb.prg` of xHarbour (with HB_EXTENSION and HB_COMPAT_C53). The screen layout and cursor movements match xHarbour; the row data are held in a cache of our own, and after stabilisation the data source stands on the record of the cursor row.

- `TBColumn`: `Block`, `Heading`, `Footing`, `Picture`, `Width`, `ColSep`, `HeadSep`, `FootSep`, `DefColor` (1 to 4 indexes), `ColorBlock`, `Cargo`, `PreBlock`, `PostBlock`, `SetStyle()`, `AddStyle()`; assigning a value of another type is ignored. Function `TBColumnNew()`.
- `TBrowse`: `New()`, `TBrowseNew()`, `TBrowseDB()` (the current work area); movements `Up()`, `Down()`, `PageUp()`, `PageDown()`, `GoTop()`, `GoBottom()`, `Left()`, `Right()`, `Home()`, `End()`, `PanLeft()`, `PanRight()`, `PanHome()`, `PanEnd()`; columns `AddColumn()`, `InsColumn()`, `SetColumn()`, `DelColumn()`, `GetColumn()` (also by heading), `GetColPos()`, `GetColName()`, `ColWidth()`; `Stabilize()`, `ForceStable()`, `RefreshAll()`, `RefreshCurrent()`, `Invalidate()`, `Configure()`, `Hilite()`, `DeHilite()`, `ColorRect()`; variables `ColorSpec`, `ColSep`, `HeadSep`, `FootSep`, `Border`, `Freeze`, `AutoLite`, `ColPos`, `RowPos`, `RowCount`, `ColCount`, `LeftVisible`, `RightVisible`, `HitTop`, `HitBottom`, `Stable`, `nTop`/`nLeft`/`nBottom`/`nRight`, `SkipBlock`, `GoTopBlock`, `GoBottomBlock`, `Cargo`; from Clipper 5.3 `ApplyKey()`, `SetKey()` (default keys as in xHarbour), `SetStyle()`, `Message`.
- The width of a column is the largest of the value and the heading and footing lines (`;` breaks lines), at most the width of the window; free space is divided before and after the columns. Numbers are on the right, logical values `T`/`F` in the middle, others on the left; rows after the last record are empty.
- `Stabilize()` draws everything at once and returns .T. (like xHarbour).

xHarbour behaviour that rHarbour imitates:

- A change of `ColSep` or a heading after the first display takes effect only after `Configure()`.
- `RowCount` right after `AddColumn()` does not count the heading of the first column (until the browser is displayed).
- Several `Down()` past the bottom edge leave the cursor on its row and scroll the data.
- After only some rows are drawn (for example `ColorRect()`), the cursor moves at most to the last drawn row.
- `RowPos := 1` of a stable browser means `GoTop()`.
- `ColorRect()` of a stable browser is not used when a key is waiting.

For the mouse see M8d3. The date with time type is missing.

## Behaviour according to xHarbour

- `?` and `??` print logical values as `.T.`/`.F.` (`hb_conOut()`); output to a device (`@ SAY`, `DevOut()`, `DispOut()`) as `T`/`F` (`hb_itemStringCon()`). Up to M7 rHarbour printed only `T`/`F` even with `?`; the golden tests are corrected.
- `?` goes to the screen only with SET CONSOLE ON, then to the ALTERNATE file (with SET ALTERNATE ON) and to the EXTRA file (`hb_conOutAlt()`). The file gets the extension `.txt`, with `ADDITIVE` it is appended to (over the final Chr(26)); on closing Chr(26) is written if `_SET_EOF` is on (the default outside Unix).
- Console output (`hb_gt_def_WriteCon()`): BEL, BS, CR, LF, wrapping at the right edge, scrolling the screen below the last row. `DevOut()` and `DispOutAt()` cut the text at the right edge and leave the cursor after the text even outside the screen.
- `DispBox()`: a box is up to 9 characters (corners and sides clockwise from the top left, then the fill); missing characters repeat the last one. The cursor goes inside the box; `HB_DispBox()` does not change the cursor.
- `SaveScreen()` stores 2 bytes per cell (character, colour); a region is limited to the screen and turned around if the order is reversed.
- `SetColor()` returns all five colours (`W/N,N/W,N/N,N/N,N/W`); an empty string sets the default, an empty item does not change the colour, `+` belongs to the foreground and `*` to the background (`W+/B*`).
- `OutStd()` and `OutErr()` on a terminal (TRM) write LF as CR LF, because GTTRM leaves ONLCR on for terminal output.
- Keyboard buffer: first the text from `KEYBOARD` (`;` is Enter), then keys from the device; a full buffer overwrites the last key. `Inkey( n )` with n < 0.01 waits without a limit (like Clipper).

## Verification against xHarbour

The golden tests `get_class` and `get_edit` (class `Get`: buffers, cursor positions, editing, screen output) and `get_read`, `get_read2` (READ with VALID/WHEN, RANGE, a date, a logical value, an array element, PRIVATE, SET KEY, CONFIRM, `__KillRead()`, ReadExit, a password with a caption and a message, `READ MSG AT`) have the output of a real xHarbour (`xhbmk -gtcgi`). Keys are supplied by `KEYBOARD`; `hb_KeyPut()` in xHarbour's GTCGI inserts an extra Enter.

The golden tests `tbrowse_keys`, `tbrowse_move`, `tbrowse_db`, `tbrowse_cols` and `tbrowse_freeze` store screen snapshots (text and colour attributes from `SaveScreen()`) with `tests/golden/tbsnap.ch` (so do `dbedit_udf`, `dbedit_modes` and `browse_edit`); their `.out` is the output of a real xHarbour with GTSTD (GTCGI in xHarbour does not write to the screen buffer).


The behaviour of M8b is compared with a real xHarbour (`references/xharbour` @ `13f796c`, built with `make_gnu.sh` on Linux). The tool `tools/gtcompare/` runs the same program compiled by xHarbour (GTTRM) and rHarbour (TRM) in a pseudoterminal of 25 × 80, sends the same keys and compares the screens including colours and the cursor position; for GTCGI it compares the outputs byte by byte. MENU TO, AChoice() (also with a user function), Alert(), SET KEY, WAIT, Inkey() blocks and Alt+C give the same screens. The output of the golden test `gt_wait` is the output of xHarbour with GTCGI, the screen of `gt_menu` matches GTTRM.

Procedure (Linux, needs gcc, make, bison and `pip install pyte`):

```sh
cp -r references/xharbour /tmp/xhbuild && cd /tmp/xhbuild
HB_MT= HB_WITHOUT_GTSLN=yes HB_WITHOUT_X11=yes HB_GPM_MOUSE=no \
HB_INSTALL_PREFIX=/tmp/xhinst C_USR="-w -fcommon -std=gnu89" ./make_gnu.sh install
cd - && export XHB_BIN=/tmp/xhinst/bin
tools/gtcompare/compare.sh trm test.prg '\x1b[B|SNAP|\r'   # keys separated by |
tools/gtcompare/compare.sh cgi test.prg
```

Differences:

- Alt+C in `Alert()`: xHarbour prints the levels `HB_GTALERT (0)` and `ALERT (187)` (a line of its `alert.prg`), rHarbour only `ALERT (0)`.
- Items of `AChoice()` given as an array are converted by printing the value, not by `hb_ValToStr()`.

## Browse() and DbEdit() (M8d2)

Functions of the rHarbour PRG library (`rharbour-compiler/lib/browse.prg`, `dbedit.prg`), written from scratch according to the behaviour of `browse.prg` and `dbedit.prg` of xHarbour.

- `DbEdit( [nTop], [nLeft], [nBottom], [nRight], [axColumns], [xUserFunc], [xPictures], [xHeadings], [xHeadSep], [xColSep], [xFootSep], [xFootings], [xPreBlock], [xPostBlock] )`:
  - A column is an expression (a string), a block or `{ xColumn, bColorBlock }`. Without columns all fields are shown, and memo fields are shown as `<Memo>`.
  - The user function is a name or a block and receives `nMode`, `nColPos` and the TBrowse object. Before the first key it is called with `DE_INIT` (-1). With `DE_EXCEPT` it is called for every key before the key is processed.
  - Keys typed in advance are processed before the call with `DE_INIT`.
  - The return value 3 turns on append mode (an undocumented Clipper mode). The value `DE_APPEND` is not in `dbedit.ch`, the same as in xHarbour.
  - Ctrl+Up and Ctrl+Down move a column.
  - When the user function changes, deletes or adds a record, the browser is redrawn.
  - Without a user function, or with `.T.`, Esc and Enter end browsing. With `.F.` the table is only displayed.
  - Errors: without a work area DBCMD/2001, an argument of a wrong type BASE/1127 with the operation and description swapped, as in xHarbour.
- `Browse( [nTop, nLeft, nBottom, nRight] )`:
  - A box with a status line (`Record n/m`, `<new>`, `<Deleted>`, `<bof>`, `<none>`).
  - Enter or a character key edits the cell with a GET. After Enter the cursor moves to the next column, after the last column to the next row (an xHarbour extension).
  - Del deletes and recalls a record. Down on the last record adds a new one. Ins toggles insert mode.
  - In a read-only table a beep sounds instead of editing.
  - A memo field is edited with `MemoEdit()` in a framed window with the heading `[ FIELD ]` in the middle of the browser. It is saved only after Ctrl+W.
- `common.ch` (`DEFAULT … TO`, `ISNIL()`…), `HB_IsNil()`, `HB_IsNumeric()`, `HB_IsLogical()`, `HB_IsDate()`, `HB_IsDateTime()`, `HB_IsTimeStamp()`, `HB_IsBlock()`, `HB_IsPointer()`, `HB_IsString()`, `HB_IsChar()`, `HB_IsMemo()`, `HB_IsArray()` (.F. for an object), `HB_IsObject()`, `HB_IsHash()`, `HB_IsNull()`.
- `KEYBOARD Chr( 0 )`: a null key is discarded on reading and `Inkey()` sets `LastKey()` to 0. `NextKey()` discards it and returns 0. DbEdit() uses this to reset `LastKey()` before the call with `DE_IDLE`.
- TRM: after `DispEnd()` the cursor returns to the place according to `SetPos()`. At the end of the program a line break is written if the cursor is not at the start of a line (like GTTRM).

## Mouse (M8d3)

- The TRM driver turns on mouse reporting of the terminal (xterm 1002 and SGR 1006) and reads both encodings, SGR and the older X10 (`ESC [ M`) used by GTTRM of xHarbour. At the end it turns reporting off. Text in the terminal is then selected with the mouse and Shift.
- The WIN driver turns on `ENABLE_MOUSE_INPUT` and reads the `MOUSE_EVENT` records of the console.
- Every report produces keys as in xHarbour: first `K_MOUSEMOVE` when the position changes, then the wheel (`K_MWFORWARD`, `K_MWBACKWARD`) and finally the buttons that changed (`K_LBUTTONDOWN`/`UP`, `K_RBUTTONDOWN`/`UP`, `K_MBUTTONDOWN`/`UP`). A press within `MDblClk()` ms (default 168) after the previous press of the same button gives `K_LDBLCLK` and similar.
- Mouse keys pass through `Inkey()` only according to `SET EVENTMASK` (default `INKEY_KEYBOARD`) or the mask in the argument. Keys inserted with `KEYBOARD` are not filtered by the mask, the same as in xHarbour.
- Functions: `MPresent()` (.T. only for TRM and WIN), `MRow()`, `MCol()`, `MSetPos()` (only remembers the position), `MLeftDown()`, `MRightDown()`, `MSetCursor()`, `MShow()`, `MHide()` (visibility is only remembered), `MDblClk()`, `MSaveState()`, `MRestState()`, `MSetBounds()` (does nothing, like the xHarbour drivers), `NumButtons()` and `SetMouse()` (Xbase++).
- TBrowse:
  - `HitTest( nRow, nCol )` returns the `HT*` codes from `button.ch`. It counts heading rows from the outer top row even if the browser has a box (like xHarbour).
  - `mRowPos` and `mColPos` with `SET EVENTMASK` other than `INKEY_KEYBOARD` test the current mouse position.
  - The default keys of `ApplyKey()` include the wheel (moving up and down over the browser) and `K_LBUTTONDOWN` (`TBMouse()` moves the cursor to the cell).
- `MENU TO` (M8d4, after `menuto.prg`): a mouse movement (`K_MOUSEMOVE`, only with `SET EVENTMASK` including movement) over a prompt selects it. A click or double click selects the prompt under the mouse and ends the menu; a click outside the prompts ends the menu with the current prompt, as in xHarbour.
- `AChoice()` (M8d4, after `achoice.prg`): the wheel scrolls like PgUp and PgDn, a click moves the selection to the item under the mouse (only an available one), a double click chooses it. With a user function a double click sets `LastKey()` to Enter and the function receives `AC_EXCEPT`; a click alone does not call the function. A click outside the window does nothing.
- READ (M8d4, after `tgetlist.prg` with HB_COMPAT_C53): a click in the active GET moves the cursor to the column under the mouse. A click in another GET goes to it, but only if VALID of the active GET and WHEN of the target GET pass (`HBGetList:HitTest()`, state `GE_MOUSEHIT`). The function `HitTest( aGetList, nRow, nCol )` calls the test of the active READ. The mouse does not work in a GET with a password.

## CT windows (M8e1)

Windows of the CT library (Clipper Tools) according to `source/ct/ctwin.c` and `ctwfunc.c` of xHarbour. The code is in `gt/ctwin.rs` (windows in the terminal core) and `rtl/ctwin.rs` (functions).

- A window has its own contents, cursor, colours (`SetColor()`), cursor shape and margins. The coordinates of `@ SAY`, `SetPos()`, `Row()`, `Col()`, `MaxRow()`, `MaxCol()`, `SaveScreen()`, `Scroll()`, `DispBox()`, `MRow()` and `MCol()` apply inside the margins of the current window.
- The screen shows the windows according to a map: in every cell the top window, or the shadow of the window above it. A shadow (`WSetShadow()`) changes only the colour of the cells below it; a new window with a shadow starts cleared.
- Window 0 is the screen below the windows. Writing to window 0 (`?`, `@ SAY`, `RestScreen()`) goes to the window that is on top at that place, and `SaveScreen()` in window 0 reads what the screen shows. xHarbour does the same.
- After the first call of `WOpen()`, `WBoard()`, `WMode()`, `WStep()`, `CtwInit()` or `CtwLastKey()` the CT rules apply to the screen as well: a column past the edge stops one position after it, a negative column is counted from the end of the previous row, a row above the top edge stops at the edge and console output above the screen does not scroll.
- `WBox()` draws a box along the edge of the window and enlarges the margins by one character; `WFormat()` changes the margins, without arguments it removes them.
- `WBoard()` limits the area for windows, `WMode()` allows a window to extend past the edge of the area on individual sides.
- `SetClearA()`, `SetClearB()`: the colour and character with which a window is cleared; `HB_Scroll()` without a character fills with the character of `SetClearB()`.
- `WList()` returns window numbers from bottom to top as characters and `Chr( 0 )` for the screen. `WSetMove()` and `WStep()` are only remembered.
- At the end of the program the windows are closed and the terminal shows the screen below them (the DUMP driver prints what is visible).

Differences from xHarbour:

- `WMove()` and `WCenter()` redraw the screen at once. xHarbour waits for the next output after `WMove()` and after `WCenter()` it shows the window in the new place only after another change of windows.
- `WAlias()` moves the current window to a new number. xHarbour leaves the current window at the old number and the next output crashes the program.
- Functions for a window (`WBox()`, `WMove()`, `WRow()`…) refuse a window whose number is greater than the number of open windows, the same as xHarbour.

`Alert()` (M8e2): once CT windows have been started, `Alert()` opens a CT window in the middle of the screen (after `hb_ctw_gt_Alert()`), regardless of the current window. The window has a single box and a shadow according to `WSetShadow()`. The message is broken only at line ends (`;`), the buttons have no spaces around them and are separated by three spaces. The choice is made with arrows, Tab, Enter, the space bar, the first letter or a mouse click; Esc returns 0.

The `ctw_*` rewrites of functions from `ctwin.ch` are missing; xHarbour does not use them anyway.

## Clipper 5.3 controls (M8c3a, M8c3b, M8c3c)

Classes of the rHarbour PRG library (`rharbour-compiler/lib/guictrl.prg`, `listbox.prg`), written from scratch according to the behaviour of `checkbox.prg`, `pushbtn.prg`, `radiobtn.prg`, `radiogrp.prg`, `scrollbr.prg` and `listbox.prg` of xHarbour. Reading in READ is in `getsys.prg` (`GuiReader()`).

- `@ r, c GET lVar CHECKBOX [CAPTION] [MESSAGE] [COLOR] [FOCUS] [STATE] [STYLE]`: a check box `[√]`, the space bar toggles it.
- `@ r, c GET xVar PUSHBUTTON [CAPTION] [STATE] [STYLE]`: a button `<…>` (a style of 2 characters) or in a box (a style of 8 characters). The space bar or Enter runs the block `STATE`.
- `@ t, l, b, r GET xVar RADIOGROUP aButtons [CAPTION]`: a group of radio buttons in a box (double when it has focus). The up and down arrows select, the letter after `&` selects a button. A numeric variable receives the position, a character one the data of the button (`RadioButto( r, c, cCaption, cData )`, without data the caption without `&`).
- Tab, Shift+Tab, Enter, PgUp/PgDn, Ctrl+W, Esc and Alt+letter (the accelerator of the caption) behave as in a GET. A mouse click on a control operates it, a click on another GET goes to it.
- Functions and classes: `CheckBox()`, `PushButton()`, `RadioButto()`, `RadioGroup()`, `ScrollBar()` (vertical and horizontal, `Display()`, `Update()`, `HitTest()`), `HBCheckBox`, `HBPushButton`, `HBRadioButton`, `HBRadioGroup`, `HBScrollBar`, `GuiReader()`, `GuiApplyKey()`, `GuiGetPreValidate()`, `GuiGetPostValidate()`, `__Caption()`. `ClassName()` returns the Clipper names (`CHECKBOX`, `PUSHBUTTON`, `RADIOBUTTO`, `SCROLLBAR`), for the group `HBRADIOGROUP`.

- `@ t, l, b, r GET xVar LISTBOX aItems [CAPTION] [MESSAGE] [COLOR] [FOCUS] [STATE] [DROPDOWN] [SCROLLBAR]` (M8c3b): a list in a box, the items are strings or `{ cText, cData }`. Arrows select, a letter selects the next item starting with that letter, the mouse selects and moves the scroll bar. With `DROPDOWN` the first row shows the selected item and the button `Chr( 31 )`; the space bar or a click on the button opens the list. A numeric variable receives the position, a character one the data of the item (without data, the text).
- `@ t, l, b, r GET xVar TBROWSE oBrowse [ALIAS a] [MESSAGE]` (M8c3b): the browser receives the keys; Tab, Shift+Tab, Enter, Esc and Ctrl+W that it does not process leave the GET (`TBReader()`).
- `ListBox()`, `HBListBox` (`AddItem()`, `InsItem()`, `DelItem()`, `FindText()`, `FindData()`, `Select()`, `NextItem()`, `PrevItem()`, `Open()`, `Close()`, `Scroll()`, `HitTest()` …), `TBReader()`.

Differences from xHarbour:

- The button of a drop-down list is `Chr( 31 )` on all systems. Outside Windows, xHarbour changes it to `Chr( 240 )` after creation.
- `HBListBox`: `DelItem()` deletes the item (xHarbour deletes inside the item), `InsItem()` also inserts before the last item, `Scroll()` after a click on the scroll bar always moves the thumb as well and block scrolling up works (xHarbour crashes there on a non-existent `::bitmap`), `nTopItem` is the same as `TopItem`.
- `HBRadioGroup:HitTest()` returns `HTBOTTOM` at the bottom edge and `HTBOTTOMRIGHT` in the bottom right corner according to `button.ch`. xHarbour has them swapped.
- `HBRadioGroup:InsItem()` inserts a button. In xHarbour it never does (it compares the class name `RADIOBUTTN`).
- `GuiGetPreValidate()` and `GuiGetPostValidate()` call WHEN and VALID of the control. In xHarbour the first calls WHEN of an ordinary GET and the second a method that does not exist.

### Menus (M8c3c)

Classes in `rharbour-compiler/lib/menusys.prg`, written from scratch according to the behaviour of `tmenuitm.prg`, `tpopup.prg`, `ttopbar.prg` and `mssgline.prg` of xHarbour.

- `MenuItem( cCaption, bBlock | oPopUp, nShortcut, cMessage, nID )` (`HBMenuItem`): an item; `MENU_SEPARATOR` (`button.ch`) is a separator. `Checked` shows the mark `√`, an item with a submenu has `►`.
- `Popup( [nTop, nLeft, nBottom, nRight] )` (`PopUpMenu`): a drop-down menu in a box (`Border`, by default single with the separator `SEPARATOR_SINGLE`). Without coordinates the top bar places it below its item and a nested one next to its item (`SetCoors()`), always on the screen.
- `TopBar( nRow, nLeft, nRight )` (`TopBarMenu`): the top bar, items two columns apart.
- `MenuModal( oTopBar, nSelection, nMsgRow, nMsgLeft, nMsgRight, cMsgColor, GetList )`: choosing from a menu. Arrows, Enter, Esc (closes a submenu, on the bar returns -1), the letter after `&` in a submenu, Alt+letter on the bar, keyboard shortcuts (`nShortcut`) in the whole menu, the mouse (click, dragging with the button pressed). It returns the `nID` of the executed item. After an item is executed the menu always ends. With `nSelection` 0 the first key decides (one other than an accelerator and a shortcut selects the first item). The message line shows `cMessage` of the current item. With `GetList`, Alt+letter of a GET caption and a click on a GET leave the menu and READ goes to that GET.
- `READ MENU oTopBar`: Alt+letter of the bar or a click on the bar opens the menu from a GET; menu shortcuts work in a GET as well.
- Methods as in Clipper: `AddItem()`, `InsItem()`, `DelItem()`, `SetItem()`, `GetItem()`, `GetFirst()`/`GetLast()`/`GetNext()`/`GetPrev()`, `GetAccel()`, `GetShortct()`, `HitTest()`, `Select()`, `Display()`, `Open()`/`Close()`/`IsOpen()` of a submenu, `IsShortcut()`, `IsQuick()`, `ModalGet()`, `Modal()`.

Preserved peculiarities of xHarbour: `TopBarMenu:Select()` of the current item deselects it (so `MenuModal()` with the same item that stayed current after the previous run starts without a selected item), after Esc on the bar and after an item is executed the bar item stays highlighted, `DelItem()` of the bar does not recompute the columns of the other items.

Differences from xHarbour:

- A click on the bar during READ MENU opens the clicked item with its submenu. xHarbour opens the menu without a selected item and waits for another key (it passes an unfilled item number).
- `Accelerator( GetList, nKey, oMsg )` works. In xHarbour it passes the arguments in a different order and `MenuModal()` with `GetList` crashes on Alt+letter.
- When `MenuModal()` ends with the very first key (a shortcut) or on a disabled item, it restores the cursor, its shape and the message line as after a normal end. xHarbour leaves them (the cursor stays hidden).
- `TopBarMenu:InsItem( 1, … )` inserts an item at the beginning (xHarbour crashes).

## MemoEdit() and HBEditor

Functions and classes of the rHarbour PRG library (`rharbour-compiler/lib/memoedit.prg`), written from scratch according to the behaviour of `memoedit.prg`, `teditor.prg` and `ttextlin.prg` of xHarbour. The functions for memo lines (`MemoLine()`, `MLCount()`…) are described in [rtl.md](rtl.md).

- `MemoEdit( [cString], [nTop], [nLeft], [nBottom], [nRight], [lEditMode], [cUserFunction], [nLineLength], [nTabSize], [nTextBuffRow], [nTextBuffColumn], [nWindowRow], [nWindowColumn] )`:
  - The default window is the whole screen, a tab is 3 spaces (tabs in the text are replaced with spaces), line length = window width. A negative line length turns wrapping off (lines of up to 255 characters), otherwise the length is at least 6.
  - Ctrl+W saves and returns the text with wrapped lines ended by a soft line ending (`Chr( 141 ) + Chr( 10 )`) and the others by the line ending of the system. Esc returns the original text. With a changed text and `SET SCOREBOARD ON`, Esc asks `(Abort Edit? Y/N)`.
  - Keys: arrows, Ctrl+arrows (word), Home/End, Ctrl+Home/End, PgUp/PgDn, Ctrl+PgUp/PgDn, Enter, Del, Backspace (joins lines), Tab, Ins (insert mode, `<insert>` on row 0 with the scoreboard), Ctrl+Y (deletes a line), Ctrl+T (deletes a word), Ctrl+N (inserts a line). Typing past the edge wraps the paragraph. The mouse wheel scrolls by a line.
  - With `lEditMode` .F. the text can only be viewed. With a logical user function the text is only displayed and the cursor ends on the row `nBottom`.
  - The user function (a name) receives the mode, row, column (from 0) and the editor object. The modes and return values are in `memoedit.ch` (`ME_INIT` is repeated until the function returns `ME_DEFAULT`; `ME_IDLE`; `ME_UNKEY`/`ME_UNKEYX` for keys the editor does not know; `ME_IGNORE`, `ME_DATA`, `ME_TOGGLEWRAP`, `ME_TOGGLESCROLL`, `ME_WORDRIGHT`, `ME_BOTTOMRIGHT`, 1–31 = the action of that key).
  - `SetKey()` blocks take precedence. Argument errors: BASE/1127 with the description `<arg> Argument type error`, operation `MEMOEDIT`.
- The class `HBEditor` (the editor core, it can be inherited: `KeyboardHook()`, `IdleHook()`, `LineColor()`), `HBTextLine` (a line: `cText`, `lSoftCR`), `TMemoEditor` (the editor of `MemoEdit()`).

Differences from xHarbour:

- rHarbour has no extended key codes (`HB_EXT_INKEY`), so selecting text with Shift and the clipboard are missing (`ME_PASTE` does nothing). Ctrl+letters have Clipper codes: Ctrl+End = Ctrl+W saves, Ctrl+A = Home and so on. xHarbour in GTTRM distinguishes these keys with extended codes, and `LastKey()` in the user function returns a value above 512 after Ctrl+letter.
- Ctrl+B (reformatting a paragraph) is missing for now.
- When viewing (`lEditMode` .F.), Esc ends the editor at once and the user function does not receive it, as in Harbour. xHarbour calls it with Esc (`ME_UNKEY`), so a program that itself inserts Esc after PgDn to show the next page would end.
- `Browse()` in xHarbour with GTTRM does not save a memo (it compares `LastKey()` with Ctrl+W without extended codes), rHarbour saves it after Ctrl+W like Clipper.

## Not available yet

- Changing the window size at run time, the clipboard, `HB_SetKeyCP()`.
- Ctrl+Break (`HB_BREAK_FLAG`). Alt+D works when debugging, see [debugging.md](debugging.md).
- `HB_SetKeyGet()`, `HB_SetKeySave()`, `HB_SetKeyCheck()`, `HB_SetKeyArray()` and the third argument of `SetKey()`: the xHarbour documentation describes them, but the library does not compile them without `HB_EXTENSION` in C.
- An error on creating the ALTERNATE/EXTRA file (TERM 2013/2015) offers only the default action, not a retry.
