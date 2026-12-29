/*
 * rtabstat.prg - rTab: walks over records, values with their counts,
 * statistics of a column and records with the same key. Without a screen.
 */

/* So many values are sorted at once. */
#define PART_ROWS   50000

/* ------------------------------------------------------------------ */
/* Records                                                             */
/* ------------------------------------------------------------------ */

/* Which records a step works with: "all" (from the top), "next" (so many
   from the current one), "record" (this one only), "rest" (from the current
   one on); "for" and "while" are blocks or NIL. */
FUNCTION RtScope( bFor )

   RETURN { "all" => .T., "next" => NIL, "record" => NIL, "for" => bFor, "while" => NIL }

/* Evaluates bEach on the records of a scope and comes back to the current
   one. bProgress gets the number of the records passed. Returns the number
   of the records found. */
FUNCTION RtWalk( hScope, bEach, bProgress )

   LOCAL nRec := RecNo(), lEof := Eof(), nSeen := 0, nFound := 0, nMax := hScope[ "next" ]

   IF hScope[ "record" ] != NIL
      dbGoto( hScope[ "record" ] )
      nMax := 1
   ELSEIF hScope[ "all" ]
      dbGoTop()
   ENDIF
   DO WHILE ! Eof() .AND. ( nMax == NIL .OR. nSeen < nMax )
      IF hScope[ "while" ] != NIL .AND. ! Eval( hScope[ "while" ] )
         EXIT
      ENDIF
      nSeen++
      IF hScope[ "for" ] == NIL .OR. Eval( hScope[ "for" ] )
         nFound++
         Eval( bEach )
      ENDIF
      IF nSeen % 500 == 0 .AND. bProgress != NIL
         Eval( bProgress, nSeen )
      ENDIF
      IF nMax == NIL .OR. nSeen < nMax
         dbSkip()
      ENDIF
   ENDDO
   IF lEof
      dbGoBottom()
      dbSkip()
   ELSE
      dbGoto( nRec )
   ENDIF

   RETURN nFound

/* The numbers of the records of a scope. A change of the data goes by this
   list: a changed key would move the records in the order. */
FUNCTION RtRecords( hScope, bProgress )

   LOCAL aRecords := {}

   RtWalk( hScope, {|| AAdd( aRecords, RecNo() ) }, bProgress )

   RETURN aRecords

/* ------------------------------------------------------------------ */
/* Values                                                              */
/* ------------------------------------------------------------------ */

/* The value for counting: a text without the spaces at its end, an array
   from a memo as a text. */
STATIC FUNCTION Clean( xValue )

   IF hb_isArray( xValue )
      RETURN DbuText( xValue )
   ENDIF

   RETURN iif( hb_isString( xValue ), RTrim( xValue ), xValue )

/* Counts the values of a block over the records of a scope. Returns
   { "records" => number, "rows" => { { value, count, first record } } },
   the rows in the order of the values. */
FUNCTION RtValues( bValue, hScope, bProgress )

   LOCAL aRows := {}, aPart := {}, nCount, cType := NIL

   nCount := RtWalk( hScope, {|| TakeValue( Clean( Eval( bValue ) ), @aPart, @aRows, @cType ) }, bProgress )
   aRows := Merge( aRows, Pack( aPart ) )
   IF cType == "C"
      /* Now in the order of the alphabet. */
      ASort( aRows,,, {| a, b | a[ 1 ] < b[ 1 ] } )
   ENDIF

   RETURN { "records" => nCount, "rows" => aRows }

STATIC PROCEDURE TakeValue( xValue, aPart, aRows, cType )

   LOCAL cNow := iif( hb_isString( xValue ), "C", ValType( xValue ) )

   IF cType == NIL
      cType := cNow
   ELSEIF ! cNow == cType
      /* Memos can keep values of more types: all of them as texts. */
      IF ! cType == "C"
         AEval( aPart, {| a | a[ 1 ] := AllTrim( DbuText( a[ 1 ] ) ) } )
         AEval( aRows, {| a | a[ 1 ] := AllTrim( DbuText( a[ 1 ] ) ) } )
         cType := "C"
         aPart := Joined( aRows, aPart )
         aRows := {}
      ENDIF
      xValue := AllTrim( DbuText( xValue ) )
   ENDIF
   AAdd( aPart, { xValue, 1, RecNo() } )
   IF Len( aPart ) >= PART_ROWS
      aRows := Merge( aRows, Pack( aPart ) )
      aPart := {}
   ENDIF

   RETURN

