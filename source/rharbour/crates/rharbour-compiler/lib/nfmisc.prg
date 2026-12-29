/*
 * nfmisc.prg – functions of the Nanforum library (FT_*) for arrays,
 * strings, numbers, bits, conversions, printer codes, disks and settings.
 *
 * After the documentation of Nanforum and the behaviour of Harbour
 * (`contrib/hbnf`) and xHarbour (`contrib/libnf`); the code is rHarbour's
 * own.
 */

#include "fileio.ch"
#include "set.ch"

#define ESC  Chr( 27 )

STATIC s_nSeed, s_bTick, s_nTickMs := 0, s_nTickLast := 0, s_hTick

/* ----- arrays -------------------------------------------------------- */

/* The bounds of a part of an array, moved into the array. */
STATIC PROCEDURE ArrayRange( aArray, nStart, nEnd )

   nEnd := Max( 1, Min( iif( nEnd == NIL, Len( aArray ), nEnd ), Len( aArray ) ) )
   nStart := Max( 1, Min( iif( nStart == NIL, 1, nStart ), nEnd ) )

   RETURN

/* FT_ASum(): the sum of numbers and of the lengths of strings. */
FUNCTION FT_ASum( aArray, nStart, nEnd )

   LOCAL nSum := 0

   ArrayRange( aArray, @nStart, @nEnd )
   AEval( aArray, {| x | nSum += iif( HB_ISNUMERIC( x ), x, ;
      iif( HB_ISSTRING( x ), Len( x ), 0 ) ) }, nStart, nEnd - nStart + 1 )

   RETURN nSum

FUNCTION FT_AAvg( aArray, nStart, nEnd )

   IF ! HB_ISARRAY( aArray ) .OR. Empty( aArray )
      RETURN 0
   ENDIF
   ArrayRange( aArray, @nStart, @nEnd )

   RETURN FT_ASum( aArray, nStart, nEnd ) / ( nEnd - nStart + 1 )

FUNCTION FT_AMedian( aArray, nStart, nEnd )

   LOCAL aPart, nLen, nHalf

   ArrayRange( aArray, @nStart, @nEnd )
   nLen := nEnd - nStart + 1
   aPart := ASort( ACopy( aArray, Array( nLen ), nStart, nLen ) )
   nHalf := Int( nLen / 2 )
   IF nLen % 2 == 0
      RETURN Int( ( aPart[ nHalf ] + aPart[ nHalf + 1 ] ) / 2 )
   ENDIF

   RETURN aPart[ nHalf + 1 ]

/* FT_ANoMatches( aArray, bCompare, [nStart], [nEnd] ) */
FUNCTION FT_ANoMatches( aArray, bCompare, nStart, nEnd )

   LOCAL nCount := 0

   ArrayRange( aArray, @nStart, @nEnd )
   AEval( aArray, {| x | iif( Eval( bCompare, x ), nCount++, NIL ) }, ;
      nStart, nEnd - nStart + 1 )

   RETURN nCount

FUNCTION FT_ADesSort( aArray, nStart, nEnd )

   ArrayRange( aArray, @nStart, @nEnd )

   /* nEnd counts the elements here, as in the originals */
   RETURN ASort( aArray, nStart, nEnd, {| x, y | x > y } )

/* FT_AAddition( aList1, aList2, [lTrim], [lCaseSens] ): the first list
   and what the second one has more. */
FUNCTION FT_AAddition( aList1, aList2, lTrim, lCase )

   LOCAL aRet := AClone( aList1 ), x, xKey
   LOCAL bKey := {| c | c := iif( lTrim, AllTrim( c ), c ), iif( lCase, c, Upper( c ) ) }

   lTrim := iif( lTrim == NIL, .T., lTrim )
   lCase := iif( lCase == NIL, .T., lCase )
   FOR EACH x IN aList2
      xKey := Eval( bKey, x )
      IF AScan( aList1, {| c | Eval( bKey, c ) == xKey } ) == 0
         AAdd( aRet, x )
      ENDIF
   NEXT

   RETURN aRet

/* The length of an element on the screen. */
STATIC FUNCTION ShownLen( xElement, nColumn )

   IF HB_ISSTRING( xElement )
      RETURN Len( xElement )
   ELSEIF HB_ISARRAY( xElement )
      xElement := xElement[ nColumn ]
   ENDIF

   RETURN Len( LTrim( Transform( xElement, "@X" ) ) )

STATIC FUNCTION ShownLens( aArray, nColumn, nStart, nCount )

   LOCAL aLen := {}

   nColumn := iif( nColumn == NIL, 1, nColumn )
   nStart := iif( nStart == NIL, 1, nStart )
   AEval( aArray, {| x | AAdd( aLen, ShownLen( x, nColumn ) ) }, nStart, nCount )

   RETURN aLen

/* FT_AEMaxLen( aArray, [nColumn], [nStart], [nCount] ) */
FUNCTION FT_AEMaxLen( aArray, nColumn, nStart, nCount )

   LOCAL nMax := 0

   AEval( ShownLens( aArray, nColumn, nStart, nCount ), {| n | nMax := Max( nMax, n ) } )

   RETURN nMax

