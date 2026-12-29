/*
 * hbsix.prg – functions of SIx Driver (Sx_*) of the rHarbour library.
 *
 * Written for rHarbour; the functions behave as those of xHarbour
 * (source/rdd/hbsix/sxord.c, sxtable.c, sxcompat.prg, sxredir.c). They
 * work through dbOrderInfo() and dbInfo(), so they serve DBFNTX and
 * DBFCDX alike. Compression and Sx_Version() are native (rtl/six.rs).
 */

#include "common.ch"
#include "dbinfo.ch"

/* ---- choice of the order --------------------------------------------- */

/*
 * The order of the usual arguments ( xTag, xBag ) as dbOrderInfo() takes
 * them: { xOrder, xBag }, or NIL when the bag number is not positive. A
 * tag name goes with a bag name only, a tag number with a bag number.
 */
STATIC FUNCTION SxOrder( xTag, xBag )

   DO CASE
   CASE HB_ISSTRING( xTag )
      RETURN { xTag, iif( HB_ISSTRING( xBag ), xBag, NIL ) }
   CASE HB_ISNUMERIC( xTag )
      IF xBag == NIL
         RETURN { xTag, NIL }
      ENDIF
      IF ! HB_ISNUMERIC( xBag ) .OR. xBag <= 0
         RETURN NIL
      ENDIF
      RETURN { xTag, xBag }
   ENDCASE

   RETURN { NIL, NIL }

// dbOrderInfo() for the order of ( xTag, xBag ); xDefault when there is
// no table or no such order.
STATIC FUNCTION SxInfo( nInfo, xTag, xBag, xNew, xDefault )

   LOCAL aOrd

   IF Used() .AND. ( aOrd := SxOrder( xTag, xBag ) ) != NIL
      RETURN dbOrderInfo( nInfo, aOrd[ 2 ], aOrd[ 1 ], xNew )
   ENDIF

   RETURN xDefault

STATIC FUNCTION SxIfNum( xValue )
   RETURN iif( HB_ISNUMERIC( xValue ), xValue, 0 )

STATIC FUNCTION SxIfLog( xValue )
   RETURN HB_ISLOGICAL( xValue ) .AND. xValue

/* ---- orders ---------------------------------------------------------- */

FUNCTION Sx_TagOrder( xTag, xBag )
   RETURN SxIfNum( SxInfo( DBOI_NUMBER, xTag, xBag,, 0 ) )

// Position of the order inside its bag.
FUNCTION Sx_TagNo( xTag, xBag )

   LOCAL nOrder := Sx_TagOrder( xTag, xBag ), cBag, nFirst

   IF nOrder != 0
      cBag := dbOrderInfo( DBOI_FULLPATH,, nOrder )
      IF HB_ISSTRING( cBag ) .AND. ! Empty( cBag )
         nFirst := dbOrderInfo( DBOI_BAGORDER, cBag )
         IF HB_ISNUMERIC( nFirst )
            RETURN nOrder - nFirst + 1
         ENDIF
      ENDIF
   ENDIF

   RETURN 0

FUNCTION Sx_Freeze( xTag, xBag )
   RETURN SxIfLog( SxInfo( DBOI_CUSTOM, xTag, xBag, .T., .F. ) )

FUNCTION Sx_Warm( xTag, xBag )

   LOCAL xResult := SxInfo( DBOI_CHGONLY, xTag, xBag, .F., NIL )

   RETURN HB_ISLOGICAL( xResult ) .AND. ! xResult

FUNCTION Sx_Chill( xTag, xBag )
   RETURN SxIfLog( SxInfo( DBOI_CHGONLY, xTag, xBag, .T., .F. ) )

// 4 hot, 3 warm, 2 chilled, 1 frozen; -1 without the order.
FUNCTION Sx_Thermometer( xTag, xBag )

   LOCAL aOrd, nOrder, nTemp

   IF ! Used() .OR. ( aOrd := SxOrder( xTag, xBag ) ) == NIL
      RETURN -1
   ENDIF
   nOrder := SxIfNum( dbOrderInfo( DBOI_NUMBER, aOrd[ 2 ], aOrd[ 1 ] ) )
   IF nOrder == 0
      RETURN -1
   ENDIF
   DO CASE
   CASE SxIfLog( dbOrderInfo( DBOI_CUSTOM,, nOrder ) )
      nTemp := 4
   CASE SxIfLog( dbOrderInfo( DBOI_CHGONLY,, nOrder ) )
      nTemp := 3
   CASE SxIfLog( dbOrderInfo( DBOI_PARTIAL,, nOrder ) )
      nTemp := 2
   OTHERWISE
      nTemp := 1
   ENDCASE

   RETURN nTemp

