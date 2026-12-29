// COPY TO, APPEND FROM, SDF, DELIMITED, SORT, TOTAL, JOIN, UPDATE,
// COPY STRUCTURE and CREATE FROM. The output is that of xHarbour.

PROCEDURE Main()
   LOCAL aStruct, i, oErr

   SET DATE FORMAT TO "yyyy-mm-dd"
   dbCreate( "src", { { "CODE", "C", 6, 0 }, { "NAME", "C", 12, 0 }, { "QTY", "N", 7, 2 }, ;
                      { "DAY", "D", 8, 0 }, { "OK", "L", 1, 0 } } )
   USE src NEW
   Add( "B1", 'say "hi"', 12.5, SToD( "20261222" ), .T. )
   Add( "A1", "", -3, CToD( "" ), .F. )
   Add( "", "a,b", 0, SToD( "20240229" ), .T. )
   Add( "B1", "Second b", 7, SToD( "19991231" ), .F. )
   Add( "C1", "last one", 9999.99, SToD( "20261222" ), .T. )
   APPEND BLANK
   GO 4
   DELETE
   GO TOP

   ? "--- tables"
   COPY TO all
   Dump( "all" )
   COPY TO part FIELDS qty, code FOR QTY > 5
   Dump( "part" )
   GO 2
   COPY NEXT 2 TO part
   Dump( "part" )
   ? RecNo(), Eof(), Alias()
   COPY TO part RECORD 5
   Dump( "part" )
   GO 3
   COPY TO part REST
   Dump( "part" )
   GO TOP
   COPY TO part WHILE CODE != "C1"
   Dump( "part" )
   SET DELETED ON
   COPY TO part
   Dump( "part" )
   SET DELETED OFF
   SET FILTER TO OK
   COPY TO part
   Dump( "part" )
   SET FILTER TO

   ? "--- text files"
   COPY TO out SDF
   Text( "out.txt" )
   COPY TO out FIELDS name, day SDF FOR OK
   Text( "out.txt" )
   COPY TO out DELIMITED
   Text( "out.txt" )
   COPY TO out DELIMITED WITH "'"
   Text( "out.txt" )
   COPY TO out DELIMITED WITH BLANK
   Text( "out.txt" )
   COPY TO out DELIMITED WITH TAB
   Text( "out.txt" )
   COPY TO out DELIMITED WITH ( { "", ";" } )
   Text( "out.txt" )
   COPY TO out.csv FIELDS code, qty FOR QTY > 0 DELIMITED WITH ( { '"', ";" } )
   Text( "out.csv" )

   ? "--- append"
   COPY STRUCTURE TO dst
   USE dst NEW
   APPEND FROM all
   Show()
   ZAP
   APPEND FROM all FIELDS code, day FOR QTY > 5
   Show()
   ZAP
   MemoWrit( "in.txt", "K1    Text in a line, too long  1.50" + EOL() + ;
             "K2" + EOL() + EOL() + "K3    abcdefghijkl  12.3 20260102T" + EOL(), .F. )
   APPEND FROM in SDF
   Show()
   ZAP
   APPEND FROM in SDF FOR CODE = "K"
   Show()
   ZAP
   MemoWrit( "in.txt", '"Q1","one, two",12.345,20261222,T' + EOL() + ;
             'plain ,  name x ,1e3,2026,y' + EOL() + ;
             '"open' + EOL() + ;
             ',,,,' + EOL() + ;
             '"long code here","a""b"zz,1234567890,20260101,no,extra,more' + EOL() + ;
             '"last"', .F. )
   APPEND FROM in DELIMITED
   Show()
   ZAP
   APPEND FROM in DELIMITED WHILE CODE != "open"
   Show()
   ZAP
   MemoWrit( "in.txt", "x y 5 20260304 t" + EOL() + "z" + EOL(), .F. )
   APPEND FROM in DELIMITED WITH BLANK
   Show()
   CLOSE

   ? "--- sort"
   SELECT src
   SORT TO part ON code, qty/D
   Dump( "part" )
   SORT TO part ON name/C, code
   Dump( "part" )
   SORT TO part ON day/D, code FOR ! Empty( CODE )
   Dump( "part" )

   ? "--- structure"
   COPY STRUCTURE TO part FIELDS name, nothing, code
   Dump( "part" )
   COPY STRUCTURE EXTENDED TO ext
   Dump( "ext" )
   CREATE made FROM ext NEW
   ? Alias(), FCount(), LastRec()
   aStruct := dbStruct()
   FOR i := 1 TO Len( aStruct )
      ?? "", aStruct[ i, 1 ] + aStruct[ i, 2 ], aStruct[ i, 3 ], aStruct[ i, 4 ]
   NEXT
   CLOSE
   CREATE empty NEW
   ? Alias(), FCount(), LastRec(), FieldName( 1 )
   CLOSE

   ? "--- total"
   SELECT src
   INDEX ON code TO code
   TOTAL TO part ON code FIELDS qty
   Dump( "part" )
   SET INDEX TO

   ? "--- join and update"
   dbCreate( "names", { { "CODE", "C", 6, 0 }, { "LONG", "C", 10, 0 } } )
   USE names NEW
   APPEND BLANK
   REPLACE code WITH "A1", long WITH "Alpha"
   APPEND BLANK
   REPLACE code WITH "B1", long WITH "Beta"
   SELECT src
   JOIN WITH names TO part FIELDS code, qty, names->long FOR code == names->code
   Dump( "part" )
   SET INDEX TO code
   UPDATE FROM names ON code REPLACE name WITH names->long
   Show()
   UPDATE FROM names ON code RANDOM REPLACE name WITH Upper( names->long )
   Show()
   SET INDEX TO

   ? "--- errors"
   BEGIN SEQUENCE
      ErrorBlock( {| e | Break( e ) } )
      APPEND FROM missing
   RECOVER USING oErr
      ? oErr:subSystem, oErr:subCode, oErr:genCode, oErr:osCode, oErr:fileName, Select(), Alias()
   END SEQUENCE
   BEGIN SEQUENCE
      APPEND FROM missing SDF
   RECOVER USING oErr
      ? oErr:subSystem, oErr:subCode, oErr:genCode, oErr:osCode, oErr:fileName, Select(), Alias()
   END SEQUENCE
   BEGIN SEQUENCE
      COPY TO part FOR Bad()
   RECOVER USING oErr
      ? oErr:subSystem, oErr:subCode, oErr:genCode, Select(), Alias()
   END SEQUENCE
   CLOSE ALL
   BEGIN SEQUENCE
      COPY TO part
   RECOVER USING oErr
      ? oErr:subSystem, oErr:subCode, oErr:genCode, oErr:operation
   END SEQUENCE

   RETURN

STATIC FUNCTION Bad()
   LOCAL x
   RETURN x + 1

STATIC FUNCTION EOL()
   RETURN Chr( 13 ) + Chr( 10 )

STATIC PROCEDURE Add( ... )
   LOCAL i

   APPEND BLANK
   FOR i := 1 TO PCount()
      FieldPut( i, PValue( i ) )
   NEXT
   RETURN

STATIC PROCEDURE Text( cFile )
   LOCAL cText := StrTran( MemoRead( cFile ), Chr( 13 ), "" )

   ? cFile
   ? StrTran( cText, Chr( 26 ), "" )
   RETURN

STATIC PROCEDURE Dump( cFile )
   LOCAL nArea := Select()

   ? cFile + ":"
   USE ( cFile ) NEW ALIAS dump
   Show()
   CLOSE
   dbSelectArea( nArea )
   RETURN

STATIC PROCEDURE Show()
   LOCAL i

   GO TOP
   DO WHILE ! Eof()
      ? iif( Deleted(), "*", " " )
      FOR i := 1 TO FCount()
         ?? "|"
         ?? FieldGet( i )
      NEXT
      SKIP
   ENDDO
   RETURN