FUNCTION FT_AEMinLen( aArray, nColumn, nStart, nCount )

   LOCAL nMin := 65519

   AEval( ShownLens( aArray, nColumn, nStart, nCount ), {| n | nMin := Min( nMin, n ) } )

   RETURN nMin

/* FT_SaveArr( aArray, cFile, @nError ): each element as its type, the
   length in four bytes and the text; a block cannot be saved. Dates are
   written as DToS(). */
FUNCTION FT_SaveArr( aArray, cFile, nError )

   LOCAL nHandle := FCreate( cFile ), lOk

   nError := FError()
   IF nHandle == F_ERROR
      RETURN .F.
   ENDIF
   lOk := ArrWrite( nHandle, aArray, @nError )
   FClose( nHandle )

   RETURN lOk

STATIC FUNCTION ArrWrite( nHandle, xValue, nError )

   LOCAL cType := Left( ValType( xValue ), 1 ), cData := "", lOk := .T., x

   SWITCH cType
   CASE "C"
   CASE "M"
      cType := "C"
      cData := xValue
      EXIT
   CASE "D"
      cData := PadR( DToS( xValue ), 8 )
      EXIT
   CASE "T"
      cType := "D"
      cData := PadR( DToS( xValue ), 8 )
      EXIT
   CASE "L"
      cData := iif( xValue, "T", "F" )
      EXIT
   CASE "N"
      cData := Str( xValue )
      EXIT
   CASE "A"
   CASE "U"
      EXIT
   OTHERWISE
      lOk := .F.
   ENDSWITCH

   IF FWrite( nHandle, cType + L2Bin( iif( cType == "A", Len( xValue ), Len( cData ) ) ) + cData ) != 5 + Len( cData )
      nError := FError()
      RETURN .F.
   ENDIF
   IF cType == "A"
      FOR EACH x IN xValue
         lOk := ArrWrite( nHandle, x, @nError ) .AND. lOk
      NEXT
   ENDIF

   RETURN lOk

FUNCTION FT_RestArr( cFile, nError )

   LOCAL nHandle := FOpen( cFile ), aArray

   nError := FError()
   IF nHandle == F_ERROR
      RETURN {}
   ENDIF
   aArray := ArrRead( nHandle, @nError )
   FClose( nHandle )

   RETURN aArray

STATIC FUNCTION ArrRead( nHandle, nError )

   LOCAL cType := FReadStrX( nHandle, 1 ), cLen := FReadStrX( nHandle, 4 )
   LOCAL nLen, cData, aArray, i

   nError := FError()
   IF Len( cLen ) < 4
      RETURN NIL
   ENDIF
   nLen := Bin2L( cLen )
   IF cType == "A"
      aArray := {}
      FOR i := 1 TO nLen
         IF hb_FEof( nHandle )
            EXIT
         ENDIF
         AAdd( aArray, ArrRead( nHandle, @nError ) )
      NEXT
      RETURN aArray
   ENDIF
   cData := FReadStrX( nHandle, nLen )
   nError := FError()

   SWITCH cType
   CASE "C"
      RETURN cData
   CASE "D"
      RETURN iif( Empty( hb_SToD( cData ) ), CToD( cData ), hb_SToD( cData ) )
   CASE "L"
      RETURN cData == "T"
   CASE "N"
      RETURN Val( cData )
   ENDSWITCH

   RETURN NIL

/* nLen bytes of a file, zero bytes included. */
STATIC FUNCTION FReadStrX( nHandle, nLen )

   LOCAL cData := Space( nLen )

   nLen := FRead( nHandle, @cData, nLen )

   RETURN Left( cData, nLen )

/* ----- strings ------------------------------------------------------- */

/* FT_At2( cSearch, cTarget, [nOccurs], [lCaseSens] ): the last place when
   there are less than nOccurs. */
FUNCTION FT_At2( cSearch, cTarget, nOccurs, lCase )

   LOCAL nPos := 0, nNext

   IF lCase != NIL .AND. ! lCase
      cSearch := Upper( cSearch )
      cTarget := Upper( cTarget )
   ENDIF
   FOR nOccurs := iif( nOccurs == NIL, 1, nOccurs ) TO 1 STEP -1
      IF ( nNext := hb_At( cSearch, cTarget, nPos + 1 ) ) == 0
         EXIT
      ENDIF
      nPos := nNext
   NEXT

   RETURN nPos

FUNCTION FT_RAt2( cSearch, cTarget, nOccurs, lCase )

   LOCAL nPos := 0

   IF lCase != NIL .AND. ! lCase
      cSearch := Upper( cSearch )
      cTarget := Upper( cTarget )
   ENDIF
   FOR nOccurs := iif( nOccurs == NIL, 1, nOccurs ) TO 1 STEP -1
      IF ( nPos := RAt( cSearch, cTarget ) ) == 0
         EXIT
      ENDIF
      cTarget := Left( cTarget, nPos - 1 )
   NEXT

   RETURN nPos

