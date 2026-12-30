# What is new

## 0.3.0 (30 December 2026)

New:

- **Threads**: `hb_threadStart()`, `hb_mutexNotify()` and the other functions of Harbour, `StartThread()`, `Subscribe()` and the other names of xHarbour, `THREAD STATIC`. The threads take turns, a long computation does not end sooner. See [Threads](threads.md).
- **Languages of messages**: `hb_langSelect()` with 39 languages of Harbour gives the names of days and months, messages and descriptions of errors. Without it a program stays in English. See [Languages of messages](languages.md).
- **Modules loaded at run time**: `.hrb` files made by `rharbour build -gh`, `hb_hrbLoad()`, `hb_hrbRun()` and others, and the compiler inside a program: `hb_compileFromBuf()`. See [Modules](modules.md).
- **ZIP archives**: `hb_ZipFile()`, `hb_UnzipFile()`, `hb_GetFilesInZip()`, `hb_zip*()` and `hb_unzip*()` with passwords and files over 4 GB. No library is needed. See [ZIP archives](zip.md).
- The compression level of `hb_ZCompress()`, `hb_gzCompress()` and `HB_Compress()` is used; compressed data and PDF files are smaller.
- Constants `HB_FA_*` in `fileio.ch`.

Changed:

- The version of the `.rbc` format is 13. Files `.rbc` made by 0.2.0 have to be compiled again; finished executables go on working.
- On Linux `*` and `?` in `hb_FileMatch()` do not match `/`, as in Harbour.

## 0.2.0 (30 December 2026)

The first public version: the language of Clipper, Harbour and xHarbour, DBF tables with NTX and CDX indexes, screens and forms, printing and PDF, networking, DLL and OLE, `.hbp` projects, the debugger, support for VS Code, DBU and rTab. What works and what is missing is in [What rHarbour supports](support.md).
