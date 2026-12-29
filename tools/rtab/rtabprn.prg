/*
 * rtabprn.prg - rTab: the records on paper or in a PDF file, with groups
 * and totals. Without a screen; prints with the PS* functions.
 */

#include "pscript.ch"

/* Millimetres. */
#define PAD           1.2      // between the text of a cell and its edge
#define GAP_TITLE     3
#define FONT_MAX      9
#define FONT_MIN      6
#define TEXT_MIN     14        // the narrowest column of texts

/* The kinds of the lines. */
#define LINE_ROW      1
#define LINE_GROUP    2
#define LINE_SUM      3
#define LINE_LABEL    4        // the words of the sums on a line of their own

/*
 * Prints the records of a scope. hOpt:
 *    "columns"    see RtColumns()
 *    "scope"      which records, see RtScope()
 *    "title"      heading
 *    "note"       a line under the heading, ""
 *    "group"      block of the value that makes groups, NIL without them
 *    "grouphead"  what the groups are by
 *    "totals"     numbers of the columns to add up
 *    "landscape"  .T., .F., NIL: by the width of the columns
 *    "file"       a PDF file, or NIL for a printer
 *    "printer"    number of the printer, 0 the default one
 *    "progress"   block or NIL
 * Returns { "records", "pages", "cut" (texts that had no room) }. Without
 * records a PDF says that there are none and a printer gets nothing.
 */
FUNCTION RtPrint( hOpt )

   LOCAL aLines, hPage, nError, hRet, nRec := RecNo(), lDone := .F., aRecords

   aRecords := RtRecords( hOpt[ "scope" ], hOpt[ "progress" ] )
   IF Len( aRecords ) == 0 .AND. hOpt[ "file" ] == NIL
      RETURN { "records" => 0, "pages" => 0, "cut" => 0 }
   ENDIF
   aLines := Lines( aRecords, hOpt )
   IF PSInit() != PSE_NOERROR
      CmdFail( "The print cannot be started." )
   ENDIF
   TRY
      PSAsciiToAnsi( .T. )
      PSSetUnit( APS_MILL )
      PSSetPageSize( DMPAPER_A4 )
      IF hOpt[ "file" ] == NIL
         PSSetDevice( DEV_PRINTER )
         PSSetPrinter( hOpt[ "printer" ] )
      ELSE
         PSSetDevice( DEV_PDFFILE )
         PSSetFileName( hOpt[ "file" ] )
      ENDIF
      hPage := Layout( aRecords, aLines, hOpt )
      aLines := Labels( aLines, hPage, hOpt )
      nError := PSBeginDoc( hOpt[ "printer" ], hOpt[ "title" ], iif( hPage[ "landscape" ], APS_LANDSCAPE, APS_PORTRAIT ) )
      IF nError != PSE_NOERROR
         CmdFail( iif( hOpt[ "file" ] == NIL, "The printer is not available.", "The PDF file cannot be created: " + hOpt[ "file" ] ) )
      ENDIF
      TRY
         hRet := Pages( aLines, hPage, hOpt )
         lDone := .T.
      FINALLY
         IF lDone
            PSEndDoc()
         ELSE
            PSAbort()
         ENDIF
      END
   FINALLY
      PSShutDown()
      dbGoto( nRec )
   END
   IF hOpt[ "file" ] != NIL .AND. ! File( hOpt[ "file" ] )
      CmdFail( "The PDF file cannot be written: " + hOpt[ "file" ] )
   ENDIF
   hRet[ "records" ] := Len( aRecords )

   RETURN hRet

/* ------------------------------------------------------------------ */
/* What will be printed                                                */
/* ------------------------------------------------------------------ */

/* The lines: { kind, record or text, sums }. The records of a group stand
   together, whatever the order of the table is. */
