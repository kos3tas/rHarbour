/*
 * nfclrsel.prg – FT_ClrSel() and FT_Pegs() of the Nanforum library.
 *
 * After the documentation of Nanforum and the behaviour of Harbour's
 * `contrib/hbnf`; the code is rHarbour's own.
 */

#include "inkey.ch"
#include "setcurs.ch"

#define BOX_SINGLE  ( Chr( 218 ) + Chr( 196 ) + Chr( 191 ) + Chr( 179 ) + ;
                      Chr( 217 ) + Chr( 196 ) + Chr( 192 ) + Chr( 179 ) )
#define BOX_DOUBLE  ( Chr( 201 ) + Chr( 205 ) + Chr( 187 ) + Chr( 186 ) + ;
                      Chr( 188 ) + Chr( 205 ) + Chr( 200 ) + Chr( 186 ) )
#define HLINE       Chr( 196 )

/* a color setting: { cName, cColor, cType, cCharacter } */
#define C_NAME   1
#define C_CLR    2
#define C_TYPE   3
#define C_CHAR   4

/* FT_ClrSel( aSettings, [lColor], [cSample] ) -> aSettings: lets the user
   choose the colors of a program from a palette, with a sample of what
   they are for: cType "D" desktop, "T" title, "M" menu, "G" gets, "W"
   window (default), "B" browser, "A" AChoice(). */
FUNCTION FT_ClrSel( aSettings, lColor, cSample )

   LOCAL aOld := AClone( aSettings ), aNames := {}, aPalette, aSet, cBefore := ""
   LOCAL nWidth := 1, nTop, nLeft, nBottom, nRight, nChoice := 1, cAfter := "", i, j
   LOCAL nRow := Row(), nCol := Col(), aSets := FT_SaveSets(), cScreen := SaveScreen()

   lColor := iif( lColor == NIL, IsColor(), lColor )
   cSample := PadR( iif( cSample == NIL, Chr( 254 ) + Chr( 254 ), cSample ), 2 )
   SetCursor( SC_NONE )
   SetColor( iif( lColor, "GR+/N,,N/N", "W+/N,,N/N" ) )
   hb_Scroll()

   aPalette := Palette( iif( lColor, { "N", "B", "G", "BG", "R", "RB", "GR", "W" }, { "N", "B", "W" } ) )
   DispBegin()
   hb_DispBox( 0, 28, Len( aPalette ) + 1, 30 + Len( aPalette ) * 3, BOX_SINGLE )
   FOR i := 1 TO Len( aPalette )
      FOR j := 1 TO Len( aPalette )
         hb_DispOutAt( i, j * 3 + 27, cSample, aPalette[ i, j ] )
      NEXT
   NEXT
   DispEnd()

   FOR EACH aSet IN aSettings
      ASize( aSet, 4 )
      aSet[ C_CLR ] := Upper( iif( aSet[ C_CLR ] == NIL, "", aSet[ C_CLR ] ) )
      aSet[ C_TYPE ] := Upper( iif( aSet[ C_TYPE ] == NIL, "W", aSet[ C_TYPE ] ) )
      aSet[ C_CHAR ] := iif( aSet[ C_CHAR ] == NIL, "", aSet[ C_CHAR ] )
      cBefore += aSet[ C_CLR ] + "|" + aSet[ C_CHAR ] + "|"
      nWidth := Max( nWidth, Min( Len( aSet[ C_NAME ] ), 20 ) )
   NEXT
   AEval( aSettings, {| a | AAdd( aNames, " " + PadR( a[ C_NAME ], nWidth ) + " " ) } )
   nWidth += 2
   nTop := Max( Int( ( 18 - Len( aNames ) ) / 2 ) - 1, 1 )
   nBottom := Min( nTop + Len( aNames ) + 1, 17 )
   nLeft := Max( Int( ( 27 - nWidth ) / 2 ) - 2, 1 )
   nRight := Min( nLeft + nWidth + 3, 26 )

   DO WHILE nChoice != 0
      SetColor( iif( lColor, "N/W,W+/R", "N/W,W+/N" ) )
      hb_Scroll( nTop, nLeft, nBottom, nRight )
      hb_DispBox( nTop, nLeft + 1, nBottom, nRight - 1, BOX_DOUBLE )
      nChoice := AChoice( nTop + 1, nLeft + 2, nBottom - 1, nRight - 2, aNames,,, nChoice )
      IF nChoice != 0
         hb_DispOutAt( Row(), nLeft + 2, aNames[ nChoice ], hb_ColorIndex( SetColor(), 1 ) )
         hb_DispBox( nTop, nLeft + 1, nBottom, nRight - 1, BOX_SINGLE )
         ChangeSetting( aSettings[ nChoice ], aPalette, lColor )
      ENDIF
   ENDDO

   AEval( aSettings, {| a | cAfter += a[ C_CLR ] + "|" + a[ C_CHAR ] + "|" } )
   nChoice := 1
   IF ! cAfter == cBefore
      nChoice := Alert( "Colors have been modified...", { "Save New Colors", "Restore Original" } )
   ENDIF
   FT_RestSets( aSets )
   RestScreen( ,,,, cScreen )
   SetPos( nRow, nCol )

   RETURN iif( nChoice == 1, aSettings, aOld )

