# Databases and RDD (M7)

Milestone M7 is divided into parts:

| Part | Contents | Status |
| --- | --- | --- |
| M7a | RDD core, work areas, aliases, `FIELD`, DBF tables without memos, commands `USE`/`REPLACE`/`LOCATE`… | done |
| M7b | DBT and FPT memo files, `RddInfo`/`DbInfo` for memos, `SET MEMOBLOCK`/`SET MFILEEXT` | done |
| M7c | locking through the OS (shared access by several processes), lock schemes, `DbInfo` for locks | done |
| M7d | NTX indexes: M7d1 the NTX file, `INDEX ON`, `SEEK`, key maintenance; M7d2 several tags in a file (CTX), scopes, custom and temporary indexes, `DbOrderInfo` | done |
| M7e | CDX indexes | done |

The model is xHarbour @ `13f796c`: `source/rdd/dbf1.c` (the DBF format and driver), `source/rdd/workarea.c` (`hb_waCreateFields`, `hb_waEval`, `hb_waLocate`), `source/rdd/wacore.c` and `wafunc.c` (table of areas, aliases, `hb_rddSelectWorkAreaAlias`), `source/rdd/dbcmd.c` (the `Db*()` functions), `source/rdd/fieldhb.c`, `source/vm/hvm.c` (aliased variables, `hb_vmSelectWorkarea`) and `include/std.ch` (syntax of commands). The code is not taken over, the behaviour is rewritten according to the source.

## Crates

- `rharbour-rdd` – without a dependency on the VM:
  - `dbf.rs` – `Area`: header and field descriptions, reading and writing a record, conversion of field values ↔ `Value`, `append`, `delete`/`recall`, `PACK`, `ZAP`, locks of records, the file and the header, errors according to `dbf1.c`.
  - `memo.rs` – DBT and FPT memo files: header, blocks, list of free blocks (GC), encoding of FlexFile and SIx values, copying during `PACK`.
  - `workareas.rs` – `Workareas`: areas 1–65535, the current area, alias lookup (`hb_rddGetAliasNumber`), the default driver, `NetErr()`.
  - `lib.rs` – error codes `EDBCMD_*` and `EDBF_*`, `dbcmd_error()`, alias validity.
- `rharbour-vm/src/db/relation.rs` – relations between areas (`SET RELATION`).
- `rharbour-vm/src/db.rs` – functions for programs (the table `DB_FUNCTIONS`), navigation with a filter and `SET DELETED`, `DbEval`/`LOCATE` with a scope (FOR, WHILE, NEXT, RECORD, REST) and handling of the instructions for fields and aliases.

## Language

- `FIELD a, b [IN alias]` declares fields; `alias->field`, `FIELD->x`, `_FIELD->x`, `M->x`, `MEMVAR->x`, `(expression)->x` and `alias->( expression )`.
- When read, an undeclared name is looked up first as a field of the current area, then as a memvar; otherwise error BASE/1003 that can be retried (HB_P_PUSHVARIABLE). An assignment to an undeclared name goes to a memvar (HB_P_POPVARIABLE).
- `(expression)->x` selects an area like `hb_vmSelectWorkarea`: a number = area number, a string = alias, `"M"`/`"MEMV…"` = memvar, `"FIEL…"` = a field of the current area, any other type = error 1065 with substitution.
- An unknown alias is BASE/1002 (NOALIAS), an unknown field BASE/1003 (NOVAR); both can be retried. The letters `A`–`K` mean areas 1–11 and `M` memvar, unless an alias of that name exists.
- New bytecode instructions (`.rbc` format v6): `PushArea`, `SelectAlias`, `SelectArea`, `SwapArea`, `LoadVar`, `LoadField`, `StoreField`, `LoadAliased`, `StoreAliased`.

## Functions