// nScope: 0 top, 1 bottom, 2 (default) both.
FUNCTION Sx_ClrScope( nScope, xBag )

   LOCAL aOrd

   IF Used() .AND. ( aOrd := SxOrder( nScope, xBag ) ) != NIL
      nScope := iif( HB_ISNUMERIC( nScope ), nScope, 2 )
      IF nScope != 0
         dbOrderInfo( DBOI_SCOPEBOTTOMCLEAR, aOrd[ 2 ], aOrd[ 1 ] )
      ENDIF
      IF nScope == 0 .OR. nScope == 2
         dbOrderInfo( DBOI_SCOPETOPCLEAR, aOrd[ 2 ], aOrd[ 1 ] )
      ENDIF
   ENDIF

   RETURN NIL

FUNCTION Sx_SetScope( nScope, xValue, xBag )

   LOCAL aOrd

   IF Used() .AND. ( aOrd := SxOrder( nScope, xBag ) ) != NIL
      RETURN dbOrderInfo( iif( SxIfNum( nScope ) != 0, DBOI_SCOPEBOTTOM, DBOI_SCOPETOP ), ;
         aOrd[ 2 ], aOrd[ 1 ], xValue )
   ENDIF

   RETURN NIL

FUNCTION Sx_IsReindex()
   RETURN Used() .AND. SxIfLog( dbOrderInfo( DBOI_ISREINDEX ) )

FUNCTION Sx_Step()
   RETURN iif( Used(), SxIfNum( dbOrderInfo( DBOI_EVALSTEP ) ), 0 )

FUNCTION Sx_KeysIncluded()
   RETURN iif( Used(), SxIfNum( dbOrderInfo( DBOI_KEYSINCLUDED ) ), 0 )

FUNCTION Sx_I_IndexName()

   LOCAL xName

   IF Used()
      xName := dbOrderInfo( DBOI_I_BAGNAME )
   ENDIF

   RETURN iif( HB_ISSTRING( xName ), xName, "" )

FUNCTION Sx_I_TagName()

   LOCAL xName

   IF Used()
      xName := dbOrderInfo( DBOI_I_TAGNAME )
   ENDIF

   RETURN iif( HB_ISSTRING( xName ), xName, "" )

FUNCTION Sx_IndexCount()
   RETURN iif( Used(), SxIfNum( dbOrderInfo( DBOI_BAGCOUNT ) ), 0 )

FUNCTION Sx_IndexName( xTag, xBag )

   LOCAL xName := SxInfo( DBOI_FULLPATH, xTag, xBag,, "" )

   RETURN iif( HB_ISSTRING( xName ), xName, "" )

// With only a name the argument is the bag, not the tag.
FUNCTION Sx_IndexType( xTag, xBag )

   LOCAL xType

   IF Used()
      IF PCount() == 1 .AND. HB_ISSTRING( xTag )
         xType := dbOrderInfo( DBOI_INDEXTYPE, xTag )
      ELSE
         xType := SxInfo( DBOI_INDEXTYPE, xTag, xBag )
      ENDIF
   ENDIF

   RETURN iif( HB_ISNUMERIC( xType ), xType, DBOI_TYPE_UNDEF )

// Turns the direction of the order around.
FUNCTION Sx_Descend( xTag, xBag )

   LOCAL aOrd, xDesc

   IF Used() .AND. ( aOrd := SxOrder( xTag, xBag ) ) != NIL
      xDesc := dbOrderInfo( DBOI_ISDESC, aOrd[ 2 ], aOrd[ 1 ] )
      IF HB_ISLOGICAL( xDesc )
         dbOrderInfo( DBOI_ISDESC, aOrd[ 2 ], aOrd[ 1 ], ! xDesc )
      ENDIF
   ENDIF

   RETURN NIL

FUNCTION Sx_KeyAdd( xTag, xBag, xKey )
   RETURN SxIfLog( SxInfo( DBOI_KEYADD, xTag, xBag, xKey, .F. ) )