/* FT_FindITh( cSearch, cString, nOccurs, [lIgnoreCase] ): without
   overlapping; the case does not matter by default. */
FUNCTION FT_FindITh( cSearch, cString, nOccurs, lNoCase )

   LOCAL nPos := 0, i

   IF ! HB_ISLOGICAL( lNoCase ) .OR. lNoCase
      cSearch := Upper( cSearch )
      cString := Upper( cString )
   ENDIF
   FOR i := 1 TO nOccurs
      nPos := hb_At( cSearch, cString, iif( i == 1, 1, nPos + Len( cSearch ) ) )
      IF nPos == 0
         EXIT
      ENDIF
   NEXT

   RETURN nPos

FUNCTION FT_NoOccur( cSearch, cString, lNoCase )

   IF ! HB_ISLOGICAL( lNoCase ) .OR. lNoCase
      cSearch := Upper( cSearch )
      cString := Upper( cString )
   ENDIF
   IF Len( cSearch ) == 0
      RETURN 0
   ENDIF

   RETURN Int( ( Len( cString ) - Len( StrTran( cString, cSearch ) ) ) / Len( cSearch ) )

/* FT_Proper( cString ): capitals at the beginning of words and after "Mc". */
FUNCTION FT_Proper( cString )

   LOCAL cRet := "", c, cPrev := " ", i

   IF ! HB_ISSTRING( cString )
      RETURN ""
   ENDIF
   FOR i := 1 TO Len( cString )
      c := SubStr( cString, i, 1 )
      IF cPrev $ " -'" .OR. ( i > 2 .AND. SubStr( cString, i - 2, 2 ) == "Mc" )
         cRet += Upper( c )
      ELSE
         cRet += Lower( c )
      ENDIF
      cPrev := c
   NEXT

   RETURN cRet

/* FT_Metaph( cName, [nSize] ): the metaphone of a name. The order of the
   steps gives the code, so that it fits the ones stored in indexes. */
FUNCTION FT_Metaph( cName, nSize )

   LOCAL cMeta := " ", c, aStep, i

   STATIC s_aStart := { ;
      { " KN", " N" }, { " GN", " N" }, { " PN", " N" }, { " AE", " E" }, ;
      { " X", " S" }, { " WR", " R" }, { " WHO", " H" }, { " WH", " W" }, ;
      { " MCG", " MK" }, { " MC", " MK" }, { " MACG", " MK" }, { " MAC", " MK" }, ;
      { " GI", " K" }, { "MB ", "M " }, { "NG ", "N " } }
   STATIC s_aPairs := { ;
      { "BB", "B" }, { "CC", "CH" }, { "DD", "T" }, { "FF", "F" }, { "GG", "K" }, ;
      { "KK", "K" }, { "LL", "L" }, { "MM", "M" }, { "NN", "N" }, { "PP", "P" }, ;
      { "RR", "R" }, { "SS", "S" }, { "TT", "T" }, { "XX", "KS" }, { "ZZ", "S" }, ;
      { "DGE", "J" }, { "DGY", "J" }, { "DGI", "J" }, { "GI", "J" }, { "GE", "J" }, ;
      { "GY", "J" }, { "X", "KS" }, { "ISCH", "IX" }, { "SCH", "SK" }, { "CIA", "X" }, ;
      { "SIO", "X" }, { "SIA", "X" }, { "SH", "X" }, { "TIA", "X" }, { "TIO", "X" }, ;
      { "TCH", "X" }, { "CH", "X" }, { "SCI", "S" }, { "SCE", "S" }, { "SCY", "S" }, ;
      { "CI", "S" }, { "CE", "S" }, { "CY", "S" }, { "Z", "S" }, { "TH", "0" } }
   /* "v" is any vowel, "#" a Y before one */
   STATIC s_aVowels := { ;
      { "Yv", "#" }, { "Y", "" }, { "#", "Yv" }, { "GHv", "G" }, { "vGHT", "T" }, ;
      { "vGH", "W" }, { "GN", "N" }, { "G", "K" }, { "vHv", "H" }, { "vH", "" }, ;
      { "PH", "F" }, { "V", "F" }, { "D", "T" }, { "CK", "K" }, { "Q", "K" }, ;
      { "C", "K" }, { "v", "" } }

   FOR EACH c IN Upper( AllTrim( iif( cName == NIL, "", cName ) ) )
      IF c == " " .OR. IsAlpha( c )
         cMeta += c
      ENDIF
   NEXT
   cMeta += " "

   FOR EACH aStep IN s_aStart
      cMeta := StrTran( cMeta, aStep[ 1 ], aStep[ 2 ] )
   NEXT
   IF " " $ SubStr( cMeta, 2, Len( cMeta ) - 2 )
      cMeta := " " + StrTran( cMeta, " " ) + " "
   ENDIF
   FOR EACH aStep IN s_aPairs
      /* the original looks for a C here, not for SIA */
      IF !( aStep[ 1 ] == "SIA" ) .OR. "C" $ cMeta
         cMeta := StrTran( cMeta, aStep[ 1 ], aStep[ 2 ] )
      ENDIF
   NEXT
   FOR i := 3 TO Len( cMeta )
      IF SubStr( cMeta, i, 1 ) $ "AEIOU"
         cMeta := Stuff( cMeta, i, 1, "v" )
      ENDIF
   NEXT
   FOR EACH aStep IN s_aVowels
      cMeta := StrTran( cMeta, aStep[ 1 ], aStep[ 2 ] )
   NEXT

   RETURN PadR( AllTrim( cMeta ), iif( nSize == NIL, 4, nSize ) )