`Used`, `Select`, `Alias`, `Dbf`, `DbSelectArea`, `DbUseArea`, `DbCreate`, `DbCloseArea`, `DbCloseAll`, `DbAppend`, `DbDelete`, `DbRecall`, `Deleted`, `DbGoto`, `DbGoTop`, `DbGoBottom`, `DbSkip`, `Bof`, `Eof`, `Found`, `RecNo`, `RecCount`, `LastRec`, `FCount`, `FieldName`/`Field`, `FieldPos`, `FieldGet`, `FieldPut`, `(HB_)FieldLen`, `(HB_)FieldDec`, `(HB_)FieldType`, `DbStruct`, `AFields`, `Header`, `RecSize`, `LUpdate`, `DbTableExt`, `NetErr`, `DbCommit`, `DbCommitAll`, `__DbPack`, `__DbZap`, `DbEval`, `__DbLocate`, `__DbSetLocate`, `__DbContinue`, `__DbSetFound`, `DbSetFilter`, `DbClearFilter`, `DbFilter`, `RddSetDefault`, `DbSetDriver`, `RddName`, `RddList`, `RLock`, `Lock`, `DbRLock`, `FLock`, `DbUnlock`, `DbRUnlock`, `DbUnlockAll`, `DbRLockList`.

Also `RddInfo`, `HB_RddInfo` and `DbInfo` (exceptions see below).

The drivers `DBF`, `DBFFPT`, `DBFNTX` (default) and `DBFCDX` differ in the memo file: `DBF` has no memos, `DBFNTX` uses DBT, `DBFFPT` and `DBFCDX` use FPT (like `hb_ntxInit` and `dbffpt1.c`). The name of the driver appears in errors (`SubSystem`).

Relations: `DbSetRelation`, `DbClearRelation`, `DbClearRel`, `DbRelation`, `DbRSelect`, `OrdSetRelation`, `__DbSetRelation`, `__DbClearRelation`.

## Commands (`std.ch`)

`USE … [VIA] [ALIAS] [NEW] [EXCLUSIVE|SHARED] [READONLY] [CODEPAGE]`, `SELECT`, `CLOSE [alias|DATABASES|ALL]`, `APPEND BLANK`, `PACK`, `ZAP`, `COMMIT`, `UNLOCK [ALL]`, `GO`/`GOTO [TOP|BOTTOM]`, `SKIP [n] [ALIAS a]`, `SET FILTER TO`, `LOCATE`, `CONTINUE`, `REPLACE`, `DELETE`, `RECALL`, `COUNT`, `SUM`, `AVERAGE`, `SET EXCLUSIVE`, `SET DELETED`, `SET MEMOBLOCK`/`SET MBLOCKSIZE`, `SET MFILEEXT`. The rules are written anew according to the syntax in `include/std.ch`.

### Relations

```
SET RELATION [ADDITIVE] TO <expression> INTO <alias> [SCOPED] [, <expression> INTO <alias> [SCOPED] …]
SET RELATION TO
```

- The child table is positioned only when the program needs its record (reading a field, `RecNo()`, `Eof()`, `Found()`, `SKIP` …). Moving in the parent table therefore does not evaluate the expression by itself. A direct move in the child table (`GO`, `SEEK`, `GO TOP`) cancels a waiting relation.
- With a controlling order the result of the expression is looked up like `SEEK` without `SOFTSEEK`, without an order it is a record number. If the key is not found or the parent table is at EOF, the child is at EOF.
- `SCOPED` (or `OrdSetRelation()`) also restricts the order of the child table to the found key.
- Relations can form a chain. `APPEND BLANK` in the parent table does not move the child, and neither does a change of a field; it takes effect only after `SKIP 0` or another move.
- Closing a table ends its relations in both directions, `DbCloseAll()` closes parents before children.
- `REPLACE alias->field WITH …` writes to a field of another area (`FIELD->alias->field` is the same as `alias->field` in the language).

### Copying tables (N3)

`COPY TO`, `APPEND FROM` (a table, `SDF`, `DELIMITED [WITH …]`), `COPY STRUCTURE [EXTENDED]`, `CREATE [FROM]`, `SORT`, `TOTAL`, `UPDATE` and `JOIN`. The way: a command from `std.ch` calls a function `__db…()` from `lib/dbcmds.prg`, the transfer of records is done by the VM (`rharbour-vm/src/db/transfer.rs`) and text files by `rharbour-rdd/src/dbf/text.rs`. The golden tests `db_copy` and `db_copytypes` have output identical to a real xHarbour.