STATIC FUNCTION Joined( aOne, aTwo )

   LOCAL aAll := AClone( aOne )

   AEval( aTwo, {| a | AAdd( aAll, a ) } )

   RETURN aAll

/* Sorts rows by the bytes, whatever the alphabet of the program: there two
   different texts could have the same place. */
STATIC PROCEDURE SortBytes( aRows )

   LOCAL cPage := hb_SetCodepage( "EN" )

   TRY
      ASort( aRows,,, {| a, b | a[ 1 ] < b[ 1 ] .OR. ( a[ 1 ] == b[ 1 ] .AND. a[ 3 ] < b[ 3 ] ) } )
   FINALLY
      hb_SetCodepage( cPage )
   END

   RETURN

/* Puts the rows with the same value together. */
STATIC FUNCTION Pack( aPart )

   LOCAL aRows := {}, aRow, aLast := NIL

   SortBytes( aPart )
   FOR EACH aRow IN aPart
      IF aLast != NIL .AND. aLast[ 1 ] == aRow[ 1 ]
         aLast[ 2 ] += aRow[ 2 ]
      ELSE
         aLast := aRow
         AAdd( aRows, aRow )
      ENDIF
   NEXT

   RETURN aRows

/* Joins two sorted lists of rows. */
STATIC FUNCTION Merge( aOne, aTwo )

   LOCAL aRows := {}, n := 1, i := 1, cPage

   IF Len( aOne ) == 0
      RETURN aTwo
   ELSEIF Len( aTwo ) == 0
      RETURN aOne
   ENDIF
   cPage := hb_SetCodepage( "EN" )
   TRY
      DO WHILE n <= Len( aOne ) .OR. i <= Len( aTwo )
         IF i > Len( aTwo )
            AAdd( aRows, aOne[ n++ ] )
         ELSEIF n > Len( aOne )
            AAdd( aRows, aTwo[ i++ ] )
         ELSEIF aOne[ n ][ 1 ] == aTwo[ i ][ 1 ]
            aOne[ n ][ 2 ] += aTwo[ i ][ 2 ]
            aOne[ n ][ 3 ] := Min( aOne[ n ][ 3 ], aTwo[ i ][ 3 ] )
            AAdd( aRows, aOne[ n++ ] )
            i++
         ELSEIF aOne[ n ][ 1 ] < aTwo[ i ][ 1 ]
            AAdd( aRows, aOne[ n++ ] )
         ELSE
            AAdd( aRows, aTwo[ i++ ] )
         ENDIF
      ENDDO
   FINALLY
      hb_SetCodepage( cPage )
   END

   RETURN aRows

/* The rows from the most frequent value. */
FUNCTION RtByCount( aRows )

   LOCAL aSort := {}, aOut := {}

   /* The same counts stay in the order of the values. */
   AEval( aRows, {| a, n | AAdd( aSort, { a[ 2 ], n } ) } )
   ASort( aSort,,, {| a, b | a[ 1 ] > b[ 1 ] .OR. ( a[ 1 ] == b[ 1 ] .AND. a[ 2 ] < b[ 2 ] ) } )
   AEval( aSort, {| a | AAdd( aOut, aRows[ a[ 2 ] ] ) } )

   RETURN aOut

/* A value for a list: one line, without the empty ones. */
FUNCTION RtShown( xValue, nWidth )

   LOCAL cText := AllTrim( DbuText( xValue ) ), n

   IF Empty( xValue ) .AND. ! ValType( xValue ) $ "NL"
      cText := "(empty)"
   ENDIF
   IF nWidth != NIL
      cText := Left( cText, nWidth )
   ENDIF
   FOR n := 1 TO 31
      IF Chr( n ) $ cText
         cText := StrTran( cText, Chr( n ), " " )
      ENDIF
   NEXT

   RETURN cText

/* ------------------------------------------------------------------ */
/* Statistics                                                          */
/* ------------------------------------------------------------------ */

/* What the values from RtValues() say about a column: { { name, value } },
   the values as texts. */
