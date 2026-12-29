// NTX orders: INDEX ON, SET INDEX, SET ORDER, SEEK, key upkeep, REINDEX
#include "dbinfo.ch"

PROCEDURE Main()
   LOCAL o, x, i

   dbCreate( "people", { { "NAME", "C", 10, 0 }, { "AGE", "N", 5, 1 }, ;
                         { "BORN", "D", 8, 0 }, { "OK", "L", 1, 0 } } )
   USE people
   AddRow( "Jones", 42, "19820105", .T. )
   AddRow( "adams", -3.5, "", .F. )
   AddRow( "Baker", 17, "20070320", .T. )
   AddRow( "Clark", 42, "19820105", .F. )
   AddRow( "Adams", 0, "19991231", .T. )
   AddRow( "Evans", -12, "19600701", .F. )

   ? "-- index on name"
   INDEX ON name TO pname
   ? IndexOrd(), IndexKey(), OrdName(), OrdBagName(), OrdBagExt(), OrdCount(), OrdKeyCount()
   ? RecNo(), Bof(), Eof()
   ShowList()
   ListBack()

   ? "-- seek"
   ? dbSeek( "Clark" ), RecNo(), Found(), Eof()
   ? dbSeek( "Ba" ), RecNo(), Found()
   ? dbSeek( "Cz" ), RecNo(), Found(), Eof()
   ? dbSeek( "Cz", .T. ), RecNo(), Found(), Eof()
   ? dbSeek( "zz", .T. ), RecNo(), Found(), Eof()
   SET SOFTSEEK ON
   ? dbSeek( "D" ), RecNo(), Found()
   SET SOFTSEEK OFF
   FIND Evans
   ? RecNo(), Found()
   SEEK "Jones"
   ? RecNo(), Found(), OrdKeyNo(), OrdKeyVal()
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      ? dbSeek( NIL )
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:Operation
   END SEQUENCE
   ErrorBlock( o )

   ? "-- numeric, date and logical keys"
   INDEX ON age TO page
   ? OrdCount(), IndexKey(), OrdKeyCount()
   ShowList( {|| Str( age, 5, 1 ) } )
   ? dbSeek( 42 ), RecNo(), dbSeek( -3.5 ), RecNo(), dbSeek( 5 ), Eof()
   SEEK 42 LAST
   ? RecNo(), OrdKeyNo(), OrdKeyVal()
   INDEX ON born TO pborn
   ShowList( {|| DToS( born ) } )
   ? dbSeek( SToD( "19820105" ) ), RecNo(), dbSeek( SToD( "" ) ), RecNo()
   INDEX ON ok TO pok
   ShowList( {|| ok } )
   ? dbSeek( .F. ), RecNo(), OrdKeyVal()

   ? "-- descending, unique, for"
   INDEX ON age TO pdesc DESCENDING
   ShowList( {|| Str( age, 5, 1 ) } )
   ? OrdDescend(), OrdIsUnique(), dbSeek( 0 ), RecNo()
   INDEX ON age TO puniq UNIQUE
   ShowList( {|| Str( age, 5, 1 ) } )
   ? OrdIsUnique(), OrdKeyCount()
   INDEX ON Upper( name ) TO pfor FOR age > 0
   ShowList()
   ? OrdFor(), OrdKeyCount()
   INDEX ON Upper( name ) TAG upname TO ptag
   ? OrdName(), OrdBagName(), File( "ptag.ntx" )
   INDEX ON age TAG agetag
   ? OrdName(), OrdBagName(), File( "people.ntx" )

   ? "-- several orders"
   SET INDEX TO pname, page, pdesc
   ? OrdCount(), IndexOrd(), OrdName( 2 ), OrdNumber( "PDESC" ), OrdKey( "page" )
   GO TOP
   ? RecNo()
   SET ORDER TO 2
   GO TOP
   ? IndexOrd(), RecNo()
   SET ORDER TO TAG pdesc
   GO TOP
   ? IndexOrd(), RecNo(), OrdSetFocus( "pname" ), IndexOrd()
   dbSetOrder( "2" )
   ? IndexOrd(), OrdSetFocus( 0 ), IndexOrd()
   ? OrdSetFocus( "nothing" ), IndexOrd()
   SET ORDER TO 1
   ? OrdDescend( ,, .T. ), OrdDescend()
   ShowList()
   ? dbSeek( "Clark" ), RecNo()
   OrdDescend( ,, .F. )

   ? "-- key upkeep"
   GO 3
   REPLACE name WITH "Zed"
   ShowList()
   SET ORDER TO 2
   GO TOP
   REPLACE age WITH 99
   ShowList( {|| Str( age, 5, 1 ) } )
   APPEND BLANK
   REPLACE name WITH "Moore", age WITH 30
   SET ORDER TO 1
   ShowList()
   SET ORDER TO 3
   ShowList( {|| Str( age, 5, 1 ) } )
   GO 1
   DELETE
   SET DELETED ON
   SET ORDER TO 1
   ShowList()
   ? dbSeek( "Jones" ), RecNo(), Eof()
   SET DELETED OFF
   CLOSE

   ? "-- reopen, pack, reindex, zap"
   USE people INDEX pname, page
   ? OrdCount(), IndexOrd(), OrdKeyCount( 1 ), OrdKeyCount( 2 ), RecNo()
   PACK
   ? LastRec(), OrdKeyCount( 1 ), OrdKeyCount( 2 )
   ShowList()
   REINDEX
   ? LastRec(), OrdKeyCount( 1 ), RecNo()
   SET ORDER TO 2
   ShowList( {|| Str( age, 5, 1 ) } )
   ZAP
   ? LastRec(), OrdKeyCount( 1 ), OrdKeyCount( 2 ), Eof()
   APPEND BLANK
   REPLACE name WITH "Single"
   ? OrdKeyCount( 1 ), OrdKeyCount( 2 )
   CLOSE INDEXES
   ? OrdCount(), IndexOrd(), IndexKey()
   CLOSE
   ? FileSize( "pname.ntx" ), HexBytes( "pname.ntx", 0, 24 )
   ? HexBytes( "pname.ntx", 278, 4 ), HexBytes( "pname.ntx", 1024, 8 )

   ? "-- shared areas"
   USE people SHARED ALIAS s1 INDEX pname NEW
   USE people SHARED ALIAS s2 INDEX pname NEW
   SELECT s1
   APPEND BLANK
   REPLACE name WITH "Brown"
   UNLOCK
   SELECT s2
   ? dbSeek( "Brown" ), RecNo(), OrdKeyCount()
   IF RLock()
      REPLACE name WITH "Aaron"
      UNLOCK
   ENDIF
   SELECT s1
   GO TOP
   ? name, RecNo()
   ? dbSeek( "Brown" ), Eof()
   CLOSE ALL

   ? "-- errors"
   USE people
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      ? dbSeek( "x" )
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:CanDefault
   END SEQUENCE
   BEGIN SEQUENCE
      INDEX ON {} TO pbad
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem
   END SEQUENCE
   BEGIN SEQUENCE
      INDEX ON name TO pbad FOR 1
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem
   END SEQUENCE
   BEGIN SEQUENCE
      SET INDEX TO nosuchfile
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem, x:OsCode != 0, x:FileName
   END SEQUENCE
   ErrorBlock( o )
   ? OrdCount(), IndexOrd()
   CLOSE
   dbCreate( "plain", { { "N", "N", 3, 0 } }, "DBF" )
   USE plain VIA "DBF"
   ? IndexOrd(), OrdCount(), OrdBagExt(), OrdKey()
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      INDEX ON n TO pplain
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:SubSystem
   END SEQUENCE
   ErrorBlock( o )
   CLOSE
