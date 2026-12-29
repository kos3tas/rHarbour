# Getting started

rHarbour compiles programs written for CA-Clipper, Harbour and xHarbour into one executable for Windows or Linux. This page takes you from installation to your first program.

## Installation

**A ready-made package.** Unpack the archive to a folder of your choice, for example `C:\rHarbour` or `~/rharbour`. Nothing is installed, no other program or library is needed. Try it in a terminal:

```text
C:\rHarbour\rharbour --version
```

To write just `rharbour`, add the folder to the `PATH` of the system.

**From the sources.** You need [Rust](https://rustup.rs) and, on Windows, the C++ build tools of Visual Studio.

```text
cd source/rharbour
cargo build --release
```

The result is `target/release/rharbour` (`rharbour.exe` on Windows).

## The first program

Save this as `hello.prg`:

```foxpro
PROCEDURE Main( cName )

   LOCAL cWho := iif( Empty( cName ), "world", cName )

   ? "Hello, " + cWho + "!"
   ? "Today is", Date()

   RETURN
```

Run it:

```text
rharbour run hello.prg
rharbour run hello.prg -- Anna
```

The words after `--` are passed to `Main()`. Now make an executable:

```text
rharbour build hello.prg
```

It creates `hello.exe` (`hello` on Linux). It runs on another computer without rHarbour.

## A table

```foxpro
PROCEDURE Main()

   IF ! File( "people.dbf" )
      dbCreate( "people", { { "NAME", "C", 20, 0 }, { "BORN", "D", 8, 0 } } )
   ENDIF

   USE people NEW EXCLUSIVE
   INDEX ON Upper( FIELD->NAME ) TO people

   APPEND BLANK
   REPLACE NAME WITH "Alice", BORN WITH SToD( "19900512" )

   Browse()
   CLOSE

   RETURN
```

`Browse()` shows the table on the whole screen; leave it with Esc. The sample `samples/demo.prg` shows forms, menus and browsers, and `samples/stock.hbp` is a small stock application.

## Bringing an existing program

- **National characters.** Sources are read as UTF-8. For older files name the code page: `rharbour build program.prg --source-codepage CS852`. More is in [Code pages](code-pages.md).
- **More source files.** List them in the command (`rharbour build main.prg reports.prg`) or in a project. rHarbour reads `.hbp` projects of `hbmk2`, see [Building and projects](building.md).
- **Header files.** Folders for `#include` are given with `-I folder`. The usual headers (`inkey.ch`, `hbclass.ch`, `fileio.ch`…) are built in.
- **Index and driver.** The default driver is `DBFNTX`. For CDX call `rddSetDefault( "DBFCDX" )` first. `REQUEST DBFCDX` is accepted but not needed.
- **What may not work.** See [What rHarbour supports](support.md).

## When something goes wrong

A compile error shows the file, line and place:

```text
hello.prg:5:18: error[E2001]: expected end of statement, found `cWho`
```

An error at run time shows the description, the values and the list of calls, like the default error handler of Clipper. It is also written to `error.log` when the program uses the screen. To go through a program step by step, use the debugger:

```text
rharbour cld hello.prg
```

It is described in [Terminal debugger](cld.md). For VS Code see [Debugging](debugging.md).

## Where next

- [Command line](command-line.md): all commands and options of `rharbour`
- [Language](language.md): an overview of the language with examples
- [What rHarbour supports](support.md)
- [Writing programs in VS Code](editor.md)
