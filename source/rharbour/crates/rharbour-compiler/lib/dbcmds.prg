/*
 * dbcmds.prg – commands that copy tables, of the rHarbour library:
 * COPY STRUCTURE [EXTENDED], CREATE [FROM], COPY TO / APPEND FROM with
 * SDF and DELIMITED, SORT, TOTAL, JOIN and UPDATE.
 *
 * Written for rHarbour; the functions behave as those of xHarbour
 * (source/rdd/dbstrux.prg, dbsdf.prg, dbdelim.prg, dbsort.prg,
 * dbtotal.prg, dbjoin.prg, dbupdat.prg). The records are copied by the
 * native functions __dbCopy(), __dbApp(), __dbTrans() and __dbArrange().
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rdd/dbtotal.prg,
 * dbupdat.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

// Items of DbStruct().
#define FLD_NAME   1
#define FLD_TYPE   2
#define FLD_LEN    3
#define FLD_DEC    4

/* ---- relations ----------------------------------------------------- */

FUNCTION dbClearRel()

   RETURN dbClearRelation()

// A relation that also limits the child's order to the value.
FUNCTION ordSetRelation( xArea, bRelation, cRelation )

   RETURN dbSetRelation( xArea, bRelation, cRelation, .T. )

/* ---- structures ---------------------------------------------------- */

// The fields named in aFields in that order, all without a list. Names
// that do not exist are left out.
FUNCTION __dbStructFilter( aStruct, aFields )

   LOCAL aPicked := {}, cName, nPos

   IF Empty( aFields )
      RETURN aStruct
   ENDIF
   FOR EACH cName IN aFields
      cName := RTrim( Upper( cName ) )
      nPos := AScan( aStruct, {| aField | aField[ FLD_NAME ] == cName } )
      IF nPos > 0
         AAdd( aPicked, aStruct[ nPos ] )
      ENDIF
   NEXT

   RETURN aPicked

FUNCTION __dbCopyStruct( cFile, aFields, cDriver )

   RETURN dbCreate( cFile, __dbStructFilter( dbStruct(), aFields ), cDriver )

// Writes the structure of the current table as records of a new table.
FUNCTION __dbCopyXStruct( cFile )

   LOCAL nArea := Select(), aStruct := dbStruct(), aField, oError, lFailed := .F.

   IF Empty( aStruct )
      RETURN .F.
   ENDIF

   BEGIN SEQUENCE
      dbSelectArea( 0 )
      __dbCreate( cFile )
      FOR EACH aField IN aStruct
         // The length column has three digits: long texts put the rest
         // into the decimals.
         IF aField[ FLD_TYPE ] == "C" .AND. aField[ FLD_LEN ] > 255
            aField[ FLD_DEC ] := Int( aField[ FLD_LEN ] / 256 )
            aField[ FLD_LEN ] := aField[ FLD_LEN ] % 256
         ENDIF
         dbAppend()
         FieldPut( FLD_NAME, aField[ FLD_NAME ] )
         FieldPut( FLD_TYPE, aField[ FLD_TYPE ] )
         FieldPut( FLD_LEN, aField[ FLD_LEN ] )
         FieldPut( FLD_DEC, aField[ FLD_DEC ] )
      NEXT
   RECOVER USING oError
      lFailed := .T.
   END SEQUENCE

   IF Select() != nArea
      dbCloseArea()
      dbSelectArea( nArea )
   ENDIF
   IF lFailed
      Break( oError )
   ENDIF

   RETURN .T.

// CREATE: an empty structure table, or a table made from one. The new
// table stays open.
FUNCTION __dbCreate( cFile, cFrom, cDriver, lNew, cAlias, cCodePage, nConnection )

   LOCAL nArea := Select(), aStruct := {}, aField, oError

   IF lNew == NIL
      lNew := .F.
   ENDIF
   IF cAlias == NIL
      cAlias := BaseName( cFile )
   ENDIF
   IF Used() .AND. ! lNew
      dbCloseArea()
   ENDIF

   BEGIN SEQUENCE
      IF Empty( cFrom )
         aStruct := { { "FIELD_NAME", "C", 10, 0 }, { "FIELD_TYPE", "C", 1, 0 }, ;
                      { "FIELD_LEN", "N", 3, 0 }, { "FIELD_DEC", "N", 3, 0 } }
         lNew := .F.
      ELSE
         dbUseArea( lNew,, cFrom, "" )
         dbEval( {|| AAdd( aStruct, { FIELD->FIELD_NAME, FIELD->FIELD_TYPE, ;
                                      FIELD->FIELD_LEN, FIELD->FIELD_DEC } ) } )
         dbCloseArea()
         IF lNew
            dbSelectArea( nArea )
         ENDIF
         FOR EACH aField IN aStruct
            IF Upper( Left( aField[ FLD_TYPE ], 1 ) ) == "C" .AND. aField[ FLD_DEC ] != 0
               aField[ FLD_LEN ] += aField[ FLD_DEC ] * 256
               aField[ FLD_DEC ] := 0
            ENDIF
         NEXT
      ENDIF
      dbCreate( cFile, aStruct, cDriver, lNew, cAlias,, cCodePage, nConnection )
   RECOVER USING oError
      dbCloseArea()
      Break( oError )
   END SEQUENCE

   RETURN Used()

