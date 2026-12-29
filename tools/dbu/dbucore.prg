/*
 * dbucore.prg - the DBU table manager: work with data, without a screen.
 *
 * CSV files (RFC 4180), rebuilding a table with another structure or code
 * page, a table from a CSV file, conversion of values, index definitions.
 * The functions raise run-time errors; the caller handles them.
 *
 * The strings of this file are plain ASCII: the texts for the user are in
 * the other files.
 */

#include "common.ch"
#include "dbinfo.ch"
#include "dbstruct.ch"
#include "fileio.ch"
#include "dbu.ch"

/* The aliases of the tables that a relation has limited to its records,
   see DbuConnect(). */
STATIC s_aScoped := {}

/* ------------------------------------------------------------------ */
/* File names                                                          */
/* ------------------------------------------------------------------ */

/* The folder of a file name with the separator at the end, or "". */
FUNCTION DbuPath( cFile )

   LOCAL nPos := Max( Max( RAt( "/", cFile ), RAt( "\", cFile ) ), RAt( ":", cFile ) )

   RETURN Left( cFile, nPos )

/* The file name without the folder. */
FUNCTION DbuFileName( cFile )

   RETURN SubStr( cFile, Len( DbuPath( cFile ) ) + 1 )

/* The extension with the dot, or "". */
FUNCTION DbuExt( cFile )

   LOCAL cName := DbuFileName( cFile ), nPos := RAt( ".", cName )

   RETURN iif( nPos > 1, SubStr( cName, nPos ), "" )

/* The file with another extension (a missing one is added). */
FUNCTION DbuSetExt( cFile, cExt )

   RETURN Left( cFile, Len( cFile ) - Len( DbuExt( cFile ) ) ) + cExt

/* A file name of the same folder and extension that is not used yet:
   goods.dbf, "_bak" -> goods_bak.dbf, goods_bak2.dbf... */
FUNCTION DbuFreeName( cFile, cSuffix )

   LOCAL cExt := DbuExt( cFile ), cBase := DbuSetExt( cFile, "" ), n := 1, cNew

   DO WHILE .T.
      cNew := cBase + cSuffix + iif( n == 1, "", LTrim( Str( n ) ) )
      IF ! File( cNew + cExt ) .AND. ! File( cNew + ".fpt" ) .AND. ! File( cNew + ".dbt" )
         EXIT
      ENDIF
      n++
   ENDDO

   RETURN cNew + cExt

/* A free alias made of the file name. */
FUNCTION DbuAlias( cFile )

   LOCAL cName := Upper( DbuSetExt( DbuFileName( cFile ), "" ) ), cAlias := "", cChar, n

   FOR n := 1 TO Len( cName )
      cChar := SubStr( cName, n, 1 )
      cAlias += iif( cChar $ "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_", cChar, "_" )
   NEXT
   /* A single letter A-K is the name of a work area, M means variables. */
   IF Empty( cAlias ) .OR. IsDigit( cAlias ) .OR. Len( cAlias ) == 1 .OR. ;
      cAlias == "FIELD" .OR. cAlias == "MEMVAR"
      cAlias := "T_" + cAlias
   ENDIF
   cAlias := Left( cAlias, 10 )
   cName := cAlias
   n := 1
   DO WHILE Select( cAlias ) != 0
      cAlias := Left( cName, 7 ) + "_" + LTrim( Str( ++n ) )
   ENDDO

   RETURN cAlias

/* The whole path of a file with "/" as the separator. */
FUNCTION DbuFullPath( cFile )

   cFile := StrTran( cFile, "\", "/" )
   IF ! Left( cFile, 1 ) == "/" .AND. ! SubStr( cFile, 2, 1 ) == ":"
      cFile := StrTran( hb_cwd(), "\", "/" ) + cFile
   ENDIF

   RETURN StrTran( hb_PathNormalize( cFile ), "\", "/" )

/* The same text for the same file. */
FUNCTION DbuFileKey( cFile )

   RETURN Lower( DbuFullPath( cFile ) )

/* ------------------------------------------------------------------ */
/* Code pages                                                          */
/* ------------------------------------------------------------------ */

/* The code page mark of a DBF header (byte 29) and the pages with it.
   The first page of a mark is the one DBU opens the table with. */
STATIC FUNCTION PageMarks()

   RETURN { ;
      { 0x64, "CS852,CS852C,SK852,SK852C,PL852,HU852,HU852C,HU852S,HR852,RO852,SL852" }, ;
      { 0xC8, "CSWIN,SKWIN,PLWIN,HUWIN,HUWINS,HRWIN,ROWIN,SLWIN,SRWIN" }, ;
      { 0x68, "CSKAM,SKKAM" }, ;
      { 0x69, "PLMAZ" }, ;
      { 0x01, "EL437,IT437,HR437,SL437" }, ;
      { 0x02, "DE850,DE850M,ES850,ES850C,ES850M,FR850,FR850C,FR850M,IT850,IT850M,NL850,NL850M,PT850,SV850,SV850M,SVCLIP" }, ;
      { 0x03, "DEWIN,ESWIN,ESWINC,ESMWIN,FRWIN,ITWIN,SVWIN" }, ;
      { 0x65, "RU866,BG866,UA866" }, ;
      { 0xC9, "RUWIN,BGWIN,UA1251" }, ;
      { 0x6A, "EL737" }, ;
      { 0xCB, "ELWIN" }, ;
      { 0x6B, "TR857" }, ;
      { 0xCA, "TRWIN" }, ;
      { 0x66, "DK865,NO865" }, ;
      { 0xCC, "LTWIN" } }

/* The code page that the header of a table names, or "". */
FUNCTION DbuDetectPage( cFile )

   LOCAL nMark := Asc( SubStr( ReadHead( cFile, 32 ), 30, 1 ) ), aMark

   IF nMark != 0
      FOR EACH aMark IN PageMarks()
         IF aMark[ 1 ] == nMark
            RETURN Left( aMark[ 2 ], At( ",", aMark[ 2 ] + "," ) - 1 )
         ENDIF
      NEXT
   ENDIF

   RETURN ""

/* Guesses the code page of Czech and Slovak texts in a table without the
   mark: the page that makes the most letters of them. Returns "" when the
   first records have no letters with accents or say nothing clear. */
FUNCTION DbuGuessPage( cFile )

   LOCAL cHead := ReadHead( cFile, 65536 ), cPage, cBest := "", nBest := 0, nSecond := 0, nScore, n
   /* The letters in CP1250, those with a hacek first. */
   LOCAL cGood := Codes( { 154, 232, 248, 158, 236, 249, 157, 239, 242, 138, 200, 216, 142, 204, 217, 141, 207, 210, 190, 188 } )
   LOCAL cAlso := Codes( { 225, 233, 237, 243, 250, 253, 193, 201, 205, 211, 218, 221, 228, 244, 229, 224 } )
   LOCAL aCount := Array( 256 ), cChar, nCode

   AFill( aCount, 0 )
   FOR n := Max( 33, Asc( SubStr( cHead, 9, 1 ) ) + 256 * Asc( SubStr( cHead, 10, 1 ) ) + 1 ) TO Len( cHead )
      /* By the code: ">" on texts follows the alphabet of the code page. */
      IF ( nCode := Asc( SubStr( cHead, n, 1 ) ) ) > 127
         aCount[ nCode + 1 ]++
      ENDIF
   NEXT
   FOR EACH cPage IN { "CS852", "CSWIN", "CSKAM" }
      nScore := 0
      FOR n := 128 TO 255
         IF aCount[ n + 1 ] > 0
            cChar := hb_Translate( Chr( n ), cPage, "CSWIN" )
            nScore += aCount[ n + 1 ] * iif( cChar $ cGood, 2, iif( cChar $ cAlso, 1, -2 ) )
         ENDIF
      NEXT
      IF nScore > nBest
         nSecond := nBest
         nBest := nScore
         cBest := cPage
      ELSEIF nScore > nSecond
         nSecond := nScore
      ENDIF
   NEXT

   RETURN iif( nBest > nSecond, cBest, "" )

STATIC FUNCTION Codes( aCodes )

   LOCAL cText := ""

   AEval( aCodes, {| n | cText += Chr( n ) } )

   RETURN cText

/* The mark of a code page, 0 for a page without one. */
FUNCTION DbuPageMark( cPage )

   LOCAL aMark

   FOR EACH aMark IN PageMarks()
      IF "," + Upper( cPage ) + "," $ "," + aMark[ 2 ] + ","
         RETURN aMark[ 1 ]
      ENDIF
   NEXT

   RETURN 0

/* Writes the mark into the header of a closed table. */
STATIC PROCEDURE WriteMark( cFile, nMark )

   LOCAL nHandle := FOpen( cFile, FO_READWRITE )

   IF nHandle != F_ERROR
      FSeek( nHandle, 29, FS_SET )
      FWrite( nHandle, Chr( nMark ) )
      FClose( nHandle )
   ENDIF

   RETURN

STATIC FUNCTION ReadHead( cFile, nSize )

   LOCAL nHandle := FOpen( cFile, FO_READ + FO_SHARED ), cHead := Space( nSize ), nRead

   IF nHandle == F_ERROR
      RETURN ""
   ENDIF
   nRead := FRead( nHandle, @cHead, nSize )
   FClose( nHandle )

   RETURN Left( cHead, nRead )

/* The driver for a table: by its index and memo files. */
FUNCTION DbuDetectDriver( cFile )

   IF File( DbuSetExt( cFile, ".cdx" ) ) .OR. File( DbuSetExt( cFile, ".fpt" ) )
      RETURN "DBFCDX"
   ELSEIF File( DbuSetExt( cFile, ".dbt" ) ) .OR. File( DbuSetExt( cFile, ".ntx" ) )
      RETURN "DBFNTX"
   ENDIF

   RETURN "DBFCDX"

/* ------------------------------------------------------------------ */
/* Values and texts                                                    */
/* ------------------------------------------------------------------ */

/* Date and time as "2026-12-22 13:45:00", milliseconds only when set. */
FUNCTION DbuStamp( tValue )

   LOCAL c := TToS( tValue )

   IF Empty( tValue ) .OR. Empty( Left( c, 8 ) )
      RETURN ""
   ENDIF

   RETURN Left( c, 4 ) + "-" + SubStr( c, 5, 2 ) + "-" + SubStr( c, 7, 2 ) + " " + ;
      SubStr( c, 9, 2 ) + ":" + SubStr( c, 11, 2 ) + ":" + SubStr( c, 13, 2 ) + ;
      iif( Val( SubStr( c, 16, 3 ) ) == 0, "", SubStr( c, 15, 4 ) )

STATIC FUNCTION NoStamp()

   RETURN SToT( "00000000" )

/* A number from a text with a decimal point or comma and with separated
   thousands; lOk (by reference) is .F. when the text is no number. */
FUNCTION DbuToNumber( cText, lOk )

   LOCAL nPoint, nComma, cBody, cSign := ""

   cText := StrTran( StrTran( AllTrim( cText ), " " ), Chr( 160 ) )
   lOk := .T.
   IF cText == ""
      RETURN 0
   ENDIF
   IF Left( cText, 1 ) $ "+-"
      cSign := Left( cText, 1 )
      cText := SubStr( cText, 2 )
   ENDIF
   nPoint := RAt( ".", cText )
   nComma := RAt( ",", cText )
   IF nPoint > 0 .AND. nComma > 0
      /* The last one is the decimal separator. */
      cText := StrTran( cText, iif( nPoint > nComma, ",", "." ) )
   ENDIF
   cText := StrTran( cText, ",", "." )
   cBody := StrTran( cText, "." )
   IF ! DbuIsDigits( cBody ) .OR. Len( cText ) - Len( cBody ) > 1
      lOk := .F.
      RETURN 0
   ENDIF

   RETURN Val( cSign + cText )

FUNCTION DbuIsDigits( cText )

   LOCAL n

   FOR n := 1 TO Len( cText )
      IF ! IsDigit( SubStr( cText, n, 1 ) )
         RETURN .F.
      ENDIF
   NEXT

   RETURN ! cText == ""

/* A date from "20261222", "2026-12-22" or "22.12.2026" (day, month, year
   with any separator). */
FUNCTION DbuToDate( cText, lOk )

   LOCAL aPart, dValue, n

   cText := StrTran( AllTrim( cText ), " " )
   lOk := .T.
   IF cText == "" .OR. DbuIsBlankDate( cText )
      RETURN CToD( "" )
   ENDIF
   IF Len( cText ) == 8 .AND. DbuIsDigits( cText )
      dValue := SToD( cText )
   ELSE
      aPart := DbuSplit( StrTran( StrTran( cText, "/", "." ), "-", "." ), "." )
      IF Len( aPart ) != 3 .OR. AScan( aPart, {| c | ! DbuIsDigits( c ) } ) > 0
         lOk := .F.
         RETURN CToD( "" )
      ENDIF
      n := iif( Len( aPart[ 1 ] ) == 4, 1, 3 )
      IF Len( aPart[ n ] ) != 4 .OR. Len( aPart[ 2 ] ) > 2 .OR. Len( aPart[ 4 - n ] ) > 2
         lOk := .F.
         RETURN CToD( "" )
      ENDIF
      dValue := SToD( aPart[ n ] + PadL( aPart[ 2 ], 2, "0" ) + PadL( aPart[ 4 - n ], 2, "0" ) )
   ENDIF
   lOk := ! Empty( dValue )

   RETURN dValue

STATIC FUNCTION DbuIsBlankDate( cText )

   RETURN StrTran( StrTran( StrTran( cText, "." ), "-" ), "/" ) == ""

/* Date and time from a date, a space or "T" and hh:mm[:ss[.fff]]. */
FUNCTION DbuToStamp( cText, lOk )

   LOCAL nPos, dDay, cTime := "", aPart, nSec, nHour, nMin

   cText := AllTrim( cText )
   IF ( nPos := At( "T", Upper( cText ) ) ) == 0
      nPos := RAt( " ", cText )
      IF nPos > 0 .AND. ! ":" $ SubStr( cText, nPos )
         nPos := 0
      ENDIF
   ENDIF
   IF nPos > 0
      cTime := AllTrim( SubStr( cText, nPos + 1 ) )
      cText := Left( cText, nPos - 1 )
   ENDIF
   dDay := DbuToDate( cText, @lOk )
   IF ! lOk .OR. ( Empty( dDay ) .AND. cTime == "" )
      RETURN NoStamp()
   ENDIF
   aPart := DbuSplit( iif( cTime == "", "0:0", cTime ), ":" )
   IF Empty( dDay ) .OR. Len( aPart ) < 2 .OR. Len( aPart ) > 3 .OR. ;
      ! DbuIsDigits( aPart[ 1 ] ) .OR. ! DbuIsDigits( aPart[ 2 ] )
      lOk := .F.
      RETURN NoStamp()
   ENDIF
   nHour := Val( aPart[ 1 ] )
   nMin := Val( aPart[ 2 ] )
   nSec := iif( Len( aPart ) == 3, DbuToNumber( aPart[ 3 ], @lOk ), 0 )
   IF ! lOk .OR. nHour > 23 .OR. nMin > 59 .OR. nSec < 0 .OR. nSec >= 60
      lOk := .F.
      RETURN NoStamp()
   ENDIF

   RETURN SToT( DToS( dDay ) + StrZero( nHour, 2 ) + StrZero( nMin, 2 ) + ;
      StrZero( nSec, 6, 3 ) )

FUNCTION DbuToLogical( cText, lOk )

   cText := Upper( AllTrim( StrTran( cText, "." ) ) )
   lOk := .T.
   DO CASE
   CASE cText == "T" .OR. cText == "TRUE" .OR. cText == "Y" .OR. cText == "YES" .OR. ;
        cText == "1" .OR. cText == "A" .OR. cText == "ANO"
      RETURN .T.
   CASE cText == "F" .OR. cText == "FALSE" .OR. cText == "N" .OR. cText == "NO" .OR. ;
        cText == "0" .OR. cText == "NE" .OR. cText == ""
      RETURN .F.
   ENDCASE
   lOk := .F.

   RETURN .F.

/* The kind of a field type: C, N, D, T, L. */
FUNCTION DbuKind( cType )

   DO CASE
   CASE cType $ "NFIBY+248"
      RETURN "N"
   CASE cType $ "T@="
      RETURN "T"
   CASE cType $ "DL"
      RETURN cType
   ENDCASE

   RETURN "C"

/* Converts a value to a field { name, type, len, dec }. lLoss (by
   reference) becomes .T. when the field cannot keep the value. */
FUNCTION DbuConvert( xValue, aField, lLoss )

   LOCAL cFrom := ValType( xValue ), cTo := DbuKind( aField[ DBS_TYPE ] ), lOk := .T.

   lLoss := .F.
   IF cFrom == "M"
      cFrom := "C"
   ENDIF
   IF cFrom == "U"
      RETURN EmptyValue( cTo )
   ENDIF
   IF cFrom == "A"
      /* An array in a memo stays an array in another memo. */
      IF aField[ DBS_TYPE ] == "M" .AND. ! Lower( dbInfo( DBI_MEMOEXT ) ) == ".dbt"
         RETURN xValue
      ENDIF
      xValue := iif( Len( xValue ) == 0, "", DbuText( xValue ) )
      cFrom := "C"
   ENDIF

   DO CASE
   CASE cTo == "C"
      DO CASE
      CASE cFrom == "N"
         xValue := LTrim( Str( xValue ) )
      CASE cFrom == "D"
         xValue := iif( Empty( xValue ), "", ;
            iif( aField[ DBS_TYPE ] == "M" .OR. aField[ DBS_LEN ] >= 10, DToC( xValue ), DToS( xValue ) ) )
      CASE cFrom == "T"
         xValue := DbuStamp( xValue )
      CASE cFrom == "L"
         xValue := iif( xValue, "T", "F" )
      ENDCASE
      IF aField[ DBS_TYPE ] == "C" .AND. Len( RTrim( xValue ) ) > aField[ DBS_LEN ]
         lLoss := .T.
         xValue := Left( xValue, aField[ DBS_LEN ] )
      ENDIF

   CASE cTo == "N"
      DO CASE
      CASE cFrom == "C"
         xValue := DbuToNumber( xValue, @lOk )
      CASE cFrom == "L"
         xValue := iif( xValue, 1, 0 )
      CASE cFrom != "N"
         lOk := Empty( xValue )
         xValue := 0
      ENDCASE
      IF lOk .AND. ! Fits( @xValue, aField )
         lOk := .F.
      ENDIF

   CASE cTo == "D"
      DO CASE
      CASE cFrom == "C"
         xValue := DbuToDate( xValue, @lOk )
         IF ! lOk
            /* The day of a text with date and time. */
            xValue := CToD( "" )
         ENDIF
      CASE cFrom == "T"
         xValue := SToD( Left( TToS( xValue ), 8 ) )
      CASE cFrom != "D"
         lOk := Empty( xValue )
         xValue := CToD( "" )
      ENDCASE

   CASE cTo == "T"
      DO CASE
      CASE cFrom == "C"
         xValue := DbuToStamp( xValue, @lOk )
      CASE cFrom == "D"
         xValue := iif( Empty( xValue ), NoStamp(), SToT( DToS( xValue ) ) )
      CASE cFrom != "T"
         lOk := Empty( xValue )
         xValue := NoStamp()
      ENDCASE

   CASE cTo == "L"
      DO CASE
      CASE cFrom == "C"
         xValue := DbuToLogical( xValue, @lOk )
      CASE cFrom == "N"
         xValue := ( xValue != 0 )
      CASE cFrom != "L"
         lOk := Empty( xValue )
         xValue := .F.
      ENDCASE
   ENDCASE
   lLoss := lLoss .OR. ! lOk

   RETURN xValue

/* .T. when the number fits; a number with more decimals is rounded, one
   that is too large becomes zero. */
STATIC FUNCTION Fits( nValue, aField )

   LOCAL cType := aField[ DBS_TYPE ], nRound, nLimit

   IF ! cType $ "NFI"
      RETURN .T.
   ENDIF
   nRound := Round( nValue, aField[ DBS_DEC ] )
   IF cType == "I"
      nLimit := 2 ^ ( 8 * aField[ DBS_LEN ] - 1 ) / 10 ^ aField[ DBS_DEC ]
      IF nRound >= nLimit .OR. nRound < -nLimit
         nValue := 0
         RETURN .F.
      ENDIF
   ELSEIF "*" $ Str( nRound, aField[ DBS_LEN ], aField[ DBS_DEC ] )
      nValue := 0
      RETURN .F.
   ENDIF
   IF Abs( nRound - nValue ) > 0.0000001
      nValue := nRound
      RETURN .F.
   ENDIF
   nValue := nRound

   RETURN .T.

STATIC FUNCTION EmptyValue( cKind )

   DO CASE
   CASE cKind == "N"
      RETURN 0
   CASE cKind == "D"
      RETURN CToD( "" )
   CASE cKind == "T"
      RETURN NoStamp()
   CASE cKind == "L"
      RETURN .F.
   ENDCASE

   RETURN ""

/* Splits a text at each separator, without quotes. */
FUNCTION DbuSplit( cText, cSep )

   LOCAL aPart := {}, nPos

   DO WHILE ( nPos := At( cSep, cText ) ) > 0
      AAdd( aPart, Left( cText, nPos - 1 ) )
      cText := SubStr( cText, nPos + Len( cSep ) )
   ENDDO
   AAdd( aPart, cText )

   RETURN aPart

/* ------------------------------------------------------------------ */
/* Index definitions                                                   */
/* ------------------------------------------------------------------ */

/* The open orders of the current area as arrays indexed by IX_*. */
FUNCTION DbuIndexes()

   LOCAL aList := {}, n, nMax := OrdCount(), cFull

   FOR n := 1 TO nMax
      cFull := dbOrderInfo( DBOI_FULLPATH,, n )
      AAdd( aList, { iif( Empty( cFull ), OrdBagName( n ), cFull ), OrdName( n ), OrdKey( n ), ;
         OrdFor( n ), OrdIsUnique( n ), OrdDescend( n ), OrdCustom( n ) } )
   NEXT

   RETURN aList

/* Creates an order in the current area from its definition. */
PROCEDURE DbuMakeIndex( aIndex )

   LOCAL cKey := aIndex[ IX_KEY ], cFor := aIndex[ IX_FOR ]

   IF Empty( cFor )
      cFor := NIL
   ENDIF
   OrdCondSet( cFor, iif( cFor == NIL, NIL, &( "{||" + iif( cFor == NIL, ".T.", cFor ) + "}" ) ), ;
      ,,,, RecNo(),,,, aIndex[ IX_DESCEND ],, .T.,, aIndex[ IX_CUSTOM ] )
   OrdCreate( aIndex[ IX_BAG ], aIndex[ IX_TAG ], cKey, &( "{||" + cKey + "}" ), aIndex[ IX_UNIQUE ] )

   RETURN

/* Replaces field names in an expression; the texts in quotes stay.
   aNames: { { cOld, cNew }, ... } */
FUNCTION DbuRenameInExpr( cExpr, aNames )

   LOCAL cOut := "", cWord := "", cQuote := "", cChar, n, nPos

   IF Empty( cExpr )
      RETURN cExpr
   ENDIF
   FOR n := 1 TO Len( cExpr ) + 1
      cChar := SubStr( cExpr, n, 1 )
      IF cQuote == "" .AND. ( IsAlpha( cChar ) .OR. IsDigit( cChar ) .OR. cChar == "_" )
         cWord += cChar
         LOOP
      ENDIF
      IF ! cWord == ""
         nPos := AScan( aNames, {| a | a[ 1 ] == Upper( cWord ) } )
         /* A word before "(" is a function. */
         cOut += iif( nPos > 0 .AND. ! Left( LTrim( SubStr( cExpr, n ) ), 1 ) == "(", ;
            aNames[ Max( nPos, 1 ), 2 ], cWord )
         cWord := ""
      ENDIF
      IF ! cQuote == ""
         IF cChar == cQuote
            cQuote := ""
         ENDIF
      ELSEIF cChar $ ['"] .AND. ! cChar == ""
         cQuote := cChar
      ENDIF
      cOut += cChar
   NEXT

   RETURN cOut

/* ------------------------------------------------------------------ */
/* Relations                                                           */
/* ------------------------------------------------------------------ */

/* .T. when an expression reads a table by its alias: "ALIAS->". */
FUNCTION DbuUsesAlias( cExpr, cAlias )

   LOCAL cText := Upper( StrTran( cExpr, " " ) ), nFrom := 1, nPos, cBefore

   DO WHILE ( nPos := At( Upper( cAlias ) + "->", SubStr( cText, nFrom ) ) ) > 0
      cBefore := iif( nFrom + nPos == 2, " ", SubStr( cText, nFrom + nPos - 2, 1 ) )
      IF ! ( IsAlpha( cBefore ) .OR. IsDigit( cBefore ) .OR. cBefore == "_" )
         RETURN .T.
      ENDIF
      nFrom += nPos
   ENDDO

   RETURN .F.

/*
 * Sets the relations of the open tables. Each table is a hash with "alias",
 * "order" and "relations": { { "into" => alias, "expr" => expression,
 * "order" => the order of the other table, "" for record numbers,
 * "only" => .T. shows only the matching records there }, ... }.
 *
 * A table whose area is closed for a while is left out. A relation that
 * cannot be set is removed; the function returns these as hashes with
 * "from", "into" and "why": "order", "type" or "expr".
 */
FUNCTION DbuConnect( aTables )

   LOCAL aLost := {}, nArea := Select(), cAlias, hTab, hRel, n, nInto, cWhy

   FOR EACH cAlias IN s_aScoped
      IF Select( cAlias ) > 0
         ( cAlias )->( OrdScope( 0, NIL ) )
         ( cAlias )->( OrdScope( 1, NIL ) )
      ENDIF
   NEXT
   s_aScoped := {}
   FOR EACH hTab IN aTables
      IF Select( hTab[ "alias" ] ) == 0
         LOOP
      ENDIF
      dbSelectArea( hTab[ "alias" ] )
      dbClearRelation()
      n := 1
      DO WHILE n <= Len( hTab[ "relations" ] )
         hRel := hTab[ "relations" ][ n ]
         IF Select( hRel[ "into" ] ) == 0
            n++
            LOOP
         ENDIF
         nInto := AScan( aTables, {| h | h[ "alias" ] == hRel[ "into" ] } )
         IF ( cWhy := DbuRelationFault( hRel ) ) == ""
            ( hRel[ "into" ] )->( SetOrder( hRel[ "order" ] ) )
            IF nInto > 0
               aTables[ nInto ][ "order" ] := hRel[ "order" ]
            ENDIF
            IF hRel[ "only" ]
               OrdSetRelation( hRel[ "into" ], &( "{||" + hRel[ "expr" ] + "}" ), hRel[ "expr" ] )
               AAdd( s_aScoped, hRel[ "into" ] )
            ELSE
               dbSetRelation( hRel[ "into" ], &( "{||" + hRel[ "expr" ] + "}" ), hRel[ "expr" ] )
            ENDIF
            n++
         ELSE
            AAdd( aLost, { "from" => hTab[ "alias" ], "into" => hRel[ "into" ], "why" => cWhy } )
            hb_ADel( hTab[ "relations" ], n, .T. )
         ENDIF
      ENDDO
   NEXT
   dbSelectArea( nArea )

   RETURN aLost

STATIC PROCEDURE SetOrder( cOrder )

   IF cOrder == ""
      dbSetOrder( 0 )
   ELSE
      OrdSetFocus( cOrder )
   ENDIF

   RETURN

/* Why a relation from the current area cannot be set, or "". */
FUNCTION DbuRelationFault( hRel )

   LOCAL cInto := hRel[ "into" ], cKey := "", cType, cWhy := ""

   IF ! hRel[ "order" ] == ""
      IF ( cInto )->( OrdNumber( hRel[ "order" ] ) ) == 0
         RETURN "order"
      ENDIF
      cKey := ( cInto )->( OrdKey( hRel[ "order" ] ) )
   ENDIF
   TRY
      cType := ValType( Eval( &( "{||" + hRel[ "expr" ] + "}" ) ) )
      IF ! cType == iif( cKey == "", "N", ( cInto )->( ValType( Eval( &( "{||" + cKey + "}" ) ) ) ) )
         cWhy := "type"
      ENDIF
   CATCH
      cWhy := "expr"
   END

   RETURN cWhy

/* .T. when the relations lead from one alias to another. */
FUNCTION DbuLeadsTo( aTables, cFrom, cTo )

   LOCAL n := AScan( aTables, {| h | h[ "alias" ] == cFrom } ), hRel

   IF cFrom == cTo
      RETURN .T.
   ENDIF
   IF n > 0
      FOR EACH hRel IN aTables[ n ][ "relations" ]
         IF DbuLeadsTo( aTables, hRel[ "into" ], cTo )
            RETURN .T.
         ENDIF
      NEXT
   ENDIF

   RETURN .F.

/* ------------------------------------------------------------------ */
/* A table with another structure or code page                         */
/* ------------------------------------------------------------------ */

/*
 * Rewrites a closed table. hOpt:
 *    "driver"    the RDD
 *    "struct"    the new structure: { name, type, len, dec, old name }, the
 *                old name is NIL for a new field; NIL keeps the structure
 *    "from"      the code page of the table
 *    "to"        its new code page, NIL keeps it
 *    "indexes"   index files to open beside the structural one
 *    "progress"  block called with the number of records done and all
 *
 * The new table is written into a temporary file first; the old one stays
 * as <name>_bak.dbf. Its orders are created again, renamed fields are
 * changed in their expressions. Returns a hash:
 *    "records"   number of records
 *    "loss"      number of values that did not fit
 *    "first"     { record, field } of the first of them, or NIL
 *    "backup"    name of the old table
 *    "failed"    { { index definition, message }, ... }
 *    "indexes"   the index files that exist now
 */
FUNCTION DbuRebuild( cFile, hOpt )

   LOCAL hRet := { "records" => 0, "loss" => 0, "first" => NIL, "failed" => {}, "indexes" => {} }
   LOCAL cDriver := hOpt[ "driver" ], cFrom := hOpt[ "from" ], cTo := hOpt[ "to" ]
   LOCAL cPage, cOldAlias, cNewAlias, cTemp, aStruct := hOpt[ "struct" ], aOld, aIndex, aNames := {}
   LOCAL nArea := Select(), aField, aFrom, n, nMark, lDone := .F., cMemo, cBak, oError, cBag
   LOCAL lDeleted := Set( _SET_DELETED, .F. ), aMoved := {}

   cTo := iif( cTo == NIL, cFrom, cTo )
   nMark := Asc( SubStr( ReadHead( cFile, 32 ), 30, 1 ) )
   IF ! cTo == cFrom
      nMark := DbuPageMark( cTo )
   ENDIF
   cTemp := DbuFreeName( cFile, "_tmp" )
   cPage := hb_SetCodepage()

   TRY
      hb_SetCodepage( cFrom )
      cOldAlias := DbuAlias( "dbuold" )
      dbUseArea( .T., cDriver, cFile, cOldAlias, .F., .F., cFrom )
      IF ! Empty( hOpt[ "indexes" ] )
         AEval( hOpt[ "indexes" ], {| c | OrdListAdd( c ) } )
      ENDIF
      aIndex := DbuIndexes()
      OrdListClear()
      dbSetOrder( 0 )
      cMemo := MemoFile( cFile )
      aOld := dbStruct()
      IF aStruct == NIL
         aStruct := AClone( aOld )
         AEval( aStruct, {| a | AAdd( a, a[ DBS_NAME ] ) } )
      ENDIF
      aFrom := Array( Len( aStruct ) )
      FOR n := 1 TO Len( aStruct )
         aField := aStruct[ n ]
         aFrom[ n ] := iif( aField[ 5 ] == NIL, 0, FieldPos( aField[ 5 ] ) )
         IF aFrom[ n ] > 0 .AND. ! Upper( aField[ 5 ] ) == Upper( aField[ DBS_NAME ] )
            AAdd( aNames, { Upper( aField[ 5 ] ), Upper( aField[ DBS_NAME ] ) } )
         ENDIF
      NEXT

      dbCreate( cTemp, AEval( AClone( aStruct ), {| a | ASize( a, 4 ) } ), cDriver )
      cNewAlias := DbuAlias( "dbunew" )
      dbUseArea( .T., cDriver, cTemp, cNewAlias, .F., .F., cTo )
      CopyRecords( cOldAlias, cNewAlias, aStruct, aFrom, hOpt[ "progress" ], hRet )
      ( cNewAlias )->( dbCloseArea() )
      ( cOldAlias )->( dbCloseArea() )
      WriteMark( cTemp, nMark )

      /* The new files take the place of the old ones. */
      cBak := DbuFreeName( cFile, "_bak" )
      MoveFile( cFile, cBak, aMoved )
      IF ! cMemo == ""
         MoveFile( cMemo, DbuSetExt( cBak, DbuExt( cMemo ) ), aMoved )
      ENDIF
      MoveFile( cTemp, cFile, aMoved )
      cMemo := MemoFile( cTemp )
      IF ! cMemo == ""
         MoveFile( cMemo, DbuSetExt( cFile, DbuExt( cMemo ) ), aMoved )
      ENDIF
      hRet[ "backup" ] := cBak
      lDone := .T.

      /* The orders: their old files do not match the table any more. */
      FOR n := 1 TO Len( aIndex )
         IF File( aIndex[ n, IX_BAG ] )
            FErase( aIndex[ n, IX_BAG ] )
         ENDIF
      NEXT
      dbUseArea( .T., cDriver, cFile, cNewAlias, .F., .F., cTo )
      hb_SetCodepage( cTo )
      FOR n := 1 TO Len( aIndex )
         aIndex[ n, IX_KEY ] := DbuRenameInExpr( aIndex[ n, IX_KEY ], aNames )
         aIndex[ n, IX_FOR ] := DbuRenameInExpr( aIndex[ n, IX_FOR ], aNames )
         TRY
            DbuMakeIndex( aIndex[ n ] )
            cBag := aIndex[ n, IX_BAG ]
            IF AScan( hRet[ "indexes" ], {| c | c == cBag } ) == 0
               AAdd( hRet[ "indexes" ], cBag )
            ENDIF
         CATCH oError
            AAdd( hRet[ "failed" ], { aIndex[ n ], oError:Description } )
         END
      NEXT
   FINALLY
      CloseAlias( cOldAlias )
      CloseAlias( cNewAlias )
      IF ! lDone
         /* Back to the old names, the last one first. */
         FOR n := Len( aMoved ) TO 1 STEP -1
            FRename( aMoved[ n, 2 ], aMoved[ n, 1 ] )
         NEXT
         FErase( cTemp )
         FErase( DbuSetExt( cTemp, ".fpt" ) )
         FErase( DbuSetExt( cTemp, ".dbt" ) )
      ENDIF
      hb_SetCodepage( cPage )
      Set( _SET_DELETED, lDeleted )
      dbSelectArea( nArea )
   END

   RETURN hRet

STATIC PROCEDURE CopyRecords( cOldAlias, cNewAlias, aStruct, aFrom, bProgress, hRet )

   LOCAL nOld := Select( cOldAlias ), nNew := Select( cNewAlias ), nField, nFields := Len( aStruct )
   LOCAL xValue, lLoss, nAll := ( cOldAlias )->( LastRec() ), nDone := 0

   dbSelectArea( nOld )
   dbGoTop()
   DO WHILE ! Eof()
      dbSelectArea( nNew )
      dbAppend()
      FOR nField := 1 TO nFields
         /* A field "=" gets the time of the change by itself. */
         IF aFrom[ nField ] > 0 .AND. ! aStruct[ nField, DBS_TYPE ] == "="
            xValue := ( nOld )->( FieldGet( aFrom[ nField ] ) )
            xValue := DbuConvert( xValue, aStruct[ nField ], @lLoss )
            IF lLoss
               IF hRet[ "loss" ]++ == 0
                  hRet[ "first" ] := { ( nOld )->( RecNo() ), aStruct[ nField, DBS_NAME ] }
               ENDIF
            ENDIF
            FieldPut( nField, xValue )
         ENDIF
      NEXT
      IF ( nOld )->( Deleted() )
         dbDelete()
      ENDIF
      dbSelectArea( nOld )
      dbSkip()
      IF ++nDone % 500 == 0 .AND. bProgress != NIL
         Eval( bProgress, nDone, nAll )
      ENDIF
   ENDDO
   hRet[ "records" ] := nDone

   RETURN

STATIC PROCEDURE CloseAlias( cAlias )

   IF cAlias != NIL .AND. Select( cAlias ) > 0
      ( cAlias )->( dbCloseArea() )
   ENDIF

   RETURN

STATIC FUNCTION MemoFile( cFile )

   LOCAL cExt

   FOR EACH cExt IN { ".fpt", ".dbt" }
      IF File( DbuSetExt( cFile, cExt ) )
         RETURN DbuSetExt( cFile, cExt )
      ENDIF
   NEXT

   RETURN ""

STATIC PROCEDURE MoveFile( cFrom, cTo, aMoved )

   IF FRename( cFrom, cTo ) != 0
      DbuRaise( "Cannot rename " + cFrom + " to " + cTo, cFrom, FError() )
   ENDIF
   AAdd( aMoved, { cFrom, cTo } )

   RETURN

/* Raises an error of DBU. */
PROCEDURE DbuRaise( cText, cFile, nOsCode )

   LOCAL oError := ErrorNew()

   oError:SubSystem := "DBU"
   oError:SubCode := 1
   oError:Severity := 2
   oError:Description := cText
   IF cFile != NIL
      oError:FileName := cFile
      oError:OsCode := nOsCode
   ENDIF
   Eval( ErrorBlock(), oError )

   RETURN

/* ------------------------------------------------------------------ */
/* CSV export                                                          */
/* ------------------------------------------------------------------ */

/*
 * Writes the current area into a CSV file, in the current order and with
 * the current filter. hOpt:
 *    "page"      code page of the table
 *    "topage"    code page of the file, "UTF8" for UTF-8
 *    "bom"       .T. writes the UTF-8 byte order mark
 *    "sep"       separator
 *    "header"    .T. writes the field names first
 *    "comma"     .T. writes decimal commas
 *    "dmy"       .T. writes dates as dd.mm.yyyy, else yyyy-mm-dd
 *    "deleted"   .T. writes the deleted records, too
 *    "progress"  block
 *    "for"       block, only the records where it is .T.; may be left out
 *    "fields"    numbers of the fields to write; may be left out
 * Returns the number of records.
 */
FUNCTION DbuCsvExport( cFile, hOpt )

   LOCAL cPage := hb_SetCodepage(), nHandle, cOut := "", cLine, nField, aFields := hb_HGetDef( hOpt, "fields" ), bFor := hb_HGetDef( hOpt, "for" )
   LOCAL cSep := hOpt[ "sep" ], nCount := 0, nRec := RecNo(), lSame, lDeleted := hOpt[ "deleted" ]

   IF aFields == NIL
      aFields := {}
      FOR nField := 1 TO FCount()
         AAdd( aFields, nField )
      NEXT
   ENDIF
   nHandle := FCreate( cFile )
   IF nHandle == F_ERROR
      DbuRaise( "Cannot create " + cFile, cFile, FError() )
   ENDIF
   lSame := ( hOpt[ "topage" ] == hOpt[ "page" ] )

   TRY
      hb_SetCodepage( hOpt[ "page" ] )
      IF hOpt[ "topage" ] == "UTF8" .AND. hOpt[ "bom" ]
         cOut := UTF8_MARK
      ENDIF
      IF hOpt[ "header" ]
         cLine := ""
         FOR EACH nField IN aFields
            cLine += iif( HB_EnumIndex() > 1, cSep, "" ) + CsvQuote( FieldName( nField ), cSep )
         NEXT
         cOut += cLine + CRLF
      ENDIF
      dbGoTop()
      DO WHILE ! Eof()
         IF ( lDeleted .OR. ! Deleted() ) .AND. ( bFor == NIL .OR. Eval( bFor ) )
            cLine := ""
            FOR EACH nField IN aFields
               IF HB_EnumIndex() > 1
                  cLine += cSep
               ENDIF
               cLine += CsvQuote( CsvText( FieldGet( nField ), hOpt ), cSep )
            NEXT
            IF ! lSame
               cLine := FromPage( cLine, hOpt[ "page" ], hOpt[ "topage" ] )
            ENDIF
            cOut += cLine + CRLF
            IF Len( cOut ) > 32000
               WriteOut( nHandle, cOut, cFile )
               cOut := ""
            ENDIF
            IF ++nCount % 500 == 0 .AND. hOpt[ "progress" ] != NIL
               Eval( hOpt[ "progress" ], nCount, LastRec() )
            ENDIF
         ENDIF
         dbSkip()
      ENDDO
      WriteOut( nHandle, cOut, cFile )
   FINALLY
      FClose( nHandle )
      hb_SetCodepage( cPage )
      dbGoto( nRec )
   END

   RETURN nCount

STATIC PROCEDURE WriteOut( nHandle, cText, cFile )

   IF FWrite( nHandle, cText ) != Len( cText )
      DbuRaise( "Cannot write " + cFile, cFile, FError() )
   ENDIF

   RETURN

STATIC FUNCTION FromPage( cText, cFrom, cTo )

   IF cTo == "UTF8"
      RETURN hb_StrToUTF8( cText, cFrom )
   ENDIF

   RETURN hb_Translate( cText, cFrom, cTo )

STATIC FUNCTION CsvText( xValue, hOpt )

   LOCAL cType := ValType( xValue )

   DO CASE
   CASE cType == "N"
      xValue := LTrim( Str( xValue ) )
      IF hOpt[ "comma" ]
         xValue := StrTran( xValue, ".", "," )
      ENDIF
      RETURN xValue
   CASE cType == "D"
      IF Empty( xValue )
         RETURN ""
      ENDIF
      xValue := DToS( xValue )
      IF hOpt[ "dmy" ]
         RETURN SubStr( xValue, 7, 2 ) + "." + SubStr( xValue, 5, 2 ) + "." + Left( xValue, 4 )
      ENDIF
      RETURN Left( xValue, 4 ) + "-" + SubStr( xValue, 5, 2 ) + "-" + SubStr( xValue, 7, 2 )
   CASE cType == "T"
      RETURN DbuStamp( xValue )
   CASE cType == "L"
      RETURN iif( xValue, "T", "F" )
   CASE cType == "M"
      RETURN xValue
   CASE cType != "C"
      RETURN DbuText( xValue )
   ENDCASE

   RETURN RTrim( xValue )

STATIC FUNCTION CsvQuote( cText, cSep )

   IF cSep $ cText .OR. '"' $ cText .OR. Chr( 10 ) $ cText .OR. Chr( 13 ) $ cText .OR. ;
      Left( cText, 1 ) == " "
      RETURN '"' + StrTran( cText, '"', '""' ) + '"'
   ENDIF

   RETURN cText

/* ------------------------------------------------------------------ */
/* CSV import                                                          */
/* ------------------------------------------------------------------ */

/* The reader of a CSV file: { handle, buffer, at the end of file, code
   page of the file, code page of the texts it gives, separator }. */
#define RD_HANDLE   1
#define RD_BUFFER   2
#define RD_END      3
#define RD_FROM     4
#define RD_TO       5
#define RD_SEP      6

STATIC FUNCTION CsvOpen( cFile, cFrom, cTo, cSep )

   LOCAL nHandle := FOpen( cFile, FO_READ + FO_SHARED ), aRead

   IF nHandle == F_ERROR
      DbuRaise( "Cannot open " + cFile, cFile, FError() )
   ENDIF
   aRead := { nHandle, "", .F., cFrom, cTo, cSep }
   FillBuffer( aRead )
   IF Left( aRead[ RD_BUFFER ], 3 ) == UTF8_MARK
      aRead[ RD_BUFFER ] := SubStr( aRead[ RD_BUFFER ], 4 )
      aRead[ RD_FROM ] := "UTF8"
   ENDIF

   RETURN aRead

STATIC PROCEDURE FillBuffer( aRead )

   LOCAL cPart := Space( 4096 ), nRead := FRead( aRead[ RD_HANDLE ], @cPart, 4096 )

   IF nRead == 0
      aRead[ RD_END ] := .T.
   ELSE
      aRead[ RD_BUFFER ] += Left( cPart, nRead )
   ENDIF

   RETURN

/* The next line without its end, NIL after the last one. */
STATIC FUNCTION CsvLine( aRead )

   LOCAL nPos, cLine

   DO WHILE ( nPos := At( Chr( 10 ), aRead[ RD_BUFFER ] ) ) == 0 .AND. ! aRead[ RD_END ]
      FillBuffer( aRead )
   ENDDO
   IF nPos == 0
      IF aRead[ RD_BUFFER ] == ""
         RETURN NIL
      ENDIF
      cLine := aRead[ RD_BUFFER ]
      aRead[ RD_BUFFER ] := ""
   ELSE
      cLine := Left( aRead[ RD_BUFFER ], nPos - 1 )
      aRead[ RD_BUFFER ] := SubStr( aRead[ RD_BUFFER ], nPos + 1 )
   ENDIF

   RETURN cLine

/* The next record as an array of texts, NIL after the last one. A quoted
   text may go over more lines. Empty lines are left out. */
STATIC FUNCTION CsvRecord( aRead )

   LOCAL cText, cNext, aItems, lOpen := .F.

   DO WHILE .T.
      cText := CsvLine( aRead )
      IF cText == NIL
         RETURN NIL
      ENDIF
      IF ! ( cText == "" .OR. cText == Chr( 13 ) )
         EXIT
      ENDIF
   ENDDO
   DO WHILE .T.
      aItems := DbuCsvSplit( cText, aRead[ RD_SEP ], @lOpen )
      IF ! lOpen .OR. ( cNext := CsvLine( aRead ) ) == NIL
         EXIT
      ENDIF
      cText += Chr( 10 ) + cNext
   ENDDO
   IF ! aRead[ RD_FROM ] == aRead[ RD_TO ]
      IF aRead[ RD_FROM ] == "UTF8"
         AEval( aItems, {| c, n | aItems[ n ] := hb_UTF8ToStr( c, aRead[ RD_TO ] ) } )
      ELSE
         AEval( aItems, {| c, n | aItems[ n ] := hb_Translate( c, aRead[ RD_FROM ], aRead[ RD_TO ] ) } )
      ENDIF
   ENDIF

   RETURN aItems

/* Splits a CSV line. lOpen (by reference) is .T. when the last text has
   no closing quote, that is, it goes on with the next line. */
FUNCTION DbuCsvSplit( cText, cSep, lOpen )

   LOCAL aItems := {}, nPos, cItem

   lOpen := .F.
   IF ! '"' $ cText
      RETURN DbuSplit( iif( Right( cText, 1 ) == Chr( 13 ), Left( cText, Len( cText ) - 1 ), cText ), cSep )
   ENDIF
   DO WHILE .T.
      IF Left( cText, 1 ) == '"'
         cItem := ""
         cText := SubStr( cText, 2 )
         DO WHILE .T.
            nPos := At( '"', cText )
            IF nPos == 0
               lOpen := .T.
               AAdd( aItems, cItem + cText )
               RETURN aItems
            ENDIF
            cItem += Left( cText, nPos - 1 )
            cText := SubStr( cText, nPos + 1 )
            IF ! Left( cText, 1 ) == '"'
               EXIT
            ENDIF
            cItem += '"'
            cText := SubStr( cText, 2 )
         ENDDO
         /* Text after the closing quote belongs to the item. */
         nPos := At( cSep, cText )
         cItem += StrTran( iif( nPos == 0, cText, Left( cText, nPos - 1 ) ), Chr( 13 ) )
      ELSE
         nPos := At( cSep, cText )
         cItem := iif( nPos == 0, StrTran( cText, Chr( 13 ) ), Left( cText, nPos - 1 ) )
      ENDIF
      AAdd( aItems, cItem )
      IF nPos == 0
         EXIT
      ENDIF
      cText := SubStr( cText, nPos + Len( cSep ) )
   ENDDO

   RETURN aItems

/* The separator of a CSV file: the most frequent one of its first line. */
FUNCTION DbuCsvSep( cFile )

   LOCAL cLine := ReadHead( cFile, 4096 ), cSep, cBest := ";", nBest := 0, nCount, lOpen

   cLine := Left( cLine, At( Chr( 10 ), cLine + Chr( 10 ) ) - 1 )
   FOR EACH cSep IN { ";", ",", Chr( 9 ), "|" }
      nCount := Len( DbuCsvSplit( cLine, cSep, @lOpen ) )
      IF nCount > nBest
         nBest := nCount
         cBest := cSep
      ENDIF
   NEXT

   RETURN cBest

/* .T. for a file with the byte order mark or with valid UTF-8 texts in
   its first 32 KB; .F. for a file with other bytes above 127. */
FUNCTION DbuIsUtf8( cFile )

   LOCAL cHead := ReadHead( cFile, 32768 ), n, nCode, nMore := 0, nLen := Len( cHead )

   IF Left( cHead, 3 ) == UTF8_MARK
      RETURN .T.
   ENDIF
   FOR n := 1 TO nLen
      nCode := Asc( SubStr( cHead, n, 1 ) )
      IF nMore > 0
         IF nCode < 128 .OR. nCode > 191
            RETURN .F.
         ENDIF
         nMore--
      ELSEIF nCode >= 128
         DO CASE
         CASE nCode >= 194 .AND. nCode <= 223
            nMore := 1
         CASE nCode >= 224 .AND. nCode <= 239
            nMore := 2
         CASE nCode >= 240 .AND. nCode <= 244
            nMore := 3
         OTHERWISE
            RETURN .F.
         ENDCASE
      ENDIF
   NEXT

   RETURN .T.

/*
 * Appends the records of a CSV file to the current area. hOpt:
 *    "page"      code page of the table
 *    "from"      code page of the file, "UTF8" for UTF-8
 *    "sep"       separator
 *    "header"    .T.: the first record has the names of the fields (in any
 *                order, accents do not matter); .F.: the items go to the fields in their order
 *    "map"       numbers of the fields for the items, instead of the names
 *    "progress"  block
 * Returns a hash:
 *    "records", "loss", "first" { record, field } as DbuRebuild()
 *    "unknown"   names of the header that are no fields
 */
FUNCTION DbuCsvImport( cFile, hOpt )

   LOCAL hRet := { "records" => 0, "loss" => 0, "first" => NIL, "unknown" => {} }
   LOCAL cPage := hb_SetCodepage(), aRead, aItems, aStruct := dbStruct(), aMap, n, nField, lLoss, xValue

   aRead := CsvOpen( cFile, hOpt[ "from" ], hOpt[ "page" ], hOpt[ "sep" ] )
   TRY
      hb_SetCodepage( hOpt[ "page" ] )
      IF hOpt[ "map" ] != NIL
         aMap := hOpt[ "map" ]
      ENDIF
      IF hOpt[ "header" ]
         aItems := CsvRecord( aRead )
         IF aMap == NIL .AND. aItems != NIL
            aMap := {}
            FOR n := 1 TO Len( aItems )
               nField := FieldPos( AllTrim( aItems[ n ] ) )
               IF nField == 0
                  /* The name that DBU gives a field for such a column. */
                  nField := FieldPos( DbuNewName( hb_StrToUTF8( aItems[ n ], hOpt[ "page" ] ), {}, 0 ) )
               ENDIF
               AAdd( aMap, nField )
               IF nField == 0
                  AAdd( hRet[ "unknown" ], AllTrim( aItems[ n ] ) )
               ENDIF
            NEXT
         ENDIF
      ELSEIF aMap == NIL
         aMap := {}
         AEval( aStruct, {| a, i | HB_SYMBOL_UNUSED( a ), AAdd( aMap, i ) } )
      ENDIF

      DO WHILE ( aItems := CsvRecord( aRead ) ) != NIL
         dbAppend()
         IF NetErr()
            DbuRaise( "Cannot append a record" )
         ENDIF
         FOR n := 1 TO Min( Len( aItems ), Len( aMap ) )
            nField := aMap[ n ]
            IF nField > 0 .AND. ! aStruct[ nField, DBS_TYPE ] == "="
               xValue := DbuConvert( aItems[ n ], aStruct[ nField ], @lLoss )
               IF lLoss
                  IF hRet[ "loss" ]++ == 0
                     hRet[ "first" ] := { RecNo(), aStruct[ nField, DBS_NAME ] }
                  ENDIF
               ENDIF
               FieldPut( nField, xValue )
            ENDIF
         NEXT
         IF ++hRet[ "records" ] % 500 == 0 .AND. hOpt[ "progress" ] != NIL
            Eval( hOpt[ "progress" ], hRet[ "records" ] )
         ENDIF
      ENDDO
      dbCommit()
      dbUnlock()
   FINALLY
      FClose( aRead[ RD_HANDLE ] )
      hb_SetCodepage( cPage )
   END

   RETURN hRet

/* What the texts of a column can be, see DbuCsvStruct(). */
#define CO_EMPTY    1
#define CO_NUMBER   2
#define CO_DATE     3
#define CO_STAMP    4
#define CO_LOGICAL  5
#define CO_LEN      6
#define CO_INT      7
#define CO_DEC      8

/* A structure for the table of a CSV file, guessed from all its records.
   cPage is the code page of the table. */
FUNCTION DbuCsvStruct( cFile, cFrom, cPage, cSep, lHeader )

   LOCAL aRead := CsvOpen( cFile, cFrom, cPage, cSep ), aItems, aCols := {}, aNames := {}, n, aStruct := {}

   TRY
      IF lHeader
         aNames := CsvRecord( aRead )
         IF aNames == NIL
            aNames := {}
         ENDIF
         AEval( aNames, {|| AAdd( aCols, NewColumn() ) } )
      ENDIF
      DO WHILE ( aItems := CsvRecord( aRead ) ) != NIL
         FOR n := 1 TO Len( aItems )
            IF n > Len( aCols )
               AAdd( aCols, NewColumn() )
            ENDIF
            LookAt( aCols[ n ], AllTrim( aItems[ n ] ), Len( RTrim( aItems[ n ] ) ) )
         NEXT
      ENDDO
   FINALLY
      FClose( aRead[ RD_HANDLE ] )
   END

   FOR n := 1 TO Len( aCols )
      AAdd( aStruct, ColumnField( aCols[ n ], ;
         DbuNewName( iif( n <= Len( aNames ), hb_StrToUTF8( aNames[ n ], cPage ), "" ), aStruct, n ) ) )
   NEXT

   RETURN aStruct

STATIC FUNCTION NewColumn()

   RETURN { .T., .T., .T., .T., .T., 1, 1, 0 }

STATIC PROCEDURE LookAt( aCol, cText, nLen )

   LOCAL lOk, nPos

   IF cText == ""
      RETURN
   ENDIF
   aCol[ CO_EMPTY ] := .F.
   aCol[ CO_LEN ] := Max( aCol[ CO_LEN ], nLen )
   IF aCol[ CO_NUMBER ]
      /* "007" is a code, not a number. */
      DbuToNumber( cText, @lOk )
      IF ! lOk .OR. Left( cText, 1 ) == "+" .OR. ( Left( cText, 1 ) == "0" .AND. IsDigit( SubStr( cText, 2, 1 ) ) )
         aCol[ CO_NUMBER ] := .F.
      ELSE
         cText := StrTran( cText, ",", "." )
         nPos := RAt( ".", cText )
         aCol[ CO_INT ] := Max( aCol[ CO_INT ], iif( nPos == 0, Len( cText ), nPos - 1 ) )
         aCol[ CO_DEC ] := Max( aCol[ CO_DEC ], iif( nPos == 0, 0, Len( cText ) - nPos ) )
      ENDIF
   ENDIF
   IF aCol[ CO_DATE ]
      DbuToDate( cText, @lOk )
      aCol[ CO_DATE ] := lOk .AND. ! DbuIsDigits( cText )
   ENDIF
   IF aCol[ CO_STAMP ]
      DbuToStamp( cText, @lOk )
      aCol[ CO_STAMP ] := lOk .AND. ! DbuIsDigits( cText )
   ENDIF
   IF aCol[ CO_LOGICAL ]
      DbuToLogical( cText, @lOk )
      aCol[ CO_LOGICAL ] := lOk .AND. ! DbuIsDigits( cText )
   ENDIF

   RETURN

STATIC FUNCTION ColumnField( aCol, cName )

   LOCAL nLen

   DO CASE
   CASE aCol[ CO_EMPTY ]
      RETURN { cName, "C", 10, 0 }
   CASE aCol[ CO_LOGICAL ]
      RETURN { cName, "L", 1, 0 }
   CASE aCol[ CO_DATE ]
      RETURN { cName, "D", 8, 0 }
   CASE aCol[ CO_STAMP ]
      RETURN { cName, "T", 8, 0 }
   CASE aCol[ CO_NUMBER ]
      nLen := aCol[ CO_INT ] + iif( aCol[ CO_DEC ] > 0, aCol[ CO_DEC ] + 1, 0 )
      IF nLen <= 19 .AND. aCol[ CO_DEC ] <= 9
         RETURN { cName, "N", nLen, aCol[ CO_DEC ] }
      ENDIF
   ENDCASE
   IF aCol[ CO_LEN ] > 254
      RETURN { cName, "M", 10, 0 }
   ENDIF

   RETURN { cName, "C", aCol[ CO_LEN ], 0 }

/* A field name of a text in UTF-8: letters without accents, 10 characters
   at most, not used in aStruct yet. */
FUNCTION DbuNewName( cText, aStruct, nField )

   LOCAL cName := "", cChar, n, cBase

   cText := Upper( Plain( AllTrim( cText ) ) )
   FOR n := 1 TO Len( cText )
      cChar := SubStr( cText, n, 1 )
      IF cChar $ "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
         cName += cChar
      ELSEIF ! Right( cName, 1 ) == "_" .AND. ! cName == ""
         cName += "_"
      ENDIF
   NEXT
   cName := Left( cName, 10 )
   IF Right( cName, 1 ) == "_"
      cName := Left( cName, Len( cName ) - 1 )
   ENDIF
   IF cName == ""
      cName := "FIELD" + LTrim( Str( nField ) )
   ELSEIF IsDigit( cName )
      cName := Left( "P" + cName, 10 )
   ENDIF
   cBase := cName
   n := 1
   DO WHILE AScan( aStruct, {| a | a[ DBS_NAME ] == cName } ) > 0
      cChar := LTrim( Str( ++n ) )
      cName := Left( cBase, 10 - Len( cChar ) ) + cChar
   ENDDO

   RETURN cName

/* Letters with accents (UTF-8, Latin-1 and Latin Extended-A) without
   them; other characters above 127 become spaces. */
STATIC FUNCTION Plain( cText )

   LOCAL cOut := "", n := 1, nCode
   /* U+00C0 to U+00FF and U+0100 to U+017F. */
   LOCAL cLatin := "AAAAAAACEEEEIIIIDNOOOOO OUUUUY saaaaaaaceeeeiiiidnooooo ouuuuy y"
   LOCAL cExtended := "AaAaAaCcCcCcCcDdDdEeEeEeEeEeGgGgGgGgHhHhIiIiIiIiIiIiJjKkkLlLlLlLlLlNnNnNnnNnOoOoOoOoRrRrRrSsSsSsSsTtTtTtUuUuUuUuUuUuWwYyYZzZzZzs"

   DO WHILE n <= Len( cText )
      nCode := Asc( SubStr( cText, n, 1 ) )
      IF nCode < 128
         cOut += Chr( nCode )
         n++
      ELSEIF nCode >= 194 .AND. nCode <= 223
         nCode := ( nCode - 192 ) * 64 + Asc( SubStr( cText, n + 1, 1 ) ) - 128
         DO CASE
         CASE nCode >= 0xC0 .AND. nCode <= 0xFF
            cOut += SubStr( cLatin, nCode - 0xC0 + 1, 1 )
         CASE nCode >= 0x100 .AND. nCode <= 0x17F
            cOut += SubStr( cExtended, nCode - 0x100 + 1, 1 )
         OTHERWISE
            cOut += " "
         ENDCASE
         n += 2
      ELSE
         cOut += " "
         n += iif( nCode >= 240, 4, iif( nCode >= 224, 3, 1 ) )
      ENDIF
   ENDDO

   RETURN cOut

/* ------------------------------------------------------------------ */
/* A new table                                                         */
/* ------------------------------------------------------------------ */

/* Creates an empty table and writes its code page into the header. */
PROCEDURE DbuCreate( cFile, aStruct, cDriver, cPage )

   dbCreate( cFile, AEval( AClone( aStruct ), {| a | ASize( a, 4 ) } ), cDriver )
   WriteMark( cFile, DbuPageMark( cPage ) )

   RETURN

/* Checks a structure; returns { row, code } of the first mistake, or NIL.
   Codes: "empty" (no field), "name", "twice", "type", "len", "dec". */
FUNCTION DbuCheckStruct( aStruct )

   LOCAL n, aField, cName, cType, nLen, nDec

   IF Empty( aStruct )
      RETURN { 0, "empty" }
   ENDIF
   FOR n := 1 TO Len( aStruct )
      aField := aStruct[ n ]
      cName := aField[ DBS_NAME ]
      cType := aField[ DBS_TYPE ]
      nLen := aField[ DBS_LEN ]
      nDec := aField[ DBS_DEC ]
      IF ! IsFieldName( cName )
         RETURN { n, "name" }
      ELSEIF AScan( aStruct, {| a | a[ DBS_NAME ] == cName } ) < n
         RETURN { n, "twice" }
      ELSEIF Len( cType ) != 1 .OR. ! cType $ "CNDLMFIBYT@="
         RETURN { n, "type" }
      ELSEIF nLen < 1 .OR. ( cType $ "NF" .AND. nLen > 32 ) .OR. ( cType == "I" .AND. nLen > 8 ) .OR. nLen > 65535
         RETURN { n, "len" }
      ELSEIF nDec < 0 .OR. ( nDec > 0 .AND. ! cType $ "NFIBY" ) .OR. ( cType $ "NF" .AND. nDec > 0 .AND. nDec > nLen - 2 )
         RETURN { n, "dec" }
      ENDIF
   NEXT

   RETURN NIL

STATIC FUNCTION IsFieldName( cName )

   LOCAL n

   IF Empty( cName ) .OR. Len( cName ) > 10 .OR. ! Left( cName, 1 ) $ "ABCDEFGHIJKLMNOPQRSTUVWXYZ_"
      RETURN .F.
   ENDIF
   FOR n := 2 TO Len( cName )
      IF ! SubStr( cName, n, 1 ) $ "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_"
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

/* The length and decimals that a type has by itself, or NIL when they can
   be chosen. */
FUNCTION DbuFixedLen( cType )

   DO CASE
   CASE cType $ "DTBY@="
      RETURN 8
   CASE cType == "L"
      RETURN 1
   CASE cType == "M"
      RETURN 10
   ENDCASE

   RETURN NIL

/* A memo may keep other values than a text: FlexFile and SIx (DBFCDX,
   FPT) store whole arrays, numbers and dates there. */
FUNCTION DbuIsText( xValue )

   RETURN ValType( xValue ) $ "CMU"

/* The lines that show a value kept in a memo; an array item by item. */
FUNCTION DbuValueLines( xValue, cIndent )

   LOCAL aLines := {}, xItem, cNumber

   hb_default( @cIndent, "" )
   IF ! hb_isArray( xValue )
      RETURN { cIndent + iif( ValType( xValue ) == "U", "NIL", AllTrim( DbuText( xValue ) ) ) }
   ENDIF
   IF Len( xValue ) == 0
      RETURN { cIndent + "{}" }
   ENDIF
   FOR EACH xItem IN xValue
      cNumber := cIndent + PadL( LTrim( Str( HB_EnumIndex() ) ), Len( LTrim( Str( Len( xValue ) ) ) ) ) + "  "
      IF hb_isArray( xItem ) .AND. Len( xItem ) > 0
         AAdd( aLines, cNumber + "{" + LTrim( Str( Len( xItem ) ) ) + "}" )
         AEval( DbuValueLines( xItem, Space( Len( cNumber ) ) ), {| c | AAdd( aLines, c ) } )
      ELSE
         AAdd( aLines, cNumber + DbuValueLines( xItem )[ 1 ] )
      ENDIF
   NEXT

   RETURN aLines

/* A value as a text to show and to search: one line. */
FUNCTION DbuText( xValue )

   LOCAL cType := ValType( xValue )

   DO CASE
   CASE cType == "N"
      RETURN Str( xValue )
   CASE cType == "D"
      RETURN DToC( xValue )
   CASE cType == "T"
      RETURN DbuStamp( xValue )
   CASE cType == "L"
      RETURN iif( xValue, "T", "F" )
   CASE cType == "U"
      RETURN ""
   CASE ! cType $ "CM"
      RETURN hb_ValToExp( xValue )
   ENDCASE

   RETURN xValue

/* A value as an expression, for a filter by the value of a cell. */
FUNCTION DbuLiteral( xValue )

   LOCAL cType := ValType( xValue )

   DO CASE
   CASE cType == "N"
      RETURN LTrim( Str( xValue ) )
   CASE cType == "D"
      RETURN 'SToD( "' + DToS( xValue ) + '" )'
   CASE cType == "T"
      RETURN 'SToT( "' + iif( Empty( xValue ), "00000000", TToS( xValue ) ) + '" )'
   CASE cType == "L"
      RETURN iif( xValue, ".T.", ".F." )
   ENDCASE
   IF ! '"' $ xValue
      RETURN '"' + xValue + '"'
   ELSEIF ! "'" $ xValue
      RETURN "'" + xValue + "'"
   ENDIF

   RETURN "[" + xValue + "]"
