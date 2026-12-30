# Calling libraries and OLE

A PRG program can call functions in dynamic libraries (`.dll`, `.so`) and control other programs through OLE (Excel, Word, Outlook, databases through ADO). The names of functions and commands come from both Harbour and xHarbour, so old sources compile unchanged. No other library is added to the EXE.

| | Windows | Linux |
| --- | --- | --- |
| library calls | yes | yes |
| OLE | yes | no, creating an object returns `NIL` |

## Calling library functions

### Harbour

```
#include "hbdyn.ch"

? hb_DynCall( { "GetTickCount", "kernel32.dll", HB_DYN_CTYPE_LONG_UNSIGNED } )

cText := Space( 260 )
nLength := hb_DynCall( { "GetWindowsDirectoryA", "kernel32.dll", HB_DYN_CTYPE_INT }, @cText, 260 )
```

| Function | Meaning |
| --- | --- |
| `hb_DynCall( { cFunction, cLibrary \| pLibrary [, nOptions [, nType1, …] ] }, … )` | calls a function; options and types are in `hbdyn.ch` |
| `hb_libLoad( cLibrary )`, `hb_libFree( pLibrary )` | loads and releases a library |
| `hb_libError()` | text of the last error |
| `hb_libGetFunSym()` | always `NIL`: libraries with Harbour functions (harbour.dll) cannot be loaded; for `.hrb` files see [modules.md](modules.md) |

### xHarbour

| Function | Meaning |
| --- | --- |
| `DllLoad()`, `LoadLibrary()`, `LibLoad()` | loads a library |
| `DllUnload()`, `FreeLibrary()`, `LibFree()` | releases it |
| `GetProcAddress( pLibrary, cFunction )` | address of a function |
| `DllCall( cLibrary \| pLibrary, nOptions, cFunction \| pFunction, … )` | calls a function; options `DC_*` are in `hbdll.ch` |
| `DllPrepareCall( cLibrary, nOptions, cFunction )`, `DllExecuteCall( pCall, … )` | the same in two steps, for repeated calls |
| `CallDll( pFunction, … )` | calls a function by its address |
| `GetLastError()`, `SetLastError()` | the Windows error code after the last call (`errno` on Linux) |

### Commands from hbdll.ch

```
#include "hbdll.ch"

IMPORT GetTickCount() FROM kernel32.dll
DECLARE integer GetWindowsDirectory IN kernel32 AS "GetWindowsDirectoryA" string @cBuf, integer nLen
DLL32 FUNCTION SysDir( cBuf AS LPSTR, nLen AS LONG ) AS LONG PASCAL FROM "GetSystemDirectoryA" LIB "kernel32.dll"
```

Each command creates an ordinary function. The library is loaded on the first call.

### How values are passed

- A number with decimals goes as a `double`, other numbers as integers, a logical value as 0 or 1, `NIL` as zero.
- A string goes as a pointer to the text. With `@`, what the function left there is stored back in the variable. The program prepares the space in advance, for example with `Space( 260 )`.
- At most 15 parameters. Structures are passed as a string of bytes; `cstruct.ch` is not available yet.
- A 32-bit library cannot be called from a 64-bit program. Its 64-bit version is needed. Building `rharbour` as 32-bit (`i686-pc-windows-msvc`) should work, but it has not been tried on Windows.

> A wrong number or type of parameters can crash the program, the same as in C. Neither the compiler nor the runtime can detect it.

## OLE

### Harbour

```
oExcel := win_oleCreateObject( "Excel.Application" )
IF Empty( oExcel )
   ? "Excel is not available:", win_oleErrorText()
   RETURN
ENDIF
oExcel:Workbooks:Add()
oExcel:ActiveSheet:Cells( 1, 1 ):Value := "Hello"
oExcel:Visible := .T.
```

- `win_oleCreateObject( cClass )` creates an object, `win_oleGetActiveObject( cClass )` finds a running one. If that is not possible, they return `NIL`.
- `win_oleClassExists()`, `win_oleError()` and `win_oleErrorText()` tell whether a class exists and how the last operation ended.
- `o[ x ]` is the default property, `FOR EACH x IN oCollection` goes through a collection.
- A hash as the first argument passes parameters by name: `oBook:SaveAs( { "Filename" => cFile } )`.
- The functions starting with `__ole` and the types `WIN_VT_*` from `hbole.ch` pass an exact type, for example a two-dimensional array for a range of cells:

```
oSheet:Range( "A1:C2" ):Value := __oleVariantNew( WIN_VT_VARIANT + WIN_VT_ARRAY, { { 1, 2, 3 }, { 4, 5, 6 } }, 2, 3 )
```

Texts are converted according to the code page of the program.

### xHarbour

- `CreateObject( cClass )`, `GetActiveObject( cClass )` and the class `TOleAuto`. If an object cannot be created, an error occurs that `TRY … CATCH` catches.
- `VTWrapper( nType, x )` and `VTArrayWrapper( nType, a )` pass a value of an exact type (`vt.ch`), `OleDefaultArg()` stands for an omitted argument.
- `OleError()`, `Ole2TxtError()`, `OleExceptionDescription()`, `IsOleObjectRegistered()` and other functions from `win32ole.prg`.
- Texts are in the Windows code page (1250 for Czech) as in xHarbour; older programs convert them themselves with `HB_OemToAnsi()`.

### When an object ends

An object is released when the program stops using it. rHarbour finds that out during memory cleanup: while working with OLE within about a tenth of a second, before waiting for a key and at the end of the program. Harbour and xHarbour release it at once. When the moment matters (Excel must end before a file is deleted), `hb_gcAll( .T. )` helps, and for `TOleAuto` also `o:Release()`.

## FOR EACH over your own objects

A collection can also be an object of a PRG class:

- with a method `OPERATOR "FOR EACH"` (xHarbour, constants `FOREACH_*` from `hboo.ch`),
- with the methods `__enumStart()`, `__enumSkip()` and `__enumStop()` (Harbour).

`FOR EACH … DESCEND` goes backwards.

## Differences from the originals

- `Empty()` of a released library is `.T.` (`.F.` in Harbour).
- Numbers with decimals are passed correctly in a 64-bit program; `hb_DynCall()` in Harbour sends them to the wrong registers there.
- `DllPrepareCall()` of an unknown function ends with error BASE/2010, xHarbour shows a message window.
- The calling convention (`DC_CALL_CDECL`, `DC_CALL_STD`) has no influence on the result, rHarbour chooses the right one itself.
- Parameter types in the commands from `hbdll.ch` are not taken into account, the type of the value decides. Of the result types only `FLOAT` and `DOUBLE` are recognised.
- `__enumIndex()` in a loop over an OLE object starts with one, in Harbour with zero.
- A `TOleAuto` error describes the cause even where xHarbour, after another attempt, reports only `DISP_E_MEMBERNOTFOUND`.

## Missing

- Object events (ActiveX, `win_axInit()`), your own OLE server.
- Structures from `cstruct.ch` and `wintypes.ch`, callbacks (a PRG function passed to a library).
- The rest of the hbwin library (`win_prn*`, `wapi_*` except `wapi_GetLastError()` and `wapi_SetLastError()`).

## How it was verified

Library calls and Harbour OLE are compared with a real 64-bit Harbour under Wine; the same test runs on Linux. The class `TOleAuto` follows the xHarbour source and was tried under Wine. Excel was started with `CreateObject()` on real Windows; Word and ADO have not been tried.