Behaviour taken from xHarbour that may surprise (ideas for improvement are in [improvements.md](improvements.md)):

- `SORT` compares the bytes of a field, so negative numbers are not sorted by value.
- `DELIMITED` does not escape quotes inside a text and leaves out memo and `T` fields.

Differences:

- `CODEPAGE` with `SDF` and `DELIMITED` really converts the texts, xHarbour ignores it.
- `TOTAL … CODEPAGE` passes the code page correctly (xHarbour loses it because of shifted arguments).
- `SORT` keeps the order of records with the same key and also writes the contents of memo fields to the new table.

## The DBF format

- Field types: `C`, `L`, `D` (8, 3 and 4 bytes), `N`, `F`, `I` (1–8 bytes), `Y`, `B`, `T`/`@` (date and time), `=` (time of change). Lengths and decimals are adjusted in `DbCreate` as in `hb_waCreateFields`.
- Header: version 0x03 (0x30 with Visual FoxPro types), date of the last change = today, number of records and the end mark 0x1A when opened exclusively.
- A number that does not fit in a field is error EG_DATAWIDTH (34) with the code EDBF DATAWIDTH; a value of a wrong type EG_DATATYPE (33).
- Text is converted between the code page of the table (`CODEPAGE`) and the code page of the program.

### Reading in blocks

- A table opened exclusively for writing is read in blocks of 32 KB when the program walks it (`ReadAhead` in `dbf.rs`): the block is read when the neighbouring record is asked for, a jump by `SEEK` or `GO` reads the record alone. Writes go to the file at once and to the block as well.
- A **shared or read-only** table is always read from the file record by record, because another program may have changed it. The same applies once the program has asked for the file handle (`DBI_FILEHANDLE`).
- Index pages stay in memory decoded; of a shared index they are thrown away whenever its counter in the header shows a change by somebody else.

## Memos (M7b)

The model is `source/rdd/dbffpt/dbffpt1.c` and the memo part of `source/rdd/dbf1.c`.

- The type of the memo file is determined from the version byte in the DBF header: 0x83, 0x8B, 0x7B, 0x04 → DBT; 0xF5 → FPT; Visual FoxPro (0x30–0x32) with the flag 0x02 in byte 28 → FPT; 0xE5 (SMT) is not opened (EG_OPEN, EDBF_MEMOTYPE). On creation 0x83 (DBT), 0xF5 (FPT), 0x8B (dBase IV with memos) or 0x30 with the flag is written.
- DBT: blocks of 512 bytes, a pointer to the next block in the header (little endian), the text ends with a pair of 0x1A. Writing a shorter text to the same number of blocks goes to the same place, otherwise to the end.
- FPT: a header of 512 bytes (versions STD, SIx) or 1024 bytes (FlexFile, default), block size 64 by default. Values: text (with code page conversion, except for the binary fields `W`, `P`, `G`), arrays and nested arrays, NIL, logical values, dates, integers and decimal numbers (FlexFile and SIx). Other types (hash, code block, date with time) are stored as an empty memo, as in xHarbour.
- Released blocks are recorded in the list of free blocks (GC) in the header (SIx) or in a FlexFile page and are reused.
- `PACK` rewrites the memo file to a temporary file with only the live memo values and returns it; `ZAP` creates an empty memo file.
- `RddInfo`: `RDDI_MEMOEXT`, `RDDI_MEMOTYPE`, `RDDI_MEMOBLOCKSIZE`, `RDDI_MEMOVERSION`, `RDDI_MEMOGCTYPE`, `RDDI_MEMOREADLOCK`, `RDDI_MEMOREUSE`; `DbInfo`: `DBI_MEMOEXT`, `DBI_MEMOBLOCKSIZE`, `DBI_MEMOTYPE`, `DBI_MEMOVERSION`. The constants are in the built-in header `dbinfo.ch`.
- `SET MEMOBLOCK` applies to newly created FPT files; `SET MFILEEXT` only to a driver or area with FPT (like `hb_fptInfo`).
- Memo errors have `SubSystem` according to the driver and `FileName` of the memo file: opening EG_OPEN/EDBF_OPEN_MEMO (1002), creation EG_CREATE/EDBF_CREATE_MEMO (1005), wrong type EG_DATATYPE, a damaged pointer in a record EG_CORRUPTION/EDBF_CORRUPT (with the Default choice reading returns an empty string).