/* ----- numbers ------------------------------------------------------- */

FUNCTION FT_GCD( nNumber1, nNumber2 )

   LOCAL nRest

   IF nNumber1 == 0 .OR. nNumber2 == 0
      RETURN 0
   ENDIF
   nNumber1 := Abs( nNumber1 )
   nNumber2 := Abs( nNumber2 )
   DO WHILE ( nRest := nNumber1 % nNumber2 ) > 0
      nNumber1 := nNumber2
      nNumber2 := nRest
   ENDDO

   RETURN nNumber2

/* FT_NetPV( nInvestment, nRate, aCashFlow, [nCount] ) */
FUNCTION FT_NetPV( nInvestment, nRate, aCashFlow, nCount )

   LOCAL nValue := 0

   AEval( aCashFlow, {| n, i | nValue += n / ( 1 + nRate / 100 ) ^ i }, 1, nCount )

   RETURN nValue - nInvestment

/* FT_Rand1( nMax ): a random number from 0 up to nMax. */
FUNCTION FT_Rand1( nMax )

   IF s_nSeed == NIL
      s_nSeed := Int( Seconds() * 100 )
   ENDIF
   s_nSeed := ( s_nSeed * 31415621 + 1 ) % 100000000

   RETURN nMax * s_nSeed / 100000000

/* FT_Round( nNumber, [nTo], [cType], [cDirection], [nError] ): to nTo
   decimals ("D"), to the nearest 1/nTo ("F") or to a multiple of nTo
   ("W"); "N"ormally, "U"p or "D"own. */
FUNCTION FT_Round( nNumber, nTo, cType, cDirection, nError )

   LOCAL nResult := Abs( nNumber ), nShift

   nTo := iif( nTo == NIL, 2, nTo )
   cType := Left( iif( cType == NIL, "D", cType ), 1 )
   cDirection := Left( iif( cDirection == NIL, "N", cDirection ), 1 )
   nError := iif( nError == NIL, iif( nTo == 0, 0, 1 / nTo ^ 2 ), nError )

   IF cType == "W" .OR. Int( nTo ) == 0
      nTo := Max( iif( cType == "W", nTo, Int( nTo ) ), 1 )
      DO CASE
      CASE cDirection == "U"
         nResult := Int( nResult / nTo ) * nTo + nTo
      CASE cDirection == "D"
         nResult := Int( nResult / nTo ) * nTo
      OTHERWISE
         nResult := Int( ( nResult + nTo / 2 ) / nTo ) * nTo
      ENDCASE
   ELSE
      nTo := iif( cType == "D", 10 ^ Int( nTo ), Int( nTo ) )
      IF Abs( Int( nResult * nTo ) - nResult * nTo ) > nError
         nShift := iif( cDirection == "U", 0.5, iif( cDirection == "D", -0.5, 0 ) )
         nResult := Int( nTo * ( nResult + nShift / nTo ) + 0.5 + nError ) / nTo
      ENDIF
   ENDIF

   RETURN iif( nNumber < 0, -nResult, nResult )

/* FT_NToW( nAmount ): a whole number in English words. */
FUNCTION FT_NToW( nAmount )

   LOCAL cRet := "", nGroup, nScale := 1

   STATIC s_aScale := { "", " Thousand", " Million", " Billion", " Trillion", " Quadrillion" }

   nAmount := Int( Abs( nAmount ) )
   DO WHILE nAmount > 0 .AND. nScale <= Len( s_aScale )
      nGroup := Int( nAmount % 1000 )
      IF nGroup > 0
         cRet := HundredsToW( nGroup ) + s_aScale[ nScale ] + cRet
      ENDIF
      nAmount := Int( nAmount / 1000 )
      nScale++
   ENDDO

   RETURN LTrim( cRet )

STATIC FUNCTION HundredsToW( nGroup )

   LOCAL cRet := "", nRest := nGroup % 100

   STATIC s_aOnes := { "One", "Two", "Three", "Four", "Five", "Six", "Seven", ;
      "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen", "Fourteen", ;
      "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen" }
   STATIC s_aTens := { "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", ;
      "Seventy", "Eighty", "Ninety" }

   IF nGroup >= 100
      cRet += " " + s_aOnes[ Int( nGroup / 100 ) ] + " Hundred"
   ENDIF
   IF nRest >= 20
      cRet += " " + s_aTens[ Int( nRest / 10 ) ]
      nRest := nRest % 10
   ENDIF
   IF nRest > 0
      cRet += " " + s_aOnes[ nRest ]
   ENDIF

   RETURN cRet

