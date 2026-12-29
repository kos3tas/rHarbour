// DBFCDX (the scenarios of db_ctx): scopes, OrdKeyGoto/RelPos, OrdWildSeek,
// OrdSkipUnique, OrdFindRec, custom and temporary orders, DbOrderInfo,
// OrdDestroy, OrdBagClear
#include "dbinfo.ch"

PROCEDURE Main()
   LOCAL cLow, i, aRow, o, x
   rddSetDefault( "DBFCDX" )

   dbCreate( "items", { { "CODE", "C", 6, 0 }, { "QTY", "N", 4, 0 } } )
   USE items
   FOR EACH aRow IN { { "AB01", 5 }, { "AB02", 3 }, { "AC10", 8 }, { "BA01", 1 }, ;
                      { "BB20", 9 }, { "BC05", 2 }, { "CA11", 7 }, { "CB12", 4 }, ;
                      { "AB03", 6 }, { "DD01", 0 }, { "BA02", 10 }, { "CC00", 11 } }
      APPEND BLANK
      REPLACE code WITH aRow[ 1 ], qty WITH aRow[ 2 ]
   NEXT

   ? "-- tags in one file"
   INDEX ON code TAG code
   INDEX ON qty TAG qty
   ? OrdCount(), OrdName( 1 ), OrdName( 2 ), OrdBagName( 1 ), OrdBagName( 2 ), IndexOrd()
   ? dbOrderInfo( DBOI_ISMULTITAG ), dbOrderInfo( DBOI_INDEXTYPE ), dbOrderInfo( DBOI_BAGCOUNT ), ;
     dbOrderInfo( DBOI_BAGNUMBER ), dbOrderInfo( DBOI_BAGORDER ), dbOrderInfo( DBOI_ORDERCOUNT, "items" )
   ? File( "items.cdx" ), File( "code.cdx" ), File( "qty.cdx" )
   CLOSE
   USE items
   SET INDEX TO items
   ? OrdCount(), IndexOrd(), OrdName(), OrdKey( 2 )
   ShowList()
   SET ORDER TO TAG qty
   ShowList( {|| qty } )
   ? OrdSetFocus( "code" ), OrdSetFocus()

   ? "-- a second bag"
   INDEX ON Left( code, 1 ) TAG first TO other ADDITIVE
   ? OrdCount(), OrdBagName( 3 ), dbOrderInfo( DBOI_ISMULTITAG ), dbOrderInfo( DBOI_BAGCOUNT ), ;
     dbOrderInfo( DBOI_BAGORDER, "other" ), dbOrderInfo( DBOI_BAGNUMBER, "other" )
   INDEX ON code + "x" TAG second TO other ADDITIVE
   ? OrdCount(), dbOrderInfo( DBOI_ISMULTITAG ), OrdNumber( "second" ), OrdNumber( "first", "other" ), ;
     OrdNumber( "code", "other" ), OrdName( 2, "other" ), OrdName( 1, "other" )
   ? OrdKey( "second" ), OrdKeyCount( "second" ), OrdKeyCount( 3 )

   ? "-- scopes"
   SET ORDER TO TAG code
   SET SCOPE TO "B"
   ? OrdScope( 0 ), OrdScope( 1 ), OrdKeyCount()
   ShowList()
   SET SCOPEBOTTOM TO "BB"
   ShowList()
   GO BOTTOM
   ? RecNo(), OrdKeyNo(), OrdKeyRelPos()
   ? dbSeek( "C" ), Eof(), dbSeek( "A", .T. ), Found(), RecNo()
   SET DESCENDING ON
   ShowList()
   ? OrdScope( 0 ), OrdScope( 1 ), OrdDescend()
   SET DESCENDING OFF
   SET SCOPE TO
   ? OrdKeyCount(), OrdScope( 0 ), OrdScope( 1 )
   cLow := "C"
   OrdScope( 0, {|| cLow } )
   OrdScope( 1, {|| cLow } )
   ShowList()
   ? OrdKeyCount()
   cLow := "D"
   ? OrdKeyCount()
   ShowList()
   ? ValType( dbOrderInfo( DBOI_SCOPETOPCLEAR ) ), ValType( dbOrderInfo( DBOI_SCOPEBOTTOM ) )
   OrdScope( 1, NIL )
   ? OrdKeyCount(), ValType( OrdScope( 0 ) )
   OrdScope( 0, 5 )
   ? OrdScope( 0 ), OrdKeyCount()
   dbOrderInfo( DBOI_SCOPESET,,, "CB" )
   ShowList()
   OrdScope( 2 )
   ? OrdKeyCount()

   ? "-- key positions"
   ? OrdKeyGoto( 5 ), RecNo(), OrdKeyNo(), Str( OrdKeyRelPos(), 6, 3 )
   OrdKeyRelPos( 0.5 )
   ? RecNo(), code
   OrdKeyRelPos( 1 )
   ? RecNo(), code
   OrdKeyRelPos( 0 )
   ? RecNo(), code
   ? OrdKeyGoto( 13 ), Eof(), OrdKeyGoto( 0 )

   ? "-- wild seek"
   ? OrdWildSeek( "B?0*" ), RecNo(), code
   ? OrdWildSeek( "B?0*", .T. ), code
   ? OrdWildSeek( "B?0*", .T. ), code
   ? OrdWildSeek( "B?0*", .T. ), Eof()
   ? OrdWildSeek( "*1", .F., .T. ), code
   ? OrdWildSeek( "*1", .T., .T. ), code
   ? OrdWildSeek( "Z*" ), Eof()

   ? "-- skip unique, find record"
   SET ORDER TO TAG first IN other
   GO TOP
   i := ""
   DO WHILE ! Eof()
      i += Trim( code ) + " "
      OrdSkipUnique()
   ENDDO
   ? i
   GO BOTTOM
   ? OrdSkipUnique( -1 ), code
   SET ORDER TO TAG code
   ? OrdFindRec( 9 ), RecNo(), OrdKeyNo()
   ? OrdFindRec( 99 ), Eof()
   GO 2
   ? dbOrderInfo( DBOI_FINDRECCONT,,, 9 ), RecNo()
   GO 1
   OrdSkipRaw()
   ? RecNo()

   ? "-- custom order"
   INDEX ON code TAG cust CUSTOM ADDITIVE
   ? OrdKeyCount(), OrdCustom(), Eof(), OrdBagName()
   GO 3
   ? OrdKeyAdd()
   GO 5
   ? OrdKeyAdd()
   ? OrdKeyCount()
   ShowList()
   GO 3
   ? OrdKeyDel(), OrdKeyCount()
   REPLACE code WITH "ZZ99"
   ? OrdKeyCount()
   ShowList()
   REPLACE code WITH "AC10"
   o := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      ? OrdKeyAdd( "qty" )
   RECOVER USING x
      ? x:genCode, x:subCode, x:subSystem
   END SEQUENCE
   ErrorBlock( o )
   ? OrdCustom( "qty" ), OrdCustom( "qty",, .T. ), OrdCustom( "qty",, .F. )

   ? "-- temporary order"
   INDEX ON qty TAG tmp TO tmpbag TEMPORARY ADDITIVE
   ? OrdName(), OrdBagName(), File( "tmpbag.cdx" ), OrdKeyCount()
   ? OrdBagClear( "tmpbag" ), OrdCount(), IndexOrd()

   ? "-- dbOrderInfo"
   ? dbOrderInfo( DBOI_KEYTYPE,, "qty" ), dbOrderInfo( DBOI_KEYSIZE,, "qty" ), ;
     dbOrderInfo( DBOI_EXPRESSION,, "qty" ), dbOrderInfo( DBOI_NAME,, 2 ), dbOrderInfo( DBOI_NUMBER,, "qty" )
   ? dbOrderInfo( DBOI_ISDESC,, "qty" ), dbOrderInfo( DBOI_UNIQUE,, "qty" ), dbOrderInfo( DBOI_ISCOND,, "qty" ), ;
     dbOrderInfo( DBOI_CUSTOM,, "qty" ), dbOrderInfo( DBOI_PARTIAL,, "cust" ), dbOrderInfo( DBOI_ISREADONLY,, "qty" )
   ? dbOrderInfo( DBOI_LOCKOFFSET ), dbOrderInfo( DBOI_HPLOCKING ), dbOrderInfo( DBOI_BAGEXT ), ;
     dbOrderInfo( DBOI_KEYDEC,, "qty" ), dbOrderInfo( DBOI_ORDERCOUNT, 2 )
   SET ORDER TO TAG code
   GO 7
   ? dbOrderInfo( DBOI_KEYVAL ), dbOrderInfo( DBOI_POSITION ), dbOrderInfo( DBOI_KEYCOUNT )
   ? dbOrderInfo( DBOI_NAME,, "nosuch" ), dbOrderInfo( DBOI_KEYCOUNT,, "nosuch" ), ;
     dbOrderInfo( DBOI_ISDESC,, "nosuch" ), dbOrderInfo( DBOI_KEYSIZE,, "nosuch" ), ;
     dbOrderInfo( DBOI_INDEXTYPE,, "nosuch" ), dbOrderInfo( DBOI_POSITION,, "nosuch" )
   ? dbOrderInfo( DBOI_CONDITION,, "qty", "qty > 4" ), dbOrderInfo( DBOI_CONDITION,, "qty" ), ;
     dbOrderInfo( DBOI_PARTIAL,, "qty" )

   ? "-- destroying orders"
   ? OrdCount(), OrdName( 3 ), OrdName( 4 )
   DELETE TAG second IN other
   ? OrdCount(), OrdNumber( "second" ), OrdNumber( "first" ), dbOrderInfo( DBOI_ISMULTITAG,, "first" )
   ? OrdDestroy( "first" ), OrdCount(), File( "other.cdx" )
   ? OrdDestroy( "qty" ), OrdCount(), OrdName( 1 ), OrdName( 2 ), OrdDestroy()
   ? RddInfo( RDDI_MULTITAG ), RddInfo( RDDI_MULTITAG, .F. ), RddInfo( RDDI_ORDBAGEXT )
   INDEX ON code TAG solo
   ? OrdBagName(), File( "solo.cdx" ), OrdCount()
   RddInfo( RDDI_MULTITAG, .T. )
   CLOSE

   ? "-- the file again"
   ? HexBytes( "items.cdx", 12, 4 )
   USE items
   SET INDEX TO items
   ? OrdCount(), OrdName( 1 ), OrdName( 2 ), OrdKeyCount( 1 ), OrdKeyCount( 2 ), OrdCustom( 2 )
   ShowList()
   ? OrdBagClear( 1 ), OrdCount()
   CLOSE

   Unique()
   SkipUnique()
   Filtered()