## Locking (M7c)

The model is `hb_dbfRawLock()`, `hb_dbfLockRecord()`, `hb_dbfLockFile()`, `hb_dbfAppend()` and `hb_dbfWriteDBHeader()` from `source/rdd/dbf1.c`, memo locks from `dbffpt1.c` and `hb_fsExtOpen()` (`FXO_SHARELOCK`) from `source/rtl/filesys.c`.

- Locks are locks of a byte range in the file (crate `rharbour-runtime`, module `flock`): `LockFileEx` on Windows, open file description locks (`F_OFD_SETLK`) on Linux, classic POSIX locks on macOS and BSD. A lock belongs to an open file, so two areas with the same table in one program block each other just like two programs (xHarbour on Unix does this with its own table of locks).
- Lock positions according to the scheme (`DB_DBFLOCK_*`): CLIP and CL53 from 1,000,000,000, CL53EXT from 4,000,000,000, VFP from 0x40000000 by the offset of the record, XHB64 from 0x7FFFFFFF00000001. The default is CLIP, for `DBFCDX` VFP. The scheme is set with `SET DBFLOCKSCHEME TO`, `RddInfo( RDDI_LOCKSCHEME )` or `DbInfo( DBI_LOCKSCHEME )`.
- `RLock()`/`DbRLock()` and `FLock()` do not wait; the header lock during `APPEND` and writing the header, and memo file locks, do wait, because a program holds them only for the duration of one operation.
- `APPEND` in a shared table locks the header, counts the records again and locks the new record; if that is not possible, it reports EG_APPENDLOCK (the default error block sets `NetErr()`).
- Reading a memo in an unlocked record of a shared table runs under a shared lock of the memo file and the record is read again; writing a memo under an exclusive lock.
- Opening a table and a memo file on Unix locks the whole file (`flock`): exclusively for `EXCLUSIVE`, shared otherwise. Another program then cannot open the table exclusively (OS code 32, on creation 5). On Windows sharing modes ensure this.
- `DbInfo`: `DBI_GETLOCKARRAY`, `DBI_FULLPATH`, `DBI_ISFLOCK`, `DBI_LOCKCOUNT`, `DBI_LOCKOFFSET`, `DBI_SHARED`, `DBI_LOCKSCHEME`, `DBI_ISREADONLY`.

## NTX indexes (M7d1)

The model is `source/rdd/dbfntx/dbfntx1.c` (file format, B-tree, index locks, `hb_ntxGoCold`/`hb_ntxGoHot`, `hb_ntxSeek`, `hb_ntxTagCreate`, `hb_ntxOrderCreate`, `hb_ntxOrderListRebuild`), the functions `Ord*`/`DbSeek` from `source/rdd/dbcmd.c` and `dbcmd53.c` and the commands from `include/std.ch`.