RETURN

PROCEDURE AddRow( cName, nAge, cBorn, lOk )
   APPEND BLANK
   REPLACE name WITH cName, age WITH nAge, born WITH SToD( cBorn ), ok WITH lOk
RETURN

PROCEDURE ShowList( bShow )
   LOCAL c := ""
   IF bShow == NIL
      bShow := {|| Trim( name ) }
   ENDIF
   GO TOP
   DO WHILE ! Eof()
      c += LTrim( Str( RecNo() ) ) + ":" + AsText( Eval( bShow ) ) + " "
      SKIP
   ENDDO
   ? c
RETURN

PROCEDURE ListBack()
   LOCAL c := ""
   GO BOTTOM
   DO WHILE ! Bof()
      c += LTrim( Str( RecNo() ) ) + " "
      SKIP -1
   ENDDO
   ? c, Bof(), RecNo()
RETURN

FUNCTION AsText( x )
   IF ValType( x ) == "L"
      RETURN IIf( x, ".T.", ".F." )
   ELSEIF ValType( x ) == "N"
      RETURN LTrim( Str( x ) )
   ENDIF
RETURN x

FUNCTION FileSize( cFile )
   LOCAL h := FOpen( cFile ), n := FSeek( h, 0, 2 )
   FClose( h )
RETURN n

FUNCTION HexBytes( cFile, nFrom, nLen )
   LOCAL h := FOpen( cFile ), c := Space( nLen ), r := "", i
   FSeek( h, nFrom )
   FRead( h, @c, nLen )
   FClose( h )
   FOR i := 1 TO nLen
      r += StrZero( Asc( SubStr( c, i, 1 ) ), 3 ) + IIf( i < nLen, ".", "" )
   NEXT
RETURN r
