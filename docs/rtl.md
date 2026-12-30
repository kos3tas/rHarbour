# Runtime library (M6)

RTL functions live in the crate `rharbour-runtime` (`src/rtl/*.rs`); functions that need the VM (calling blocks, the stack) are in `rharbour-vm/src/natives.rs`. The comment of every function refers to the xHarbour source it was written from (`references/xharbour` @ `13f796c`). The code follows the documentation and those sources; adopted parts are listed in [NOTICE.md](../NOTICE.md).

## Modules

| Module | Functions |
| --- | --- |
| `rtl/string.rs` | `SubStr`, `Left`, `Right`, `Trim`, `RTrim`, `LTrim`, `AllTrim`, `Space`, `Replicate`, `Chr`, `Asc`, `At`, `RAt`, `PadR`, `PadL`, `PadC`, `Pad`, `StrTran`, `Stuff`, `IsDigit`, `IsAlpha`, `IsUpper`, `IsLower`, `IsAlNum`, `IsSpace` |
| `rtl/math.rs` | `Abs`, `Int`, `Round`, `Max`, `Min`, `Mod`, `Sqrt`, `Exp`, `Log`, `StrZero`, `Val` |
| `rtl/mod.rs` | `Str`, `ValType`, `Len`, `Empty`, `hb_Default`, `hb_DefaultValue` (Harbour) |
| `rtl/console.rs` | `QOut`, `QQOut`, printing to a printer (`PRow`, `PCol`, `SetPrc`, `__Eject`, output of `?` and `@ SAY` with `SET PRINTER`/`SET DEVICE`) and terminal functions (M8, described in [terminal.md](terminal.md)) |
| `printer.rs` | printing device: a file, a pipe to `lpr` (Unix) or a raw job of the Windows spooler; head position `PRow()`/`PCol()` |
| `rharbour-vm/src/term.rs` | wait states with blocks: `Inkey`, `SetKey`, `WAIT`, `MENU TO`, `AChoice`, Alt+C (M8b); background tasks `hb_IdleAdd`, `hb_IdleDel`, `hb_IdleState`, `hb_IdleSleep` (they run about ten times a second while the program waits for a key) |
| `rtl/dates.rs` | `Date`, `CToD`, `DToC`, `DToS`, `SToD`, `Year`, `Month`, `Day`, `DoW`, `CMonth`, `CDoW`, `Time`, `Seconds` |
| `rtl/transform.rs` | `Transform()` and the whole PICTURE logic (`@` functions and the template) |
| `rtl/array.rs` | `Array`, `AAdd`, `ASize`, `ATail`, `AIns`, `ADel`, `AFill`, `AClone`, `ACopy` |
| `rtl/set.rs` | `Set()` with all specifiers of Clipper and xHarbour (`set.ch`); `__SetCentury()` |
| `rtl/cdp.rs` | code pages, see [code-pages.md](code-pages.md) |
| `rtl/hash.rs` | `Hash`, `HGetPos`, `HHasKey`, `HGet`, `HSet`, `HDel`, `HGetKeyAt`, `HGetValueAt`, `HSetValueAt`, `HGetPairAt`, `HDelAt`, `HGetKeys`, `HGetValues`, `HFill`, `HClone`, `HSet/GetCaseMatch`, `HSet/GetAutoAdd`, `HSetPartition`, `HGetPartition`, `HAllocate`, `HSet/GetAACompatibility`, `HAAGetKeyAt`, `HAAGetValueAt`, `HAASetValueAt`, `HAADelAt`, `HAAGetPos`, `HAAGetRealPos`, `HGetVAAPos` |
| `rharbour-vm/src/natives.rs` | also `HEval`, `HScan`, `HCopy`, `HMerge` (they call blocks) |
| `rtl/files.rs` | `FOpen`, `FCreate`, `HB_FCreate`, `FRead`, `FWrite`, `FError`, `FClose`, `FErase`, `FRename`, `FSeek`, `FReadStr`, `HB_F_Eof`, `HB_FCommit`, `CurDir`, `DirChange`, `MakeDir`, `DirRemove`, `File`, `IsDirectory`, `MemoRead`, `MemoWrit`, `HB_MemoWrit`, `Directory`, `HB_OsPathSeparator`, `HB_OsPathListSeparator`, `HB_OsDriveSeparator`, `HB_OsFileMask` |
| `rtl/memo.rs` | `MemoLine`, `MLCount`, `MLPos`, `MLCToPos`, `MPosToLC`, `MemoTran`, `HardCR` |
| `rtl/ct/` | Clipper Tools (CT3) functions after `source/ct/` of xHarbour: dates (`BoM`, `EoM`, `BoQ`, `EoQ`, `BoY`, `EoY`, `WoM`, `Dmy`, `Mdy`, `AddMonth`, `Doy`, `IsLeap`, `DaysToMonth`, `DaysInMonth`, `Quarter`, `LastDayOM`, `NToCDoW`, `NToCMonth`, `CToDoW`, `CToMonth`, `Week`, `TimeValid`, `TimeToSec`, `SecToTime`, `WaitPeriod`, `MilliSec`), strings (`Center`, `CharOnly`, `WordOnly`, `CharRem`, `WordRem`, `CharMirr`, `CharMix`, `CharRepl`, `AtRepl`, `CountLeft`, `CountRight`, `PosDel`, `PosIns`, `PosRepl`, `AscPos`, `ValPos`, `SetAtLike`, `CSetAtMuPa`), tokens (`Token`, `NumToken`, `AtToken`, `TokenLower`, `TokenUpper`, `TokenSep`, `TokenInit`, `TokenNext`, `TokenNum`, `TokenEnd`, `TokenExit`, `TokenAt`), numbers and bits (`NToC`, `CToN`, `Floor`, `Ceiling`, `Sign`, `Log10`, `Fact`, `Pi`, `Sin`, `Cos`, `Tan`, `Atan`, `RToD`, `DToR`, `IsBit`, `SetBit`, `ClearBit`, `NumAnd`, `NumOr`, `NumXor`, `NumNot`, `Crypt`, `NToColor`, `ColorToN`, `Random`, `Rand`) and `hb_Random`, `hb_RandomInt`, `hb_RandomSeed`. The state between calls (tokens, `SetAtLike`, random numbers) is in `Settings::ct` |
| `rtl/ct/files.rs` | CT files and disks: `DeleteFile`, `DirMake`, `DirName`, `DriveType`, `FileMove`, `RenameFile`, `NumDiskL`, `NetDisk`, `FileSeek`, `FileAttr`, `SetFAttr`, `FileSize`, `FileDate`, `FileTime`, `SetFDaTi`, `FileDelete`, `FileCopy`, `FileCOpen`, `FileCCont`, `FileCClose`, `FileAppend`, `FileCDati`, `StrFile`, `FileStr`, `ScreenFile`, `FileScreen`, `SetFCreate`, `CSetSafety`, `FilesMax`, `TrueName`, `Volume`, `GetVolInfo`, `VolSerial` |
| `rtl/ct/screen.rs` | CT screen effects: `SayDown`, `SayMoveIn`; in `rtl/ct/files.rs` also `Network`, `PrintReady`, `IsPrinter`, in `rtl/ct/dates.rs` `SetTime` |
| `rtl/ct/chars.rs`, `positions.rs`, `errors.rs` | the rest of the CT string functions (L12): `CharAdd`, `CharAnd`…, `CharSort`, `CharPack`, `CharSwap`, `WordRepl`, `Expand`, `PadLeft`, `RemAll`, `ReplAll`, `RangeRepl`, `TabExpand`, `AtNum`, `AtAdjust`, `PosAlpha`, `PosDiff`, `StrDiff`…; `CSetArgErr` with codes from `cterror.ch`, `CSetRef` |
| `rtl/ct/math.rs` | `ASin`, `ACos`, `Atn2`, `Cot`, `SinH`, `CosH`, `TanH`, `FV`, `PV`, `Payment`, `Periods`, `Rate`, `Celsius`, `Fahrenheit`, `Infinity`, `Mantissa`, `Exponent`, `SetPrec`, `FToC`, `CToF`, `XToC`, `BitToC`, `CToBit`, `NumRoL`, `NumMirr`, `Num…X`, `IntNeg`, `IntPos`, `Complement`, `Blank`, `InvertAttr` |
| `rtl/ct/video.rs` | texts and colours on the screen: `ScreenAttr`, `ScreenMix`, `SayScreen`, `ScreenStr`, `StrScreen`, `ScreenText`, `ClearWin`, `ClWin`, `ClearEol`, `ClEol`, `CharWin`, `ColorWin`, `ColorRepl`, `InvertWin`, `UnTextWin`, `SaySpread`, `ClearSlow`, `SaveCursor`, `RestCursor` |
| `rtl/ct/keymap.rs`, `system.rs` | key translation (`SetKXLat`, `GetKXLat`, `SetKXTab`, `GetKXTab`), `KSetCaps`…, `KbdStat`, `SetLastKey`, `SetDate`, `SetNewDate`, `SetNewTime`, `EnvParam`, `NetRedir`, `NetCancel`, `NetRmtName`, `NetPrinter`, `PrintSend`, `PrintStat`, `ToolVer`, `VideoType`… |
| `rharbour-compiler/lib/cttools.prg` | CT functions written in PRG: `GetInput`, `GetPassword`, `SaveGets`, `RestGets`, `CountGets`, `CurrentGet`, `GetFldRow`, `GetFldCol`, `GetFldVar`, `ShowTime`, `KeySec`, `KeyTime`, `TrapInput`, `TrapShift`, `InkeyTrap`, `ScreenMark`, `SaveSetKey`, `RestSetKey`, `CSetKey`, `CSetCurs`, `CSetCent`, `SetRC`, `Default`, `Enhanced`, `Standard`, `Unselected`, `FieldNum`, `FieldSize`, `FieldDeci`, `DbfSize`, `DiskFree`, `DiskTotal`, `DiskUsed`, `DiskReady`, `IsDir`, `FileValid`, `TempFile` |
| `rtl/six.rs`, `lzss.rs` | SIx Driver functions written natively: LZSS compression (`_sx_StrCompress`, `_sx_StrDecompress`, `Sx_FCompress`, `Sx_FDecompress`) and `Sx_Version` |
| `rharbour-compiler/lib/hbsix.prg` | the other `Sx_*` functions (orders, scopes, locks, `Sx_Rollback`, `Sx_Compress`…) on top of `dbOrderInfo()` and `dbInfo()`, for both DBFNTX and DBFCDX |
| `rtl/hb.rs` | Harbour 3.2 functions: `hb_ATokens`, `hb_TokenCount`, `hb_TokenGet`, `hb_Bit*`, `NumToHex`, `HexToNum`, `Bin2I`, `Bin2W`, `Bin2L`, `I2Bin`, `L2Bin`…, `Descend`, `hb_ntos`, `hb_LeftEq`, `hb_IsEvalItem`, `hb_FName*`, `hb_cdpExists`, `hb_cdpUniID`, `hb_processRun`, `hb_Run`, `__Run`, `wapi_ShellExecute`, `win_PrintFileRaw`, `win_PrinterPortToName`, `win_PrinterExists`, `win_PrinterGetDefault`; in `rtl/hash.rs` the names `hb_H*`, in `rtl/files.rs` `hb_MemoRead`, `hb_FileExists`, `hb_vfExists`, `hb_FGetAttr`, `hb_vfAttrGet`, in `rtl/array.rs` `hb_ADel`, in `rtl/console.rs` `hb_gtInfo` |
| `rtl/vfile.rs` | Harbour files as pointers: `hb_vfOpen`, `hb_vfRead`, `hb_vfReadAt`, `hb_vfWrite`, `hb_vfSeek`, `hb_vfSize`, `hb_vfLoad`, `hb_vfSave`…; `hb_vfErase`, `hb_vfRename`, `hb_vfTimeGet` and others are second names of functions in `files.rs`, `paths.rs` and `process.rs` |
| `rharbour-compiler/lib/ctget.prg` | `GetSecret()` (CT) |
| `rtl/nanforum.rs` | Nanforum: text files by lines (`FT_FUse`, `FT_FSkip`, `FT_FReadLn`, `FT_FWriteLn`…), `FT_GetE` |
| `rharbour-compiler/lib/nfdate.prg` | Nanforum: date, time, accounting and calendar periods |
| `rharbour-compiler/lib/nfmisc.prg` | Nanforum: arrays, texts, numbers, bits, printing, disks, settings |
| `rharbour-compiler/lib/nfscreen.prg` | Nanforum: colours, screen regions, windows, menus, viewers, keys, mouse |
| `rharbour-compiler/lib/nfadder.prg`, `nfclrsel.prg` | Nanforum: calculator `FT_Adder()`, colour selection `FT_ClrSel()`, the game `FT_Pegs()` |
| `rtl/xhb.rs` | xhb library: `StrDel`, `AtSkipStrings`, `HB_ReadLine`, `HB_TabExpand`, `HB_Checksum`, `TimeOfDay`, `HMS2D`, `FileStats`, registry (`GetRegistry`, `SetRegistry`), printers (`GetPrinters`, `XIsPrinter`…), clipboard (`gtSetClipboard`…), system log (`HB_Syslog*`), `OS_VersionInfo`, `MessageBox`; `Inet*` without `hb_` is in `rtl/inet.rs` |
| `rharbour-compiler/lib/xhbfunc.prg` | xhb library: `hb_Decode`, `sprintf`, `hb_DumpVar`, `TraceLog`, `hb_Background*`, `OS_IsWin*`, `QueryRegistry`, `dbMerge`, `dbModifyStructure`, `DBF2Text`, the names `xhb_*` and others |
| `rharbour-compiler/lib/xhbstream.prg`, `xhblog.prg`, `xhbtable.prg` | xhb library: streams `FileReader`, `FileWriter`; logging (`hblog.ch`); tables as objects `HBTable`, `HBOrder`, `HBRecord` and the functions `Net*` |
| `rharbour-compiler/lib/xhbhtml.prg`, `xhbform.prg`, `xhbjs.prg`, `xhbcgi.prg` | xhb library: HTML pages and forms, frames and JavaScript windows, CGI programs (`THtml`, `THtmlForm`, `THtmlFrameSet`, `JWindow`, `TJSList`, `TCgi`, `TCgiFile`) |
| `disk.rs` | drive type, network drives, attributes, disk space and system name (Win32 API, Linux) for `DiskSpace`, `hb_DiskSpace`, `Os` and CT |
| `fs.rs` | table of open files, DOS error code, wildcard search, the `SET DEFAULT` and `SET PATH` directories (the layer below `rtl/files.rs`) |
| `rtl/clipper.rs` | small Clipper functions: `SoundEx`, `Word`, `NetName`, `DosError`, `FKMax`, `FKLabel`, `NationMsg`, `IsAffirm`, `IsNegative`, `Memory`, `_NatSortVer`, `_NatMsgVer`, `__NoNoAlert` |
| `rharbour-vm/src/memvar.rs` | variables by name: `__MVGet`, `__MVPut`, `__MVExist`, `__MVScope`, `__MVPublic`, `__MVPrivate`, `__MVXRelease`, `__MVRelease`, `__MVClear`, `__MVSave`, `__MVRestore` (`.mem` files) and the Clipper names `__MSave`, `__MRestore`, `__MClear`, `__MRelease`, `__MXRelease` |
| `rharbour-vm/src/files.rs` | `__CopyFile` (`COPY FILE`; an error can be retried) |
| `rharbour-compiler/lib/clipcmd.prg` | `__TextSave`, `__TextRestore`, `__Dir`, `__TypeFile`, `ADir`, `__dbList` (`LIST`, `DISPLAY`), `__SetHelpK`, `__XHelp` |
| `rharbour-compiler/lib/frmlbl.prg` | `__ReportForm`, `__LabelForm` (`REPORT FORM`, `LABEL FORM`) |
| `regex.rs`, `rtl/regex.rs` | regular expressions: `hb_regex`, `hb_regexComp`, `hb_regexHas`, `hb_regexLike`, `hb_regexMatch`, `hb_regexSplit`, `hb_regexAll`, `hb_regexAtX`, `hb_regexReplace`, `hb_regexStrTran`, `hb_AtX`, `Wild2RegEx`, `WildMatch`, `hb_WildMatch`, `hb_WildMatchI`; operators `HAS` and `LIKE` |
| `rtl/json.rs` | `hb_jsonEncode`, `hb_jsonDecode` |
| `rtl/datehb.rs` | Harbour date and time: `hb_DateTime`, `hb_TToC`, `hb_CToT`, `hb_TToS`, `hb_SToT`, `hb_TSToStr`, `hb_StrToTS`, `hb_DToT`, `hb_TToD`, `hb_Week`, `hb_CDay`, `hb_TToSec`…, `hb_TSToUTC`, `hb_UTCToTS`; `AmPm`, `Days`, `ElapTime`, `TString`, `TSSecs` |
| `rtl/unicode.rs` | `hb_UTF8*`, functions by characters `hb_U*` and by bytes `hb_B*`, `AnsiToWide`, `WideToAnsi`, `hb_cdpInfo` and others |
| `rtl/valexp.rs`, `rharbour-vm/src/serial.rs` | values as text: `hb_ValToExp`, `hb_StrToExp`, `hb_CStr`, `hb_ValToStr`, `hb_Serialize`, `hb_Deserialize` and their family |
| `rtl/paths.rs` | Harbour paths, folders and files (`hb_Path*`, `hb_Dir*`, `hb_FCopy`, `hb_FGetDateTime`, `hb_FTempCreate`, `hb_FLock`, `hb_FReadLen`…) and those of xHarbour (`CurDirX`, `DefPath`, `DirectoryRecurse`, `HB_FReadLine`, `FParse`, `FParseEx`, `FParseLine`, `FWordCount`, `FLineCount`, `FCharCount`) |
| `rtl/stringhb.rs` | `hb_StrFormat`, `hb_StrReplace`, `hb_StrShrink`, `hb_StrXor`, `hb_StrDecodEscape`, `hb_StrCDecode`, `hb_AtI`, `AtI`, `hb_RAt`, `hb_Val`, `hb_ntoc`, `hb_ascii*`, `hb_ByteSwap*`, `IsAscii`, `IsCntrl`, `IsGraph`, `IsPrint`, `IsPunct`, `IsXDigit`, `IsNull` |
| `rtl/ziparc.rs`, `zip/` | ZIP archives step by step (`hb_zip*`, `hb_unzip*`), the deflate streams of all levels; `hb_ZipFile`, `hb_UnzipFile` and others are in `rharbour-compiler/lib/ziparc.prg`; described in [zip.md](zip.md) |
| `rtl/zip.rs`, `rtl/digest.rs` | compression in memory (`hb_ZCompress`, `hb_ZUncompress`, `hb_gzCompress`, `HB_Compress`, `HB_Uncompress`…) and checksums (`hb_CRC16`, `hb_CRC32`, `hb_CRC`, `hb_CRCCT`, `hb_Adler32`) |
| `rtl/system.rs` | `hb_SetEnv`, `SetEnv`, `hb_UserName`, `hb_UserLang`, `hb_osCPU`, `hb_osIsWin*`, `hb_Version`, `hb_RandStr`, `hb_RandInt`, `hb_RandNum`, `hb_CmdLine`, `hb_ACmdLine` and others |
| `rharbour-vm/src/exec.rs` | `HB_ExecFromArray`, `hb_IsFunction`, `hb_ForNext`, `RAScan`, `hb_WAEval`, `hb_FieldGet`, `hb_FieldPut`; in `rtl/array.rs` `ASplice`, `ARemove`, `AMerge`, `HB_AIns` |
| `rharbour-vm/src/hrb.rs` | loaded modules and the compiler at run time: `hb_hrb*`, `__hrb*`, `hb_compile`, `hb_compileBuf`, `hb_compileFromBuf`, see [modules.md](modules.md) |
| `rharbour-compiler/lib/convert.prg` | `CStr`, `CStrToVal`, `ValToPrg`, `ValToPrgExp`, `PrgExpToVal`, `ValToArray`, `ValToBlock`, `ValToCharacter`, `ValToDate`, `ValToHash`, `ValToLogical`, `ValToNumber`, `ValToType`, `HB_DeserialNext`, `hb_Alert` |
| `rharbour-compiler/lib/ini.prg` | INI files: `hb_iniNew`, `hb_iniRead`, `hb_iniReadStr`, `hb_iniWrite`, `hb_iniWriteStr`, `hb_iniSetComment` (Harbour), `HB_ReadIni`, `HB_WriteIni`, `HB_SetIniComment` (xHarbour) |
| `rtl/keys.rs`, `gt/ext.rs` | Harbour keys: `hb_keyCode`, `hb_keyChar`, `hb_keyStd`, `hb_keyMod`, `hb_keyVal`, `hb_keyExt`, `hb_keyClear`, `hb_keyIns`, `hb_keyLast`, `hb_keyNext`, `hb_keySetLast`; `hb_SetKey*` is in `rharbour-vm/src/term.rs` |
| `com.rs`, `rtl/hbcom.rs` | serial port: Harbour `hb_com*` functions on the same layer as `COM_*` of CT |
| `pipe.rs`, `rtl/process.rs` | started programs and pipes: `hb_processOpen`, `hb_processValue`, `hb_processClose`, `HB_OpenProcess`, `HB_CloseProcess`, `hb_PRead`, `hb_PWrite`; links `hb_FLink`, `hb_FLinkSym`, `hb_FLinkRead`; `hb_FIsDevice` |
| `cipher.rs`, `rtl/digest.rs` | `hb_SHA224`, `hb_HMAC_SHA224`, `hb_blowfish*`, `hb_MD5Encrypt`, `hb_MD5Decrypt`, `HB_Crypt`, `HB_Decrypt` |
| `lang/` | languages of `hb_langSelect()`, see [languages.md](languages.md); the texts are generated by `tools/gen_languages.py` |
| `rtl/extra.rs` | `hb_langName`, `hb_langErrMsg`, `hb_langMessage`, `hb_BuildDate`, `StrPeek`, `StrPoke`, `SecondsSleep`, `ThreadSleep` |
| `rharbour-vm/src/db/details.rs`, `db/aliases.rs` | `dbFieldInfo`, `dbRecordInfo`, `dbFileGet`, `dbFilePut`, `rddRegister`, `hb_dbExists`, `hb_dbDrop`, `hb_dbRename`, `hb_dbCreateTemp`, `Sx_SetTrigger`, `Sx_MemoPack`; ten-character Clipper names and Summer '87 names |
| `rharbour-compiler/lib/clip53.prg`, `sixmore.prg`, `mvsave.prg` | helper functions of Clipper 5.3 (colours, menus, GET), the rest of `Sx_*` and `rdd_*`, `hb_mvSave` and `hb_mvRestore` |

