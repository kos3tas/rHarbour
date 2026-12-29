// Memo fields: DBT (DBFNTX) and FPT (DBFCDX, DBFFPT) memo files
#include "dbinfo.ch"

PROCEDURE Main()
   LOCAL x, i, o

   ? "-- DBT"
   dbCreate( "dbt1", { { "NAME", "C", 10, 0 }, { "NOTES", "M", 10, 0 } } )
   USE dbt1
   ? RddName(), Header(), RecSize(), FieldType( 2 ), FieldLen( 2 ), DbInfo( DBI_MEMOEXT )
   APPEND BLANK
   REPLACE name WITH "first", notes WITH "Hello memo world"
   APPEND BLANK
   REPLACE name WITH "second", notes WITH Replicate( "x", 600 )
   APPEND BLANK
   REPLACE name WITH "third"
   GO TOP
   DO WHILE ! Eof()
      ? RecNo(), name, Len( notes ), Left( notes, 20 )
      SKIP
   ENDDO
   GO 1
   REPLACE notes WITH "short"
   CLOSE
   ? FileSize( "dbt1.dbt" ), HexBytes( "dbt1.dbt", 0, 8 ), HexBytes( "dbt1.dbf", 0, 1 )
   USE dbt1
   GO 2
   ? Len( FIELD->notes ), FIELD->notes == Replicate( "x", 600 )
   GO 1
   ? dbt1->notes
   // an exclusively opened table denies other opens on Windows: read files after CLOSE
   CLOSE
   ? HexBytes( "dbt1.dbt", 2048, 7 )
   USE dbt1
   GO 1
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      REPLACE notes WITH 123
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:FileName, x:CanDefault, x:CanRetry
   END SEQUENCE
   ErrorBlock( o )
   GO 1
   DELETE
   PACK
   ? LastRec(), name, Len( notes ), FileSize( "dbt1.dbt" )
   CLOSE
   ? HexBytes( "dbt1.dbt", 0, 4 )
   USE dbt1
   ZAP
   ? LastRec(), FileSize( "dbt1.dbt" )
   CLOSE

   ? "-- FPT values"
   rddSetDefault( "DBFCDX" )
   dbCreate( "fpt1", { { "ID", "N", 3, 0 }, { "NOTES", "M", 10, 0 } } )
   USE fpt1
   ? RddName(), DbInfo( DBI_MEMOEXT ), DbInfo( DBI_MEMOTYPE ), DbInfo( DBI_MEMOBLOCKSIZE ), DbInfo( DBI_MEMOVERSION )
   FOR i := 1 TO 8
      APPEND BLANK
      REPLACE id WITH i
   NEXT
   GO 1 ; REPLACE notes WITH "text one"
   GO 2 ; REPLACE notes WITH { 1, "two", .T., NIL, { 3.25, -70000 }, 300, 1234567890123, "" }
   GO 3 ; REPLACE notes WITH 42
   GO 4 ; REPLACE notes WITH -3.5
   GO 5 ; REPLACE notes WITH .F.
   GO 6 ; REPLACE notes WITH SToD( "20240102" )
   GO 7 ; REPLACE notes WITH NIL
   GO 8 ; REPLACE notes WITH { "a" => 1 }
   CLOSE
   ? FileSize( "fpt1.fpt" ), HexBytes( "fpt1.fpt", 0, 8 ), HexBytes( "fpt1.fpt", 512, 10 ), HexBytes( "fpt1.dbf", 0, 1 )
   USE fpt1
   GO TOP
   DO WHILE ! Eof()
      x := notes
      IF ValType( x ) == "A"
         ? RecNo(), "A", Len( x )
         FOR i := 1 TO Len( x )
            ?? "", ValType( x[ i ] )
         NEXT
         ? x[ 1 ], x[ 2 ], x[ 3 ], x[ 4 ], x[ 5, 1 ], x[ 5, 2 ], x[ 6 ], x[ 7 ], Len( x[ 8 ] )
      ELSEIF ValType( x ) $ "CM"
         ? RecNo(), "C", Len( x ), x
      ELSE
         ? RecNo(), ValType( x ), x
      ENDIF
      SKIP
   ENDDO

   ? "-- FPT free blocks"
   GO 2 ; REPLACE notes WITH "now short"
   GO 3 ; REPLACE notes WITH Replicate( "y", 300 )
   GO 5 ; REPLACE notes WITH ""
   GO 1 ; REPLACE notes WITH Replicate( "z", 70 )
   CLOSE
   ? FileSize( "fpt1.fpt" ), HexBytes( "fpt1.fpt", 0, 4 ), HexBytes( "fpt1.fpt", 524, 12 )
   USE fpt1
   GO 2 ; DELETE
   GO 3 ; DELETE
   PACK
   CLOSE
   ? FileSize( "fpt1.fpt" ), HexBytes( "fpt1.fpt", 0, 4 ), HexBytes( "fpt1.fpt", 524, 12 )
   USE fpt1
   ? LastRec()
   GO TOP
   DO WHILE ! Eof()
      // xHarbour gives "M" for memo strings, rHarbour "C" (see docs/rdd.md)
      ? RecNo(), id, IIf( ValType( notes ) $ "CM", "C", ValType( notes ) ), IIf( ValType( notes ) $ "CM", Len( notes ), notes )
      SKIP
   ENDDO
   CLOSE

   ? "-- settings"
   ? RddInfo( RDDI_MEMOTYPE, , "DBFNTX" ), RddInfo( RDDI_MEMOEXT, , "DBFNTX" ), RddInfo( RDDI_MEMOBLOCKSIZE, , "DBFNTX" )
   ? RddInfo( RDDI_MEMOTYPE ), RddInfo( RDDI_MEMOEXT ), RddInfo( RDDI_MEMOBLOCKSIZE ), RddInfo( RDDI_MEMOVERSION )
   SET MEMOBLOCK TO 32
   ? Set( _SET_MBLOCKSIZE ), RddInfo( RDDI_MEMOBLOCKSIZE ), RddInfo( RDDI_MEMOBLOCKSIZE, , "DBFNTX" )
   SET MFILEEXT TO ".mem"
   ? RddInfo( RDDI_MEMOEXT ), RddInfo( RDDI_MEMOTYPE, DB_MEMO_FPT, "DBFFPT" ), RddInfo( RDDI_MEMOEXT, , "DBFFPT" )
   dbCreate( "fpt2", { { "M", "M", 10, 0 } }, "DBFFPT" )
   USE fpt2 VIA "DBFFPT"
   ? DbInfo( DBI_MEMOEXT ), DbInfo( DBI_MEMOBLOCKSIZE ), File( "fpt2.mem" ), File( "fpt2.fpt" )
   CLOSE
   Set( _SET_MFILEEXT, "" )
   SET MEMOBLOCK TO 0

   ? "-- SIX memo"
   ? RddInfo( RDDI_MEMOVERSION, DB_MEMOVER_SIX )
   dbCreate( "six1", { { "M", "M", 10, 0 }, { "W", "W", 4, 0 } } )
   USE six1
   ? DbInfo( DBI_MEMOVERSION ), RecSize(), DbStruct()[ 2, 2 ], DbStruct()[ 2, 3 ]
   APPEND BLANK
   REPLACE m WITH { "six", 1.5, 7, .T., SToD( "20200229" ), NIL, {} }, w WITH "blob"
   CLOSE
   ? HexBytes( "six1.fpt", 8, 8 ), HexBytes( "six1.fpt", 512, 8 )
   RddInfo( RDDI_MEMOVERSION, DB_MEMOVER_FLEX )
   USE six1
   x := m
   ? DbInfo( DBI_MEMOVERSION ), ValType( x ), Len( x ), x[ 1 ], x[ 2 ], x[ 3 ], x[ 4 ], x[ 5 ], x[ 6 ], Len( x[ 7 ] ), w
   CLOSE

   ? "-- errors"
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      USE six1 VIA "DBF"
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:FileName, x:CanDefault
   END SEQUENCE
   BEGIN SEQUENCE
      dbCreate( "plain", { { "M", "M", 10, 0 } }, "DBF" )
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:FileName
   END SEQUENCE
   ? File( "plain.dbf" ), Used()
   FErase( "fpt2.mem" )
   BEGIN SEQUENCE
      USE fpt2 VIA "DBFFPT"
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:FileName, x:CanRetry, x:CanDefault, x:OsCode
   END SEQUENCE
   ? Used()
   ErrorBlock( o )

   ? "-- ValType of memo values"
   USE dbt1
   GO 1
   x := notes
   ? ValType( notes ), ValType( x ), ValType( FieldGet( 2 ) ), Type( "notes" ), ;
     ValType( x + "" ), ValType( Left( x, 2 ) ), ValType( { x }[ 1 ] ), x == notes, x == ""
   GO 3
   ? ValType( notes ), Len( notes )
   CLOSE
RETURN

FUNCTION FileSize( cFile )
   LOCAL a := Directory( cFile )
RETURN IIf( Len( a ) > 0, a[ 1, 2 ], -1 )

FUNCTION HexBytes( cFile, nFrom, nLen )
   LOCAL h := FOpen( cFile ), c := Space( nLen ), r := "", i
   FSeek( h, nFrom )
   FRead( h, @c, nLen )
   FClose( h )
   FOR i := 1 TO nLen
      r += StrZero( Asc( SubStr( c, i, 1 ) ), 3 ) + IIf( i < nLen, ".", "" )
   NEXT
RETURN r