STATIC FUNCTION Lines( aRecords, hOpt )

   LOCAL aLines := {}, aSort, aRow, xLast, lFirst := .T., aAll := Zeros( hOpt ), aSums := Zeros( hOpt ), nCount := 0, n

   IF hOpt[ "group" ] == NIL
      FOR EACH n IN aRecords
         dbGoto( n )
         AAdd( aLines, { LINE_ROW, n, NIL } )
         AddUp( aAll, hOpt )
      NEXT
   ELSE
      aSort := {}
      FOR EACH n IN aRecords
         dbGoto( n )
         AAdd( aSort, { GroupValue( hOpt ), HB_EnumIndex(), n } )
      NEXT
      ASort( aSort,,, {| a, b | a[ 1 ] < b[ 1 ] .OR. ( ! a[ 1 ] > b[ 1 ] .AND. a[ 2 ] < b[ 2 ] ) } )
      FOR EACH aRow IN aSort
         IF lFirst .OR. ! aRow[ 1 ] == xLast
            IF ! lFirst
               AAdd( aLines, { LINE_SUM, "Total " + RtShown( xLast, 40 ) + " (" + LTrim( Str( nCount ) ) + ")", aSums } )
            ENDIF
            xLast := aRow[ 1 ]
            lFirst := .F.
            nCount := 0
            aSums := Zeros( hOpt )
            AAdd( aLines, { LINE_GROUP, hOpt[ "grouphead" ] + ": " + RtShown( xLast, 80 ), NIL } )
         ENDIF
         dbGoto( aRow[ 3 ] )
         AAdd( aLines, { LINE_ROW, aRow[ 3 ], NIL } )
         nCount++
         AddUp( aSums, hOpt )
         AddUp( aAll, hOpt )
      NEXT
      IF ! lFirst
         AAdd( aLines, { LINE_SUM, "Total " + RtShown( xLast, 40 ) + " (" + LTrim( Str( nCount ) ) + ")", aSums } )
      ENDIF
   ENDIF
   AAdd( aLines, { LINE_SUM, "Records in total: " + LTrim( Str( Len( aRecords ) ) ), aAll } )

   RETURN aLines

STATIC FUNCTION GroupValue( hOpt )

   LOCAL xValue := Eval( hOpt[ "group" ] )

   IF hb_isLogical( xValue )
      RETURN iif( xValue, "yes", "no" )
   ENDIF

   RETURN iif( hb_isString( xValue ), RTrim( xValue ), iif( ValType( xValue ) $ "NDT", xValue, DbuText( xValue ) ) )

STATIC FUNCTION Zeros( hOpt )

   RETURN AFill( Array( Len( hOpt[ "totals" ] ) ), 0 )

STATIC PROCEDURE AddUp( aSums, hOpt )

   LOCAL n

   FOR n := 1 TO Len( aSums )
      aSums[ n ] += Eval( hOpt[ "columns" ][ hOpt[ "totals" ][ n ] ][ "block" ] )
   NEXT

   RETURN

/* The text of a cell: one line. */
STATIC FUNCTION CellText( hCol )

   LOCAL cText := RtPretty( Eval( hCol[ "block" ] ), hCol[ "dec" ] )

   IF Chr( 10 ) $ cText .OR. Chr( 13 ) $ cText .OR. Chr( 9 ) $ cText
      cText := StrTran( StrTran( StrTran( cText, Chr( 13 ) ), Chr( 10 ), " " ), Chr( 9 ), " " )
   ENDIF

   RETURN cText

/* ------------------------------------------------------------------ */
/* Widths                                                              */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE UseFont( nSize, lBold )

   PSSetFont( APS_ARIAL, iif( lBold == .T., APS_BOLD, APS_PLAIN ), nSize, APS_BLACK, APS_NONE, 0 )

   RETURN

/* Finds the font, the direction of the paper and the widths of the columns.
   A number must fit whole, a text may be cut. */