RETURN

PROCEDURE ShowList( bShow )
   LOCAL c := ""
   IF bShow == NIL
      bShow := {|| Trim( code ) }
   ENDIF
   GO TOP
   DO WHILE ! Eof()
      c += LTrim( Str( RecNo() ) ) + ":" + AsText( Eval( bShow ) ) + " "
      SKIP
   ENDDO
   ? c
RETURN

FUNCTION AsText( x )
   IF ValType( x ) == "N"
      RETURN LTrim( Str( x ) )
   ENDIF
RETURN x

FUNCTION FileStr( cFile, nFrom, nLen )
   LOCAL h := FOpen( cFile ), c := Space( nLen )
   FSeek( h, nFrom )
   FRead( h, @c, nLen )
   FClose( h )
RETURN StrTran( c, Chr( 0 ), "." )

FUNCTION HexBytes( cFile, nFrom, nLen )
   LOCAL h := FOpen( cFile ), c := Space( nLen ), r := "", i
   FSeek( h, nFrom )
   FRead( h, @c, nLen )
   FClose( h )
   FOR i := 1 TO nLen
      r += StrZero( Asc( SubStr( c, i, 1 ) ), 3 ) + IIf( i < nLen, ".", "" )
   NEXT
RETURN r

PROCEDURE Unique()
   LOCAL aRow
   ? "-- DBOI_UNIQUE at run time, CUSTOM and TEMPLATE"
   dbCreate( "uniq", { { "CODE", "C", 4, 0 } } )
   USE uniq
   FOR EACH aRow IN { "B", "A", "C", "A", "B", "A", "D" }
      APPEND BLANK
      REPLACE code WITH aRow
   NEXT
   INDEX ON code TAG code
   INDEX ON code TAG dcode DESCENDING
   SET ORDER TO 1
   ? dbOrderInfo( DBOI_UNIQUE ), dbOrderInfo( DBOI_UNIQUE, , , .T. ), dbOrderInfo( DBOI_UNIQUE ), OrdKeyCount()
   ShowList()
   GO BOTTOM
   ? RecNo()
   SKIP -1
   ? RecNo()
   ? dbSeek( "B" ), RecNo(), dbSeek( "A", , .T. ), RecNo()
   GO 6
   ? OrdKeyNo()
   SET ORDER TO 2
   dbOrderInfo( DBOI_UNIQUE, , , .T. )
   ShowList()
   GO BOTTOM
   ? RecNo(), OrdKeyCount()
   ? dbSeek( "B" ), RecNo()
   SET ORDER TO 1
   dbOrderInfo( DBOI_UNIQUE, , , .F. )
   ShowList()
   ? dbOrderInfo( DBOI_ISSORTRECNO ), dbOrderInfo( DBOI_CHGONLY, , , .T. ), dbOrderInfo( DBOI_CHGONLY )
   INDEX ON code TAG cust CUSTOM
   ? dbOrderInfo( DBOI_CUSTOM ), dbOrderInfo( DBOI_TEMPLATE ), dbOrderInfo( DBOI_MULTIKEY ), ;
     dbOrderInfo( DBOI_PARTIAL )
   INDEX ON code TAG c2
   ? dbOrderInfo( DBOI_CUSTOM, , , .T. ), dbOrderInfo( DBOI_TEMPLATE ), dbOrderInfo( DBOI_MULTIKEY ), ;
     dbOrderInfo( DBOI_PARTIAL )
   GO 1
   ? OrdKeyAdd( , , "ZZ" ), OrdKeyAdd( , , "ZZ" ), OrdKeyCount(), dbOrderInfo( DBOI_MULTIKEY, , "code" ), ;
     dbOrderInfo( DBOI_TEMPLATE, , "code" )
   GO BOTTOM
   ? RecNo(), code, OrdKeyVal(), OrdKeyDel( , , "ZZ" ), OrdKeyCount()
   CLOSE