/* ---- text files ----------------------------------------------------- */

FUNCTION __dbSDF( lExport, cFile, aFields, bFor, bWhile, nNext, nRecord, lRest, cCodePage )

   IF lExport
      RETURN __dbCopy( cFile, aFields, bFor, bWhile, nNext, nRecord, lRest, "SDF",, cCodePage )
   ENDIF

   RETURN __dbApp( cFile, aFields, bFor, bWhile, nNext, nRecord, lRest, "SDF",, cCodePage )

FUNCTION __dbDelim( lExport, cFile, xDelim, aFields, bFor, bWhile, nNext, nRecord, lRest, cCodePage )

   IF lExport
      RETURN __dbCopy( cFile, aFields, bFor, bWhile, nNext, nRecord, lRest, "DELIM",, cCodePage, xDelim )
   ENDIF

   RETURN __dbApp( cFile, aFields, bFor, bWhile, nNext, nRecord, lRest, "DELIM",, cCodePage, xDelim )

/* ---- SORT ------------------------------------------------------------ */

FUNCTION __dbSort( cFile, aFields, bFor, bWhile, nNext, nRecord, lRest, ;
                   cDriver, nConnection, cCodePage )

   LOCAL nArea := Select(), aStruct := dbStruct(), nNew, oError, lFailed := .F.

   IF Empty( aStruct )
      RETURN .F.
   ENDIF

   BEGIN SEQUENCE
      dbCreate( cFile, aStruct, cDriver, .T., "",, cCodePage, nConnection )
      nNew := Select()
      dbSelectArea( nArea )
      __dbArrange( nNew, aStruct, bFor, bWhile, nNext, nRecord, lRest, aFields )
   RECOVER USING oError
      lFailed := .T.
   END SEQUENCE

   FinishCopy( nNew, nArea, lFailed, oError )

   RETURN .T.

/* ---- TOTAL ------------------------------------------------------------ */

// One record for each run of records with the same key; the fields in
// aFields hold their sums.
FUNCTION __dbTotal( cFile, xKey, aFields, xFor, xWhile, nNext, nRecord, lRest, ;
                    cDriver, nConnection, cCodePage )

   LOCAL nArea, nNew, aStruct := {}, aField, aSums, aBlocks := {}, cField, n
   LOCAL bFor, bWhile, bKey, xValue, lWritten, oError, lFailed := .F.

   bWhile := AsBlock( xWhile )
   bFor   := AsBlock( xFor )
   IF bWhile != NIL .OR. lRest == NIL
      lRest := bWhile != NIL
   ENDIF

   IF nRecord != NIL
      dbGoto( nRecord )
      nNext := 1
   ELSEIF nNext == NIL
      nNext := -1
      IF ! lRest
         dbGoTop()
      ENDIF
   ENDIF

   nArea := Select()
   FOR EACH aField IN dbStruct()
      IF ! aField[ FLD_TYPE ] == "M"
         AAdd( aStruct, aField )
      ENDIF
   NEXT
   IF Empty( aStruct )
      RETURN .F.
   ENDIF

   BEGIN SEQUENCE
      IF Empty( xKey )
         xKey := ordKey()
      ENDIF
      bKey := AsBlock( xKey )
      IF bKey == NIL
         bKey := {|| .T. }
      ENDIF

      FOR EACH cField IN aFields
         AAdd( aBlocks, SumField( cField ) )
      NEXT
      aSums := Array( Len( aBlocks ) )

      dbCreate( cFile, aStruct, cDriver, .T., "",, cCodePage, nConnection )
      nNew := Select()
      dbSelectArea( nArea )

      DO WHILE ! Eof() .AND. nNext != 0 .AND. InScope( bWhile )
         lWritten := .F.
         AFill( aSums, 0 )
         xValue := Eval( bKey )
         DO WHILE ! Eof() .AND. nNext-- != 0 .AND. InScope( bWhile ) .AND. ;
                  xValue == Eval( bKey )
            IF InScope( bFor )
               IF ! lWritten
                  __dbTransRec( nNew, aStruct )
                  dbSelectArea( nArea )
                  lWritten := .T.
               ENDIF
               FOR n := 1 TO Len( aBlocks )
                  aSums[ n ] += Eval( aBlocks[ n ] )
               NEXT
            ENDIF
            dbSkip()
         ENDDO
         IF lWritten
            dbSelectArea( nNew )
            FOR n := 1 TO Len( aBlocks )
               Eval( aBlocks[ n ], aSums[ n ] )
            NEXT
            dbSelectArea( nArea )
         ENDIF
      ENDDO
   RECOVER USING oError
      lFailed := .T.
   END SEQUENCE

   FinishCopy( nNew, nArea, lFailed, oError )

   RETURN .T.