STATIC FUNCTION Layout( aRecords, aLines, hOpt )

   LOCAL aCols := hOpt[ "columns" ], aWide := Array( Len( aCols ) ), aLine, n, i, nSize := FONT_MAX, aNeed, nSpace, lLand := ( hOpt[ "landscape" ] == .T. ), nNeed, nLow, nMargin, nRec, nShare

   /* The widest text of each column with the largest font. */
   UseFont( nSize, .T. )
   FOR n := 1 TO Len( aCols )
      aWide[ n ] := PSGetTextWidth( aCols[ n ][ "head" ] )
   NEXT
   FOR EACH aLine IN aLines
      IF aLine[ 1 ] == LINE_SUM
         FOR i := 1 TO Len( aLine[ 3 ] )
            n := hOpt[ "totals" ][ i ]
            aWide[ n ] := Max( aWide[ n ], PSGetTextWidth( RtPretty( aLine[ 3 ][ i ], aCols[ n ][ "dec" ] ) ) )
         NEXT
      ENDIF
   NEXT
   UseFont( nSize )
   FOR EACH nRec IN aRecords
      dbGoto( nRec )
      FOR n := 1 TO Len( aCols )
         aWide[ n ] := Max( aWide[ n ], PSGetTextWidth( CellText( aCols[ n ] ) ) )
      NEXT
   NEXT

   /* A printer cannot print to the edge and counts from what it can. */
   nMargin := iif( hOpt[ "file" ] == NIL, 5, 12 )
   DO WHILE .T.
      PSSetOrientation( iif( lLand, APS_LANDSCAPE, APS_PORTRAIT ) )
      nSpace := PSGetMaxWidth() - 2 * nMargin
      aNeed := {}
      AEval( aWide, {| w | AAdd( aNeed, w * nSize / FONT_MAX * 1.01 + 2 * PAD ) } )
      nNeed := Total( aNeed )
      IF nNeed <= nSpace
         EXIT
      ENDIF
      IF ! lLand .AND. hOpt[ "landscape" ] == NIL
         lLand := .T.
      ELSEIF nSize > FONT_MIN
         nSize -= 0.5
      ELSE
         /* Now the texts give some of their width, the widest most. */
         nLow := 0
         FOR n := 1 TO Len( aCols )
            nLow += iif( MayCut( aCols[ n ] ), Min( aNeed[ n ], TEXT_MIN ), aNeed[ n ] )
         NEXT
         IF nLow > nSpace
            CmdFail( "The columns do not fit in the width of the paper. Choose fewer of them" + iif( lLand, ".", ", or print in landscape." ) )
         ENDIF
         nShare := ( nSpace - nLow ) / ( nNeed - nLow )
         FOR n := 1 TO Len( aCols )
            IF MayCut( aCols[ n ] ) .AND. aNeed[ n ] > TEXT_MIN
               aNeed[ n ] := TEXT_MIN + ( aNeed[ n ] - TEXT_MIN ) * nShare
            ENDIF
         NEXT
         EXIT
      ENDIF
   ENDDO

   RETURN { "size" => nSize, "landscape" => lLand, "widths" => aNeed, "margin" => nMargin, "total" => Total( aNeed ), ;
      "row" => nSize * 0.3528 * 1.55, "height" => PSGetMaxHeight(), "width" => PSGetMaxWidth(), "cut" => 0 }

/* The words of a sum go before the first sum. Where one of them has no
   room there, they all stand on a line of their own. */
STATIC FUNCTION Labels( aLines, hPage, hOpt )

   LOCAL aOut := {}, aLine, nRoom := - 2 * PAD, n, lOwn := .F.

   IF Len( hOpt[ "totals" ] ) == 0
      RETURN aLines
   ENDIF
   FOR n := 1 TO Len( hOpt[ "columns" ] )
      IF AScan( hOpt[ "totals" ], n ) > 0
         EXIT
      ENDIF
      nRoom += hPage[ "widths" ][ n ]
   NEXT
   UseFont( hPage[ "size" ], .T. )
   FOR EACH aLine IN aLines
      IF aLine[ 1 ] == LINE_SUM .AND. PSGetTextWidth( aLine[ 2 ] ) > nRoom
         lOwn := .T.
         EXIT
      ENDIF
   NEXT
   IF ! lOwn
      RETURN aLines
   ENDIF
   FOR EACH aLine IN aLines
      IF aLine[ 1 ] == LINE_SUM
         AAdd( aOut, { LINE_LABEL, aLine[ 2 ], NIL } )
         aLine := { LINE_SUM, "", aLine[ 3 ] }
      ENDIF
      AAdd( aOut, aLine )
   NEXT

   RETURN aOut