- Indexes are supported by the drivers `DBFNTX` (default) and `DBFCDX` (since M7e1). With `DBF` and `DBFFPT`, index commands report EG_UNSUPPORTED and the `Ord*` functions return NIL/0 like `hb_waOrderInfo`.
- The NTX file: a header of 1024 bytes, pages of 1024 bytes, a B-tree with keys in the inner nodes as well, released pages in a chain. The `LARGEFILE` header (pages as block numbers) and the flags of the lock scheme are both read and written.
- In shared mode the index is read under a shared lock and written under an exclusive one (positions according to the lock scheme as in `hb_ntxIndexLockRead/Write`). Every write increases the version in the header, and other areas and programs discard their loaded pages according to it.
- Keys are evaluated in advance by the VM, which passes them to the area: the old keys before a change of a record (hot), the new keys when a record is written (cold) and the current key before a move in the order. A key is computed in the code page of the table, a `FOR` expression without switching (in `INDEX ON` the whole pass is in the code page of the table as in `hb_ntxTagCreate`).
- Commands: `INDEX ON … TO/TAG … [FOR] [WHILE] [EVAL] [EVERY] [RECORD] [NEXT] [REST] [ALL] [UNIQUE] [DESCENDING] [ADDITIVE] [USECURRENT] [USEFILTER] [EXCLUSIVE]`, `SET INDEX TO … [ADDITIVE]`, `USE … INDEX …`, `CLOSE INDEXES`, `SET ORDER TO [TAG]`, `SEEK [SOFTSEEK] [LAST]`, `FIND`, `REINDEX`, `SET SOFTSEEK`, `SET UNIQUE`.
- Functions: `OrdCondSet`, `OrdCreate`, `DbCreateIndex`, `OrdListAdd`, `DbSetIndex`, `OrdListClear`, `DbClearIndex`, `OrdListRebuild`, `DbReindex`, `OrdSetFocus`, `DbSetOrder`, `IndexOrd`, `OrdKey`, `IndexKey`, `OrdFor`, `OrdName`, `OrdNumber`, `OrdBagName`, `OrdBagExt`, `IndexExt`, `OrdCount`, `OrdKeyCount`, `OrdKeyNo`, `OrdKeyVal`, `OrdDescend`, `OrdIsUnique`, `DbSeek`.
- `PACK` and `ZAP` rebuild the indexes, `REINDEX` restores the original order after rebuilding and does `GO TOP`.
- Errors: `SEEK` without an order DBFNTX/1201 (EG_NOORDER), a key of a type that is not allowed 1026, a `FOR` of a type other than logical 1053, an index that was not found 1003.

## NTX indexes – several tags, scopes and more (M7d2)

The model is again `dbfntx1.c` (`hb_ntxIndexLoad`, `hb_ntxIndexHeaderSave`, `hb_ntxTagHeaderSave`, `hb_ntxOrderCreate`, `hb_ntxOrderDestroy`, `hb_ntxOrderInfo`, `hb_ntxTagRefreshScope`, `hb_ntxOrdKeyGoto`, `hb_ntxOrdSetRelKeyPos`, `hb_ntxOrdSkipUnique`, `hb_ntxOrdSkipWild`, `hb_ntxOrdFindRec`, `hb_ntxOrdKeyAdd/Del`), `dbcmd.c`, `dbcmd53.c`, `dbcmdx.c` (the functions `Ord*`, `DbOrderInfo`), `source/rtl/strmatch.c` (`hb_strMatchWild`) and `include/std.ch`.

- Several tags in one file (the CTX format, at most 63 tags): turned on by the default `RddInfo( RDDI_MULTITAG )`. `INDEX ON … TAG x` without `TO` creates a tag in a file with the name of the table, a second tag converts the file to a compound one. With `RDDI_MULTITAG` off and without `TO`, the file has the name of the tag. `SET INDEX TO` loads all tags of the file.
- Scopes: `OrdScope`, `SET SCOPE`, `SET SCOPETOP`, `SET SCOPEBOTTOM`, `DBOI_SCOPE*`. A scope can be a code block; it is evaluated again on `GO TOP/BOTTOM`, `SEEK`, `SKIP`, counting and key positions (`hb_ntxTagRefreshScope`). `SET DESCENDING ON/OFF` and `OrdDescend` reverse both the order and the scope.
- Functions: `OrdKeyGoto`, `OrdKeyRelPos`, `OrdWildSeek`, `OrdSkipUnique`, `OrdFindRec`, `OrdSkipRaw`, `OrdCustom`, `OrdKeyAdd`, `OrdKeyDel`, `OrdDestroy`, `OrdBagClear`, `DbOrderInfo`; commands `DELETE TAG … [IN …]`, `INDEX ON … CUSTOM`, `INDEX ON … TEMPORARY`.
- A custom index (`CUSTOM`) is not maintained when a record changes; keys are added and removed with `OrdKeyAdd`/`OrdKeyDel`. For any other index they report DBFNTX/1052 (EDBF_NOTCUSTOM).
- A temporary index (`TEMPORARY`) is created in the directory for temporary files and the file is deleted when it is closed.
- `RddInfo` of the DBFNTX driver: `RDDI_ORDBAGEXT`, `RDDI_MULTITAG`, `RDDI_SORTRECNO`, `RDDI_MULTIKEY`, `RDDI_STRUCTORD`, `RDDI_STRICTSTRUCT`.

