/*
 * rtabana.prg - rTab: the windows with duplicates, with values and their
 * counts and with the statistics of a column.
 */

#include "inkey.ch"
#include "dbstruct.ch"
#include "dbu.ch"

/* Rows of a list that can be shown; more would be of no use. */
#define LIST_MAX   20000

/* A column and a condition: { field number, block or NIL }, NIL after Esc. */
STATIC FUNCTION AskColumn( hTab, cTitle )

   LOCAL nField := ChooseField( cTitle, Max( 1, CurrentField( hTab ) ), "CNDLTM" ), cFor

   IF nField == 0
      RETURN NIL
   ENDIF
   cFor := AskExpr( cTitle + " " + FieldName( nField ), "Condition (empty: all shown records)", "", "L" )

   RETURN iif( cFor == NIL, NIL, { nField, iif( cFor == "", NIL, &( "{||" + cFor + "}" ) ) } )

PROCEDURE ColumnStatistics( hTab )

   LOCAL aAsk := AskColumn( hTab, "Statistics" ), nField, aLines := {}

   IF aAsk == NIL
      RETURN
   ENDIF
   nField := aAsk[ 1 ]
   AEval( RtStatistics( RtValues( {|| FieldGet( nField ) }, RtScope( aAsk[ 2 ] ), {| n | Progress( n ) } ) ), ;
      {| a | AAdd( aLines, PadR( a[ 1 ], 21 ) + a[ 2 ] ) } )
   ShowText( "Statistics of " + FieldName( nField ), aLines )

   RETURN

/* ------------------------------------------------------------------ */
/* Values and their counts                                             */
/* ------------------------------------------------------------------ */

PROCEDURE ColumnValues( hTab )

   LOCAL aAsk := AskColumn( hTab, "Frequencies" ), nField, hValues, aByValue, aByCount, lCount := .T., aRows, aItems := NIL, nItem := 1, nKey, nTop, cTitle

   IF aAsk == NIL
      RETURN
   ENDIF
   nField := aAsk[ 1 ]
   hValues := RtValues( {|| FieldGet( nField ) }, RtScope( aAsk[ 2 ] ), {| n | Progress( n ) } )
   IF hValues[ "records" ] == 0
      Message( "No record meets the condition." )
      RETURN
   ENDIF
   aByValue := hValues[ "rows" ]
   aByCount := RtByCount( aByValue )
   nTop := aByCount[ 1 ][ 2 ]
   cTitle := FieldName( nField ) + ": different values " + LTrim( Str( Len( aByValue ) ) ) + ", records " + LTrim( Str( hValues[ "records" ] ) )
   DO WHILE .T.
      IF aItems == NIL
         aRows := iif( lCount, aByCount, aByValue )
         aItems := {}
         AEval( aRows, {| a | AAdd( aItems, PadR( RtShown( a[ 1 ] ), 30 ) + Str( a[ 2 ], 8 ) + Str( a[ 2 ] / hValues[ "records" ] * 100, 7, 1 ) + " % " + ;
            Replicate( Chr( 219 ), Round( a[ 2 ] / nTop * 20, 0 ) ) ) }, 1, LIST_MAX )
      ENDIF
      nKey := PickKey( cTitle, aItems, @nItem, "Enter shows only these records  space bar changes the order  Esc back", { K_SPACE } )
      IF nKey == K_SPACE
         lCount := ! lCount
         aItems := NIL
         nItem := 1
      ELSE
         EXIT
      ENDIF
   ENDDO
   IF nKey == K_ENTER
      FilterByValue( hTab, nField, aRows[ nItem ][ 1 ] )
   ENDIF

   RETURN

/* Shows only the records with a value; the filter set before still holds. */
STATIC PROCEDURE FilterByValue( hTab, nField, xValue )

   LOCAL cExpr, cName := FieldName( nField )

   DO CASE
   CASE hb_isString( xValue ) .AND. dbStruct()[ nField, DBS_TYPE ] == "M" .AND. ! xValue == ""
      Message( "A memo cannot be used here, use Filter with a condition." )
      RETURN
   CASE Empty( xValue ) .AND. ! ValType( xValue ) $ "NL"
      cExpr := "Empty( " + cName + " )"
   CASE hb_isString( xValue )
      cExpr := "RTrim( " + cName + " ) == " + DbuLiteral( xValue )
   OTHERWISE
      cExpr := cName + " = " + DbuLiteral( xValue )
   ENDCASE
   IF ! Empty( hTab[ "filter" ] )
      cExpr := "( " + hTab[ "filter" ] + " ) .AND. " + cExpr
   ENDIF
   SetTableFilter( hTab, cExpr )

   RETURN

/* ------------------------------------------------------------------ */
/* Duplicates                                                          */
/* ------------------------------------------------------------------ */

