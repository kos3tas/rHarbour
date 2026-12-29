// COPY and APPEND with memo, integer, double and timestamp fields, with
// another driver, an index on the target and the header line of DELIM.
// The output is that of xHarbour.

#include "dbinfo.ch"

REQUEST DBFCDX

PROCEDURE Main()
   LOCAL aStruct

   SET DATE FORMAT TO "yyyy-mm-dd"
   SET CENTURY ON
   rddSetDefault( "DBFCDX" )
   dbCreate( "src", { { "ID", "I", 4, 0 }, { "NOTE", "M", 10, 0 }, { "D", "B", 8, 2 }, ;
                      { "T", "T", 8, 0 }, { "F", "F", 8, 3 }, { "I2", "I", 2, 1 }, ;
                      { "S", "C", 300, 0 } } )
   USE src NEW
   APPEND BLANK
   REPLACE id WITH -5, note WITH "memo one", d WITH 1.25, f WITH -2.5, i2 WITH 12.3, s WITH "text"
   FieldPut( 4, STOT( "20261222134501.250" ) )
   APPEND BLANK
   REPLACE id WITH 70000, note WITH Replicate( "x", 600 )
   APPEND BLANK

   COPY TO out SDF
   Text( "out.txt" )
   COPY TO out DELIMITED
   Text( "out.txt" )
   ? rddInfo( RDDI_SETHEADER, 1, "DELIM" ), rddInfo( RDDI_SETHEADER,, "DELIM" )
   COPY TO out FIELDS note, id, f DELIMITED
   Text( "out.txt" )
   rddInfo( RDDI_SETHEADER, 0, "DELIM" )

   ? "--- delimited back"
   COPY TO out DELIMITED
   COPY STRUCTURE TO dst
   USE dst NEW
   INDEX ON id TAG id
   APPEND FROM out FIELDS id, note, d, f, i2, s DELIMITED
   Show()
   ? "--- tables"
   ZAP
   src->( dbCloseArea() )
   APPEND FROM src
   Show()
   COPY TO dst2 VIA "DBFNTX"
   USE dst2 NEW VIA "DBFNTX"
   ? rddName()
   Show()
   CLOSE
   SELECT dst
   SORT TO dst3 ON id/D FOR .T. NEXT 2
   ? RecNo(), Eof()
   USE dst3 NEW
   ? RecCount(), id, Len( note )
   SKIP
   ? id, note
   CLOSE
   SELECT dst
   COPY STRUCTURE EXTENDED TO ext
   USE ext NEW
   Show()
   CREATE again FROM ext
   ? Alias(), Used()
   aStruct := dbStruct()
   ? aStruct[ 7, 3 ], aStruct[ 7, 4 ]

   RETURN

STATIC PROCEDURE Text( cFile )
   LOCAL cText := StrTran( MemoRead( cFile ), Chr( 13 ), "" )

   ? cFile
   ? StrTran( StrTran( cText, Chr( 26 ), "" ), Space( 200 ), "~" )
   RETURN

STATIC PROCEDURE Show()
   LOCAL i, x

   GO TOP
   DO WHILE ! Eof()
      ? RecNo()
      FOR i := 1 TO FCount()
         ?? "|"
         x := FieldGet( i )
         ?? iif( ValType( x ) $ "CM", LTrim( Str( Len( x ) ) ) + ":" + RTrim( Left( x, 20 ) ), x )
      NEXT
      SKIP
   ENDDO
   RETURN