## CDX indexes (M7e1)

The model is `source/rdd/dbfcdx/dbfcdx1.c` (`hb_cdxPageLeafEncode/Decode`, `hb_cdxTagHeaderStore`, `hb_cdxTagLoad`, `hb_cdxIndexLoad`, `hb_cdxIndexCheckVersion`, `hb_cdxIndexLockRead/Write`, `hb_cdxIndexUnLockWrite`, `hb_cdxIndexAddTag/DelTag`, `hb_cdxCreateFName`, `hb_cdxOpen`, `hb_cdxOrderListAdd`, `hb_cdxOrderListClear`, `hb_cdxOrderListDelete`, `hb_cdxOrderCreate`, `hb_cdxOrderDestroy`, `hb_cdxOrderInfo`, `hb_cdxRddInfo`, `hb_cdxKeyGetItem`, `hb_cdxValCompare`), the header `include/hbrddcdx.h`, `source/vm/set.c` (`_SET_AUTOPEN`, `_SET_AUTORDER`) and `include/std.ch`.

- Code: `rharbour-rdd/src/cdx.rs` (the CDX file), `tagtree.rs` (trait `TagTree` – scopes, `SKIP`, `GO TOP/BOTTOM`, key counts and positions shared by NTX and CDX), `bag.rs` (enum `Bag` – an open NTX or CDX file).
- The CDX file: pages of 512 bytes, a tag header of 1024 bytes, addresses in bytes. At the beginning is the structural (compound) tag, whose keys are the names of tags and whose record numbers are the addresses of their headers. Leaves are compressed (record numbers, the number of bytes identical with the previous key and omitted trailing spaces/zeros in bit fields), inner nodes carry the largest key of the descendant. Released pages are in a chain.
- Keys: character ones with the length of the expression (at most 240), numbers and dates as an 8-byte double converted so that it can be compared byte by byte (`HB_DBL2ORD`), logical ones 1 byte. `OrdKeyVal()` returns a number with decimals according to `SET DECIMALS` and a date as a date. A longer character key reports EG_DATAWIDTH/1026 with the Default choice; Default shortens the key to 240.
- Keys in the file are always ascending; a descending tag (`DESCENDING`) changes only the direction of traversal.
- Sharing: index locks according to the lock scheme (default VFP), the version in the file header is increased at every unlock after writing, and other processes discard their loaded pages according to it. Verified with 4 processes at the same time.
- The structural index (`<table>.cdx`): `INDEX ON … TAG x` without `TO` creates it, sets the flag in byte 28 of the DBF header, and it is opened automatically on `USE` (`SET AUTOPEN`, default ON; with `RddInfo( RDDI_STRICTSTRUCT )` according to the flag in the header). The controlling order after opening is determined by `SET AUTORDER` (default 0 = natural order).
- `SET INDEX TO`, `OrdListClear`, `OrdBagClear` and `INDEX ON` without `ADDITIVE` leave the structural index open. `INDEX ON … TO other` adds a new file after the structural index. `OrdDestroy` of the last tag deletes the file and, for a structural index, clears the flag in the DBF header.
- `RddInfo` of the DBFCDX driver: `RDDI_ORDBAGEXT` (`.cdx`), `RDDI_MULTITAG`, `RDDI_MULTIKEY`, `RDDI_SORTRECNO`, `RDDI_STRUCTORD` (always `.T.`), `RDDI_STRICTSTRUCT`. `DBOI_INDEXTYPE` returns `DBOI_TYPE_COMPOUND`.
- Commands `SET AUTOPEN ON/OFF`, `SET AUTORDER TO`.
- Scopes, `OrdKeyGoto`, `OrdKeyRelPos`, `OrdWildSeek`, `OrdSkipUnique`, custom and temporary tags go through the common layer as for NTX; DBFCDX differences are described in M7e2.

## CDX indexes – the rest of the Ord* functions (M7e2)