PROCEDURE Duplicates( hTab )

   LOCAL aFields, lFold := .F., cFor, hFound, aLines, aRecords, nItem := 1, nKey, aExtra, cKey

   aFields := PickFields( hTab, @lFold )
   IF aFields == NIL
      RETURN
   ENDIF
   cFor := AskExpr( "Duplicates", "Condition (empty: all shown records)", "", "L" )
   IF cFor == NIL
      RETURN
   ENDIF
   hFound := RtDuplicates( {|| RtKey( aFields, lFold ) }, RtScope( iif( cFor == "", NIL, &( "{||" + cFor + "}" ) ) ), {| n | Progress( n ) } )
   IF Len( hFound[ "groups" ] ) == 0
      Message( "No duplicates, records searched: " + LTrim( Str( hFound[ "records" ] ) ) )
      RETURN
   ENDIF
   aRecords := {}
   aLines := GroupLines( hFound[ "groups" ], aFields, aRecords )
   cKey := ""
   AEval( aFields, {| n | cKey += iif( cKey == "", "", ", " ) + FieldName( n ) } )
   nKey := PickKey( Left( "Same " + cKey, 30 ) + ": groups " + LTrim( Str( Len( hFound[ "groups" ] ) ) ) + ", extra records " + LTrim( Str( hFound[ "extra" ] ) ), ;
      aLines, @nItem, "Enter goes to the record  Del marks all but the first ones as deleted  Esc back", { K_DEL } )
   IF nKey == K_ENTER
      dbGoto( aRecords[ nItem ] )
   ELSEIF nKey == K_DEL
      aExtra := RtExtra( hFound[ "groups" ] )
      IF Ask( "Mark as deleted all duplicates but the first one in every group?;Number of records: " + LTrim( Str( Len( aExtra ) ) ) + ;
         TooMany( hTab, Len( aExtra ) ), .T. )
         ChangeRecords( hTab, aExtra, "deleting duplicates", {| hStep | DbuUndoDelete( hStep, .T. ) }, {| n | Progress( n, Len( aExtra ) ) } )
      ENDIF
   ENDIF

   RETURN

/* The fields that make the key; NIL after Esc. */
STATIC FUNCTION PickFields( hTab, lFold )

   LOCAL aStruct := dbStruct(), aOn := AFill( Array( Len( aStruct ) ), .F. ), aItems, nKey, nItem := Max( 1, CurrentField( hTab ) ), aOut := {}

   aOn[ nItem ] := .T.
   DO WHILE .T.
      aItems := {}
      AEval( aStruct, {| a, n | AAdd( aItems, iif( aOn[ n ], "[X] ", "[ ] " ) + PadR( a[ DBS_NAME ], 11 ) + a[ DBS_TYPE ] + Str( a[ DBS_LEN ], 6 ) ) } )
      AAdd( aItems, iif( lFold, "[X] ", "[ ] " ) + "ignore letter case and spaces" )
      nKey := PickKey( "Duplicates: which fields are to be the same", aItems, @nItem, "Space bar chooses  Enter searches  Esc back", { K_SPACE } )
      IF nKey == K_ESC
         RETURN NIL
      ELSEIF nKey == K_SPACE
         IF nItem > Len( aStruct )
            lFold := ! lFold
         ELSE
            aOn[ nItem ] := ! aOn[ nItem ]
            nItem++
         ENDIF
      ELSEIF AScan( aOn, .T. ) == 0
         Message( "Choose at least one field with the space bar." )
      ELSE
         EXIT
      ENDIF
   ENDDO
   AEval( aOn, {| l, n | iif( l, AAdd( aOut, n ), NIL ) } )

   RETURN aOut

/* A line for each record of the groups; aRecords gets their numbers. */
STATIC FUNCTION GroupLines( aGroups, aFields, aRecords )

   LOCAL aLines := {}, aGroup, nRec := RecNo(), n, cLine, aShow := AClone( aFields ), i

   /* The key first, then what tells the records apart. */
   FOR i := 1 TO FCount()
      IF AScan( aShow, i ) == 0 .AND. ! dbStruct()[ i, DBS_TYPE ] $ "0M"
         AAdd( aShow, i )
      ENDIF
   NEXT
   FOR EACH aGroup IN aGroups
      FOR n := 1 TO Len( aGroup )
         dbGoto( aGroup[ n ] )
         cLine := iif( n == 1, Chr( 218 ), iif( n == Len( aGroup ), Chr( 192 ), Chr( 179 ) ) ) + Str( RecNo(), 8 ) + "  "
         FOR EACH i IN aShow
            IF Len( cLine ) < 200
               cLine += PadR( RtShown( FieldGet( i ), 24 ), Min( 24, Max( 8, dbStruct()[ i, DBS_LEN ] ) ) ) + " "
            ENDIF
         NEXT
         AAdd( aLines, RTrim( cLine ) )
         AAdd( aRecords, RecNo() )
      NEXT
      IF Len( aLines ) >= LIST_MAX
         EXIT
      ENDIF
   NEXT
   dbGoto( nRec )

   RETURN aLines
