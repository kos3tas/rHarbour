// The exports and the print of rTab (tools/rtab), the parts without a screen.
#include "../../tools/dbu/dbucore.prg"
#include "../../tools/rtab/rtabstat.prg"
#include "../../tools/rtab/rtabout.prg"
#include "../../tools/rtab/rtabprn.prg"

REQUEST DBFCDX

PROCEDURE Main()

   LOCAL a, n, aCols, hRet, cText, cZip, h

   SET DATE FORMAT TO "dd.mm.yyyy"
   dbCreate( "t", { { "NAME", "C", 30, 0 }, { "PRICE", "N", 12, 2 }, { "DAY", "D", 8, 0 }, { "AT", "T", 8, 0 }, { "OK", "L", 1, 0 }, ;
      { "NOTE", "M", 10, 0 }, { "BIN", "B", 8, 3 } }, "DBFCDX" )
   USE t VIA "DBFCDX"
   FOR EACH a IN { { "Beta & <b>", 1234567.5, "20260105", "x" + Chr( 13 ) + Chr( 10 ) + Chr( 9 ) + '"y"\' + Chr( 1 ) }, ;
      { "it's", -3.25, "", { 1, "two", { .T., NIL } } }, { "", 0, "18500101", "" }, { "Beta & <b>", 1000, "20260301", 12 } }
      dbAppend()
      FieldPut( 1, a[ 1 ] )
      FieldPut( 2, a[ 2 ] )
      FieldPut( 3, SToD( a[ 3 ] ) )
      IF a[ 2 ] > 0
         FieldPut( 4, hb_SToT( a[ 3 ] + "123456789" ) )
      ENDIF
      FieldPut( 5, a[ 2 ] > 5 )
      FieldPut( 6, a[ 4 ] )
      FieldPut( 7, a[ 2 ] / 8 )
   NEXT

   ? "pretty"
   AEval( { 0, -1234.5, 1234567, 999.994, .F., SToD( "" ), NIL, { 1 } }, {| x | QQOut( " [" + RtPretty( x, iif( hb_isNumeric( x ) .AND. x > 0, 2, NIL ) ) + "]" ) } )
   ? "format"
   AEval( { "a.xlsx", "a.HTM", "a.html", "a.json", "a.sql", "a.dbf", "a" }, {| c | QQOut( " [" + RtFormat( c ) + "]" ) } )

   Show( "o.json", { "format" => "JSON" } )
   Show( "o.sql", { "format" => "SQL" } )
   aCols := RtColumns( { { "expr" => "Upper( NAME )", "head" => "Name`]" }, { "expr" => "PRICE * 2", "head" => "Double" }, { "expr" => "AT", "head" => "Double" }, ;
      { "expr" => "NOTE", "head" => "NOTE" }, { "expr" => "OK", "head" => "OK" } } )
   Show( "o.sql", { "format" => "SQL", "dialect" => "MYSQL", "table" => "my", "columns" => aCols } )
   Show( "o.sql", { "format" => "SQL", "dialect" => "MSSQL", "table" => "ms", "columns" => aCols } )
   Show( "o.json", { "format" => "JSON", "columns" => aCols, "scope" => RtScope( {|| FIELD->PRICE < 0 } ) } )
   Show( "o.json", { "format" => "JSON", "scope" => RtScope( {|| .F. } ) } )
   Show( "o.sql", { "format" => "SQL", "scope" => RtScope( {|| .F. } ), "columns" => RtColumns( { { "expr" => "OK", "head" => "OK" } } ) } )
   Show( "o.html", { "format" => "HTML", "title" => "<T>" }, "<tbody>" )

   ? "XLSX", RtExport( "o.xlsx", Filled( { "format" => "XLSX", "title" => "a/b:c" } ) ), File( "o.xlsx.tmp" )
   cZip := hb_MemoRead( "o.xlsx" )
   FOR EACH h IN Entries( cZip )
      ? " ", h[ "name" ], h[ "ok" ]
      IF "sheet1" $ h[ "name" ] .OR. h[ "name" ] == "xl/workbook.xml"
         ? StrTran( h[ "text" ], "<row", Chr( 10 ) + "<row" )
      ENDIF
   NEXT

   aCols := RtColumns()
   hRet := RtPrint( { "columns" => aCols, "scope" => RtScope(), "title" => "T", "note" => "N", "group" => {|| FIELD->NAME }, "grouphead" => "NAME", ;
      "totals" => { 2 }, "landscape" => NIL, "file" => "o.pdf", "printer" => 0, "progress" => NIL } )
   ? "PDF", hRet[ "records" ], hRet[ "pages" ], hRet[ "cut" ]
   cText := hb_MemoRead( "o.pdf" )
   FOR EACH a IN { "1 235 567,50", "1 235 564,25", "-3,25", "NAME: Beta", "Total Beta" }
      ? " ", a, a $ cText
   NEXT
   hRet := RtPrint( { "columns" => aCols, "scope" => RtScope( {|| .F. } ), "title" => "T", "note" => "", "group" => {|| FIELD->NAME }, "grouphead" => "NAME", ;
      "totals" => {}, "landscape" => .T., "file" => "e.pdf", "printer" => 0, "progress" => NIL } )
   ? "empty", hRet[ "records" ], hRet[ "pages" ], hRet[ "cut" ]
   FOR n := 1 TO 150
      dbAppend()
      FieldPut( 1, "row " + LTrim( Str( n ) ) )
      FieldPut( 6, Replicate( "long text ", 30 ) )
   NEXT
   hRet := RtPrint( { "columns" => aCols, "scope" => RtScope(), "title" => "T", "note" => "", "group" => NIL, "grouphead" => "", ;
      "totals" => {}, "landscape" => NIL, "file" => "l.pdf", "printer" => 0, "progress" => NIL } )
   ? "long", hRet[ "records" ], hRet[ "pages" ], hRet[ "cut" ]
   USE

   RETURN

/* Writes an export and shows it. */
STATIC PROCEDURE Show( cFile, hOpt, cFrom )

   LOCAL cText

   ? cFile, RtExport( cFile, Filled( hOpt ) )
   /* The ends of lines are those of the system. */
   cText := StrTran( hb_MemoRead( cFile ), Chr( 13 ) + Chr( 10 ), Chr( 10 ) )
   IF cFrom != NIL
      cText := SubStr( cText, At( cFrom, cText ) )
   ENDIF
   ? cText

   RETURN

STATIC FUNCTION Filled( hOpt )

   LOCAL hAll := { "columns" => NIL, "scope" => NIL, "title" => "t", "dialect" => "STANDARD", "table" => "t", "progress" => NIL }, cKey

   FOR EACH cKey IN hOpt:Keys
      hAll[ cKey ] := hOpt[ cKey ]
   NEXT
   IF hAll[ "columns" ] == NIL
      hAll[ "columns" ] := RtColumns()
   ENDIF
   IF hAll[ "scope" ] == NIL
      hAll[ "scope" ] := RtScope()
   ENDIF

   RETURN hAll

/* The files of a zip archive, by its local headers. A gzip stream checks
   the sum and the length too. */
STATIC FUNCTION Entries( cZip )

   LOCAL aOut := {}, nAt := 1, nName, nPacked, cText

   DO WHILE SubStr( cZip, nAt, 4 ) == "PK" + Chr( 3 ) + Chr( 4 )
      nPacked := Bin2U( SubStr( cZip, nAt + 18, 4 ) )
      nName := Bin2W( SubStr( cZip, nAt + 26, 2 ) )
      cText := hb_ZUncompress( Chr( 31 ) + Chr( 139 ) + Chr( 8 ) + Replicate( Chr( 0 ), 6 ) + Chr( 255 ) + SubStr( cZip, nAt + 30 + nName, nPacked ) + ;
         SubStr( cZip, nAt + 14, 4 ) + SubStr( cZip, nAt + 22, 4 ) )
      AAdd( aOut, { "name" => SubStr( cZip, nAt + 30, nName ), "text" => iif( cText == NIL, "", cText ), "ok" => cText != NIL } )
      nAt += 30 + nName + nPacked
   ENDDO

   RETURN aOut

PROCEDURE CmdFail( cText )

   ? "FAIL", cText

   RETURN