## Numeric arguments

As a numeric argument (`hb_param( n, HB_IT_NUMERIC )`, `ISNUM()`) xHarbour also accepts a date and a one-character string (`HB_IS_NUMERIC` in `include/hbapi.h`). A date is read as a Julian day, a string as the code of its byte. rHarbour does the same through `Value::param_num()`. The exception is the first argument of `Str()`, which must be a real number (`HB_IS_NUMBER`), while `StrZero()` accepts even `"A"` (65).

The number of error arguments follows `hb_paramError()`: missing ones are filled with NIL (`Str()` always reports 3 arguments). The errors of `AEval` (2017), `AFill` (9999) and `ASize` (2023) are `hb_errRT_BASE` without substitution in xHarbour (without the S flag).

## Dates

- Type `D` is a Julian day (`i32`), an empty date is 0. The computations are in `date.rs` (`hb_dateEncode`/`hb_dateDecode`, `hb_dateFormat`).
- The literal is `{^ yyyy/mm/dd }` or, as in Harbour, `0dyyyymmdd` and `d"yyyy-mm-dd"`.
- `SET DATE [FORMAT] [TO]`, `SET DATE AMERICAN/ANSI/BRITISH/FRENCH/GERMAN/ITALIAN/JAPANESE/USA`, `SET CENTURY`, `SET EPOCH TO` are in `std.ch`.
- Arithmetic follows `hvm.c`: date ± number, date − date = number of days, date + date adds the days. In a comparison and in a FOR loop a date is a number.
- Local time is read by `clock.rs` without external crates (`GetLocalTime` on Windows, `localtime_r` elsewhere).