FUNCTION Sx_KeyDrop( xTag, xBag, xKey )
   RETURN SxIfLog( SxInfo( DBOI_KEYDELETE, xTag, xBag, xKey, .F. ) )

FUNCTION Sx_KeyData( xTag, xBag )
   RETURN SxInfo( DBOI_KEYVAL, xTag, xBag )

// Skips in the order regardless of filters; .T. unless it went past an end.
FUNCTION Sx_KeySkip( nSkip )

   IF ! Used()
      RETURN .F.
   ENDIF
   ordSkipRaw( iif( HB_ISNUMERIC( nSkip ), nSkip, 1 ) )

   RETURN ! Eof() .AND. ! Bof()

FUNCTION Sx_KeyCount( xTag, xBag )
   RETURN SxIfNum( SxInfo( DBOI_KEYCOUNT, xTag, xBag,, 0 ) )

FUNCTION Sx_KeyNo( xTag, xBag )
   RETURN SxIfNum( SxInfo( DBOI_POSITION, xTag, xBag,, 0 ) )

FUNCTION Sx_KeyGoto( xTag, xBag, nKey )

   IF ! HB_ISNUMERIC( nKey ) .OR. nKey == 0
      RETURN .F.
   ENDIF

   RETURN SxIfLog( SxInfo( DBOI_POSITION, xTag, xBag, nKey, .F. ) )

FUNCTION Sx_SkipUnique( nDirection )

   IF Used()
      dbOrderInfo( DBOI_SKIPUNIQUE,,, nDirection )
   ENDIF

   RETURN NIL

// SEEK LAST: the last record with the key.
FUNCTION Sx_SeekLast( xKey, lSoft )

   IF ! Used() .OR. PCount() == 0
      RETURN .F.
   ENDIF

   RETURN dbSeek( xKey, SxIfLog( lSoft ), .T. )

FUNCTION Sx_TagUnique( xTag, xBag )
   RETURN SxInfo( DBOI_UNIQUE, xTag, xBag,, .F. )

// The first key, or the next one with lContinue, that matches a pattern
// with * and ?; without an order or a pattern it goes to the phantom
// record.
FUNCTION Sx_WildSeek( cPattern, lContinue )

   IF ! Used()
      RETURN .F.
   ENDIF
   IF ! HB_ISSTRING( cPattern ) .OR. Empty( cPattern ) .OR. IndexOrd() == 0
      dbGoto( 0 )
      RETURN .F.
   ENDIF

   RETURN ordWildSeek( cPattern, SxIfLog( lContinue ) )

FUNCTION Sx_ROXLock( xTag, xBag )
   RETURN SxIfLog( SxInfo( DBOI_READLOCK, xTag, xBag, .T., .F. ) )

FUNCTION Sx_ROXUnlock( xTag, xBag )

   SxInfo( DBOI_READLOCK, xTag, xBag, .F. )

   RETURN NIL

/* ---- tags and bags --------------------------------------------------- */

// Name, key, condition, unique, descending and custom of each tag.
FUNCTION Sx_TagInfo( cBag )

   LOCAL aInfo := {}, nCount, nFirst, nOrder

   IF Used() .AND. ( nCount := ordCount( cBag ) ) > 0
      nFirst := iif( HB_ISSTRING( cBag ), dbOrderInfo( DBOI_BAGORDER, cBag ), 1 )
      FOR nOrder := nFirst TO nFirst + nCount - 1
         AAdd( aInfo, { ordName( nOrder ), ordKey( nOrder ), ordFor( nOrder ), ;
            ordIsUnique( nOrder ), ordDescend( nOrder ), ordCustom( nOrder ) } )
      NEXT
   ENDIF

   RETURN aInfo

// The bag of a tag number, a bag name or the current order.
STATIC FUNCTION SxBag( xBag )

   LOCAL nOrder

   DO CASE
   CASE HB_ISNUMERIC( xBag )
      nOrder := Sx_TagOrder( 1, xBag )
      RETURN iif( nOrder == 0, NIL, dbOrderInfo( DBOI_FULLPATH,, nOrder ) )
   CASE HB_ISSTRING( xBag ) .AND. ! Empty( xBag )
      RETURN xBag
   ENDCASE

   RETURN dbOrderInfo( DBOI_FULLPATH )

FUNCTION Sx_TagCount( xBag )

   LOCAL cBag

   IF Used()
      cBag := SxBag( xBag )
      IF HB_ISSTRING( cBag ) .AND. ! Empty( cBag )
         RETURN ordCount( cBag )
      ENDIF
   ENDIF

   RETURN 0

