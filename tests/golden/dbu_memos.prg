/*
 * Arrays that programs keep in memos (DBFCDX, FPT): shown, searched,
 * exported and kept by a changed structure; the guess of a code page. Tool: tools/dbu/dbucore.prg.
 */

#include "../../tools/dbu/dbucore.prg"

REQUEST DBFCDX, DBFNTX

PROCEDURE Main()

   LOCAL cFile := "dbumemo.dbf", aItem, h, lLoss, n, cPage

   SET DATE GERMAN
   SET CENTURY ON
   Clean()
   aItem := { "005", 2, .T., SToD( "20261228" ), { "a", { "b", 1.5 } }, {}, NIL }
   dbCreate( cFile, { { "CODE", "C", 3, 0 }, { "NOTE", "M", 10, 0 } }, "DBFCDX" )
   dbUseArea( .T., "DBFCDX", cFile, "DBUMEMO", .F. )
   FOR n := 1 TO 3
      dbAppend()
      FIELD->CODE := Str( n, 3 )
   NEXT
   dbGoto( 1 )
   FIELD->NOTE := aItem
   dbGoto( 2 )
   FIELD->NOTE := {}
   dbGoto( 3 )
   FIELD->NOTE := "text"

   dbGoTop()
   DO WHILE ! Eof()
      ? RecNo(), ValType( FIELD->NOTE ), DbuIsText( FIELD->NOTE ), DbuText( FIELD->NOTE )
      AEval( DbuValueLines( FIELD->NOTE ), {| c | QOut( "   " + c ) } )
      dbSkip()
   ENDDO

   dbGoto( 1 )
   ? DbuConvert( FIELD->NOTE, { "X", "C", 200, 0 }, @lLoss ), lLoss
   ? DbuConvert( FIELD->NOTE, { "X", "C", 5, 0 }, @lLoss ), lLoss
   ? DbuConvert( FIELD->NOTE, { "X", "N", 5, 0 }, @lLoss ), lLoss
   dbGoTop()
   ? DbuCsvExport( "dbumemo.csv", { "page" => hb_SetCodepage(), "topage" => hb_SetCodepage(), "bom" => .F., "sep" => ";", ;
      "header" => .T., "comma" => .F., "dmy" => .F., "deleted" => .T., "progress" => NIL } )
   ? StrTran( hb_MemoRead( "dbumemo.csv" ), Chr( 13 ) + Chr( 10 ), " | " )
   CLOSE

   ? "a changed structure, with FPT and with DBT memos"
   FOR n := 1 TO 2
      h := DbuRebuild( cFile, { "driver" => iif( n == 1, "DBFCDX", "DBFNTX" ), "struct" => { { "CODE", "C", 5, 0, "CODE" }, ;
         { "NOTE", "M", 10, 0, "NOTE" } }, "from" => hb_SetCodepage(), "to" => NIL, "indexes" => NIL, "progress" => NIL } )
      ? h[ "records" ], h[ "loss" ]
      dbUseArea( .T., iif( n == 1, "DBFCDX", "DBFNTX" ), cFile, "DBUMEMO", .F. )
      DO WHILE ! Eof()
         ? RecNo(), ValType( FIELD->NOTE ), DbuText( FIELD->NOTE )
         dbSkip()
      ENDDO
      CLOSE
   NEXT
   Clean()

   ? "the guess of a code page does not depend on the current one"
   dbCreate( cFile, { { "NAME", "C", 20, 0 } }, "DBFCDX" )
   dbUseArea( .T., "DBFCDX", cFile, "DBUMEMO", .F. )
   FOR n := 1 TO 3
      dbAppend()
      /* "STANICE c." with a hacek in CP852, as it is in the file. */
      FIELD->NAME := "STANICE " + Chr( 0x9F ) + "."
   NEXT
   dbAppend()
   FIELD->NAME := "Hav" + Chr( 0xA1 ) + Chr( 0xFD ) + "ov"
   CLOSE
   FOR EACH h IN { "EN", "CS852", "CSWIN", "CSKAM" }
      cPage := hb_SetCodepage( h )
      ? h, DbuGuessPage( cFile )
      hb_SetCodepage( cPage )
   NEXT
   Clean()

   RETURN

STATIC PROCEDURE Clean()

   AEval( Directory( "dbumemo*.*" ), {| a | FErase( a[ 1 ] ) } )

   RETURN