/* The palette: rows are text colors, columns backgrounds. */
STATIC FUNCTION Palette( aColors )

   LOCAL aPalette := {}, aRow, cSign, cBack, cText, cBright

   FOR EACH cBright IN { "", "+" }
      FOR EACH cText IN aColors
         aRow := {}
         FOR EACH cSign IN { "", "*" }
            FOR EACH cBack IN aColors
               AAdd( aRow, cText + cBright + "/" + cBack + cSign )
            NEXT
         NEXT
         AAdd( aPalette, aRow )
      NEXT
   NEXT

   RETURN aPalette

/* The five parts of a color string. */
STATIC FUNCTION ColorParts( cColor )

   LOCAL aParts := { "W/N", "N/W", "N/N", "N/N", "N/W" }, i

   FOR i := 1 TO 5
      IF ! Empty( hb_TokenGet( cColor, i, "," ) )
         aParts[ i ] := AllTrim( hb_TokenGet( cColor, i, "," ) )
      ENDIF
   NEXT

   RETURN aParts

STATIC FUNCTION PutPart( cColor, nPart, cNew )

   LOCAL aParts := ColorParts( cColor )

   aParts[ nPart ] := cNew

   RETURN aParts[ 1 ] + "," + aParts[ 2 ] + "," + aParts[ 3 ] + "," + aParts[ 4 ] + "," + aParts[ 5 ]