FUNCTION RtStatistics( hValues )

   LOCAL aRows := hValues[ "rows" ], nAll := hValues[ "records" ], aOut := {}, aRow, aFull := {}, cType
   LOCAL nSum := 0, nMean, nPart := 0, nFull := 0, nOnce := 0, aTop, nShort, nLong := 0, nNegative := 0, nZero := 0

   Line( aOut, "Records", nAll )
   IF nAll == 0
      RETURN aOut
   ENDIF
   cType := ValType( aRows[ 1 ][ 1 ] )
   FOR EACH aRow IN aRows
      IF ! Empty( aRow[ 1 ] ) .OR. cType $ "NL"
         AAdd( aFull, aRow )
         nFull += aRow[ 2 ]
         nOnce += iif( aRow[ 2 ] == 1, 1, 0 )
         IF aTop == NIL .OR. aRow[ 2 ] > aTop[ 2 ]
            aTop := aRow
         ENDIF
         IF cType == "N"
            nSum += aRow[ 1 ] * aRow[ 2 ]
            nZero += iif( aRow[ 1 ] == 0, aRow[ 2 ], 0 )
            nNegative += iif( aRow[ 1 ] < 0, aRow[ 2 ], 0 )
         ELSEIF hb_isString( aRow[ 1 ] )
            nLong := Max( nLong, Len( aRow[ 1 ] ) )
            nShort := iif( nShort == NIL, Len( aRow[ 1 ] ), Min( nShort, Len( aRow[ 1 ] ) ) )
         ENDIF
      ENDIF
   NEXT
   IF cType == "L"
      FOR EACH aRow IN aFull
         Line( aOut, iif( aRow[ 1 ], "Yes (T)", "No (F)" ), Number( aRow[ 2 ] ) + Share( aRow[ 2 ], nAll ) )
      NEXT
      RETURN aOut
   ENDIF
   IF cType == "N"
      Line( aOut, "Zero", Number( nZero ) + Share( nZero, nAll ) )
      Line( aOut, "Negative", Number( nNegative ) + Share( nNegative, nAll ) )
   ELSE
      Line( aOut, "Filled in", Number( nFull ) + Share( nFull, nAll ) )
      Line( aOut, "Empty", Number( nAll - nFull ) + Share( nAll - nFull, nAll ) )
   ENDIF
   IF nFull == 0
      RETURN aOut
   ENDIF
   Line( aOut, "Different values", Len( aFull ) )
   Line( aOut, "Only once", nOnce )
   IF aTop[ 2 ] > 1
      Line( aOut, "Most frequent", RtShown( aTop[ 1 ], 40 ) + "  (" + Number( aTop[ 2 ] ) + "x)" )
   ENDIF
   Line( aOut, "Smallest", RtShown( aFull[ 1 ][ 1 ], 50 ) )
   Line( aOut, "Largest", RtShown( ATail( aFull )[ 1 ], 50 ) )
   IF cType $ "ND"
      Line( aOut, "Median", iif( cType == "N", Number( Median( aFull, nFull ) ), RtShown( Median( aFull, nFull ) ) ) )
   ENDIF
   IF cType == "N"
      nMean := nSum / nFull
      AEval( aFull, {| a | nPart += ( a[ 1 ] - nMean ) ^ 2 * a[ 2 ] } )
      Line( aOut, "Sum", Number( nSum ) )
      Line( aOut, "Average", Number( nMean ) )
      Line( aOut, "Standard deviation", Number( Sqrt( nPart / nFull ) ) )
   ELSEIF cType == "D"
      Line( aOut, "Range of days", ATail( aFull )[ 1 ] - aFull[ 1 ][ 1 ] )
   ELSEIF nShort != NIL
      Line( aOut, "Shortest text", nShort )
      Line( aOut, "Longest text", nLong )
   ENDIF

   RETURN aOut

STATIC PROCEDURE Line( aOut, cName, xValue )

   AAdd( aOut, { cName, iif( hb_isNumeric( xValue ), Number( xValue ), xValue ) } )

   RETURN

/* A number without the zeros at its end, at most four decimals. */
STATIC FUNCTION Number( nValue )

   LOCAL cText := LTrim( Str( Round( nValue, 4 ), 30, 4 ) )

   DO WHILE Right( cText, 1 ) == "0"
      cText := Left( cText, Len( cText ) - 1 )
   ENDDO

   RETURN iif( Right( cText, 1 ) == ".", Left( cText, Len( cText ) - 1 ), cText )