STATIC FUNCTION MayCut( hCol )

   RETURN hCol[ "type" ] $ "CM"

STATIC FUNCTION Total( aValues )

   LOCAL nSum := 0

   AEval( aValues, {| n | nSum += n } )

   RETURN nSum

/* ------------------------------------------------------------------ */
/* Pages                                                               */
/* ------------------------------------------------------------------ */

STATIC FUNCTION Pages( aLines, hPage, hOpt )

   LOCAL aPages := {}, aPage := {}, n, nFit, nPage, nTop, nUsed := 0, aLine, nWas := 0

   /* The heading of the page takes three lines more on the first one. */
   nTop := hPage[ "margin" ] + 6 + GAP_TITLE + iif( hOpt[ "note" ] == "", 0, 5 )
   nFit := Int( ( hPage[ "height" ] - nTop - 2 * hPage[ "margin" ] - 2 ) / hPage[ "row" ] ) - 1
   FOR n := 1 TO Len( aLines )
      /* The name of a group stays with its first record. */
      IF nUsed >= nFit .OR. ( aLines[ n ][ 1 ] == LINE_GROUP .AND. nUsed > nFit - 3 )
         AAdd( aPages, aPage )
         aPage := {}
         nUsed := 0
      ENDIF
      AAdd( aPage, aLines[ n ] )
      nUsed++
   NEXT
   AAdd( aPages, aPage )

   FOR nPage := 1 TO Len( aPages )
      IF nPage > 1
         PSNewPage()
      ENDIF
      n := Heading( hPage, hOpt, nTop )
      FOR EACH aLine IN aPages[ nPage ]
         PrintLine( aLine, n, hPage, hOpt )
         n += hPage[ "row" ]
      NEXT
      UseFont( 8 )
      PSTextOut( hPage[ "height" ] - hPage[ "margin" ], hPage[ "margin" ], DToC( Date() ) + "  " + Left( Time(), 5 ) )
      PSTextOut( hPage[ "height" ] - hPage[ "margin" ], hPage[ "width" ] - hPage[ "margin" ], "page " + LTrim( Str( nPage ) ) + " z " + LTrim( Str( Len( aPages ) ) ),, APS_RIGHT )
      AEval( aPages[ nPage ], {| a | nWas += iif( a[ 1 ] == LINE_ROW, 1, 0 ) } )
      IF hOpt[ "progress" ] != NIL
         Eval( hOpt[ "progress" ], nWas )
      ENDIF
   NEXT

   RETURN { "pages" => Len( aPages ), "cut" => hPage[ "cut" ] }

/* The title and the names of the columns; returns where the rows begin. */
STATIC FUNCTION Heading( hPage, hOpt, nTop )

   LOCAL nLeft := hPage[ "margin" ], n, hCol, nRow := hPage[ "row" ]

   UseFont( 13, .T. )
   PSTextOut( hPage[ "margin" ], nLeft, Cut( hOpt[ "title" ], hPage[ "width" ] - 2 * nLeft ) )
   IF ! hOpt[ "note" ] == ""
      UseFont( 8 )
      PSTextOut( hPage[ "margin" ] + 6.5, nLeft, Cut( hOpt[ "note" ], hPage[ "width" ] - 2 * nLeft ) )
   ENDIF
   PSFrame( nTop, nLeft, nTop + nRow, nLeft + hPage[ "total" ], 0, APS_NONE, RGB( 226, 231, 236 ), APS_SOLID )
   UseFont( hPage[ "size" ], .T. )
   FOR n := 1 TO Len( hOpt[ "columns" ] )
      hCol := hOpt[ "columns" ][ n ]
      Cell( nTop, nLeft, hPage[ "widths" ][ n ], hCol[ "head" ], hCol[ "type" ] == "N", hPage, .F. )
      nLeft += hPage[ "widths" ][ n ]
   NEXT

   RETURN nTop + nRow