// Copies the current record.
FUNCTION __dbTransRec( nDest, aStruct )

   RETURN __dbTrans( nDest, aStruct,,, 1 )

// The block of a field to sum; an alias must be the one of this table.
STATIC FUNCTION SumField( cField )

   LOCAL nPos := At( "->", cField ), oError

   IF nPos > 0
      IF Select( Left( cField, nPos - 1 ) ) != Select()
         oError := ErrorNew()
         oError:severity   := 2
         oError:genCode    := 7
         oError:subSystem  := "DBCMD"
         oError:canDefault := .T.
         oError:operation  := cField
         oError:subCode    := 1101
         Eval( ErrorBlock(), oError )
         Break( oError )
      ENDIF
      cField := SubStr( cField, nPos + 2 )
   ENDIF

   RETURN FieldBlock( cField )

STATIC FUNCTION AsBlock( xCode )

   IF HB_IsString( xCode ) .AND. ! Empty( xCode )
      RETURN &( "{||" + xCode + "}" )
   ELSEIF HB_IsBlock( xCode )
      RETURN xCode
   ENDIF

   RETURN NIL

STATIC FUNCTION InScope( bCond )

   RETURN bCond == NIL .OR. Eval( bCond )

/* ---- JOIN -------------------------------------------------------------- */

// A record for every pair of records of the current table and of the
// table cAlias that meets bFor.
FUNCTION __dbJoin( cAlias, cFile, aFields, bFor, cDriver, nConnection, cCodePage )

   LOCAL nMain := Select(), nDetail := Select( cAlias ), nNew
   LOCAL aStruct, aCopy := {}, aField, aItem, nPos, oError, lFailed := .F.

   aStruct := JoinStruct( nMain, nDetail, aFields )
   IF Empty( aStruct )
      RETURN .F.
   ENDIF

   BEGIN SEQUENCE
      dbCreate( cFile, aStruct, cDriver, .T., "",, cCodePage, nConnection )
      nNew := Select()
      // Where each new field comes from: area and position.
      FOR EACH aField IN aStruct
         IF ( nPos := ( nMain )->( FieldPos( aField[ FLD_NAME ] ) ) ) != 0
            AAdd( aCopy, { HB_EnumIndex(), nMain, nPos } )
         ELSEIF ( nPos := ( nDetail )->( FieldPos( aField[ FLD_NAME ] ) ) ) != 0
            AAdd( aCopy, { HB_EnumIndex(), nDetail, nPos } )
         ENDIF
      NEXT

      dbSelectArea( nMain )
      dbGoTop()
      DO WHILE ! Eof()
         ( nDetail )->( dbGoTop() )
         DO WHILE ! ( nDetail )->( Eof() )
            IF Eval( bFor )
               ( nNew )->( dbAppend() )
               FOR EACH aItem IN aCopy
                  ( nNew )->( FieldPut( aItem[ 1 ], ( aItem[ 2 ] )->( FieldGet( aItem[ 3 ] ) ) ) )
               NEXT
            ENDIF
            ( nDetail )->( dbSkip() )
         ENDDO
         dbSkip()
      ENDDO
   RECOVER USING oError
      lFailed := .T.
   END SEQUENCE

   FinishCopy( nNew, nMain, lFailed, oError )

   RETURN .T.