FUNCTION Sx_Tags( xBag )

   LOCAL aNames := {}, nOrder, nCount

   IF Used()
      DO CASE
      CASE HB_ISNUMERIC( xBag )
         nOrder := Sx_TagOrder( 1, xBag )
      CASE HB_ISSTRING( xBag ) .AND. ! Empty( xBag )
         nOrder := dbOrderInfo( DBOI_BAGORDER, xBag )
      OTHERWISE
         nOrder := ordNumber()
      ENDCASE
      IF HB_ISNUMERIC( nOrder ) .AND. nOrder != 0
         nCount := ordCount( dbOrderInfo( DBOI_FULLPATH,, nOrder ) )
         DO WHILE nCount-- > 0
            AAdd( aNames, ordName( nOrder++ ) )
         ENDDO
      ENDIF
   ENDIF

   RETURN aNames

// The order number of a tag, by its name or number, inside a bag given by
// name or number.
STATIC FUNCTION SxTagIn( xTag, xBag )

   LOCAL cBag

   DO CASE
   CASE Empty( xBag ) .OR. ! ValType( xBag ) $ "CN"
      RETURN iif( HB_ISNUMERIC( xTag ), xTag, ordNumber( xTag ) )
   CASE HB_ISSTRING( xBag )
      IF HB_ISNUMERIC( xTag )
         IF xTag >= 1 .AND. xTag <= ordCount( xBag )
            RETURN dbOrderInfo( DBOI_BAGORDER, xBag ) + xTag - 1
         ENDIF
         RETURN 0
      ENDIF
      RETURN Sx_TagOrder( xTag, xBag )
   CASE HB_ISNUMERIC( xTag )
      RETURN Sx_TagOrder( xTag, xBag )
   ENDCASE
   // A tag name in a bag number.
   IF Sx_TagOrder( 1, xBag ) != 0
      cBag := dbOrderInfo( DBOI_FULLPATH,, Sx_TagOrder( 1, xBag ) )
      IF HB_ISSTRING( cBag ) .AND. ! Empty( cBag )
         RETURN Sx_TagOrder( xTag, cBag )
      ENDIF
   ENDIF

   RETURN 0

// Makes a tag the controlling order; an empty tag leaves natural order.
FUNCTION Sx_SetTag( xTag, xBag )

   LOCAL nOrder, nOld

   IF ! Used() .OR. ! ValType( xTag ) $ "CN"
      RETURN .F.
   ENDIF
   nOrder := SxTagIn( xTag, xBag )
   IF nOrder != 0
      nOld := ordNumber()
      ordSetFocus( nOrder )
      IF ordNumber() == nOrder
         RETURN .T.
      ENDIF
      ordSetFocus( nOld )
   ELSEIF Empty( xTag )
      ordSetFocus( 0 )
      RETURN .T.
   ENDIF

   RETURN .F.

// Deletes a tag; Sx_KillTag( .T., [xBag] ) closes and deletes a whole bag.
FUNCTION Sx_KillTag( xTag, xBag )

   LOCAL cBag, nOrder

   IF HB_ISLOGICAL( xTag )
      IF xTag
         DO CASE
         CASE Empty( xBag )
            cBag := Sx_IndexName()
         CASE HB_ISNUMERIC( xBag )
            cBag := Sx_IndexName( 1, xBag )
         CASE HB_ISSTRING( xBag )
            nOrder := dbOrderInfo( DBOI_BAGORDER, xBag )
            IF HB_ISNUMERIC( nOrder ) .AND. nOrder != 0
               cBag := dbOrderInfo( DBOI_FULLPATH,, nOrder )
            ENDIF
         ENDCASE
         IF HB_ISSTRING( cBag ) .AND. ! Empty( cBag ) .AND. ordBagClear( cBag )
            RETURN FErase( cBag ) != -1
         ENDIF
      ENDIF
      RETURN .F.
   ENDIF
   IF ! ValType( xTag ) $ "CN"
      RETURN .F.
   ENDIF
   nOrder := SxTagIn( xTag, xBag )

   RETURN nOrder != 0 .AND. ordDestroy( nOrder )

FUNCTION Sx_FileOrder()
   RETURN dbOrderInfo( DBOI_BAGNUMBER )

