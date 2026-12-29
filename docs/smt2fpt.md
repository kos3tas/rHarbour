# smt2fpt, converting SMT memos to FPT

The SIx drivers for Clipper (SIXNSX, SIXCDX) store memos in an `.SMT` file. rHarbour and Harbour with the DBFCDX driver use `.FPT`. The program smt2fpt converts the tables once, including memos in which a program stored an array, numbers, dates or logical values.

## Usage

From the project root, in PowerShell:

```
.\source\rharbour\target\release\rharbour.exe build tools\smt2fpt\smt2fpt.hbp
.\tools\smt2fpt\smt2fpt.exe -n -r D:\Data        checks, changes nothing
.\tools\smt2fpt\smt2fpt.exe -r D:\Data           converts
```

You can give a table, a folder or a mask (`D:\Data\GOODS*.DBF`), also several at once. From a folder it takes only the tables with SMT memos and leaves the others alone, so it can be run repeatedly.

| Option | Meaning |
| --- | --- |
| `-n` | only checks that everything can be read |
| `-r` | goes through subfolders as well |
| `-i` | leaves memos that cannot be read empty and lists them |

Without `-i`, a table with an unreadable memo is not converted and the program prints the record and the field where it is.

## Damaged SMT header

Some SMT files have an overwritten beginning, so the block size is missing. The program then derives it from the data: it looks for a size with which all memos lie inside the file, do not overlap and the last one ends at the end of the file. If exactly one size fits, it uses it and says so. Otherwise it does not convert the table.

## What happens to the files

1. A new DBF and FPT are created next to the table under a temporary name.
2. The program opens the new table again and compares all memos with the original ones.
3. Only then does it move the original DBF and SMT (and an older FPT of the same name, if there is one) to the subfolder `smt_backup`, and the new files get their names.

If something fails, the table stays unchanged. No other program may have the table open during the conversion. The original files can be restored by moving them back from `smt_backup`.

The order of records, deleted records, the other fields and the code page stay as they were. Texts are copied byte by byte.

## Indexes

The program does not convert `.NSX` indexes, because DBFCDX cannot read them. Create them again after the conversion, either in your application or in [rTab](rtab.md) (the Indexes menu).

## Limitations

- The conversion does not support fields of type `V` (variable length) and refuses such a table.
- Encrypted SIx tables are neither supported nor detected.

## Use from a program

`tools/smt2fpt/smtfpt.prg` can be added to your own project:

```
h := SmtToFpt( "goods.dbf" )
IF ! h[ "error" ] == ""
   ? h[ "error" ]
ENDIF
```

The function `SmtIsTable( cFile )` recognises a table with SMT memos. The program must contain `REQUEST DBFCDX`.

The conversion is verified by the golden test `smt2fpt`. The SMT format is described at the beginning of `smtfpt.prg`.