// Fields of the current table, then "alias->field" of the other one.
STATIC FUNCTION JoinStruct( nMain, nDetail, aFields )

   LOCAL aStruct := {}, aField, aNames := {}, cName

   IF Empty( aFields )
      RETURN ( nMain )->( dbStruct() )
   ENDIF
   FOR EACH cName IN aFields
      AAdd( aNames, Trim( Upper( cName ) ) )
   NEXT
   FOR EACH aField IN ( nMain )->( dbStruct() )
      cName := aField[ FLD_NAME ]
      IF AScan( aNames, {| c | c == cName } ) > 0
         AAdd( aStruct, aField )
      ENDIF
   NEXT
   FOR EACH aField IN ( nDetail )->( dbStruct() )
      cName := aField[ FLD_NAME ]
      IF AScan( aNames, {| c | "->" $ c .AND. SubStr( c, At( "->", c ) + 2 ) == cName } ) > 0
         AAdd( aStruct, aField )
      ENDIF
   NEXT

   RETURN aStruct

/* ---- UPDATE ------------------------------------------------------------- */

// Changes the records of the current table by those of cAlias with the
// same key. Both are in the order of the key, or lRandom seeks it.
FUNCTION __dbUpdate( cAlias, bKey, lRandom, bAssign )

   LOCAL nArea := Select(), xKey, oError, lFailed := .F.

   dbGoTop()

   BEGIN SEQUENCE
      dbSelectArea( cAlias )
      dbGoTop()
      DO WHILE ! Eof()
         xKey := Eval( bKey )
         dbSelectArea( nArea )
         IF lRandom == .T.
            IF dbSeek( xKey )
               Eval( bAssign )
            ENDIF
         ELSE
            DO WHILE Eval( bKey ) < xKey .AND. ! Eof()
               dbSkip()
            ENDDO
            IF Eval( bKey ) == xKey .AND. ! Eof()
               Eval( bAssign )
            ENDIF
         ENDIF
         dbSelectArea( cAlias )
         dbSkip()
      ENDDO
   RECOVER USING oError
      lFailed := .T.
   END SEQUENCE

   dbSelectArea( nArea )
   IF lFailed
      Break( oError )
   ENDIF

   RETURN .T.

/* ---- helpers ------------------------------------------------------------- */

// Closes the new table, goes back to the old one and passes an error on.
STATIC PROCEDURE FinishCopy( nNew, nArea, lFailed, oError )

   IF nNew != NIL
      dbSelectArea( nNew )
      dbCloseArea()
   ENDIF
   dbSelectArea( nArea )
   IF lFailed
      Break( oError )
   ENDIF

   RETURN

STATIC FUNCTION BaseName( cFile )

   LOCAL nPos := Max( RAt( "/", cFile ), Max( RAt( "\", cFile ), RAt( ":", cFile ) ) )

   cFile := SubStr( cFile, nPos + 1 )
   nPos := RAt( ".", cFile )

   RETURN iif( nPos > 1, Left( cFile, nPos - 1 ), cFile )

/* Names of Summer '87 and names cut to ten characters */

FUNCTION __dbCopySt( cFile, aFields )
   RETURN __dbCopyStruct( cFile, aFields )

FUNCTION __dbCopyXS( cFile )
   RETURN __dbCopyXStruct( cFile )

/* Undocumented in Clipper: ordCondSet() with an unused argument. */
FUNCTION _dtxCondSet( cFor, bFor, lAll, bWhile, bEval, nEvery, xUnused, nRecNo, nNext, nRecord, lRest )
   HB_SYMBOL_UNUSED( xUnused )
   RETURN ordCondSet( cFor, bFor, lAll, bWhile, bEval, nEvery, nRecNo, nNext, nRecord, lRest )

/* Skips records for TBrowse and tells how many; does not pass the first and
 * the last one. */
FUNCTION dbSkipper( nRecs )
   LOCAL nDone := 0

   IF ! HB_ISNUMERIC( nRecs )
      nRecs := 1
   ENDIF
   nRecs := Int( nRecs )

   IF LastRec() > 0
      IF nRecs == 0
         dbSkip( 0 )
      ENDIF
      DO WHILE nDone < nRecs
         dbSkip( 1 )
         IF Eof()
            dbSkip( -1 )
            EXIT
         ENDIF
         nDone++
      ENDDO
      DO WHILE nDone > nRecs
         dbSkip( -1 )
         IF Bof()
            EXIT
         ENDIF
         nDone--
      ENDDO
   ENDIF
   RETURN nDone

/* dbSkipper() of Harbour: does not move from the end of the table. */
FUNCTION __dbSkipper( nRecs )
   IF nRecs > 0 .AND. RecNo() == LastRec() + 1
      RETURN 0
   ENDIF
   RETURN dbSkipper( nRecs )

FUNCTION ordSetRela( xArea, bRelation, cRelation )
   RETURN ordSetRelation( xArea, bRelation, cRelation )