## Hashes

- Type `H` (`hash.rs`, source `source/vm/hash.c`). Keys are numbers, dates and strings. The pairs stay in the order of insertion as in Harbour (decision of 30 December 2026) and a sorted index finds the keys; `hb_HKeepOrder( h, .F. )` sorts the pairs themselves as xHarbour does: numbers < dates < strings. The search is a rewrite of the bisection in `hb_hashSurfaceScan`, so it behaves the same even after `HSetCaseMatch()` is switched on a filled hash. Without case matching, ASCII upper case is compared.
- Default state: case-sensitive, automatic adding on. `HSetPartition()` is only metadata (the level is stored one lower). AA mode (`HSetAACompatibility()`) also remembers the order of insertion; it can be turned on only on an empty hash without paging.
- The literal `{ k => v, … }` is a call `Hash( k, v, … )` as in `harbour.sly`; it may also be in a STATIC initialiser.
- Operators: `+` merges into a copy of the left hash, `-` with a hash or an array removes keys, with a single key removes it (a missing key gives NIL, according to the source; the documentation speaks of a copy). `$`/`IN` looks for a key, for a hash with one pair for the pair (exact equality). `==` compares identity, `=` is always .F., `!=` is the negation of identity.
- Messages: `h:KEY` reads a key in upper case, `h:_KEY := v` adds it; `ClassName` is "HASH", `ClassH` 0, `Keys` and `Values` return an array.
- Index errors: a missing key is 1132 (arguments hash and key), with automatic adding off 1131 "Hash key not found and Auto Add turned off" with the operation "array dimension" and without arguments. `HGet`/`HDel` with a missing key report 1187.
- `HMerge()` according to the source: 0 OR, 1 AND, 2 XOR, 3 NOT, or a block (the documentation has 1 and 2 swapped).

