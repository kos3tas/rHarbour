# rTab, a table manager

rTab is a manager of DBF tables for the terminal that shows several tables at once and can link them. It is based on [DBU](dbu.md) and has everything DBU has: data editing, structure, indexes, filters, copies, CSV and code pages. In addition it has:

- up to several tables side by side or one below another on one screen,
- relations: choosing a customer immediately shows their invoices, and choosing an invoice its items,
- custom columns: selection, order, headings, calculations and fields from other tables,
- views: a whole set of tables saved in one file,
- printing to a printer and to PDF with groups and totals,
- export to Excel, HTML, JSON and SQL,
- undoing changes, finding duplicates, value frequencies and column statistics,
- a command line in the style of FoxPro and batches that run without a screen,
- messages that say what is wrong with a file, and an error log.

DBU keeps its way of working for quick work with a single table. Both programs are written in PRG and share most of their sources.

## Starting it

From the project root:

```
rharbour build tools\rtab\rtab.hbp                        creates tools\rtab\rtab.exe
rharbour run tools\rtab\rtab.hbp -- customer.dbf          compiles and runs at once
tools\rtab\rtab.exe customer.dbf invoices.dbf items.dbf   opens the tables on one screen
tools\rtab\rtab.exe sales.rtv                             opens a saved view
tools\rtab\rtab.exe -b update.rts                         runs a batch without a screen
```

## Several tables on the screen

A new table is added to the screen next to the others. The active one has a highlighted header, and the keys and the menu apply to it.

| Key | Function |
| --- | --- |
| Tab, Shift+Tab | next and previous table on the screen, a click works as well |
| F12 | the active table on the whole screen and back |
| F8 | list of open tables, also brings back a hidden one |