STATIC PROCEDURE PrintLine( aLine, nTop, hPage, hOpt )

   LOCAL nLeft := hPage[ "margin" ], n, hCol, i, nRight := nLeft + hPage[ "total" ]

   SWITCH aLine[ 1 ]
   CASE LINE_ROW
      dbGoto( aLine[ 2 ] )
      UseFont( hPage[ "size" ] )
      FOR n := 1 TO Len( hOpt[ "columns" ] )
         hCol := hOpt[ "columns" ][ n ]
         Cell( nTop, nLeft, hPage[ "widths" ][ n ], CellText( hCol ), hCol[ "type" ] == "N", hPage, .T. )
         nLeft += hPage[ "widths" ][ n ]
      NEXT
      PSLine( nTop + hPage[ "row" ], hPage[ "margin" ], nTop + hPage[ "row" ], nRight, 0.2, RGB( 200, 205, 210 ) )
      EXIT
   CASE LINE_GROUP
      UseFont( hPage[ "size" ], .T. )
      PSTextOut( nTop + hPage[ "row" ] * 0.2, nLeft + PAD, Cut( aLine[ 2 ], hPage[ "width" ] - 2 * hPage[ "margin" ] - 2 * PAD ) )
      PSLine( nTop + hPage[ "row" ], nLeft, nTop + hPage[ "row" ], nRight, 0.5, APS_BLACK )
      EXIT
   CASE LINE_LABEL
   CASE LINE_SUM
      UseFont( hPage[ "size" ], .T. )
      IF ! aLine[ 2 ] == ""
         PSLine( nTop, nLeft, nTop, nRight, 0.5, APS_BLACK )
         PSTextOut( nTop + hPage[ "row" ] * 0.2, nLeft + PAD, Cut( aLine[ 2 ], hPage[ "width" ] - 2 * hPage[ "margin" ] - 2 * PAD ) )
         IF aLine[ 1 ] == LINE_LABEL
            EXIT
         ENDIF
      ENDIF
      FOR n := 1 TO Len( hOpt[ "columns" ] )
         IF ( i := AScan( hOpt[ "totals" ], n ) ) > 0
            Cell( nTop, nLeft, hPage[ "widths" ][ n ], RtPretty( aLine[ 3 ][ i ], hOpt[ "columns" ][ n ][ "dec" ] ), .T., hPage, .F. )
         ENDIF
         nLeft += hPage[ "widths" ][ n ]
      NEXT
      EXIT
   END

   RETURN

STATIC PROCEDURE Cell( nTop, nLeft, nWidth, cText, lRight, hPage, lCount )

   LOCAL cShown

   IF cText == ""
      RETURN
   ENDIF
   cShown := Cut( cText, nWidth - 2 * PAD )
   IF lCount .AND. ! cShown == cText
      hPage[ "cut" ]++
   ENDIF
   IF lRight
      PSTextOut( nTop + hPage[ "row" ] * 0.2, nLeft + nWidth - PAD, cShown,, APS_RIGHT )
   ELSE
      PSTextOut( nTop + hPage[ "row" ] * 0.2, nLeft + PAD, cShown )
   ENDIF

   RETURN

/* The beginning of a text that fits a width, with dots when it is cut. */
STATIC FUNCTION Cut( cText, nWidth )

   LOCAL nLow := 0, nHigh, nTry

   IF PSGetTextWidth( cText ) <= nWidth
      RETURN cText
   ENDIF
   nHigh := Len( cText )
   DO WHILE nHigh - nLow > 1
      nTry := Int( ( nLow + nHigh ) / 2 )
      IF PSGetTextWidth( Left( cText, nTry ) + "..." ) <= nWidth
         nLow := nTry
      ELSE
         nHigh := nTry
      ENDIF
   ENDDO

   RETURN Left( cText, nLow ) + "..."