RETURN

PROCEDURE SkipUnique()
   LOCAL aRow
   ? "-- OrdSkipUnique from a record outside the order"
   dbCreate( "skipu", { { "CODE", "C", 4, 0 }, { "N", "N", 3, 0 } } )
   USE skipu
   FOR EACH aRow IN { { "A", 1 }, { "A", 2 }, { "B", 3 }, { "B", 0 }, { "C", 5 }, { "C", 6 }, { "D", 7 } }
      APPEND BLANK
      REPLACE code WITH aRow[ 1 ], n WITH aRow[ 2 ]
   NEXT
   INDEX ON code TAG code FOR n > 0
   GO 4
   OrdSkipUnique()
   ? RecNo(), code
   GO 4
   OrdSkipUnique( -1 )
   ? RecNo(), code, Bof()
   GO TOP
   OrdSkipUnique()
   ? RecNo(), code
   OrdSkipUnique()
   OrdSkipUnique()
   ? RecNo(), code
   OrdSkipUnique()
   ? RecNo(), Eof()
   OrdSkipUnique( -1 )
   ? RecNo(), code
   OrdSkipUnique( -1 )
   ? RecNo(), code
   CLOSE
RETURN

PROCEDURE Filtered()
   LOCAL aRow
   ? "-- key counts and positions with a filter"
   dbCreate( "filt", { { "CODE", "C", 4, 0 }, { "N", "N", 3, 0 } } )
   USE filt
   FOR EACH aRow IN { { "E", 1 }, { "A", 2 }, { "D", 3 }, { "B", 4 }, { "C", 5 }, { "F", 6 } }
      APPEND BLANK
      REPLACE code WITH aRow[ 1 ], n WITH aRow[ 2 ]
   NEXT
   INDEX ON code TAG code
   SET FILTER TO n % 2 == 0
   GO TOP
   ? RecNo(), OrdKeyCount(), dbOrderInfo( DBOI_KEYCOUNTRAW ), OrdKeyNo()
   SKIP
   ? RecNo(), OrdKeyNo(), dbOrderInfo( DBOI_KEYNORAW )
   GO 3
   ? OrdKeyNo(), OrdKeyGoto( 3 ), RecNo(), OrdKeyGoto( 4 ), RecNo(), Eof(), OrdKeyGoto( 0 ), Eof()
   SET ORDER TO 0
   GO TOP
   SKIP
   ? RecNo(), OrdKeyCount(), OrdKeyNo(), OrdKeyGoto( 2 ), RecNo()
   SET FILTER TO
   SET ORDER TO 1
   ? OrdKeyCount(), OrdKeyGoto( 0 ), Eof(), OrdKeyGoto( 2 ), RecNo()
   CLOSE
RETURN
