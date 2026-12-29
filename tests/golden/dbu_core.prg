// The data part of the DBU table manager (tools/dbu): conversion of
// values, CSV files, a table from a CSV file, a new structure and code page.
#include "../../tools/dbu/dbucore.prg"

PROCEDURE Main()

   LOCAL lOpen, a, h, lOk

   SET DATE FORMAT TO "dd.mm.yyyy"

   ? "names"
   ? DbuPath( "a/b/c.dbf" ), DbuFileName( "a\b.dbf" ), DbuExt( "x/y.z/c" ) == "", DbuSetExt( "a.b/c.dbf", ".cdx" )
   ? DbuAlias( "1 goods.dbf" ), DbuAlias( "a.dbf" ), DbuAlias( "long-file-name.dbf" )

   ? "numbers"
   FOR EACH a IN { "12", "-1 234,50", "1,234.5", "1.234,5", "1.2.3", "abc", "", "+7", "-" }
      ?? " " + a + ":" + LTrim( Str( DbuToNumber( a, @lOk ) ) ) + iif( lOk, "", "!" )
   NEXT
   ? "dates"
   FOR EACH a IN { "20261222", "2026-12-22", "1. 2. 2026", "31.2.2026", "x", ".  .", "1.2.26" }
      ?? " " + a + ":" + DToS( DbuToDate( a, @lOk ) ) + iif( lOk, "", "!" )
   NEXT
   ? "stamps"
   FOR EACH a IN { "2026-12-22 13:45", "2026-12-22T13:45:07.25", "22.12.2026", "25:00", "1.1.2026 24:00", "" }
      ?? " " + a + ":" + DbuStamp( DbuToStamp( a, @lOk ) ) + iif( lOk, "", "!" )
   NEXT

   ? "split"
   FOR EACH a IN { "a;b;", 'a;"b;c";d', '"say ""hi""";x', '"open;1', ";;", '5" disk;b' }
      h := DbuCsvSplit( a, ";", @lOpen )
      ?? " " + LTrim( Str( Len( h ) ) ) + "[" + h[ 1 ] + "|" + ATail( h ) + "]" + iif( lOpen, "+", "" )
   NEXT

   ? "expressions"
   ? DbuRenameInExpr( "Upper( NAME ) + 'NAME' + name2 + STR(Name) + FIELD->NAME", { { "NAME", "TITLE" } } )
   ? DbuRenameInExpr( "Left( LEFT, 3 )", { { "LEFT", "SIDE" } } )
   ? "column names"
   a := {}
   FOR EACH h IN { "Název zboží", "název  zboží", "2nd", "", "Čárový kód (EAN)", "x" }
      AAdd( a, { DbuNewName( h, a, Len( a ) + 1 ), "C", 1, 0 } )
      ?? " " + ATail( a )[ 1 ]
   NEXT

   Tables( "DBFCDX" )
   Tables( "DBFNTX" )
   RETURN

