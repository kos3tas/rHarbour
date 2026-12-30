# Notice

rHarbour, a compiler and runtime for programs of the CA-Clipper family.

Copyright 2026 Kostas Michailidis

rHarbour is free software under the GNU General Public License, version 2 or (at your option) any later version, with an exception for the programs made with it. See [LICENSE](LICENSE) and [LICENSE-EXCEPTION](LICENSE-EXCEPTION). It comes without any warranty.

## Harbour and xHarbour

rHarbour is built on the work of the [Harbour](https://github.com/harbour/core) and [xHarbour](https://github.com/xHarbour-org/xharbour) projects and their many authors. Both are under the GNU GPL, version 2 or any later version, with the exception of the Harbour Project. rHarbour is not affiliated with them.

These files contain parts of their sources, changed for rHarbour in 2026. The names of the authors are in the head of each file.

| File of rHarbour | Source |
| --- | --- |
| `source/rharbour/crates/rharbour-compiler/lib/browse.prg` | xHarbour: `source/rtl/browse.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/class.prg` | xHarbour: `source/rtl/tclass.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/clip53.prg` | Harbour: `src/rtl/color53.prg, einstv52.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/cttools.prg` | Harbour: `contrib/hbct/getinfo.prg, getsecrt.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/dbcmds.prg` | xHarbour: `source/rdd/dbtotal.prg, dbupdat.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/dbedit.prg` | xHarbour: `source/rtl/dbedit.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/errorsys.prg` | xHarbour: `source/rtl/errorsys.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/get.prg` | xHarbour: `source/rtl/tget.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/getsys.prg` | xHarbour: `source/rtl/getsys.prg, tgetlist.prg, tgetint.prg, getlist.prg, readvar.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/guictrl.prg` | xHarbour: `source/rtl/checkbox.prg, pushbtn.prg, radiobtn.prg, radiogrp.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/listbox.prg` | xHarbour: `source/rtl/listbox.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/memoedit.prg` | xHarbour: `source/rtl/teditor.prg, memoedit.prg, ttextlin.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/menusys.prg` | xHarbour: `source/rtl/tmenuitm.prg, tpopup.prg, ttopbar.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/object.prg` | xHarbour: `source/rtl/tobject.prg, objfunc.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/ole.prg` | Harbour: `contrib/hbwin/oleauto.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/sixmore.prg` | Harbour: `src/rdd/hbsix/sxcompat.prg, sxini.prg, sxtrig.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/tbrowse.prg` | xHarbour: `source/rtl/tbrowse.prg, tbcolumn.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/tip.prg` | Harbour: `contrib/hbtip/url.prg, client.prg, encoder.prg, encb64.prg, encqp.prg, encurl.prg, mail.prg, mailassy.prg, mailsend.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/tipcli.prg` | Harbour: `contrib/hbtip/smtpcli.prg, popcli.prg, httpcli.prg, ftpcli.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhbcgi.prg` | xHarbour: `source/cgi/tcgi.prg, tfile.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhbform.prg` | xHarbour: `source/cgi/tedit.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhbhtml.prg` | xHarbour: `source/cgi/thtm.prg, htmutil.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhbjs.prg` | xHarbour: `source/cgi/tframe.prg, hjwindow.prg, htjlist.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhblog.prg` | xHarbour: `source/rtl/hblog.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhbstream.prg` | xHarbour: `source/rtl/stream.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/xhbtable.prg` | xHarbour: `source/rtl/ttable.prg` |
| `source/rharbour/crates/rharbour-compiler/lib/ziparc.prg` | Harbour: `contrib/hbziparc/ziparc.prg` |
| `source/rharbour/crates/rharbour-pp/src/include/button.ch` | xHarbour: `include/button.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/cgi.ch` | xHarbour: `source/cgi/include/cgi.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/color.ch` | xHarbour: `include/color.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/cterror.ch` | xHarbour: `include/cterror.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/ctscan.ch` | Harbour: `contrib/hbct/ctscan.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/dbinfo.ch` | xHarbour: `include/dbinfo.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/error.ch` | xHarbour: `include/error.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/fileio.ch` | xHarbour: `include/fileio.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/getexit.ch` | xHarbour: `include/getexit.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbclass.ch` | xHarbour: `include/hbclass.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbcom.ch` | xHarbour: `include/hbcom.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbcomprs.ch` | xHarbour: `include/hbcomprs.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbdyn.ch` | Harbour: `include/hbdyn.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbgtinfo.ch` | xHarbour: `include/hbgtinfo.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hblang.ch` | Harbour: `include/hblang.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hblog.ch` | xHarbour: `include/hblog.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hblogdef.ch` | xHarbour: `include/hblogdef.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbmzip.ch` | Harbour: `contrib/hbmzip/hbmzip.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbole.ch` | Harbour: `contrib/hbwin/hbole.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hboo.ch` | xHarbour: `include/hboo.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbsix.ch` | xHarbour: `include/hbsix.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbsocket.ch` | Harbour: `include/hbsocket.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbsxdef.ch` | xHarbour: `include/hbsxdef.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbver.ch` | Harbour: `include/hbver.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/hbzlib.ch` | Harbour: `include/hbzlib.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/html.ch` | xHarbour: `source/cgi/include/html.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/htmlclrs.ch` | xHarbour: `source/cgi/include/htmlclrs.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/htmlform.ch` | xHarbour: `source/cgi/include/htmlform.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/inkey.ch` | xHarbour: `include/inkey.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/ord.ch` | xHarbour: `include/ord.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/set.ch` | xHarbour: `include/set.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/setcurs.ch` | xHarbour: `include/setcurs.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/tbrowse.ch` | xHarbour: `include/tbrowse.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/ttable.ch` | xHarbour: `include/ttable.ch` |
| `source/rharbour/crates/rharbour-pp/src/include/vt.ch` | xHarbour: `include/vt.ch` |
| `source/rharbour/crates/rharbour-pp/src/std.ch` | xHarbour: `include/std.ch` |
| `tools/hbtest/driver.prg` | xHarbour: `utils/hbtest/hbtest.prg` |

The modules of the compiler, the runtime and the databases in Rust (`source/rharbour/crates/`) were written for rHarbour after the behavior of xHarbour and Harbour. Some of their algorithms follow the C sources; the comments name the source files.

The tables of code pages (`source/rharbour/crates/rharbour-runtime/src/codepage/data.rs`, `data_raw.rs`) are generated from the sources of xHarbour (`source/codepage`) and Harbour (`src/codepage`).

The texts of the languages (`source/rharbour/crates/rharbour-runtime/src/lang/data.rs`) are generated from the language modules of Harbour (`src/lang`), written by its contributors.

## Nanforum Toolkit

The functions `FT_*` follow the Nanforum Toolkit, which its authors placed in the public domain.

## Widths of PDF fonts

The widths of the standard PDF fonts (`source/rharbour/crates/rharbour-runtime/src/pscript/afm.rs`) come from the AFM files of Adobe Systems Incorporated; the notice is in that file.

## Libraries

The libraries linked into rHarbour and their licenses are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

## Trademarks

CA-Clipper, PageScript and other names belong to their owners. rHarbour uses them only to say what it is compatible with.