STATIC PROCEDURE ChangeSetting( aSet, aPalette, lColor )

   LOCAL cType := aSet[ C_TYPE ], aLines, nWidth, nTop, nBottom, nLeft, nRight, nChoice := 1
   LOCAL cColor := SetColor(), cScreen := SaveScreen( 18, 0, MaxRow(), MaxCol() ), cTitle, i

   IF cType == "T"
      Sample( aSet )
      PickColor( aSet, 1, aPalette )
   ELSE
      DO CASE
      CASE cType == "D"
         aLines := { " Color ", " Character " }
      CASE cType == "M"
         aLines := { " Prompt ", " Message ", " HotKey ", " LightBar ", " LightBar HotKey " }
      CASE cType $ "AB"
         aLines := { " Standard ", " Selected ", " Border ", " Unavailable " }
      OTHERWISE
         aLines := { " Standard ", " Selected ", " Border ", " Unselected " }
      ENDCASE
      nWidth := Len( aSet[ C_NAME ] ) + 2
      AEval( aLines, {| c | nWidth := Max( nWidth, Len( c ) ) } )
      nTop := iif( cType == "M", 18, 19 )
      nBottom := nTop + Len( aLines ) + 1
      nLeft := Max( Int( ( 27 - nWidth ) / 2 ) - 2, 1 )
      nRight := Min( nLeft + nWidth + 3, 26 )
      cTitle := " " + aSet[ C_NAME ] + " "
      SetColor( "N/W" )
      hb_Scroll( nTop, nLeft, nBottom, nRight )
      DO WHILE .T.
         Sample( aSet )
         SetColor( iif( lColor, "N/W,W+/R,,,N/W", "N/W,W+/N,,,N/W" ) )
         hb_DispBox( nTop, nLeft + 1, nBottom, nRight - 1, BOX_DOUBLE )
         hb_DispOutAt( nTop, nLeft + 2, PadC( cTitle, nRight - nLeft - 3, Chr( 205 ) ) )
         FOR i := 1 TO Len( aLines )
            @ nTop + i, nLeft + 2 PROMPT PadR( aLines[ i ], nRight - nLeft - 3 )
         NEXT
         MENU TO nChoice
         IF nChoice == 0
            EXIT
         ELSEIF cType == "D" .AND. nChoice == 2
            PickCharacter( aSet )
         ELSE
            hb_DispBox( nTop, nLeft + 1, nBottom, nRight - 1, BOX_SINGLE )
            hb_DispOutAt( nTop, nLeft + 2, PadC( cTitle, nRight - nLeft - 3, HLINE ) )
            /* the fourth part of a color string is not used */
            PickColor( aSet, iif( nChoice == 4 .AND. cType != "M", 5, nChoice ), aPalette )
         ENDIF
      ENDDO
   ENDIF
   RestScreen( 18, 0, MaxRow(), MaxCol(), cScreen )
   SetColor( cColor )

   RETURN

/* Moves over the palette; the sample follows. */
STATIC PROCEDURE PickColor( aSet, nPart, aPalette )

   LOCAL nSize := Len( aPalette ), nRow := 0, nCol := 0, nKey, cOld := aSet[ C_CLR ], i

   FOR i := 1 TO nSize
      IF ( nCol := AScan( aPalette[ i ], {| c | c == ColorParts( cOld )[ nPart ] } ) ) > 0
         nRow := i
         EXIT
      ENDIF
   NEXT
   IF nRow == 0
      nRow := nSize / 2
      nCol := 1
   ENDIF
   hb_DispBox( 0, 28, nSize + 1, 30 + nSize * 3, BOX_DOUBLE, "GR+/N" )
   DO WHILE .T.
      aSet[ C_CLR ] := PutPart( cOld, nPart, aPalette[ nRow, nCol ] )
      Sample( aSet )
      hb_DispOutAt( nRow, nCol * 3 + 26, Chr( 16 ), "W+/N" )
      hb_DispOutAt( nRow, nCol * 3 + 29, Chr( 17 ), "W+/N" )
      nKey := Inkey( 0 )
      hb_DispOutAt( nRow, nCol * 3 + 26, " ", "W+/N" )
      hb_DispOutAt( nRow, nCol * 3 + 29, " ", "W+/N" )
      SWITCH nKey
      CASE K_UP    ; nRow := iif( nRow == 1, nSize, nRow - 1 ) ; EXIT
      CASE K_DOWN  ; nRow := iif( nRow == nSize, 1, nRow + 1 ) ; EXIT
      CASE K_LEFT  ; nCol := iif( nCol == 1, nSize, nCol - 1 ) ; EXIT
      CASE K_RIGHT ; nCol := iif( nCol == nSize, 1, nCol + 1 ) ; EXIT
      CASE K_ESC   ; aSet[ C_CLR ] := cOld ; EXIT
      ENDSWITCH
      IF nKey == K_ESC .OR. nKey == K_ENTER
         EXIT
      ENDIF
   ENDDO
   hb_DispBox( 0, 28, nSize + 1, 30 + nSize * 3, BOX_SINGLE, "GR+/N" )

   RETURN