FUNCTION Sx_SetFileOrd( nBag )
   RETURN iif( HB_ISNUMERIC( nBag ), ordSetFocus( Sx_TagOrder( 1, nBag ) ), ordSetFocus() )

/* ---- values ------------------------------------------------------------ */

FUNCTION sxChar( nLen, xValue )

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      EXIT
   CASE "N"
      xValue := Str( xValue )
      EXIT
   CASE "D"
      xValue := DToS( xValue )
      EXIT
   CASE "L"
      xValue := iif( xValue, "T", "F" )
      EXIT
   OTHERWISE
      xValue := iif( HB_ISNUMERIC( nLen ), "", Space( 10 ) )
   END SWITCH

   RETURN iif( HB_ISNUMERIC( nLen ), PadR( LTrim( xValue ), nLen ), xValue )

FUNCTION sxNum( xValue )

   SWITCH ValType( xValue )
   CASE "N"
      RETURN xValue
   CASE "C"
   CASE "M"
      RETURN Val( xValue )
   CASE "D"
      RETURN xValue - SToD()
   CASE "L"
      RETURN iif( xValue, 1, 0 )
   END SWITCH

   RETURN 0.00

FUNCTION sxDate( xValue )

   SWITCH ValType( xValue )
   CASE "D"
      RETURN xValue
   CASE "C"
   CASE "M"
      RETURN CToD( xValue )
   CASE "N"
      RETURN SToD() + xValue
   END SWITCH

   RETURN SToD()

FUNCTION sxLog( xValue )

   SWITCH ValType( xValue )
   CASE "L"
      RETURN xValue
   CASE "C"
   CASE "M"
      RETURN AScan( { "T", "t", "Y", "y", ".T.", ".t.", ".Y.", ".y." }, {| c | c == xValue } ) > 0
   CASE "N"
      RETURN xValue != 0
   END SWITCH

   RETURN .F.

// Strings are compressed, arrays item by item, other values stay.
FUNCTION Sx_Compress( xValue )

   LOCAL aResult, n

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      RETURN _sx_StrCompress( xValue )
   CASE "A"
      aResult := Array( Len( xValue ) )
      FOR n := 1 TO Len( xValue )
         aResult[ n ] := Sx_Compress( xValue[ n ] )
      NEXT
      RETURN aResult
   END SWITCH

   RETURN xValue

FUNCTION Sx_Decompress( xValue )

   LOCAL aResult, n

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      RETURN _sx_StrDecompress( xValue )
   CASE "A"
      aResult := Array( Len( xValue ) )
      FOR n := 1 TO Len( xValue )
         aResult[ n ] := Sx_Decompress( xValue[ n ] )
      NEXT
      RETURN aResult
   END SWITCH

   RETURN xValue

/* ---- tables and locks -------------------------------------------------- */

FUNCTION Sx_GetLocks()
   RETURN iif( Used(), dbInfo( DBI_GETLOCKARRAY ), NIL )

FUNCTION Sx_IsFLocked()
   RETURN Used() .AND. dbInfo( DBI_ISFLOCK )

FUNCTION Sx_IsReadOnly()
   RETURN Used() .AND. dbInfo( DBI_ISREADONLY )

FUNCTION Sx_IsShared()
   RETURN Used() .AND. dbInfo( DBI_SHARED )

FUNCTION Sx_TableName()
   RETURN iif( Used(), dbInfo( DBI_FULLPATH ), "" )

// Forgets the changes of the current record; with 0 also in the child
// areas of the relations, with another number in that work area.
FUNCTION Sx_Rollback( nArea )

   LOCAL lChildren := HB_ISNUMERIC( nArea ) .AND. nArea == 0

   IF HB_ISNUMERIC( nArea ) .AND. nArea != 0
      IF Empty( Alias( nArea ) )
         RETURN .F.
      ENDIF
      ( nArea )->( dbInfo( DBI_ROLLBACK ) )
      RETURN .T.
   ENDIF
   IF ! Used()
      RETURN .F.
   ENDIF
   SxRollback( lChildren )

   RETURN .T.

STATIC PROCEDURE SxRollback( lChildren )

   LOCAL n := 1, nChild

   dbInfo( DBI_ROLLBACK )
   IF lChildren
      DO WHILE ( nChild := dbRSelect( n++ ) ) != 0
         ( nChild )->( SxRollback( .T. ) )
      ENDDO
   ENDIF

   RETURN