The View menu chooses the layout (automatic, stacked, side by side) and can hide a table. A hidden table stays open and relations through it keep working. The other keys are the same as in [DBU](dbu.md#keys); F1 shows an overview.

## Relations

View, Relations links the active table with another one:

1. choose the other table,
2. its index used for searching, or the record number,
3. an expression from the active table whose value is looked for. If a field has the same name as the index key, it is filled in,
4. whether to show only the records that belong to the selected one. The choice "all" only goes to the first of them.

In the list of relations Ins adds another one, Del removes a relation and the space bar switches between "matching only" and "all". Relations can be chained (customer, invoices, items). rTab does not allow them to be linked in a circle.

When a record is added with Ins in a restricted table, the key is filled in automatically. Changing the order of a table that a relation leads to would break the link, so rTab asks first.

Bulk operations (replacing values, summary, copy, export) work only with visible records, that is, also with the restriction by relations.

## Columns

View, Columns shows the list of columns of the active table.

| Key | Function |
| --- | --- |
| Ins | adds a field of this table, a field of another open table or an expression |
| Enter | changes the expression, heading and width |
| + and - | moves the column |
| Del | removes the column, the data stay in the table |

Examples of expressions: `PRICE * QUANTITY`, `CUSTOMER->NAME`, `iif( PAID, "yes", "due" )`. Only columns that are directly a field of this table can be edited. If an expression cannot be evaluated, the column shows a question mark.

## Views

File, Save view writes the open tables, their indexes, orders, filters, columns, relations and the layout to an `.rtv` file. It is a text in JSON format in UTF-8. Paths to tables in the folder of the view and below it are relative, so the whole folder can be moved or copied. The data are not in the view.

If a table is missing, the others are opened and rTab says what is missing.

A view contains expressions that are evaluated on opening the same way as program code. Therefore open only your own views or views from someone you trust.

## Undoing changes

| Key | Function |
| --- | --- |
| Ctrl+U, Alt+Backspace | undoes the last change of the active table |
| Ctrl+Y | repeats the change that has just been undone |

The same is in the Records menu. The history of changes there shows a list and undoes the selected change with all newer ones. Editing a field, marking for deletion and removing the mark, adding a record, bulk replacement, appending and import can be undone. One command is one change, even if it changed thousands of records.

- Every table has its own history. It lasts as long as the table is open and is not saved to disk.
- An added record that was undone stays in the table marked as deleted, because only PACK removes it from the DBF.
- If another program changed the value in the meantime, rTab says so and offers to undo only the others, or to overwrite it as well.
- PACK, ZAP, a change of structure and a change of the code page clear the history. After them the record numbers or fields no longer match.
- At most 200,000 values per table are kept, the oldest changes drop out first. Before a larger change rTab warns that it cannot be undone.

DBU has no undo.

## Data analysis

The Analysis menu works with the displayed records, that is, with the filter and the restriction by relations, and also asks for a condition.

**Duplicates** finds records with the same selected fields. The space bar selects fields; the last line turns on comparison that ignores case and extra spaces. In the result, Enter goes to a record and Del marks all records of the group except the first one as deleted. The marking can be undone. Records already deleted and records with empty fields are not counted.

**Value frequencies** shows which values are in a column, how many times and with what share. The space bar switches sorting by count and by value, Enter displays only records with the selected value.

**Column statistics** shows, depending on the field type, the number of filled, empty and different values, the most common value, the smallest and the largest, the median, sum, average, standard deviation (of the whole population, divided by the number of records) and text lengths.

## Printing

Ctrl+P or Data, Print prints the displayed records with the columns that are currently on the screen. It asks for:

- **a title** and **a condition** that further restricts the records,
- **groups**: an expression by which the records are sorted and divided, for example `CITY` or `Year( DATE )`. Every group has its own total,
- **columns to sum**: the space bar selects them; those with decimals are selected in advance,
- **where**: to a PDF file, to the default printer, or to one from the list.

The paper is A4. If the columns do not fit in portrait, landscape is used, then the font is made smaller and only at the end are long texts shortened. After printing, rTab says how many texts were shortened. Numbers and dates are never shortened: if they still do not fit, rTab asks for fewer columns. Deleted records are not printed.

## Export

Data, Export to XLSX, HTML, JSON, SQL writes the displayed records and the columns from the screen, including calculated ones and those from other tables. CSV has its own menu item.

| Format | What is created |
| --- | --- |
| XLSX | a workbook for Excel and LibreOffice. Numbers and dates stay numbers and dates, the first row is frozen and has a filter |
| HTML | a page with a table, everything in one file |
| JSON | an array of objects in UTF-8, one record per line. Arrays stored in memos stay arrays, an empty date is `null` |
| SQL | `CREATE TABLE` and `INSERT` in one transaction, separately for PostgreSQL and SQLite, MySQL and MariaDB, Microsoft SQL Server |

- An Excel sheet has at most 1,048,576 rows and 32,767 characters in a cell. Longer memos are shortened, more records are refused by rTab.
- Dates before 1 March 1900 are text in XLSX, because Excel computes them wrongly.
- The SQL script only creates the table and does not delete an existing one. It contains no indexes.

## Command line

F11 or Ctrl+F2 opens a line below the tables for commands similar to FoxPro. It works with the active table and changes are immediately visible above it. The up and down arrows bring back previous commands, PgUp and PgDn scroll the output, Tab completes a field name, F1 lists the commands, Esc closes the line. Long reading (LIST, COUNT) can be interrupted with Esc, writing is not interrupted.

```
LIST CODE, NAME, PRICE * 1.21 FOR PRICE > 100
REPLACE PRICE WITH PRICE * 1.1, CHANGED WITH Date() FOR GROUP = "A"
DUPLICATES ON NAME, CITY NOCASE
```

| Command | What it does |
| --- | --- |
| `USE table [ALIAS a] [PAGE p] [INDEX file, ...]` | opens another table, `USE` alone closes the active one |
| `SELECT alias`, `CLOSE [alias]`, `CLOSE ALL` | switches and closes tables |
| `VIEW view` | opens an `.rtv` view |
| `LIST [expressions] [scope]`, `DISPLAY` | lists records, `DISPLAY` only the current one |
| `LIST STRUCTURE`, `LIST INDEXES`, `LIST TABLES` | lists fields, indexes, open tables |
| `GO TOP`, `GO BOTTOM`, `GO number`, `SKIP [n]` | goes to a record |
| `SEEK expression`, `LOCATE FOR condition`, `CONTINUE` | searches by index, by condition and further |
| `SET FILTER TO [condition]`, `SET ORDER TO [index]` | sets, without a value clears |
| `SET DELETED ON` or `OFF`, `SET EXACT ON` or `OFF` | hides deleted records, exact comparison of texts |
| `REPLACE field WITH expression [, ...] [scope]` | changes a field |
| `APPEND BLANK` | adds an empty record |
| `APPEND FROM file [PAGE p] [SEPARATOR c] [SDF or DELIMITED]` | appends a `.dbf`, `.csv` or text |
| `DELETE [scope]`, `RECALL [scope]` | marks as deleted, removes the mark |
| `PACK`, `ZAP`, `REINDEX` | removes deleted records, removes everything, rebuilds indexes |
| `UNDO [n]`, `REDO [n]` | undoes changes, repeats them |
| `INDEX ON expression TAG name [FOR condition] [UNIQUE] [DESCENDING]` | creates an index |
| `COUNT [scope]`, `SUM expressions [scope]`, `AVERAGE expressions [scope]` | computes |
| `STATISTICS field [scope]`, `FREQUENCY field [scope] [TOP n]` | statistics and frequencies |
| `DUPLICATES ON field [, ...] [NOCASE] [scope] [DELETE]` | finds duplicates, with `DELETE` marks them as deleted |
| `COPY TO file [FIELDS field, ...] [scope] [PAGE p] [SEPARATOR c] [SDF or DELIMITED]` | writes a `.dbf`, `.csv` or text depending on the extension and options |
| `COPY TO file [FIELDS expression [AS heading], ...] [scope] [TITLE text] [DIALECT d]` | writes an `.xlsx`, `.html`, `.json` or `.sql`; `DIALECT` is `STANDARD`, `MYSQL` or `MSSQL` |
| `PRINT [expression [AS heading], ...] [scope] TO file.pdf` or `TO PRINTER [name]` | prints; further options are `TITLE text`, `GROUP expression`, `TOTAL columns`, `LANDSCAPE` and `PORTRAIT` |
| `COPY STRUCTURE TO file` | creates an empty table with the same fields |
| `SORT TO file ON field[/D] [, ...] [FOR condition]` | writes a sorted table |
| `CREATE table FROM file.csv [PAGE p] [SEPARATOR c]` | creates a table according to a CSV and reads it |
| `CONVERT TO page` | converts the table to another code page, keeps the original as a backup |
| `CD folder` | goes to the folder from which file names are taken |
| `? expressions`, `name = expression` | prints values, stores a value in a variable |
| `DO script [WITH a, b]`, `DO script FILES mask` | runs a script, once or for every file |
| `ASSERT condition [, text]` | a check: if it does not hold, it is an error |
| `HELP`, `QUIT` | overview of commands, end of the program |

- **The scope** is `FOR condition`, `WHILE condition`, `NEXT n`, `RECORD n`, `ALL` or `REST`. Without a scope, `REPLACE`, `DELETE`, `RECALL` and `DISPLAY` work only with the current record, the other commands with all of them.
- Commands can be shortened to four letters (`REPL`, `DISP`), upper and lower case do not matter.
- Unlike FoxPro, after `REPLACE`, `LIST`, `COUNT` and similar the current record stays where it was.
- If a value would not fit in a field, `REPLACE` does nothing and says where the first such value is. A text can be shortened with `Left()`.
- `COPY TO` and `PRINT` also take deleted records until `SET DELETED ON` hides them. The windows in the menu leave them out.
- A text with a space after `TITLE` or `AS` belongs in quotes: `PRINT CODE, PRICE * 1.21 AS "With tax" TO pricelist.pdf TITLE "Price list"`.
- A file name with a space belongs in quotes, an expression with a name in parentheses: `COPY TO ( "backup" + DToS( Date() ) )`.
- Code pages are written `CP852`, `CP1250`, `KAMENICKY`, for CSV also `UTF8`, or by their rHarbour name (`CSWIN`).

## Batches

```
rtab.exe [-l log.txt] -b script.rts [arguments]
rtab.exe [-l log.txt] -c "command" [-c "command"]
```

A batch executes commands without a screen and writes its output to standard output, so it can be started from a `.bat`, PowerShell or the Task Scheduler. With `-l` the output also goes to a file in UTF-8. The exit code is 0 when everything is fine, 1 after an error and 2 for wrong options.

A script is a text file `.rts` in UTF-8 or Windows-1250, with one command per line. A semicolon at the end of a line means that the command continues on the next one. A comment starts with an asterisk, `//` or `&&`. Arguments are substituted for `%1` to `%9`, `%%` is a percent sign.

```
* New prices, started with: rtab.exe -b reprice.rts data\goods.dbf 1.05
USE %1
ASSERT RecCount() > 0, "the table is empty"
REPLACE PRICE WITH Round( PRICE * %2, 2 ) FOR PRICE > 0
COPY TO pricelist.csv FIELDS CODE, NAME, PRICE
```

- The first error ends the batch. The output and `rtab.log` then contain the name of the script, the line number and the command. What was done before the error stays done.
- **A batch asks nothing.** `PACK` and `ZAP` run at once and `COPY`, `SORT` and `CREATE` overwrite an existing file. Changes cannot be undone in a batch, so make a copy of important data first.
- `DO update.rts FILES data\*.dbf` runs the script for every file separately, the file name is `%1`.
- A script is a program and can change or overwrite files, so run only those you trust. It can also be started from the Analysis menu, where changes in open tables can be undone.

A sample is in `tools\rtab\sample`: it creates a table from a CSV file, finds duplicates, changes prices and writes an export.

## Errors and the log

If a file cannot be opened, rTab looks at its contents and says what is in it and what to do about it. It recognises for example:

| Situation | Message |
| --- | --- |
| another type of file | "This is not a DBF table, by its contents it is…" (a text, an Excel workbook, a PDF, an index and others) |
| an empty file, an unknown header, an unknown field type | what exactly is wrong in the header |
| a file shorter than the header says | a warning that the data are not complete |
| a missing memo file | the name of the missing file |
| an index that belongs to another table | which key field is missing in the table |
| a damaged index | an offer to open the table without it |
| the file is held by another program, missing rights, the file does not exist | the reason given by the system |

The Details button shows a technical description: the operation, the error code, the system code, the size and first bytes of the file and the place in the program.

The same is written to the log `rtab.log` next to the program (or to the temporary folder if it is not possible to write there). Help, Error log shows it from the newest record. After reaching 1 MB it is renamed to `rtab.old.log` and a new one is started. The log contains file paths, the first 16 bytes of files and the beginnings of the values where an error occurred (at most 40 characters), so keep that in mind before sending it to anyone. DBU has the same in the file `dbu.log`.

## Sources

| File | Contents |
| --- | --- |
| `tools/rtab/rtab.prg` | start, menu, tables on the screen and their layout |
| `tools/rtab/rtabdlg.prg` | columns, relations, saving and opening a view |
| `tools/rtab/rtabview.prg` | computing the layout and the `.rtv` format, without a screen |
| `tools/rtab/rtabana.prg` | windows with duplicates, frequencies and statistics |
| `tools/rtab/rtabstat.prg` | their computations, without a screen |
| `tools/rtab/rtabcmd.prg` | commands and scripts |
| `tools/rtab/rtabcon.prg` | the command line on the screen and batch runs |
| `tools/rtab/rtabout.prg` | export to XLSX, HTML, JSON and SQL, without a screen |
| `tools/rtab/rtabprn.prg` | the report for a printer and PDF, without a screen |
| `tools/rtab/rtabexp.prg` | windows for export and printing |
| `tools/dbu/dbuundo.prg` | undoing changes, without a screen |
| `tools/dbu/*.prg` | parts shared with DBU, described in [dbu.md](dbu.md#sources) |

The golden test `rtab_view` verifies the layout and views, `rtab_stat` the analyses and undoing changes, `rtab_out` exports and printing, `dbu_errors` the recognition of files and descriptions of errors. The test `rtab.rs` runs the batch `tests/rtab/batch.rts` with most of the commands and compares its output. The screens are tried in a pseudoterminal on Linux and as `rtab.exe` under Wine.

## Inspiration

The features were chosen from the descriptions of the programs DBF Viewer 2000, DBF Commander, Otis and VisiData and of the BROWSE command of FoxPro. The command line is based on the commands of dBASE and FoxPro. No code was taken from them.