FUNCTION RtNumber( nValue )

   RETURN Number( nValue )

STATIC FUNCTION Share( nPart, nAll )

   RETURN "  (" + LTrim( Str( nPart / nAll * 100, 8, 1 ) ) + " %)"

/* The value in the middle; between two numbers their average, of two dates
   the first one. */
STATIC FUNCTION Median( aRows, nCount )

   LOCAL xLow := Nth( aRows, Int( ( nCount + 1 ) / 2 ) ), xHigh

   IF nCount % 2 == 0 .AND. hb_isNumeric( xLow )
      xHigh := Nth( aRows, nCount / 2 + 1 )
      RETURN ( xLow + xHigh ) / 2
   ENDIF

   RETURN xLow

STATIC FUNCTION Nth( aRows, nWanted )

   LOCAL n := 0, nSeen := 0

   DO WHILE nSeen < nWanted
      nSeen += aRows[ ++n ][ 2 ]
   ENDDO

   RETURN aRows[ n ][ 1 ]

/* ------------------------------------------------------------------ */
/* Duplicates                                                          */
/* ------------------------------------------------------------------ */

/* The key of a record from some of its fields, NIL when all of them are
   empty. lFold: capital and small letters and spaces do not matter. */
FUNCTION RtKey( aFields, lFold )

   LOCAL cKey := "", nField, xValue, lEmpty := .T.

   FOR EACH nField IN aFields
      xValue := FieldGet( nField )
      lEmpty := lEmpty .AND. Empty( xValue ) .AND. ! hb_isLogical( xValue )
      IF hb_isString( xValue )
         xValue := iif( lFold, Squeeze( Upper( AllTrim( xValue ) ) ), RTrim( xValue ) )
      ELSEIF hb_isDate( xValue ) .AND. ValType( xValue ) == "D"
         xValue := DToS( xValue )
      ELSE
         xValue := AllTrim( DbuText( xValue ) )
      ENDIF
      cKey += iif( cKey == "" .AND. HB_EnumIndex() == 1, "", Chr( 0 ) ) + xValue
   NEXT

   RETURN iif( lEmpty, NIL, cKey )

/* One space between words. */
STATIC FUNCTION Squeeze( cText )

   DO WHILE "  " $ cText
      cText := StrTran( cText, "  ", " " )
   ENDDO

   RETURN cText

/* Finds the records with the same key; bKey returns a text or NIL to leave
   the record out. The deleted records do not count. Returns { "records",
   "extra" (all but the first ones), "groups" => { { records... } } }, the
   groups in the order of their keys. */
FUNCTION RtDuplicates( bKey, hScope, bProgress )

   LOCAL aKeys := {}, cKey, aGroups := {}, aRow, cLast := NIL, aGroup := {}, nExtra := 0, nCount

   nCount := RtWalk( hScope, {|| iif( Deleted() .OR. ( cKey := Eval( bKey ) ) == NIL, NIL, AAdd( aKeys, { cKey, 1, RecNo() } ) ) }, bProgress )
   SortBytes( aKeys )
   FOR EACH aRow IN aKeys
      IF cLast != NIL .AND. cLast == aRow[ 1 ]
         IF Len( aGroup ) == 1
            AAdd( aGroups, { cLast, aGroup } )
         ENDIF
         AAdd( aGroup, aRow[ 3 ] )
         nExtra++
      ELSE
         cLast := aRow[ 1 ]
         aGroup := { aRow[ 3 ] }
      ENDIF
   NEXT
   ASort( aGroups,,, {| a, b | a[ 1 ] < b[ 1 ] } )
   AEval( aGroups, {| a, n | aGroups[ n ] := a[ 2 ] } )

   RETURN { "records" => nCount, "extra" => nExtra, "groups" => aGroups }

/* All records of the groups but the first ones. */
FUNCTION RtExtra( aGroups )

   LOCAL aOut := {}, aGroup, n

   FOR EACH aGroup IN aGroups
      FOR n := 2 TO Len( aGroup )
         AAdd( aOut, aGroup[ n ] )
      NEXT
   NEXT

   RETURN aOut
