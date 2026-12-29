// DBFCDX: tags in the structural index, numeric, date and descending
// keys, FOR/UNIQUE, the structural index opened at USE (SET AUTOPEN,
// SET AUTORDER) with its flag in the DBF header, order list clearing,
// OrdDestroy, PACK/ZAP/REINDEX, long keys and RddInfo
#include "dbinfo.ch"

PROCEDURE Main()
   LOCAL aRow, o

   rddSetDefault( "DBFCDX" )
   ? rddInfo( RDDI_ORDBAGEXT ), rddInfo( RDDI_MULTITAG ), rddInfo( RDDI_MULTIKEY ), ;
     rddInfo( RDDI_STRICTSTRUCT ), Set( _SET_AUTOPEN ), Set( _SET_AUTORDER )
   dbCreate( "items", { { "CODE", "C", 6, 0 }, { "QTY", "N", 4, 0 }, { "D", "D", 8, 0 } } )
   USE items
   FOR EACH aRow IN { { "AB01", 5 }, { "AB02", -3 }, { "AC10", 8 }, { "BA01", 1 }, ;
                      { "BB20", 9 }, { "AB01", 2 } }
      APPEND BLANK
      REPLACE code WITH aRow[ 1 ], qty WITH aRow[ 2 ], d WITH SToD( "20260101" ) - aRow[ 2 ]
   NEXT

   ? "-- tags"
   INDEX ON code TAG code
   INDEX ON qty TAG qty
   INDEX ON d TAG d DESCENDING
   INDEX ON qty TAG big FOR qty > 2
   INDEX ON code TAG ucode UNIQUE
   ? OrdCount(), OrdName( 1 ), OrdName( 3 ), OrdBagName( 1 ), OrdBagName( 5 ), IndexOrd(), IndexExt()
   ? OrdFor( 4 ), OrdIsUnique( 5 ), OrdDescend( 3 ), OrdKeyCount( 4 ), OrdKeyCount( 5 )
   ? dbOrderInfo( DBOI_ISMULTITAG ), dbOrderInfo( DBOI_INDEXTYPE ), dbOrderInfo( DBOI_BAGCOUNT ), ;
     dbOrderInfo( DBOI_BAGEXT ), dbOrderInfo( DBOI_KEYTYPE, , 2 ), dbOrderInfo( DBOI_KEYSIZE, , 2 ), ;
     dbOrderInfo( DBOI_KEYSIZE, , 1 )
   SET ORDER TO 3
   ShowList()
   SET ORDER TO 2
   ShowList( {|| qty } )
   ? dbSeek( 8 ), RecNo(), OrdKeyVal(), dbSeek( -3 ), RecNo(), dbSeek( 4 ), RecNo()
   SET ORDER TO TAG d
   ? dbSeek( SToD( "20251224" ) ), RecNo(), ValType( OrdKeyVal() ), DToS( OrdKeyVal() )
   SET ORDER TO TAG code
   ? dbSeek( "BA" ), RecNo(), OrdKeyNo(), OrdKeyCount(), dbSeek( "AB01", , .T. ), RecNo()

   ? "-- keys follow the records"
   GO 2
   REPLACE code WITH "ZZ99", qty WITH 20
   GO BOTTOM
   ? code, RecNo()
   SET ORDER TO TAG qty
   GO BOTTOM
   ? qty, RecNo()
   SET ORDER TO TAG big
   ShowList( {|| qty } )
   CLOSE
   ? File( "items.cdx" ), HexBytes( "items.dbf", 28, 1 ), HexBytes( "items.cdx", 12, 4 )

   ? "-- the structural index at USE"
   USE items
   ? OrdCount(), IndexOrd(), OrdKey( 2 ), OrdName( 5 )
   SET ORDER TO 1
   ShowList()
   CLOSE
   SET AUTORDER TO 2
   USE items
   ? OrdCount(), IndexOrd(), RecNo()
   CLOSE
   SET AUTORDER TO 0
   SET AUTOPEN OFF
   USE items
   ? OrdCount(), IndexOrd()
   SET INDEX TO items
   ? OrdCount(), IndexOrd()
   CLOSE
   SET AUTOPEN ON

   ? "-- clearing the order list"
   USE items
   INDEX ON qty TAG other TO second
   ? OrdCount(), OrdBagName( 6 ), IndexOrd()
   SET INDEX TO
   ? OrdCount(), IndexOrd()
   OrdListAdd( "second" )
   ? OrdCount(), IndexOrd()
   OrdBagClear( "items" )
   ? OrdCount()
   OrdBagClear( "second" )
   ? OrdCount()
   INDEX ON qty TAG other TO second ADDITIVE
   ? OrdCount()

   ? "-- PACK, REINDEX, ZAP"
   DELETE FOR qty < 3
   PACK
   ? LastRec(), OrdKeyCount( 1 ), OrdKeyCount( 4 ), OrdKeyCount( 5 )
   REINDEX
   ? LastRec(), OrdKeyCount( 1 ), OrdKeyCount( 4 ), OrdKeyCount( 5 )
   SET ORDER TO 1
   ShowList()
   ZAP
   ? LastRec(), OrdKeyCount( 1 ), OrdCount()
   APPEND BLANK
   REPLACE code WITH "Q", qty WITH 7
   ? OrdKeyCount( 1 ), OrdKeyCount( 4 )

   ? "-- OrdDestroy"
   OrdDestroy( "code" )
   OrdDestroy( "qty" )
   OrdDestroy( "d" )
   OrdDestroy( "big" )
   ? OrdCount(), File( "items.cdx" ), OrdName( 1 )
   OrdDestroy( "ucode" )
   ? OrdCount(), File( "items.cdx" ), OrdName( 1 )
   CLOSE
   ? HexBytes( "items.dbf", 28, 1 )
   USE items
   ? OrdCount()
   INDEX ON code TAG c2
   CLOSE
   ? HexBytes( "items.dbf", 28, 1 )

   ? "-- shared"
   USE items SHARED
   ? OrdCount(), IndexOrd()
   SET ORDER TO 1
   ? dbSeek( "Q" ), RecNo()
   APPEND BLANK
   REPLACE code WITH "A"
   SET ORDER TO 1
   GO TOP
   ? code, RecNo()
   CLOSE

   ? "-- long keys"
   USE items
   o := ErrorBlock( {| e | QOut( e:genCode, e:subCode, e:canDefault, e:description ), .F. } )
   INDEX ON Replicate( code, 50 ) TAG long
   ErrorBlock( o )
   ? OrdCount(), Len( OrdKeyVal() ), IndexOrd()
   o := ErrorBlock( {| e | QOut( e:genCode, e:subCode, e:canDefault ), Break( e ) } )
   BEGIN SEQUENCE
      INDEX ON Replicate( code, 50 ) TAG long2
   END SEQUENCE
   ErrorBlock( o )
   ? OrdCount()
   CLOSE
RETURN

PROCEDURE ShowList( bShow )
   LOCAL c := ""
   IF bShow == NIL
      bShow := {|| code }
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
RETURN RTrim( x )

FUNCTION HexBytes( cFile, nFrom, nLen )
   LOCAL h := FOpen( cFile ), c := Space( nLen ), r := "", i
   FSeek( h, nFrom )
   FRead( h, @c, nLen )
   FClose( h )
   FOR i := 1 TO nLen
      r += StrZero( Asc( SubStr( c, i, 1 ) ), 3 ) + IIf( i < nLen, ".", "" )
   NEXT
RETURN r
