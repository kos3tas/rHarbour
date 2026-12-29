rHarbour <version>
==================

A compiler of the Clipper language, compatible with Harbour and xHarbour.
Nothing has to be installed, unpack the archive to any folder and run:

   rharbour run samples/demo.prg        compiles and runs a program
   rharbour build samples/demo.prg      makes an executable
   rharbour --help                      all commands

Contents

   help/index.html    the help, open it in a browser
   rharbour           the compiler
   dbu, rtab          managers of DBF tables
   smt2fpt            converts tables with SMT memos to FPT
   samples/           sample programs
   vscode/            extension for VS Code, see "Writing in the editor"
                      in the help

License

rHarbour is free software under the GNU GPL version 2 or later with an
exception for programs created with it: you may distribute your programs
under any license. The files in this package contain the library ring under
the Apache License 2.0 and are therefore distributed under the GPL version 3.

   LICENSE                     GPL version 2
   LICENSE-GPL-3               GPL version 3
   LICENSE-EXCEPTION           the exception for your programs
   NOTICE.md                   parts based on Harbour and xHarbour
   THIRD-PARTY-LICENSES.txt    libraries inside, include this file also
                               with your own programs

The source code is published at the same place as this package, under the
tag of the same version.
