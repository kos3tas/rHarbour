// dbInfo(), rddInfo(), dbFieldInfo() and dbRecordInfo(): as xHarbour.
#include "dbinfo.ch"
#include "dbstruct.ch"
REQUEST DBFCDX, DBFFPT, DBFDBT
PROCEDURE Main()
   LOCAL i, n, d
   SET DATE GERMAN
   FOR EACH d IN { "DBFNTX", "DBFCDX" }
      ? "== " + d
      rddSetDefault( d )
      dbCreate( "t1", { { "NAME", "C", 10, 0 }, { "PRICE", "N", 8, 2 }, { "DAY", "D", 8, 0 }, { "NOTE", "M", 10, 0 }, { "FLAG", "L", 1, 0 } }, d )
      USE t1 SHARED NEW
      FOR i := 1 TO 5
         dbAppend()
         FIELD->NAME := "record" + Str( i, 1 )
         FIELD->PRICE := i * 1.5
         FIELD->DAY := StoD( "20240101" ) + i
         IF i != 3
            FIELD->NOTE := Replicate( "memo ", i * 10 )
         ENDIF
         dbUnlock()
      NEXT
      dbGoto( 2 )
      FOR i := 0 TO 110
         n := i
         Show( "rdd " + Str( i, 4 ), E( {|| rddInfo( n ) } ) )
      NEXT
      FOR i := 0 TO 260
         n := i
         IF !( hb_ntos2( i ) $ "|4|23|38|139|" )
         Show( "db " + Str( i, 4 ), E( {|| dbInfo( n ) } ) )
         ENDIF
      NEXT
      FOR i := 0 TO 120
         n := i
         Show( "fld1 " + Str( i, 4 ), E( {|| dbFieldInfo( n, 2 ) } ) )
         Show( "fld4 " + Str( i, 4 ), E( {|| dbFieldInfo( n, 4 ) } ) )
      NEXT
      FOR i := 0 TO 12
         n := i
         Show( "rec " + Str( i, 4 ), E( {|| dbRecordInfo( n ) } ) )
         Show( "rec3 " + Str( i, 4 ), E( {|| dbRecordInfo( n, 3 ) } ) )
         Show( "rec9 " + Str( i, 4 ), E( {|| dbRecordInfo( n, 9 ) } ) )
      NEXT
      ? RecNo()
      Show( "f0", E( {|| dbFieldInfo( DBS_NAME, 0 ) } ) )
      Show( "f9", E( {|| dbFieldInfo( DBS_NAME, 9 ) } ) )
      Show( "f", E( {|| dbFieldInfo() } ) )
      Show( "r", E( {|| dbRecordInfo() } ) )
      dbCloseArea()
      Show( "n1", E( {|| dbInfo( 1 ) } ) )
      Show( "n2", E( {|| dbFieldInfo( 1, 1 ) } ) )
      Show( "n3", E( {|| dbRecordInfo( 1 ) } ) )
      FErase( "t1.dbf" ); FErase( "t1.dbt" ); FErase( "t1.fpt" )
   NEXT
   RETURN
FUNCTION hb_ntos2( n )
   RETURN "|" + LTrim( Str( n ) ) + "|"
PROCEDURE Show( c, x )
   LOCAL r := ValType( x ) + " "
   IF x == NIL
      RETURN
   ENDIF
   DO CASE
   CASE ValType( x ) $ "CM" ; r += "[" + x + "]"
   CASE ValType( x ) == "N" ; r += LTrim( Str( x ) )
   CASE ValType( x ) == "L" ; r += iif( x, "T", "F" )
   CASE ValType( x ) == "D" ; r += DToC( x )
   CASE ValType( x ) == "A" ; r += LTrim( Str( Len( x ) ) )
   ENDCASE
   ? c, r
   RETURN
FUNCTION E( b )
   LOCAL e, r := "", bOld := ErrorBlock( {| o | Break( o ) } )
   BEGIN SEQUENCE
      r := Eval( b )
   RECOVER USING e
      r := "ERR " + e:SubSystem + "/" + LTrim( Str( e:SubCode ) ) + " " + e:Description + " " + e:Operation + " " + LTrim( Str( e:GenCode ) ) + iif( e:CanRetry, "R", "" ) + iif( e:CanDefault, "D", "" ) + iif( e:CanSubstitute, "S", "" )
      IF ValType( e:Args ) == "A"
         AEval( e:Args, {| a | r += " " + ValType( a ) } )
      ENDIF
   END SEQUENCE
   ErrorBlock( bOld )
   RETURN r