/* FT_D2E( nNumber, [nPrecision] ): "1.234560E3". */
FUNCTION FT_D2E( nDec, nPrecision )

   LOCAL nExp := 0

   nPrecision := iif( nPrecision == NIL, 6, nPrecision )
   IF nDec != 0
      nExp := Floor( Log10( Abs( nDec ) ) )
      nDec /= 10 ^ nExp
      IF Round( Abs( nDec ), nPrecision ) >= 10
         nDec /= 10
         nExp++
      ELSEIF Round( Abs( nDec ), nPrecision ) < 1
         nDec *= 10
         nExp--
      ENDIF
   ENDIF

   RETURN LTrim( Str( nDec, nPrecision + 3, nPrecision ) ) + "E" + hb_ntos( Int( nExp ) )

FUNCTION FT_E2D( cNumber )

   LOCAL nAt := At( "E", cNumber )

   RETURN Val( Left( cNumber, nAt - 1 ) ) * 10 ^ Val( SubStr( cNumber, nAt + 1 ) )

FUNCTION FT_Hex2Dec( cHex )
   RETURN hb_HexToNum( cHex )

/* FT_Dec2Bin( nByte ): eight digits. */
FUNCTION FT_Dec2Bin( nNumber )

   LOCAL cRet := "", i

   FOR i := 7 TO 0 STEP -1
      cRet += iif( hb_bitTest( nNumber, i ), "1", "0" )
   NEXT

   RETURN cRet

/* FT_Sqzn( nValue, [nSize], [nDecimals] ): a number packed with two
   digits in a byte; the highest bit of the first byte is the sign. */
FUNCTION FT_Sqzn( nValue, nSize, nDecimals )

   LOCAL cDigits, cRet := "", i

   nSize := EvenSize( nSize )
   nDecimals := iif( nDecimals == NIL, 0, nDecimals )
   cDigits := StrTran( Str( Abs( nValue * 10 ^ nDecimals ), nSize, 0 ), " ", "0" )
   FOR i := 1 TO nSize STEP 2
      cRet += Chr( Val( SubStr( cDigits, i, 2 ) ) + iif( i == 1 .AND. nValue < 0, 128, 0 ) )
   NEXT

   RETURN cRet

FUNCTION FT_Unsqzn( cPacked, nSize, nDecimals )

   LOCAL cDigits, i, lMinus := Asc( cPacked ) > 127

   nSize := EvenSize( nSize )
   nDecimals := iif( nDecimals == NIL, 0, nDecimals )
   cDigits := StrZero( Asc( cPacked ) % 128, 2 )
   FOR i := 2 TO Len( cPacked )
      cDigits += StrZero( Asc( SubStr( cPacked, i, 1 ) ), 2 )
   NEXT
   cDigits := Left( cDigits, nSize - nDecimals ) + "." + SubStr( cDigits, nSize - nDecimals + 1 )

   RETURN Val( cDigits ) * iif( lMinus, -1, 1 )

STATIC FUNCTION EvenSize( nSize )
   RETURN iif( nSize == NIL, 10, nSize + nSize % 2 )

/* FT_Descend( xValue ): a key for an index in descending order. */
FUNCTION FT_Descend( xValue )

   LOCAL cRet, c

   SWITCH ValType( xValue )
   CASE "N"
      RETURN 0 - xValue
   CASE "D"
   CASE "T"
      RETURN 5231808 - ( xValue - hb_SToD( "00010101" ) + 1721426 )
   CASE "L"
      RETURN ! xValue
   CASE "C"
   CASE "M"
      cRet := ""
      FOR EACH c IN xValue
         cRet += Chr( ( 256 - Asc( c ) ) % 256 )
      NEXT
      RETURN cRet
   ENDSWITCH

   RETURN NIL

/* ----- bits of a byte ------------------------------------------------ */

STATIC FUNCTION ByteOp( cByte1, xByte2, cType, bOp )

   IF HB_ISSTRING( cByte1 ) .AND. ValType( xByte2 ) == cType
      RETURN Chr( hb_bitAnd( Eval( bOp, Asc( cByte1 ), iif( cType == "C", Asc( xByte2 ), xByte2 ) ), 255 ) )
   ENDIF

   RETURN NIL

FUNCTION FT_BitSet( cByte, nBit )
   RETURN ByteOp( cByte, nBit, "N", {| n, b | hb_bitSet( n, b ) } )

FUNCTION FT_BitClr( cByte, nBit )
   RETURN ByteOp( cByte, nBit, "N", {| n, b | hb_bitReset( n, b ) } )

FUNCTION FT_ByteAnd( cByte1, cByte2 )
   RETURN ByteOp( cByte1, cByte2, "C", {| n, m | hb_bitAnd( n, m ) } )

FUNCTION FT_ByteOr( cByte1, cByte2 )
   RETURN ByteOp( cByte1, cByte2, "C", {| n, m | hb_bitOr( n, m ) } )