## Files

- `fs.rs` keeps the table of open files in the VM. The numbers 0, 1 and 2 are standard input, output and error output; `FWrite( 1, … )` writes to the console of the program. Opened files get the lowest free number starting with 3.
- `FError()` returns the DOS code of the last operation (`hb_fsError()`), converted from the system error according to `fserror.c`: on Unix a table of errno (ENOENT 2, ENOTDIR 3, EMFILE 4, EACCES 5, EBADF 6, EINVAL 13, ESPIPE 25, ENOSPC 29, EEXIST 32, EAGAIN 33 …), on Windows the Win32 code (ERROR_ALREADY_EXISTS is 5), and a sharing violation 32 is reported by `FError()` as 5.
- `FOpen()` with a name that is not a string is error BASE/2021 (an undocumented Clipper error). Modes `FO_READ/WRITE/READWRITE`, flags `FO_CREAT`, `FO_TRUNC`, `FO_EXCL`. Sharing modes (`FO_EXCLUSIVE`, `FO_DENYWRITE` …) apply on Windows; on Unix xHarbour does not enforce them either.
- `FRead()` needs a buffer passed by reference; the limit is the length of the buffer + 1 (Clipper's `_parcsiz()`), the last byte is read but does not fit in the buffer. `FWrite()` with zero length truncates the file at the current position. `FSeek()` with a negative offset from the start returns the current position and error 25. `FReadStr()` ends at the first NUL.
- `File()` knows wildcards and does not find directories; it does not search SET DEFAULT and SET PATH yet. It sets `FError()` to 0 or 2 like the search in `hb_fsFile()`.
- Outside Unix `MemoWrit()` adds the end-of-file character Chr(26) (the third argument .F. turns it off) and `MemoRead()` leaves it out again there.
- `Directory( mask, attributes, onlyDirs, fullPath )` returns `{ name, size, date, time, attributes }`. Hidden and system entries and directories only when requested by an attribute. On Unix the mask is evaluated as `fnmatch()` with `FNM_PERIOD` (case-sensitive, `*` does not find dot files), on Windows as `FindFirstFile()` (case-insensitive, `*.*` finds everything, in a non-root directory also `.` and `..`). Attributes on Unix follow the file type (`A` file, `D` directory, `L` link …). The order is that of the system.
- File names are bytes in the run-time code page: on Unix they go to the system unchanged, on Windows they are converted to Unicode through the character set of the code page.
- The compiler has built-in headers `fileio.ch` and `directry.ch` (our own text, values of the Clipper interface); a file of the same name on the `-I` path takes precedence.

## Memo lines

- `MemoLine()`, `MLCount()`, `MLPos()`, `MLCToPos()` and `MPosToLC()` divide a text into lines according to `mlcfunc.c` of xHarbour: a line ends with the line ending of the system (CR LF on Windows, LF elsewhere), with a soft line ending `Chr( 141 ) + Chr( 10 )` (only without wrapping, with wrapping it is skipped) or by width (default 79). With wrapping (default) it breaks after the last space or tab, and a word longer than the line is divided. Tabs (default 4) count as columns and `MemoLine()` expands them to spaces. The tab width is limited to the line width minus one.
- `MemoLine()` takes in the 7th argument a position from which to search and returns in it, by reference, the position after the line.
- Width 0 would make an xHarbour program loop forever; rHarbour advances by at least one character.
- `MemoTran()` replaces CR LF with the first character of the 2nd argument (default `;`) and a soft line ending with the first character of the 3rd argument (default a space); an empty string only removes them. `HardCR()` changes soft line endings to CR LF.

## Type T (timestamp)

- `Value::Timestamp` = Julian day + milliseconds since midnight (`HB_IT_TIMEFLAG`). `ValType()` is "T", `ClassName` "TIMEFLAG".
- The literal `{^ [y/m/d] hh:mm[:ss[.ccc]] [AM|PM] }` is always a timestamp, even with zero time; the parser rewrites it to a call `__DateTimeLit()` (it may be in a STATIC initialiser). Without a date the day is 0.
- Display: the date according to SET DATE FORMAT, a space and the time according to `SET TIME FORMAT` (default `hh:mm:ss.ccc`, `Set( _SET_TIMEFORMAT )` = 207). The format is read by `hb_timeFormat()`: `H`, `M`, `S` (one letter gives only the second digit), `C` fractions, `PM`/`AM` after `P` switches to 12-hour time.
- Arithmetic (`hb_vmSumDate`, `hb_vmMinus`): T ± an integer moves the day and keeps the time, T ± a fraction moves the time as well; T + T and T + D add days and times; the difference of two date/time values is an integer, or a number with 6 decimals when the time differs. Number − T is error 1082.
- Comparison: two timestamps compare day and time, a timestamp with a date only the day.
- Functions: `DateTime()`, `TToD`, `TToS` (`YYYYMMDDhhmmss.ccc`), `TToC` (2nd argument 2 or .F. leaves out the date), `Hour`, `Minute`, `Secs`, `SToT`; `Year`, `Month`, `Day`, `DToS`, `DToC`, `DoW`, `CMonth`, `CDoW` and `Empty()` accept a timestamp as well.
- `CToT( text, [2 | .F.] )` reads the date according to SET DATE FORMAT (a rewrite of `hb_datectod`) and the time according to SET TIME FORMAT (`hb_timectot`); 2 or .F. reads only the time, on the day 30 December 1899. An invalid date gives an empty timestamp. Recognition of `AM`/`PM` follows the source, which often does not recognise the mark after a space.
- `Transform()` with a picture displays the date as a date and appends ` hh:mm:ss.ccc`; with an empty picture the same as `?`. `Str()` with a timestamp is error 1099 and `++`/`--` error 1086/1087 (xHarbour does not take a timestamp for a date in `hb_vmInc`).

## Operators added in M6

- A list of expressions `( e1, e2, … )` evaluates all of them and returns the last one.
- `++` and `--` have their own instruction (`hb_vmInc`, `hb_vmDec`): they also work for a date and a one-character string (`"A"++` = `"B"`), errors 1086/1087 have one argument.
- Because of `PUSH_DATE` and `INC`/`DEC` the bytecode format is version 5.

## FOR EACH

- `FOR EACH var IN expression … NEXT` as in xHarbour: one variable, `DESCEND` from Harbour. For objects see [dll-ole.md](dll-ole.md). It goes through arrays, strings (by characters) and hashes (values; in AA mode in the order of insertion). Any other value is error BASE/1602 "array access" with the arguments value and 1.
- The parser rewrites the loop to `IF __EnumStart( @var, expression ); DO WHILE __EnumNext(); … ENDDO; __EnumEnd(); ENDIF`, so LOOP and EXIT work as in DO WHILE. The VM keeps the state of the loops (native functions in `natives.rs`).
- An assignment to the loop variable is written back to the array element. After the loop (also after EXIT) the variable is NIL. `HB_EnumIndex()` returns the position in the innermost loop, 0 outside a loop.

## Verification with hbtest

`tools/hbtest/run.py` runs a test file from `references/xharbour/utils/hbtest` (the file is only read, not copied). The expected values of hbtest come from Harbour and Clipper, so every failure is checked against the xHarbour source. Example: `python3 tools/hbtest/run.py rt_str Main_STR` (after `cargo build`).

Status on 15 December 2026 (Linux):

| File | Passed | Remaining differences |
| --- | --- | --- |
| `rt_math` | 300/302 | constant folding by the compiler |
| `rt_date` | 85/85 | |
| `rt_trans` | 376/376 | |
| `rt_str` | 488/496 | differences confirmed by the xHarbour source (below) |
| `rt_stra` | 165/166 | `Str("A")` is an error in xHarbour |
| `rt_array` | 198/225 | objects as arrays (M9), `ATail("")` |
| `rt_hvm` | 384/408 | `:ClassH` (M9), `TBColumnNew()` (M8) |
| `rt_hvma` | 288/331 | constant folding, `__MVGET`, objects as arrays, width of a literal with leading zeros |
| `rt_misc` | – | needs `SetColor()` and other terminal SETs (M8) |
| `rt_file` | 112/116 | `FError()` after `FErase(1)`, `File()` without a match, `FO_EXCLUSIVE` on Unix (below) |

## Deliberate differences from hbtest (xHarbour behaviour)

- `Chr(256)`, `At("", …)`, `SubStr()` with a negative length, the error of `Right()`: the xHarbour source is followed (`chrasc.c`, `hbstr.c` hb_strAt, `substr.c`, `right.c`).
- `Str("A", 10, 2)` is error 1099 (`str.c`: `HB_IS_NUMBER`), `ATail("")` returns NIL (`arrayshb.c`).
- `{|| NIL } == {|| NIL }` is .F. (comparison of identity, `hvm.c` hb_vmExactlyEqual).
- `FError()` returns the error of the last operation (`hb_fsError()` in `philes.c`), not the value set with `hb_fsSetFError()`: after `FErase(1)` the previous code therefore stays, hbtest expects 3. `File()` without a match leaves 2 (the search in `hbffind.c`), hbtest expects 0. A double `FOpen( …, FO_EXCLUSIVE )` succeeds on Unix, because xHarbour does not enforce sharing there; on Windows it gives 5.
- `4 / 2` gives `2.00`: in xHarbour an integer arises only by constant folding in the compiler, the runtime returns a double with SET DECIMALS (`hvm.c` hb_vmDivide). rHarbour does not fold constants yet (the same for `%`, `1 .AND. .F.`).

## Clipper commands (L10)

- **`SET DEFAULT TO <dir>`** is the directory of new and searched tables, indexes, memo files, `.mem`, `SET ALTERNATE/EXTRA TO` and `.frm`/`.lbl`. When opening, a name without a directory is searched in DEFAULT, then in the **`SET PATH TO`** directories (separated by `;` or `,`, on Unix also `:`), otherwise it is created in DEFAULT (`hb_fsExtName()` of xHarbour). `File()`, `TYPE` and `COPY FILE` search the current directory first.
- **`SAVE TO`/`RESTORE FROM`** write Clipper `.mem` files: a record of 32 bytes (name of 10 characters, type + 128, width, decimals), then the value; `EXTENDED` (xHarbour) has names of up to 64 characters. Only C, N, D, L and T are written, in descending order of names as in xHarbour. `RESTORE` without `ADDITIVE` first clears all variables except GETLIST; the new variables are PRIVATE to the function that calls `RESTORE`.
- **`RELEASE <variables>`** sets a visible PRIVATE to NIL, otherwise it removes a PUBLIC. **`RELEASE ALL [LIKE|EXCEPT <mask>]`** sets only the PRIVATE variables of the current function to NIL. **`CLEAR MEMORY`** removes all except GETLIST.
- **`TEXT … ENDTEXT`** is processed by the preprocessor: the lines between them are text and each line is printed with `QOut()`. `TEXT TO FILE <f>` writes through `SET EXTRA` (default extension `.prn`), `TEXT TO PRINTER` to the printer, `TEXT INTO <variable>` (Harbour) joins the lines with `hb_eol()`, `text <func>, <end>` (xHarbour) calls your own functions.
- **`DO <proc> [WITH <arguments>]`** passes variables by reference, expressions by value; `DO &cName` and `DO name.prg` work as well.
- **`REPORT FORM`** and **`LABEL FORM`** read `.frm` (1990 bytes) and `.lbl` (1034 bytes) files of RL.EXE and dBASE III; the output is the same as in xHarbour character by character, including groups, subtotals and wrapping text in a column.
- **`SET FORMAT TO <proc>`** makes `READ` run the procedure before reading, **`CLOSE FORMAT`** cancels it.

## Common functions of Harbour and xHarbour (L11)

Where Harbour and xHarbour have the same function with different behaviour, xHarbour applies. Functions that only Harbour has behave as in Harbour.

- **Regular expressions** run on our own engine (`regex.rs`) without the PCRE library. It supports groups, back references, lazy and possessive repetition, lookahead and lookbehind, the classes `\d \w \s [[:alpha:]]` and the options `(?i)`, `(?m)`, `(?s)`, `(?x)`. It does not support recursion, conditions, `\p{…}` and the verbs `(*…)`. `cText HAS cRegex` searches for the expression in the text, for `cText LIKE cRegex` the whole text must match.
- **JSON**: `hb_jsonEncode( xValue, .T. )` writes readably on several lines. A date is the text `"YYYYMMDD"`, a block and an object are `null`.
- **`hb_StrFormat()`** knows `%c %d %x %X %f %s`, positions (`%2$s`), the flags `- + 0` and space, width and number of decimals.
- **Compression** is zlib and gzip. It reads data from any program and any program reads its output, but the bytes of the output differ from those of the zlib library, the size is about the same. The levels are 0 (only store) to 9 (smallest), without one it is 6. For ZIP archives see [zip.md](zip.md).
- **`hb_RandStr()`, `hb_RandInt()`, `hb_RandNum()` and `hb_Rand32()`** take randomness from the system and are also suitable for passwords and keys. `hb_Random*()` and `Random()` are fast and predictable.
- **`HB_ExecFromArray()`** calls a function by name, `@Function()`, a block or a method of an object with arguments from an array.

Differences from the original:

- Regular expressions: xHarbour does not see the text after `Chr( 0 )`, rHarbour works with the whole string. An empty match moves the search by one character. Without case matching only ASCII letters are compared. `hb_regexMatch()` has the third argument as in xHarbour (the whole text).
- `hb_jsonEncode()` in xHarbour writes a date as a day number (`2461043`), rHarbour as a text like Harbour. After an unreadable JSON the variable is NIL, xHarbour leaves the part already read in it.
- `hb_Serialize()` stores time exactly to milliseconds; it does not support blocks and the class `HBPersistent`. `ValToPrg()` prints object variables in alphabetical order.
- Codes above U+10FFFF are the replacement character U+FFFD in UTF-8.
- `hb_Directory()` and `hb_DirScan()` do not enter links to folders. `hb_FCopy()` of a file to itself is an error and the file stays unchanged.
- `hb_StrClear()` always returns .T. when it overwrites the variable; Harbour returns .F. if the text is shared with another variable.
- `HB_Compress()` with its own memory stores the length of the result in the fifth argument, as the documentation promises (xHarbour does not store it by mistake).
- `hb_Version()` returns the name and numbers of rHarbour, `hb_osIsWin*()` the real version of Windows.
- `hb_Alert()` has no time limit (the fourth argument).

## Environment

`SetCancel()` reads and sets whether Alt+C ends the program. `Version()` returns the name and version of rHarbour (xHarbour returns its own).

## rHarbour rules

- `IsUpper()` and `IsLower()` are true only for letters that have a counterpart of the other case in the code page.
- `RAt()` with a start position after the end of the string searches from the end; xHarbour would read memory after the string.
- `HGetVAAPos()` returns an empty array for a hash outside AA mode. `HMerge()`/`HCopy()` with a range outside the hash clips it.
- `FWrite()` with a length or offset after the end of the string writes only what is in the string (xHarbour would read memory after it).
- `FRename()` does not overwrite an existing target on Windows (like `MoveFile()` in xHarbour), on Unix it does (like `rename()`).
- `Directory()` with `onlyDirs` or `fullPath` does not change the current directory (xHarbour goes to the directory of the mask). It does not return the volume label (`V`).
- `CurDir( disk )` of another disk works only on Windows.
- `Secs()` with a value other than a date or timestamp reports error 1112 (xHarbour calls `TsSecs()`).
- FOR EACH over a hash outside AA mode gives values; xHarbour creates a `HASHENTRY` object (classes come in M9). An assignment to the loop variable is written to the array only before the next step (in xHarbour the variable is a reference to the element), and only if the value changed. RETURN inside a loop cleans up the state of the loop (xHarbour leaves it hanging).

## The rest of the Clipper Tools library (L12)

The functions follow xHarbour. Where it does not have a function, Harbour (hbct) applies. The headers `ct.ch`, `ctdisk.ch`, `cterror.ch`, `ctscan.ch` and `ctvideo.ch` were added as well.

- **Wrong arguments** are controlled by `CSetArgErr( nMode )`. Without it a function returns a substitute value; with a mode from `CT_ARGERR_WARNING` to `CT_ARGERR_CATASTROPHIC` an error of the subsystem `CT` with a code from `cterror.ch` arises, which `ErrorBlock()` receives.
- **Arguments by reference**: functions like `CharAdd( @cText, … )` change the variable as well. After `CSetRef( .T. )` they no longer return the result.
- **Key translation** (`SetKXLat()`, `SetKXTab()`) takes keys from `ctscan.ch`, the `hbct_*` variants take `Inkey()` codes. It applies to the keyboard, not to `KEYBOARD` and `hb_keyPut()`.
- **Windows** also have `WHide()`, `WShow()`, `WLevel()` and `WShadow()` from Harbour.
- **`ShowTime()`, `KeySec()` and `KeyTime()`** run while the program waits for a key.
- **`PUBLIC GetList`** exists in every program from the start, so `@ … GET` and `READ` work without a declaration.

Differences from the original:

- `CharRela()` and `CharRelRep()` work according to the CT documentation. In both Harbour and xHarbour they have swapped arguments and search wrongly.
- `WordRepl()` with a shorter replacement repeats its last pair, both originals read past the end of the text. `PosChar()` outside the text and a shift by a negative number of bits change nothing.
- `CharList()`, `CharNoList()` and `CharSList()` also count characters above 127 correctly (Harbour has a bug here). `CharSpread()` without a character fills with spaces.
- `WordOne()` with only one argument returns the text unchanged like xHarbour.
- `NumLine()` and `MaxLine()` crash in the 64-bit xHarbour we tried, here they return the correct result.
- `CSetSafety()` returns a logical value (xHarbour 0 or 1). `PrintSend()` returns the number of bytes sent like xHarbour, the original CT the number of bytes not sent.
- `TrapInput()`: the function may return a substitute key. In xHarbour keys get lost after it is turned on. `TrapShift()` also recognises Ctrl and `InkeyTrap()` keeps to the waiting time.
- `KSetCaps()`, `KSetNum()` and `KSetScroll()` return the previous state and really switch the key on Windows.
- `FileValid()`, `DiskReady()`, `DiskTotal()` and other disk functions work with Windows drives, on Linux with the current volume.
- Functions for devices that no longer exist (`SetFont()`, `VGAPalette()`, `CharPix()`, `VideoType()`, `PrintStat()`, `DSetKBIOS()`) return the same fixed value as Harbour. `SetDate()`, `SetNewDate()`, `SetNewTime()` and `Volume()` work only on Windows with administrator rights.

## The remaining functions of Clipper, Harbour and xHarbour (L13)

Over 250 names: functions of Clipper 5.3, the rest of `Sx_*`, keys, the serial port, running programs, ciphers and small things. Added headers: `hbcom.ch`, `hbmemvar.ch`, `hbsxdef.ch`, and `HB_KF_*` and `HB_KX_*` in `inkey.ch`. The outputs were compared with a real Harbour and xHarbour, the serial port through a virtual terminal on Linux.

- **`hb_SetKey( nKey, bAction, bCondition )`** and `SetKey()` share one list. An action with a condition runs only if the condition returns `.T.`
- **`hb_processOpen()`** starts a program and returns pipes to its input and output. They are used with `FRead()`, `FWrite()` and `FClose()`; `hb_PRead()` can also limit the waiting.
- **`hb_mvSave()`** stores character, numeric and logical values and dates. The `.hbv` file has its own format; files from Harbour cannot be loaded and vice versa. `SAVE TO` serves for `.mem` files.
- **`Sx_SetTrigger()` triggers** call a function on opening, writing, reading a field, adding, deleting, `PACK`, `ZAP` and closing a table.
- **`hb_dbCreateTemp()`** creates a table that disappears after it is closed.

Differences from the originals:

- `hb_processOpen()` reports a program that does not exist directly with the value -1. The originals on Linux return the number of a process that ends at once.
- In the `hb_com*` functions flow control is turned on for input and output together. `hb_comDiscardChar()` is missing, `hb_comErrorChar()` works only on Windows. `hb_comLastNum()` returns the highest real port (Harbour always 256). They have not been tried on a real device yet.
- `Sx_File2Blob()` works even without the third argument and `rdd_Info()` returns the data of the driver. In the originals they end with an error or an empty array.
- A trigger on reading a field receives its correct number as in Harbour (xHarbour sends another one).
- The procedures `TBAddCol()`, `TBModal()` and other `TB*` of Clipper 5.3 are empty, the same as in Harbour.

## The Nanforum library (L15)

The whole Nanforum library (`FT_*`, `hbnf` in Harbour, `libnf` in xHarbour) is part of the compiler, nothing has to be linked. The functions can also be called from macros, and a function of the program with the same name takes precedence. The header `ftmenuto.ch` adds the extended command `@ … PROMPT`. Outputs and screens were compared with a real Harbour.

- **Text files**: `FT_FUse()` returns a file number and -1 after an error, like Harbour and the original Nanforum. **xHarbour returns `.T.` or `.F.`**, so the condition `IF FT_FUse( cFile )` has to be rewritten to `IF FT_FUse( cFile ) >= 0`.
- **The line length is not limited.** `FT_FBufferSize()` only determines how many bytes are read at a time. A line ends with CR LF, LF or a single CR.
- **From xHarbour** there are also `FT_FNew()`, `FT_FClose()`, `FT_FCloseAll()`, `FT_FSeek()`, `FT_FRSeek()`, `FT_FArray()`, `FT_FReadLn_Ex()`, `FT_FActive()`, `FT_FAlias()`, `FT_FFileName()`, `FT_FFlush()`, `FT_FChanged()`, `FT_FWriteEnable()`, `FT_FSetNewLine()` and the second argument of `FT_FAppend()`.
- **`AChoice()`** also accepts a code block as the user function (like Harbour), because `FT_Menu1()` needs it.

Differences from the originals:

- Changes of a text file are written at once. xHarbour keeps them in memory until the file is closed, which is why `FT_FDeleted()` and `FT_FRecall()` always return `.F.` `FT_FEof()` without an open file returns `.T.`
- `FT_FWriteLn()` with a longer text, inserting a line and deleting the last line damage the file in Harbour on Linux, here they work correctly. `FT_FSkip()` past the start of the file returns the number of lines really skipped.
- `FT_NToW()` does not produce double spaces, `FT_D2E()` also computes negative numbers correctly, and `FT_Descend()` dates.
- `FT_SaveArr()` stores a date as `YYYYMMDD`, so it does not depend on `SET DATE`.
- `FT_BrwsWhl()` does not lose a key pressed while drawing. `FT_MButPrs()` and `FT_MButRel()` report real presses, `FT_DispMsg()` does not change the caller's array.
- `FT_Adder()`, `FT_ClrSel()` and `FT_Pegs()` are written anew; they have the same controls but their own look and texts.
- Functions for devices that no longer exist (`FT_SetMode()`, `FT_Adapter()`, `FT_IsShare()`, `FT_DosVer()`…) return the same fixed value as Harbour.
- Functions only for DOS and Novell are left out: `FT_Int86()`, `FT_Inp()`, `FT_Outp()`, `FT_Peek()`, `FT_Poke()`, `FT_Reboot()`, `FT_ScanCode()` and `FT_NW*()`.

## The xhb library (L16)

Functions and classes that xHarbour has built in and Harbour has in the `xhb` library are part of the compiler. Nothing has to be linked and a program from either side works unchanged. Names with the prefix `xhb_` work as well. A function of the program with the same name takes precedence. The outputs were compared with a real xHarbour.

| Area | What is done | Header |
| --- | --- | --- |
| Values and texts | `hb_Decode()`, `hb_DecodeOrEmpty()`, `sprintf()`, `ValToObject()`, `ValToTimestamp()`, `hb_ArrayBlock()`, `hb_Exec()`, `StrDel()`, `AtSkipStrings()`, `HB_ReadLine()`, `HB_TabExpand()` | |
| Debugging | `hb_DumpVar()`, `TraceLog()`, `SET TRACE`, `hb_ToOutDebug()`, `hb_ToLogFile()`, `ASSERT()` | `assert.ch` |
| Log | `INIT LOG`, `LOG`, `CLOSE LOG`; console, file, table, system log, Windows debugging, e-mail, network port | `hblog.ch` |
| Background tasks | `hb_BackgroundAdd()` and its family, `SET BACKGROUND TASKS` | |
| Files | `FileReader()`, `FileWriter()`, classes `TStream*`, `FileStats()` | |
| Tables | `DEFINE TABLE`, `DEFINE ORDER`, `CREATE DATABASE`, `HBTable`, `HBOrder`, `HBRecord`, `NetDbUse()`, `NetRecLock()`…, `dbMerge()`, `dbImport()`, `dbModifyStructure()`, `DBF2Text()` | `ttable.ch`, `ord.ch` |
| HTML and CGI | `THtml`, `THtmlForm`, `THtmlControl`, `THtmlFrameSet`, `JWindow`, `TJSList`, `TCgi`, `TCgiFile`, `HtmlBrowse()` | `html.ch`, `htmlform.ch`, `htmlclrs.ch`, `cgi.ch` |
| Classes | `OVERRIDE METHOD`, `EXTEND CLASS` for classes of the program | `hbclass.ch`, `xhbcls.ch` |
| Networking | `Inet*()` without the prefix `hb_` | |
| Windows | registry, system version `OS_*()`, printers, clipboard, `MessageBox()` | |

Other headers: `xhb.ch`, `hbcompat.ch`, `hbgtinfo.ch`, `hblogdef.ch`, `simpleio.ch`. Headers of Harbour and xHarbour for functions that were ready before: `hb.ch`, `hbcomprs.ch`, `hbeol.ch`, `hbhash.ch`, `hblang.ch`, `hbmemory.ch`, `hbsetup.ch`, `hbsix.ch`, `hbver.ch`, `hbzlib.ch`, `rddsys.ch`; `hbextern.ch`, `hbextcdp.ch` and `hbextlng.ch` are empty, everything is linked. `hbsix.ch` is without `SUBINDEX` and the clauses `TRIGGER` and `PASSWORD` of `USE`.

An HTML page looks the same as in xHarbour:

```foxpro
#include "html.ch"

PROCEDURE Main()
   LOCAL oPage
   DEFINE CGI TITLE "Customers" CHARSET "windows-1250" OF oPage
   USE customers
   HtmlBrowse( oPage )
   oPage:CgiClose()
   RETURN
```

Differences from the originals:

- **Background tasks** run only while waiting for a key and in `hb_BackgroundRun()`, not between any two statements.
- **Log**: `PRIORITY WARNING` and other names also work with `PRIORITY`, not only with `PRIO`. A log to a table (`hb_LogDbf`) ends with an error in xHarbour because the index key is too long, here it works. A log to a network port accepts connections while the program waits.
- **`HBTable`**: `SetMonitor( .T. )` really turns on transactions, `Undo()` undoes changes starting with the last one and `HBOrder` remembers `UNIQUE`. `FastReindex()` rebuilds the index, it does not delete it. `NetDbUse()` respects a request for read-only opening.
- **`sprintf()`** does not cut off the character after `%u` and supports `%8.2f`.
- **`THtml`** corrects the original's misspelled attribute names (`ALING`, `vlnk`) and missing quotes and equals signs. `START FONT` and `MARQUEE` use the given size and colour, `DEFINE CELL` the given font. Scripts inserted with `HtmlJsCmd()` and `JWindow` are in their place in the page, xHarbour writes them before `<HTML>`.
- **`CHARSET`** is really written to the page (xHarbour accepts it but does not use it). The author's e-mail that used to be in the page header is not there.
- **Forms**: `TEXTAREA` is a real multi-line field and `MULTIPLE` is written.
- **`TCgi`** decodes all characters `%hh` (the original only some of them), also reads `multipart/form-data` forms and values with the character `=`. `Field()` looks for the whole name, the original accepts its beginning too. A field named like a method or variable of the class is available only through `Field()`, so that a request from the web cannot overwrite part of the program.
- **`TCgiFile`** correctly reads the last line without an ending, and LF endings. In the original `WriteByte()`, `Rename()`, `Erase()`, `Exists()` and `Tell()` do not work.
- **`OS_IsWin*()` and the registry** return `.F.` or `NIL` outside Windows. On Linux the clipboard exists only inside the program.
- Neither `HtmlBrowse()` nor `Say()` converts the characters `<` and `&` in data, the same as the original. Convert texts from strangers yourself, for example `StrTran( cText, "<", "&lt;" )`.

Not verified on a real device: a log by e-mail, a log to a network port and printing through the xhb names.

Left out: XML (`TXml*`), `Win32Prn`, `Win32Bmp` and graphics, C structures, Windows services and signals, the `TRPC*` server, classes of basic types (`ENABLE TYPE CLASS`, `EXTEND CLASS CHARACTER`) and the internal functions `xhb_Plus()` to `xhb_Pow()`.

## Missing

- A one-character string as a number works with `+`, `++`, `--` and in function arguments. xHarbour also accepts it with `*`, `/`, `-`, `%` and `**` (`"a" * 2` = 194), where rHarbour reports an error.
- Assignment to a character of a string, constant folding.
- From the Harbour core: `hb_socket*()`, translations (`hb_i18n_Set()` and others), `hb_vfConfig()`, `hb_vfLockTest()`, `hb_vfCopyFileEx()`, `hb_gz*()` on files, the BLOB root (`DBI_BLOB_*`), `hb_trace*()`, `hb_langNew()`, the profiler and internal functions with `__`.
- Only a small part of the hbwin library is available; XML and other parts listed under L16 are missing from xhb, and nothing from hbmisc and other add-ons is available.