STATIC PROCEDURE Tables( cDriver )

   LOCAL h, aStruct, cFile := "dbutest.dbf", oError

   ? "----", cDriver
   Clean()
   dbCreate( "dbutest", { { "CODE", "C", 6, 0 }, { "NAME", "C", 12, 0 }, { "PRICE", "N", 9, 2 }, ;
      { "DAY", "D", 8, 0 }, { "OK", "L", 1, 0 }, { "NOTE", "M", 10, 0 }, { "T", "T", 8, 0 } }, cDriver )
   dbUseArea( .T., cDriver, "dbutest", "DBUTEST", .F., .F., "CSWIN" )
   Add( "A1", Chr( 138 ) + "roub", 1.5, SToD( "20260102" ), .T., "line 1" + CRLF + 'line "2"', SToT( "20260102030405" ) )
   Add( "B2", "a;b", -12345.67, SToD( "" ), .F., "", NoStamp() )
   Add( "C3", " x", 0, SToD( "20001231" ), .F., "tail ", SToT( "19991231235959.500" ) )
   Add( "007", "12", 7, SToD( "20001231" ), .F., "tail ", NoStamp() )
   dbGoto( 3 )
   dbDelete()
   IF cDriver == "DBFCDX"
      INDEX ON Upper( NAME ) TAG NAME FOR PRICE != 0
      INDEX ON CODE TAG CODE DESCENDING
   ELSE
      INDEX ON Upper( NAME ) TO dbuname
      INDEX ON CODE TO dbucode DESCENDING
   ENDIF
   dbSetOrder( 0 )

   ? "export", DbuCsvExport( "dbutest.csv", Options( "UTF8", ";", .T. ) )
   Dump( "dbutest.csv" )
   ? "export", DbuCsvExport( "dbutest2.csv", { "page" => "CSWIN", "topage" => "CS852", "bom" => .T., "sep" => ",", ;
      "header" => .F., "comma" => .T., "dmy" => .T., "deleted" => .T., "progress" => NIL } )
   Dump( "dbutest2.csv" )
   ? DbuCsvSep( "dbutest.csv" ), DbuCsvSep( "dbutest2.csv" ), DbuIsUtf8( "dbutest.csv" ), DbuIsUtf8( "dbutest2.csv" )

   ? "import"
   h := DbuCsvImport( "dbutest.csv", { "page" => "CSWIN", "from" => "UTF8", "sep" => ";", "header" => .T., ;
      "map" => NIL, "progress" => NIL } )
   ? h[ "records" ], h[ "loss" ], Len( h[ "unknown" ] ), LastRec()
   dbGoto( 5 )
   ? CODE, Asc( NAME ), PRICE, DAY, OK, MLCount( NOTE ), DbuStamp( T )
   CLOSE

   ? "structure of a CSV file"
   aStruct := DbuCsvStruct( "dbutest.csv", "UTF8", "CSWIN", ";", .T. )
   AEval( aStruct, {| a | QOut( PadR( a[ 1 ], 10 ), a[ 2 ], Str( a[ 3 ], 3 ), Str( a[ 4 ], 2 ) ) } )

   /* PRICE becomes a text, NAME a shorter one with another name and place,
      CODE a number, DAY and OK texts, NOTE is dropped, EXTRA is new. */
   ? "rebuild"
   aStruct := { { "TITLE", "C", 4, 0, "NAME" }, { "CODE", "N", 3, 0, "CODE" }, { "PRICE", "C", 10, 0, "PRICE" }, ;
      { "DAY", "C", 10, 0, "DAY" }, { "EXTRA", "N", 5, 1, NIL }, { "OK", "N", 1, 0, "OK" }, { "T", "D", 8, 0, "T" } }
   h := DbuRebuild( cFile, { "driver" => cDriver, "struct" => aStruct, "from" => "CSWIN", "to" => "CS852", ;
      "indexes" => iif( cDriver == "DBFNTX", { "dbuname.ntx", "dbucode.ntx" }, NIL ), "progress" => NIL } )
   ? h[ "records" ], h[ "loss" ], h[ "first" ][ 1 ], h[ "first" ][ 2 ], h[ "backup" ], Len( h[ "failed" ] ), Len( h[ "indexes" ] )
   ? "mark", DbuDetectPage( cFile ), "/", DbuDetectPage( h[ "backup" ] )
   dbUseArea( .T., cDriver, cFile, "DBUTEST", .F., .F., "CS852" )
   IF cDriver == "DBFNTX"
      AEval( h[ "indexes" ], {| c | OrdListAdd( c ) } )
   ENDIF
   AEval( DbuIndexes(), {| a | QOut( DbuFileName( a[ IX_BAG ] ), a[ IX_TAG ], a[ IX_KEY ], a[ IX_FOR ], a[ IX_DESCEND ] ) } )
   dbSetOrder( 0 )
   dbGoTop()
   DO WHILE ! Eof()
      ? Deleted(), Asc( TITLE ), TITLE == " x  ", CODE, PRICE, DAY, EXTRA, OK, DToS( T )
      dbSkip()
   ENDDO
   CLOSE

   ? "a failure leaves the table alone"
   TRY
      DbuRebuild( cFile, { "driver" => cDriver, "struct" => { { "X", "?", 1, 0, "CODE" } }, "from" => "CS852", ;
         "to" => NIL, "indexes" => NIL, "progress" => NIL } )
   CATCH oError
      ? oError:Description
   END
   ? File( "dbutest.dbf" ), Len( Directory( "dbutest_tmp*" ) ), Len( Directory( "dbutest_bak*" ) ), Select(), hb_SetCodepage()

   ? "a failed rename puts the files back"
   Clean()
   dbCreate( "dbutest", { { "CODE", "C", 6, 0 }, { "NOTE", "M", 10, 0 } }, cDriver )
   MakeDir( "dbutest_bak" + iif( cDriver == "DBFCDX", ".fpt", ".dbt" ) )
   TRY
      DbuRebuild( cFile, { "driver" => cDriver, "struct" => { { "CODE", "C", 9, 0, "CODE" }, ;
         { "NOTE", "M", 10, 0, "NOTE" } }, "from" => "CS852", "to" => NIL, "indexes" => NIL, "progress" => NIL } )
   CATCH oError
      ? oError:Description
   END
   DirRemove( "dbutest_bak" + iif( cDriver == "DBFCDX", ".fpt", ".dbt" ) )
   AEval( ASort( Directory( "dbutest*.*" ),,, {| a, b | a[ 1 ] < b[ 1 ] } ), {| a | QOut( Lower( a[ 1 ] ), a[ 2 ] ) } )
   Clean()
   RETURN

STATIC FUNCTION Options( cTo, cSep, lHeader )

   RETURN { "page" => "CSWIN", "topage" => cTo, "bom" => .T., "sep" => cSep, "header" => lHeader, ;
      "comma" => .F., "dmy" => .F., "deleted" => .F., "progress" => NIL }

STATIC PROCEDURE Add( ... )

   LOCAL n

   dbAppend()
   FOR n := 1 TO PCount()
      FieldPut( n, PValue( n ) )
   NEXT
   RETURN

STATIC PROCEDURE Dump( cFile )

   LOCAL cText := MemoRead( cFile ), n, cChar

   ?
   FOR n := 1 TO Len( cText )
      cChar := SubStr( cText, n, 1 )
      IF cChar == Chr( 10 )
         ?? "<LF>"
         ?
      ELSEIF Asc( cChar ) < 32 .OR. Asc( cChar ) > 126
         ?? "<" + LTrim( Str( Asc( cChar ) ) ) + ">"
      ELSE
         ?? cChar
      ENDIF
   NEXT
   RETURN

STATIC PROCEDURE Clean()

   AEval( Directory( "dbutest*.*" ), {| a | FErase( a[ 1 ] ) } )
   FErase( "dbuname.ntx" )
   FErase( "dbucode.ntx" )
   RETURN