FUNCTION FT_ByteXor( cByte1, cByte2 )
   RETURN ByteOp( cByte1, cByte2, "C", {| n, m | hb_bitXor( n, m ) } )

FUNCTION FT_ByteNot( cByte )
   RETURN ByteOp( cByte, 0, "N", {| n | hb_bitNot( n ) } )

FUNCTION FT_ByteNeg( cByte )
   RETURN ByteOp( cByte, 0, "N", {| n | 256 - n } )

FUNCTION FT_IsBit( cByte, nBit )

   IF HB_ISSTRING( cByte ) .AND. HB_ISNUMERIC( nBit )
      RETURN hb_bitTest( Asc( cByte ), nBit )
   ENDIF

   RETURN NIL

FUNCTION FT_IsBitOn( nWord, nBit )
   RETURN hb_bitTest( nWord, nBit )

FUNCTION FT_Byt2Bit( cByte )
   RETURN iif( HB_ISSTRING( cByte ), FT_Dec2Bin( Asc( cByte ) ), NIL )

FUNCTION FT_Byt2Hex( cByte )
   RETURN iif( HB_ISSTRING( cByte ), hb_StrToHex( Left( cByte, 1 ) ) + "h", NIL )

/* ----- conversions --------------------------------------------------- */

/* FT_XToY( xValue, cType, [lYesNo] ): the value as another type. */
FUNCTION FT_XToY( xValue, cType, lYesNo )

   LOCAL cFrom := ValType( xValue )

   IF cFrom == cType .OR. ( cFrom == "M" .AND. cType == "C" )
      RETURN xValue
   ENDIF

   DO CASE
   CASE cType == "C"
      SWITCH cFrom
      CASE "N"
         RETURN hb_ntos( xValue )
      CASE "D"
         RETURN DToC( xValue )
      CASE "L"
         RETURN iif( xValue, ".T.", ".F." )
      ENDSWITCH
      RETURN ""
   CASE cType == "D"
      SWITCH cFrom
      CASE "C"
      CASE "M"
         RETURN CToD( xValue )
      CASE "N"
         RETURN hb_SToD( "01000101" ) + xValue
      CASE "L"
         RETURN iif( xValue, Date(), hb_SToD( "" ) )
      ENDSWITCH
      RETURN hb_SToD( "" )
   CASE cType == "N"
      SWITCH cFrom
      CASE "C"
      CASE "M"
         RETURN Val( xValue )
      CASE "D"
         RETURN xValue - hb_SToD( "01000101" )
      CASE "L"
         RETURN iif( xValue, 1, 0 )
      ENDSWITCH
      RETURN 0
   CASE cType == "L"
      SWITCH cFrom
      CASE "C"
      CASE "M"
         RETURN Upper( xValue ) == iif( lYesNo != NIL .AND. lYesNo, "Y", ".T." )
      CASE "D"
         RETURN ! Empty( xValue )
      CASE "N"
         RETURN xValue != 0
      ENDSWITCH
      RETURN .F.
   CASE cType == "A"
      RETURN { xValue }
   CASE cType == "B"
      RETURN {|| xValue }
   ENDCASE

   RETURN xValue

/* ----- printer codes ------------------------------------------------- */

/* FT_EscCode( "\027E" ): \nnn is the character with the code nnn, \\ a
   backslash. */
