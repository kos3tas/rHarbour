// SET PRINTER TO a file, SET DEVICE TO PRINTER, @ ... SAY, ? and ?? with
// SET PRINTER ON, SET MARGIN, EJECT, SetPrc(), PRow() and PCol().
PROCEDURE Main()
   LOCAL cOld

   cOld := Set( _SET_PRINTFILE, "prn_test.prn" )
   ? ValType( cOld ), PRow(), PCol()
   SET DEVICE TO PRINTER
   @ 1, 5 SAY "abc"
   ?? ""
   @ 1, 10 SAY "def"
   @ 1, 2 SAY "<"
   @ 3, 0 SAY .T.
   @ 3, 4 SAY 12
   @ 3, 20 SAY "x" + Str( PRow(), 3 ) + Str( PCol(), 3 )
   @ 2, 0 SAY "page2"
   SetPrc( 5, 1 )
   @ 5, 3 SAY PRow()
   SET DEVICE TO SCREEN
   ? "screen", PRow(), PCol()
   SET PRINTER ON
   SET CONSOLE OFF
   ? "line"
   ?? "more", 1
   SET MARGIN TO 2
   ? "margin"
   SET DEVICE TO PRINTER
   @ PRow() + 1, 0 SAY "m"
   SET MARGIN TO
   EJECT
   SET PRINTER OFF
   SET CONSOLE ON
   SET DEVICE TO SCREEN
   ? "after eject", PRow(), PCol()
   SET PRINTER TO
   Show( MemoRead( "prn_test.prn" ) )
   Set( _SET_PRINTFILE, "prn_test", .T. )
   SET PRINTER ON
   SET CONSOLE OFF
   ?? "added"
   SET CONSOLE ON
   SET PRINTER OFF
   SET PRINTER TO
   Show( MemoRead( "prn_test.prn" ) )
   FErase( "prn_test.prn" )
   RETURN

// The bytes of the printer file with control characters made visible.
STATIC PROCEDURE Show( c )
   c := StrTran( c, hb_OsNewLine(), "<NL>" )
   c := StrTran( c, Chr( 13 ), "<CR>" )
   c := StrTran( c, Chr( 12 ), "<FF>" )
   ? "[" + c + "]"
   RETURN
