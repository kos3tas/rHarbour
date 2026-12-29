# DBU, a table manager

DBU is a program for working with DBF tables in the terminal, in the spirit of Clipper's DBU and DBX. It is written entirely in PRG, so it is also a trial of rHarbour on a larger program (windows, menus, `TBrowse`, `GET`, indexes, memos). The sources are in `tools/dbu/`.

## Starting it

From the project root:

```
rharbour build tools\dbu\dbu.hbp                 creates tools\dbu\dbu.exe
rharbour run tools\dbu\dbu.hbp -- goods.dbf      compiles and runs at once
tools\dbu\dbu.exe goods.dbf moves.dbf            opens both tables
```

The extension `.dbf` can be left out. A table is opened shared; for a change of structure, `PACK`, `ZAP` and work with indexes DBU opens it exclusively for a moment. If another program has it open, DBU says so and changes nothing. A read-only file is opened without the possibility of editing.

The driver is chosen by the files next to the table: with DBT memos or an NTX index of the same name it is opened as DBFNTX, otherwise as DBFCDX.

Several tables on one screen, relations, custom columns and saved views are available in [rTab](rtab.md), which is based on DBU.

## Features

| Menu | Features |
| --- | --- |
| File | open a table, new table, new table from CSV (the structure is guessed from the data), switching between open tables |
| Records | add, delete and recall, record card, search, go to a number, filters, hiding deleted records, bulk replacement of values, column summary, `PACK`, `ZAP` |
| Structure | editing fields with data conversion, setting the code page, converting texts to another code page |
| Indexes | choosing the order, a new index or tag (with a condition, `UNIQUE`, descending), removing, reindexing, attaching an NTX or CDX file |
| Data | copy to DBF (NTX and CDX), SDF and DELIMITED, sorted copy, CSV export and import, appending from a table, SDF and DELIMITED import |

Copies, exports and summaries work with the records that are currently visible, that is, with the filter and the order.

## Keys

| Key | Function |
| --- | --- |
| arrows, PgUp, PgDn, Ctrl+PgUp, Ctrl+PgDn | moving through the records, first and last record |
| Home, End, Ctrl+Home, Ctrl+End | first and last column of the screen, or of the table |
| Enter or a letter | edit the cell; a memo opens in the editor (F2 or Ctrl+W saves) |
| Ins, Del | add a record, mark as deleted or recall |
| F2, F3 | find, find next |
| F4 | order by an index |
| F5 | record card |
| F6 | filter |
| F7 | structure |
| F8 | another open table |
| F9 | go to a record |
| F10, Esc, Alt+letter | menu |
| Alt+X | exit |

Instead of text, a memo can contain an array that a program stored in it (DBFCDX driver, FPT file). The cell shows its notation, Enter lists the items one below another, read-only. It is exported to CSV as text and stays an array when the structure changes; only in a table with DBT memos, which cannot store arrays, does it become text.

In expressions and conditions, F2 inserts a field name. The mouse selects with a click, a double click edits the cell and the wheel scrolls.

## Data safety

- A change of structure and a code page conversion write a new table next to the original. Only then is the original table renamed to `name_bak.dbf` (and the memo to `.fpt` or `.dbt`); it is never deleted. If the conversion fails, the table stays unchanged.
- Indexes are created again after a change of structure. An index whose expression uses a removed field is left out and reported.
- `PACK`, `ZAP`, removing an index and bulk replacement always ask first.

## Errors

When an operation fails, DBU gives the reason and, for a file, what it contains (for example that it is not a table but a text). The Details button shows a technical description, and the same is written to `dbu.log` next to the program. Help, Error log shows the log. A detailed description is in [rtab.md](rtab.md#errors-and-the-log).

## Code pages

DBU draws in code page CP852 and converts table texts according to the table's code page. It takes it from the mark in the DBF header, and if that is missing, it guesses it from the texts in the table. The code page in use is shown in the browser header next to the table name. If the guess is wrong, Structure, "Read as code page" corrects it. This choice does not change the data. "Convert code page", on the other hand, rewrites the texts in the file.

## CSV

DBU has its own CSV reader and writer following RFC 4180: quotes in a text are doubled, a value may contain the separator and a line break. The command `COPY TO … DELIMITED` cannot do this (see [rdd.md](rdd.md)). On import, the separator and UTF-8 are detected from the file and columns are assigned by the names in the first line; unknown columns are left out and listed.

## Sources

| File | Contents |
| --- | --- |
| `dbu.hbp`, `dbu.ch` | project, constants and colours |
| `dbu.prg` | start and main menu |
| `dbumenu.prg` | menus and commands for a table |
| `dbutab.prg` | open tables and their relations |
| `dbubrw.prg` | browser, cell editing, record card, search, filters |
| `dbuops.prg` | structure, indexes, `PACK`/`ZAP`, copies, import and export |
| `dbuui.prg` | windows, messages, lists and forms |
| `dbucore.prg` | work with data without a screen |
| `dbuundo.prg` | undoing changes, used only by [rTab](rtab.md#undoing-changes) |
| `dbuerr.prg` | recognising files, describing errors and the log, without a screen |

Except for `dbu.prg`, [rTab](rtab.md) uses all of them as well.

`dbucore.prg` is verified by the golden test `dbu_core` (DBFCDX and DBFNTX), arrays in memos by the test `dbu_memos` and `dbuerr.prg` by the test `dbu_errors`. The screen parts are tried in a pseudoterminal with the tool `tools/gtcompare/ptyrun.py`, on Linux also as `dbu.exe` under Wine.

## Not available yet

- fields of type `+` (autoincrement), `^`, `V` and `0`, which the [RDD](rdd.md) does not support yet either,
- `.vew` files of the original DBU ([rTab](rtab.md) has relations and views),
- printing.