/* The character of the desktop. */
STATIC PROCEDURE PickCharacter( aSet )

   LOCAL aChars := { " ", Chr( 176 ), Chr( 177 ), Chr( 178 ) }, cOld := aSet[ C_CHAR ], n, i, nKey

   IF ( n := AScan( aChars, {| c | c == cOld } ) ) == 0
      AAdd( aChars, cOld )
      n := 5
   ENDIF
   FOR i := 1 TO Len( aChars )
      hb_DispOutAt( 18 + i, 29, Replicate( aChars[ i ], 10 ), aSet[ C_CLR ] )
   NEXT
   DO WHILE .T.
      aSet[ C_CHAR ] := aChars[ n ]
      Sample( aSet )
      hb_DispOutAt( 18 + n, 28, Chr( 16 ), "W+/N" )
      hb_DispOutAt( 18 + n, 39, Chr( 17 ), "W+/N" )
      nKey := Inkey( 0 )
      hb_DispOutAt( 18 + n, 28, " ", "W+/N" )
      hb_DispOutAt( 18 + n, 39, " ", "W+/N" )
      IF nKey == K_ESC
         aSet[ C_CHAR ] := cOld
         EXIT
      ELSEIF nKey == K_ENTER
         EXIT
      ELSEIF nKey == K_UP
         n := iif( n == 1, Len( aChars ), n - 1 )
      ELSEIF nKey == K_DOWN
         n := iif( n == Len( aChars ), 1, n + 1 )
      ENDIF
   ENDDO
   SetColor( "W+/N" )
   hb_Scroll( 18, 28, 24, 39 )

   RETURN

/* An example of what the setting is for. */
STATIC PROCEDURE Sample( aSet )

   LOCAL c := ColorParts( aSet[ C_CLR ] ), aText, i, nLeft, V := Chr( 179 )

   DispBegin()
   SWITCH aSet[ C_TYPE ]
   CASE "D"
      hb_DispBox( 19, 43, 22, 64, Replicate( PadR( aSet[ C_CHAR ], 1 ), 9 ), c[ 1 ] )
      EXIT
   CASE "T"
      hb_DispOutAt( 20, 8, PadC( "This is an example of how the text shall look", 63 ), c[ 1 ] )
      EXIT
   CASE "M"
      hb_DispBox( 19, 41, 23, 66, Replicate( Chr( 177 ), 9 ), "W/N" )
      hb_DispBox( 19, 43, 22, 60, BOX_SINGLE, c[ 1 ] )
      hb_DispOutAt( 18, 41, "   Report  Inquiry  Quit  ", c[ 1 ] )
      hb_DispOutAt( 21, 44, " eXit           ", c[ 1 ] )
      hb_DispOutAt( 18, 43, " Report ", c[ 4 ] )
      hb_DispOutAt( 20, 44, " Product List   ", c[ 4 ] )
      hb_DispOutAt( 18, 52, "I", c[ 3 ] )
      hb_DispOutAt( 18, 61, "Q", c[ 3 ] )
      hb_DispOutAt( 21, 46, "X", c[ 3 ] )
      hb_DispOutAt( 18, 44, "R", c[ 5 ] )
      hb_DispOutAt( 20, 45, "P", c[ 5 ] )
      hb_DispOutAt( 24, 41, PadC( "Inventory Report", 26 ), c[ 2 ] )
      EXIT
   CASE "G"
      aText := { "    Invoice Entry     ", Replicate( HLINE, 22 ), "   Amount             ", "   Date               " }
      SampleBox( 19, 42, aText, c[ 1 ] )
      hb_DispOutAt( 22, 53, "  199.95", c[ 2 ] )
      hb_DispOutAt( 23, 53, DToC( hb_SToD( "19910915" ) ), c[ 5 ] )
      EXIT
   CASE "B"
      aText := { " Cust  " + V + " Name          " + V + " Amount ", ;
         Replicate( HLINE, 7 ) + Chr( 197 ) + Replicate( HLINE, 15 ) + Chr( 197 ) + Replicate( HLINE, 8 ), ;
         "  312  " + V + " Rick Shaw     " + V + " 143.25 ", ;
         " 1005  " + V + " Harry Pitts   " + V + "  78.95 ", ;
         " 3162  " + V + " Barb Wire     " + V + " 345.06 " }
      SampleBox( 18, 37, aText, c[ 1 ] )
      hb_DispOutAt( 22, 38, aText[ 4 ], c[ 2 ] )
      hb_DispOutAt( 23, 38, aText[ 5 ], c[ 5 ] )
      EXIT
   CASE "A"
      aText := { " Daily Reports     ", " Monthend Reports  ", " Quarterly Reports ", ;
         " Yearend Reports   ", " Exit ...   <Esc>  " }
      SampleBox( 18, 43, aText, c[ 1 ] )
      hb_DispOutAt( 20, 44, aText[ 2 ], c[ 2 ] )
      hb_DispOutAt( 22, 44, aText[ 4 ], c[ 5 ] )
      EXIT
   OTHERWISE
      aText := { Space( 23 ), "     Test Message      ", Space( 23 ), Replicate( HLINE, 23 ), Space( 23 ) }
      SampleBox( 18, 41, aText, c[ 1 ] )
      hb_DispOutAt( 23, 44, " Accept ", c[ 2 ] )
      hb_DispOutAt( 23, 55, " Reject ", c[ 5 ] )
   ENDSWITCH
   DispEnd()

   RETURN