// Locks a record, or each record of an array (an array of results then),
// keeping the other locks.
FUNCTION Sx_RLock( xRecord )

   LOCAL aResult, n

   IF ! Used()
      RETURN .F.
   ENDIF
   IF HB_ISARRAY( xRecord )
      aResult := Array( Len( xRecord ) )
      FOR n := 1 TO Len( xRecord )
         aResult[ n ] := dbRLock( xRecord[ n ] )
      NEXT
      RETURN aResult
   ENDIF

   RETURN dbRLock( xRecord )

// Unlocks a record, the records of an array, or all of them.
FUNCTION Sx_Unlock( xRecord )

   LOCAL n

   IF Used()
      IF HB_ISARRAY( xRecord )
         FOR n := 1 TO Len( xRecord )
            dbRUnlock( xRecord[ n ] )
         NEXT
      ELSE
         dbRUnlock( xRecord )
      ENDIF
   ENDIF

   RETURN NIL

// .T. when another process holds the lock (SIx3 tries to lock it).
FUNCTION Sx_IsLocked( xRecord )

   LOCAL nRecord

   IF ! Used()
      RETURN .F.
   ENDIF
   nRecord := iif( xRecord == NIL, RecNo(), xRecord )
   IF Sx_RLock( nRecord )
      Sx_Unlock( nRecord )
      RETURN .F.
   ENDIF

   RETURN .T.

// Sx_SetPass( cPass ) sets the password of the current area,
// Sx_SetPass( cPass, nMode, [cRdd], [nConnection] ) the one of the next
// table opened or created by the driver (what USE … PASSWORD of hbsix.ch
// calls with an empty cRdd, which Harbour refuses), Sx_SetPass( 1, x )
// returns the key of the current area as 8 bytes (modes 2 to 4 do
// nothing, as in Harbour).
FUNCTION Sx_SetPass( xPass, nMode, cRdd, nConnection )

   LOCAL nCount := PCount()

   HB_SYMBOL_UNUSED( nConnection )
   IF nCount == 1
      IF HB_ISSTRING( xPass ) .AND. Used()
         dbInfo( DBI_PASSWORD, xPass )
         RETURN .T.
      ENDIF
   ELSEIF nCount >= 2 .AND. nCount <= 4
      IF HB_ISSTRING( xPass ) .AND. HB_ISNUMERIC( nMode )
         IF cRdd == NIL
            cRdd := rddSetDefault()
         ENDIF
         IF HB_ISSTRING( cRdd ) .AND. AScan( rddList(), {| c | c == Upper( AllTrim( cRdd ) ) } ) > 0
            rddInfo( RDDI_PENDINGPASSWORD, xPass, cRdd )
            RETURN .T.
         ENDIF
      ELSEIF nCount == 2 .AND. HB_ISNUMERIC( xPass ) .AND. HB_ISSTRING( nMode ) .AND. Used()
         IF xPass == 1
            RETURN dbInfo( DBI_PASSWORD )
         ENDIF
         RETURN NIL
      ENDIF
   ENDIF

   RETURN .F.

// The key of Sx_Encrypt() and Sx_Decrypt(): the one given, otherwise the
// key of the current area.
STATIC FUNCTION SxCryptKey( xKey )

   IF ! HB_ISSTRING( xKey ) .AND. Used()
      xKey := dbInfo( DBI_PASSWORD )
   ENDIF

   RETURN xKey

FUNCTION Sx_Encrypt( cData, xKey )

   IF PCount() == 0
      RETURN NIL
   ENDIF

   RETURN __SxEnCrypt( cData, SxCryptKey( xKey ) )

FUNCTION Sx_Decrypt( cData, xKey )

   IF PCount() == 0
      RETURN NIL
   ENDIF

   RETURN __SxDeCrypt( cData, SxCryptKey( xKey ) )

// Encrypts or decrypts all records of an exclusive table.
FUNCTION Sx_DbfEncrypt( cPass )

   IF Used()
      RETURN dbInfo( DBI_ENCRYPT, cPass )
   ENDIF

   RETURN .F.

FUNCTION Sx_DbfDecrypt( cPass )

   IF Used()
      RETURN dbInfo( DBI_DECRYPT, cPass )
   ENDIF

   RETURN .F.

FUNCTION Sx_FindRec( nRecord, lCurrent )
   RETURN ordFindRec( nRecord, lCurrent )