The model is `dbfcdx1.c` (`hb_cdxOrderInfo`, `hb_cdxTagKeyRead`, `hb_cdxSeek`, `hb_cdxCurKeyRefresh`, `hb_cdxTagKeyFind`, `hb_cdxDBOIKeyCount`, `hb_cdxDBOIKeyNo`, `hb_cdxDBOIKeyGoto`, `hb_cdxDBOISkipUnique`, `hb_cdxCheckRecordFilter`, `hb_cdxCountRelKeyPos`, `hb_cdxGoToRelKeyPos`). The golden test `db_cdxord` goes through the scenarios of `db_ctx` with the DBFCDX driver and the differences below.

- `DbOrderInfo( DBOI_UNIQUE, , , .T. )` turns on uniqueness at run time (`UsrUnique`) for a tag without `UNIQUE`: the order shows only the first record of every key (in the direction of the order), `SEEK` finds that record, key counts and positions are computed by traversal.
- `DBOI_CUSTOM` turned on for a CDX tag also sets `DBOI_TEMPLATE` and `DBOI_MULTIKEY`; it can no longer be turned off then (as in xHarbour). A new custom tag has `DBOI_PARTIAL` `.F.`. `DBOI_CHGONLY` is read-only, `DBOI_ISSORTRECNO` and `DBOI_ISMULTITAG` return `.T.`, `DBOI_KEYDEC` 0, `DBOI_LOCKOFFSET` according to the lock scheme (VFP 0x7FFFFFFE).
- With a filter (`SET FILTER`), DBFCDX counts in `OrdKeyCount()`, `OrdKeyNo()` and `OrdKeyGoto()` only the records that pass the filter (and `SET DELETED`); `DBOI_KEYCOUNTRAW` and `DBOI_KEYNORAW` do not see the filter. Without an order the order of records in the table is used. DBFNTX does not use the filter in counts.
- `OrdKeyGoto()` with DBFCDX goes directly to the record of the key without skipping filtered records; `OrdKeyGoto( 0 )` and a number after the last key go to EOF and return `.T.`.
- `OrdSkipUnique()` from a record that is not in the order (`FOR`) continues from the place of its key (`hb_cdxDBOISkipUnique`); DBFNTX ends at EOF, or at the beginning, in that case.
- `OrdKeyRelPos()` is computed from CDX pages (`(0.5 + position) / number of keys` by levels), so the result can differ from DBFNTX.

## SIx encryption (L9)

- `USE … PASSWORD password` (a rule from `hbsix.ch`) calls `Sx_SetPass( password, 1, )`: the password waits for the next opening or creation of a table by the driver (`RDDI_PENDINGPASSWORD`, valid once). Without it the default password of the driver `RddInfo( RDDI_PASSWORD, cPassword )` is taken. The password of an open area is changed with `Sx_SetPass( cPassword )` or `DbInfo( DBI_PASSWORD, cPassword )`.
- The key is the first 8 bytes of the password (padded with zeros) encrypted with themselves; a record is encrypted from the 2nd byte, the deletion flag is `E` (valid) or `D` (deleted). An encrypted table has version `0x06` in the header (with memos `0x86`, `0xE6`, `0xF6`). The format is SIx 3, so files from Harbour and SIx can be opened and vice versa (the cipher is verified on sample data; `crates/rharbour-runtime/src/sixcrypt.rs`).
- With a key every written record is encrypted, even if the header does not mark the table as encrypted (a table created without a password and opened with one). An `E`/`D` record is decrypted only when a key is set; without a password the data are unreadable. A table with memo fields does not get a password.
- `Sx_DbfEncrypt( [cPassword] )` / `DbInfo( DBI_ENCRYPT )` and `Sx_DbfDecrypt()` / `DBI_DECRYPT` rewrite all records of an exclusively opened table and its header. `Sx_Encrypt( cData, [cKey] )` and `Sx_Decrypt()` encrypt a string; without a key they take the key of the current area.
- Indexes are built from decrypted values, index files are not encrypted (as in Harbour).

## Errors

- Errors of a driver have `SubSystem` according to the name of the driver, errors of functions (`NOTABLE`, `BADPARAMETER` …) `DBCMD`. An error is raised directly in the native function and `Operation` is the name of the function. The Default choice means failure of the function (success for `FieldPut`, as in xHarbour).
- The default error block additionally: a lock that can be retried returns `.T.`, an opening error with OS code 32 and a lock error during APPEND set `NetErr()` and return `.F.` (like `errorsys.prg`).