FUNCTION FT_EscCode( cInput )

   LOCAL cRet := "", i := 1, cCode

   DO WHILE i <= Len( cInput )
      cCode := SubStr( cInput, i + 1, 3 )
      DO CASE
      CASE !( SubStr( cInput, i, 1 ) == "\" )
         cRet += SubStr( cInput, i++, 1 )
      CASE Len( cCode ) == 3 .AND. IsDigit( cCode ) .AND. ;
           IsDigit( SubStr( cCode, 2 ) ) .AND. IsDigit( SubStr( cCode, 3 ) )
         cRet += Chr( Val( cCode ) )
         i += 4
      CASE Left( cCode, 1 ) == "\"
         cRet += "\"
         i += 2
      OTHERWISE
         cRet += "\"
         i++
      ENDCASE
   ENDDO

   RETURN cRet

/* FT_PChr( cList ): codes for an Epson printer from a list of numbers,
   &hex numbers, "strings" and /NAMES separated by commas. */
FUNCTION FT_PChr( cList )

   LOCAL cRet := "", cPart, aName, nEnd

   /* the first name that the item begins with counts */
   STATIC s_aNames

   IF s_aNames == NIL
      s_aNames := { ;
         { "/GRAPHIC", ESC + "t" + Chr( 1 ) }, { "/ITALIC", ESC + "t" + Chr( 0 ) }, ;
         { "/PICTURE", ESC + "t" + Chr( 1 ) + ESC + "x" + Chr( 1 ) + ESC + "k" + Chr( 1 ) + ESC + "M" + ESC + "U" }, ;
         { "/COND", Chr( 15 ) }, { "/SI", Chr( 15 ) }, ;
         { "/ROMAN", ESC + "k" + Chr( 0 ) }, { "/SANS", ESC + "k" + Chr( 1 ) }, ;
         { "/NLQ", ESC + "x" + Chr( 1 ) }, { "/DRAFT", ESC + "x" + Chr( 0 ) }, ;
         { "/ELITE", ESC + "M" }, { "/PICA", ESC + "P" }, ;
         { "/EMPHOFF", ESC + "F" }, { "/EMPH", ESC + "E" }, ;
         { "/1/6", ESC + "2" }, { "/1/8", ESC + "0" }, ;
         { "/SKIPOFF", ESC + "O" }, { "/SKIP", ESC + "N" }, ;
         { "/FF", Chr( 12 ) }, { "/EJECT", Chr( 12 ) }, ;
         { "/INIT", ESC + "@" }, { "/RESET", ESC + "@" }, ;
         { "/SPANISH", ESC + "R" + Chr( 12 ) }, { "/USA", ESC + "R" + Chr( 0 ) }, ;
         { "/ONE", ESC + "U" + Chr( 1 ) }, { "/TWO", ESC + "U" + Chr( 0 ) }, ;
         { "/FAST", ESC + "s" + Chr( 0 ) }, { "/SLOW", ESC + "s" + Chr( 1 ) }, ;
         { "/OFF", Chr( 19 ) }, { "/ON", Chr( 17 ) }, ;
         { "/BEEP", Chr( 7 ) }, { "/BELL", Chr( 7 ) }, { "/CAN", Chr( 24 ) } }
   ENDIF

   cList := RTrim( cList )
   DO WHILE ! Empty( cList )
      IF Left( cList, 1 ) == '"' .AND. ( nEnd := hb_At( '"', cList, 2 ) ) > 0
         cRet += SubStr( cList, 2, nEnd - 2 )
         nEnd := hb_At( ",", cList, nEnd )
         cPart := ""
      ELSE
         nEnd := At( ",", cList )
         cPart := iif( nEnd == 0, cList, Left( cList, nEnd - 1 ) )
         IF cPart == "" .OR. cPart == "~"
            EXIT
         ENDIF
      ENDIF
      DO CASE
      CASE Left( cPart, 1 ) == "&"
         cPart := Upper( SubStr( cPart, 2, 2 ) )
         IF Left( cPart, 1 ) $ "0123456789ABCDEF"
            IF !( Right( cPart, 1 ) $ "0123456789ABCDEF" )
               cPart := Left( cPart, 1 )
            ENDIF
            cRet += Chr( hb_HexToNum( cPart ) )
         ENDIF
      CASE Left( cPart, 1 ) == "/"
         FOR EACH aName IN s_aNames
            IF Left( Upper( cPart ), Len( aName[ 1 ] ) ) == aName[ 1 ]
               cRet += aName[ 2 ]
               EXIT
            ENDIF
         NEXT
      CASE ( Val( cPart ) > 0 .AND. Val( cPart ) < 256 ) .OR. cPart == "0"
         cRet += Chr( Val( cPart ) )
      ENDCASE
      cList := iif( nEnd == 0, "", SubStr( cList, nEnd + 1 ) )
   ENDDO

   RETURN cRet

/* ----- disks and files ----------------------------------------------- */

STATIC FUNCTION DrivePath( xDrive )

   IF HB_ISSTRING( xDrive ) .AND. ! Empty( xDrive )
      RETURN Left( xDrive, 1 ) + hb_osDriveSeparator()
   ENDIF

   RETURN ""

FUNCTION FT_DskSize( cDrive )
   RETURN hb_DiskSpace( DrivePath( cDrive ), HB_DISK_TOTAL )

FUNCTION FT_DskFree( cDrive )
   RETURN hb_DiskSpace( DrivePath( cDrive ), HB_DISK_FREE )

/* FT_Default( [cDrive] ): the current drive, changed first. */
FUNCTION FT_Default( cDrive )

   IF HB_ISSTRING( cDrive ) .AND. ! Empty( cDrive )
      DiskChange( Left( cDrive, 1 ) )
   ENDIF

   RETURN hb_CurDrive()

/* FT_FlopTst( nDrive | cPath ): 0 when the drive can be written to, 3
   when it cannot, -1 for a bad argument. */
FUNCTION FT_FlopTst( xDrive )

   LOCAL cFile, nHandle

   IF HB_ISNUMERIC( xDrive )
      xDrive := Chr( Asc( "A" ) + xDrive ) + hb_osDriveSeparator()
   ELSEIF ! HB_ISSTRING( xDrive )
      RETURN -1
   ENDIF
   IF ( nHandle := hb_FTempCreateEx( @cFile, hb_DirSepAdd( xDrive ) ) ) == F_ERROR
      RETURN 3
   ENDIF
   FClose( nHandle )
   FErase( cFile )

   RETURN 0

FUNCTION FT_ChDir( cDir )
   RETURN HB_ISSTRING( cDir ) .AND. DirChange( cDir ) == 0

FUNCTION FT_MkDir( cDir )
   RETURN HB_ISSTRING( cDir ) .AND. hb_DirCreate( cDir ) == 0

FUNCTION FT_RmDir( cDir )
   RETURN HB_ISSTRING( cDir ) .AND. hb_DirDelete( cDir ) == 0

/* FT_TempFil( [cPath], [lHidden], [@nHandle] ): creates a file with a
   new name; it stays open when the handle is wanted. */
FUNCTION FT_TempFil( cPath, lHide, nHandle )

   LOCAL cFile := ""

   cPath := iif( HB_ISSTRING( cPath ), AllTrim( cPath ), "." + hb_ps() )
   nHandle := hb_FTempCreateEx( @cFile, cPath,,, iif( HB_ISLOGICAL( lHide ) .AND. lHide, FC_HIDDEN, FC_NORMAL ) )
   IF PCount() <= 2
      FClose( nHandle )
   ENDIF

   RETURN cFile

/* ----- the program and the system ------------------------------------ */

/* FT_Linked( "Func1(),Func2()" ): whether the program has the functions. */
FUNCTION FT_Linked( cFuncs )

   LOCAL cName, lFound := .F.

   IF !( "(" $ cFuncs )
      Alert( "Warning: Expected function(s) in ft_Linked(), but none were found" )
      RETURN .F.
   ENDIF
   FOR EACH cName IN hb_ATokens( StrTran( cFuncs, ",", " " ), " " )
      IF "(" $ cName
         IF ! hb_IsFunction( AllTrim( Left( cName, At( "(", cName ) - 1 ) ) )
            RETURN .F.
         ENDIF
         lFound := .T.
      ENDIF
   NEXT

   RETURN lFound

FUNCTION FT_Origin()
   RETURN hb_ProgName()

FUNCTION FT_SysMem()
   RETURN Memory( 0 )

/* FT_DosVer(): "" outside of DOS, as in Harbour. */
FUNCTION FT_DosVer()
   RETURN ""

/* Functions of the DOS hardware: fixed values, as in Harbour. */
FUNCTION FT_IsShare()
   RETURN 0

FUNCTION FT_PrtScr()
   RETURN .F.

FUNCTION FT_SetDate()
   RETURN .F.

FUNCTION FT_SetTime()
   RETURN .F.

FUNCTION FT_SetRate()
   RETURN NIL

FUNCTION FT_IsPrint( cPort )
   RETURN IsPrinter( cPort )

/* ----- waiting ------------------------------------------------------- */

/* FT_Sleep( nSeconds, [nInitial] ): waits until nSeconds after the time
   nInitial of Seconds(), otherwise from now. */
FUNCTION FT_Sleep( nSeconds, nInitial )

   LOCAL nPassed

   IF HB_ISNUMERIC( nInitial )
      nPassed := Seconds() - nInitial
      nSeconds -= nPassed + iif( nPassed < 0, 86400, 0 )
   ENDIF
   IF nSeconds > 0
      hb_idleSleep( nSeconds )
   ENDIF

   RETURN NIL

FUNCTION FT_Idle()

   hb_idleState()

   RETURN NIL

FUNCTION FT_IAmIdle()

   hb_releaseCPU()

   RETURN NIL

/* FT_OnTick( [bBlock], [nTicks] ): a block that runs while the program
   waits for a key, every nTicks of 1/18.2 second; without a block it
   stops. */
FUNCTION FT_OnTick( bTick, nTicks )

   IF HB_ISBLOCK( bTick )
      s_bTick := bTick
      IF HB_ISNUMERIC( nTicks )
         s_nTickMs := nTicks * 1000 / 18.20648
      ENDIF
      s_nTickLast := hb_MilliSeconds()
      IF s_hTick == NIL
         s_hTick := hb_idleAdd( {|| Tick() } )
      ENDIF
   ELSE
      s_nTickMs := 0
      IF s_hTick != NIL
         hb_idleDel( s_hTick )
         s_hTick := NIL
      ENDIF
   ENDIF

   RETURN NIL

STATIC PROCEDURE Tick()

   IF hb_MilliSeconds() >= s_nTickLast + s_nTickMs
      s_nTickLast := hb_MilliSeconds()
      Eval( s_bTick )
   ENDIF

   RETURN

/* ----- SET ----------------------------------------------------------- */

/* FT_SaveSets() -> aSets: all SETs, SET CENTURY and SetBlink(). */
FUNCTION FT_SaveSets()

   LOCAL aSets := Array( _SET_COUNT ), i

   FOR i := 1 TO _SET_COUNT
      aSets[ i ] := Set( i )
   NEXT
   AAdd( aSets, __SetCentury() )
   AAdd( aSets, SetBlink() )

   RETURN aSets

FUNCTION FT_RestSets( aSets )

   LOCAL i

   FOR i := 1 TO _SET_COUNT
      /* Setting the same printer again would open it. */
      IF i != _SET_PRINTFILE .OR. ! Set( i ) == aSets[ i ]
         Set( i, aSets[ i ] )
      ENDIF
   NEXT
   __SetCentury( aSets[ _SET_COUNT + 1 ] )
   SetBlink( aSets[ _SET_COUNT + 2 ] )

   RETURN NIL