STATIC PROCEDURE SampleBox( nTop, nLeft, aText, cColor )

   LOCAL i

   hb_DispBox( nTop, nLeft, nTop + Len( aText ) + 1, nLeft + Len( aText[ 1 ] ) + 1, BOX_SINGLE, cColor )
   FOR i := 1 TO Len( aText )
      hb_DispOutAt( nTop + i, nLeft + 1, aText[ i ], cColor )
   NEXT

   RETURN

/* ----- FT_Pegs ------------------------------------------------------- */

/* FT_Pegs(): the solitaire of 33 holes. A peg jumps over another one into
   an empty hole and the other one goes away; one peg should stay. The
   number of a peg moves it, Esc ends the game. */
FUNCTION FT_Pegs()

   LOCAL cScreen := SaveScreen(), cColor := SetColor( "W/N" ), nCursor := SetCursor( SC_NORMAL )
   LOCAL aHoles := {}, aBoard, aMoves, nRow, nCol, nPeg, nTo, i, GetList

   /* the holes: row, column, whether a peg is there */
   FOR nRow := 1 TO 7
      FOR nCol := 1 TO 7
         IF ( nRow >= 3 .AND. nRow <= 5 ) .OR. ( nCol >= 3 .AND. nCol <= 5 )
            AAdd( aHoles, { nRow, nCol, !( nRow == 4 .AND. nCol == 4 ) } )
         ENDIF
      NEXT
   NEXT
   aBoard := aHoles
   hb_Scroll()
   AEval( aBoard, {| a, n | PegShow( a, n ) } )
   hb_DispBox( 22, 31, 24, 48, BOX_SINGLE + " ", "W/R" )
   hb_DispOutAt( 23, 33, "Your move:", "W/R" )

   DO WHILE .T.
      aMoves := {}
      FOR i := 1 TO Len( aBoard )
         AEval( PegMoves( aBoard, i ), {| a | AAdd( aMoves, a ) } )
      NEXT
      IF Empty( aMoves )
         nPeg := 0
         AEval( aBoard, {| a | nPeg += iif( a[ 3 ], 1, 0 ) } )
         PegMessage( "No more moves! " + hb_ntos( nPeg ) + " pieces left", 0 )
         EXIT
      ENDIF
      nPeg := 1
      GetList := {}
      @ 23, 44 GET nPeg PICTURE "##" RANGE 1, 33
      READ
      IF LastKey() == K_ESC
         EXIT
      ENDIF
      aMoves := PegMoves( aBoard, nPeg )
      IF ! aBoard[ nPeg, 3 ]
         PegMessage( "No piece there!", 2 )
         LOOP
      ELSEIF Empty( aMoves )
         PegMessage( "Illegal move!", 2 )
         LOOP
      ENDIF
      i := 1
      IF Len( aMoves ) > 1
         nTo := aMoves[ 1, 3 ]
         hb_DispBox( 21 - Len( aMoves ), 55, 22, 74, BOX_DOUBLE + " ", "W+/B" )
         hb_DispOutAt( 21 - Len( aMoves ), 58, "Possible Moves", "W+/B" )
         AEval( aMoves, {| a, n | hb_DispOutAt( 21 - Len( aMoves ) + n, 65, Str( a[ 3 ], 2 ), "W+/B" ) } )
         GetList := {}
         @ 23, 44 GET nTo PICTURE "##" VALID AScan( aMoves, {| a | a[ 3 ] == nTo } ) > 0
         READ
         i := AScan( aMoves, {| a | a[ 3 ] == nTo } )
         hb_Scroll( 21 - Len( aMoves ), 55, 22, 74 )
         AEval( aBoard, {| a, n | PegShow( a, n ) } )
      ENDIF
      IF i > 0
         aBoard[ aMoves[ i, 1 ], 3 ] := aBoard[ aMoves[ i, 2 ], 3 ] := .F.
         aBoard[ aMoves[ i, 3 ], 3 ] := .T.
         AEval( aMoves[ i ], {| n | PegShow( aBoard[ n ], n ) } )
      ENDIF
   ENDDO

   SetColor( cColor )
   SetCursor( nCursor )
   RestScreen( ,,,, cScreen )

   RETURN NIL