## Differences from xHarbour (so far)

- *Relations, an index over fields of a child table*: `INDEX ON`/`REINDEX` moves the child tables at every record. xHarbour does it only with `SET STRICTREAD ON`, otherwise it writes the same value into all keys.
- *Relations in a circle* (also a table to itself): the last relation, which closes the circle, does not move the child table. xHarbour crashes on infinite recursion.
- *Relations and drivers without orders* (`DBF`, `DBFFPT`): the child table goes to the record number. In xHarbour it does not move and `RecNo()` returns 0.
- *`SCOPED` relations and `OrdKeyCount()` with DBFNTX*: the count applies to the new scope at once. xHarbour returns the count of the previous scope if nobody asked the child table earlier.
- *An rHarbour rule*: opening a table that is already open in another area, when one of the openings is exclusive, reports a sharing error (OS code 32) on all platforms. xHarbour leaves this to the OS (on Linux the opening succeeds). The same applies to `DbCreate` of an open table.
- An exclusive lock in a table opened read-only (`READONLY`) fails on Unix (the file cannot be locked for writing), on Windows it succeeds. xHarbour behaves the same.
- On macOS and BSD, POSIX locks belong to the whole process: two areas with the same table in one program do not block each other there.
- `DBI_SHARED` is read-only, setting it has no effect. The `LOCKHANDLER` during waiting is missing in xHarbour as well.
- The value of a memo field carries a memo flag: `ValType()` and `Type()` return `"M"`, a copy of the value (a variable, an array element) keeps the flag, a new string (concatenation, `Left()` …) is `"C"`. An FPT picture (`PICT`) and SIx items are `"C"` as in xHarbour.
- A memo field with the `DBF` driver reports EG_OPEN on opening and EG_CREATE/EDBF_DATATYPE on creation as in xHarbour. The types `+` (autoincrement), `^`, `V`, `Q`, `0` are not supported: a table with them is considered damaged.
- SMT memo files (`DBFSMT`) and the variants of `V` fields are not supported.
- `RddInfo`/`DbInfo` know all indexes of xHarbour except `DBI_OPENINFO`, `DBI_RM_*` and `DBI_BLOB_*`, which return the given value. `dbFieldInfo()` always returns 0 for `DBS_FLAG` and `DBS_STEP`.
- *An rHarbour rule*: nested arrays in FlexFile/SIx memos have a depth limit of 1000 (protection against a damaged file).
- `OrdKeyCount()` with a scope in a code block returns the count computed before the scope is evaluated again; only the next call gives the new count. xHarbour behaves the same (`hb_ntxOrdKeyCount`).
- `DBOI_SCOPEEVAL` returns 0 for both CDX and NTX (a call from C does not exist).
- `DBOI_SKIPREGEX` (`OrdSkipRegex`) does not use a regular expression library in rHarbour and moves only by one record like plain `OrdSkipRaw`.
- `RDDI_ORDBAGEXT` is always `.ntx`, or `.cdx`; setting it has no effect. For DBFNTX, `RDDI_STRUCTORD` (automatic opening of the structural index on `USE`) is only stored, the opening is missing for now (it works for DBFCDX). `DBOI_STRICTREAD`, `DBOI_OPTIMIZE` and `DBOI_AUTO*` return the default value.
- When an index is traversed by keys (`OrdSkipUnique`, `OrdWildSeek`, `OrdFindRec`), in shared mode the index is locked for reading at every step, not for the whole traversal; the result can differ if another program changes the index in the meantime.
- The check of the index header version when keys are written (`hb_ntxTagHeaderCheck` in `hb_ntxGoCold`) is done for every tag separately, with the same result.
- CDX: the places where pages are split when keys are inserted and the layout of a built tree are our own (the file is valid and readable, but not necessarily byte-identical with a file from xHarbour). Approximate positions (`OrdKeyRelPos`) for CDX depend on the page layout, and because pages are split differently, they can differ slightly from xHarbour for large indexes. The `IgnoreCase` flag is read but cannot be set yet.
- Binary identity of NTX and CDX files with xHarbour is derived from the source; it has not been verified with files created by xHarbour yet.