/* The moves of a peg: { nFrom, nOver, nTo }. */
STATIC FUNCTION PegMoves( aBoard, nPeg )

   LOCAL aMoves := {}, aStep, nOver, nTo

   IF aBoard[ nPeg, 3 ]
      FOR EACH aStep IN { { -1, 0 }, { 0, -1 }, { 0, 1 }, { 1, 0 } }
         nOver := PegAt( aBoard, nPeg, aStep, 1 )
         nTo := PegAt( aBoard, nPeg, aStep, 2 )
         IF nOver > 0 .AND. nTo > 0 .AND. aBoard[ nOver, 3 ] .AND. ! aBoard[ nTo, 3 ]
            AAdd( aMoves, { nPeg, nOver, nTo } )
         ENDIF
      NEXT
   ENDIF

   RETURN aMoves

STATIC FUNCTION PegAt( aBoard, nPeg, aStep, nTimes )

   LOCAL nRow := aBoard[ nPeg, 1 ] + aStep[ 1 ] * nTimes, nCol := aBoard[ nPeg, 2 ] + aStep[ 2 ] * nTimes

   RETURN AScan( aBoard, {| a | a[ 1 ] == nRow .AND. a[ 2 ] == nCol } )

STATIC PROCEDURE PegShow( aHole, nHole )

   LOCAL nTop := ( aHole[ 1 ] - 1 ) * 3, nLeft := 5 + aHole[ 2 ] * 8
   LOCAL cColor := iif( aHole[ 3 ], "W+/RB", "W/N" )

   hb_DispBox( nTop, nLeft, nTop + 2, nLeft + 5, BOX_SINGLE + " ", cColor )
   hb_DispOutAt( nTop + 1, nLeft + 2, hb_ntos( nHole ), cColor )

   RETURN

STATIC PROCEDURE PegMessage( cText, nSeconds )

   LOCAL cScreen := SaveScreen( 23, 32, 23, 79 )

   hb_DispOutAt( 23, 33, cText, "W+/R" )
   Inkey( nSeconds )
   RestScreen( 23, 32, 23, 79, cScreen )

   RETURN
