/*
 * nfscreen.prg – functions of the Nanforum library (FT_*) for the screen,
 * colors, keys and the mouse, its menus, boxes and browsers.
 *
 * After the documentation of Nanforum and the behaviour of Harbour
 * (`contrib/hbnf`) and xHarbour (`contrib/libnf`); the code is rHarbour's
 * own.
 */

#include "achoice.ch"
#include "inkey.ch"
#include "set.ch"
#include "setcurs.ch"

#define BOX_SINGLE  ( Chr( 218 ) + Chr( 196 ) + Chr( 191 ) + Chr( 179 ) + ;
                      Chr( 217 ) + Chr( 196 ) + Chr( 192 ) + Chr( 179 ) )
#define BOX_DOUBLE  ( Chr( 201 ) + Chr( 205 ) + Chr( 187 ) + Chr( 186 ) + ;
                      Chr( 188 ) + Chr( 205 ) + Chr( 200 ) + Chr( 186 ) )

#define SEP_HEAD    ( Chr( 205 ) + Chr( 209 ) + Chr( 205 ) )
#define SEP_COL     ( " " + Chr( 179 ) + " " )
#define SEP_FOOT    ( Chr( 205 ) + Chr( 207 ) + Chr( 205 ) )

/* a prompt of FT_Prompt() */
#define P_ROW       1
#define P_COL       2
#define P_TEXT      3
#define P_COLOR     4
#define P_MSGROW    5
#define P_MSGCOL    6
#define P_MSG       7
#define P_MSGCOLOR  8
#define P_TRIGGER   9
#define P_TRIGCOLOR 10
#define P_HOME      11
#define P_END       12
#define P_UP        13
#define P_DOWN      14
#define P_LEFT      15
#define P_RIGHT     16
#define P_EXECUTE   17
#define P_KEY       18

STATIC s_aPrompts := {}, s_aFile
STATIC s_aRegions := {}, s_aVideo := {}
STATIC s_aPending := { 24, 0, 5, "W+/R,X", 0 }
STATIC s_aBlinks := {}, s_hBlink, s_nBlinkWait := 1, s_nBlinkLast, s_lBlinkOff := .F.
STATIC s_lMCursor := .F., s_lMInit := .F., s_aMDown := { .F., .F., .F. }

/* ----- colors -------------------------------------------------------- */

FUNCTION FT_Color2N( cColor )
   RETURN iif( HB_ISSTRING( cColor ), Max( hb_ColorToN( cColor ), 0 ), 0 )

FUNCTION FT_N2Color( nColor )
   RETURN iif( HB_ISNUMERIC( nColor ) .AND. nColor >= 0 .AND. nColor < 256, hb_NToColor( nColor ), "" )

/* FT_InvClr( [cColor] ): "W+/B" -> "B+/W". */
FUNCTION FT_InvClr( cColor )

   LOCAL nSlash

   cColor := iif( cColor == NIL, SetColor(), cColor )
   cColor := Left( cColor, At( ",", cColor + "," ) - 1 )
   nSlash := At( "/", cColor )

   RETURN Plain( SubStr( cColor, nSlash + 1 ) ) + ;
      iif( "*" $ cColor, "*", "" ) + iif( "+" $ cColor, "+", "" ) + "/" + ;
      Plain( Left( cColor, nSlash - 1 ) )

STATIC FUNCTION Plain( cColor )
   RETURN AllTrim( StrTran( StrTran( cColor, "+" ), "*" ) )

/* ----- parts of the screen ------------------------------------------- */

FUNCTION FT_CLS( nTop, nLeft, nBottom, nRight, nColor )
   RETURN hb_Scroll( nTop, nLeft, nBottom, nRight,,, iif( nColor == NIL, 0, nColor ) )

FUNCTION FT_VidStr( nRow, nCol, cString, nColor )
   RETURN hb_DispOutAt( nRow, nCol, cString, iif( nColor == NIL, 0, nColor ) )

FUNCTION FT_WrtChr( nRow, nCol, cChar, nColor )
   RETURN hb_DispOutAt( nRow, nCol, Left( cChar, 1 ), iif( nColor == NIL, 0, nColor ) )

FUNCTION FT_Shadow( nTop, nLeft, nBottom, nRight, nAttr )

   hb_Shadow( nTop, nLeft, nBottom, nRight, iif( nAttr == NIL, 8, nAttr ) )

   RETURN NIL

FUNCTION FT_SetAttr( nTop, nLeft, nBottom, nRight, nAttr )

   hb_ClrArea( nTop, nLeft, nBottom, nRight, nAttr )

   RETURN NIL

/* The area cut to the screen; .F. when nothing is left. */
STATIC FUNCTION OnScreen( nTop, nLeft, nBottom, nRight )

   nTop := Max( iif( nTop == NIL, 0, nTop ), 0 )
   nLeft := Max( iif( nLeft == NIL, 0, nLeft ), 0 )
   nBottom := Min( iif( nBottom == NIL, MaxRow(), nBottom ), MaxRow() )
   nRight := Min( iif( nRight == NIL, MaxCol(), nRight ), MaxCol() )

   RETURN nTop <= nBottom .AND. nLeft <= nRight

/* FT_SaveAtt() -> cAttributes: the colors of an area, a byte for a cell. */
FUNCTION FT_SaveAtt( nTop, nLeft, nBottom, nRight )
   RETURN iif( OnScreen( @nTop, @nLeft, @nBottom, @nRight ), ;
      CharEven( SaveScreen( nTop, nLeft, nBottom, nRight ) ), "" )

FUNCTION FT_RestAtt( nTop, nLeft, nBottom, nRight, cAttr )

   LOCAL cScreen, cOld

   IF ! Empty( cAttr ) .AND. OnScreen( @nTop, @nLeft, @nBottom, @nRight )
      cScreen := SaveScreen( nTop, nLeft, nBottom, nRight )
      cOld := CharEven( cScreen )
      cAttr := Left( cAttr, Len( cOld ) )
      RestScreen( nTop, nLeft, nBottom, nRight, ;
         CharMix( CharOdd( cScreen ), cAttr + SubStr( cOld, Len( cAttr ) + 1 ) ) )
   ENDIF

   RETURN NIL

/* FT_RevAttr( [nTop], [nLeft], [nBottom], [nRight] ): the color of the
   text and of the background change places. */
FUNCTION FT_RevAttr( nTop, nLeft, nBottom, nRight )

   LOCAL cAttr := "", c

   IF OnScreen( @nTop, @nLeft, @nBottom, @nRight )
      FOR EACH c IN FT_SaveAtt( nTop, nLeft, nBottom, nRight )
         cAttr += Chr( ( Asc( c ) % 16 ) * 16 + Int( Asc( c ) / 16 ) )
      NEXT
      FT_RestAtt( nTop, nLeft, nBottom, nRight, cAttr )
   ENDIF

   RETURN NIL

FUNCTION FT_RevChr( nRow, nCol )
   RETURN FT_RevAttr( nRow, nCol, nRow, nCol )

/* FT_SavRgn(): an area of the screen with its place in the first four
   bytes. */
FUNCTION FT_SavRgn( nTop, nLeft, nBottom, nRight )
   RETURN Chr( nTop ) + Chr( nLeft ) + Chr( nBottom ) + Chr( nRight ) + ;
      SaveScreen( nTop, nLeft, nBottom, nRight )

/* FT_RstRgn( cRegion, [nTop, nLeft] ): where it was, or from another
   corner. */
FUNCTION FT_RstRgn( cRegion, nTop, nLeft )

   LOCAL nOldTop := Asc( cRegion ), nOldLeft := Asc( SubStr( cRegion, 2, 1 ) )

   IF PCount() != 3
      nTop := nOldTop
      nLeft := nOldLeft
   ENDIF
   RestScreen( nTop, nLeft, nTop - nOldTop + Asc( SubStr( cRegion, 3, 1 ) ), ;
      nLeft - nOldLeft + Asc( SubStr( cRegion, 4, 1 ) ), SubStr( cRegion, 5 ) )

   RETURN NIL

/* FT_RgnStack( "push" | "pop" | "pop all", [nTop], [nLeft], [nBottom],
   [nRight] ) */
FUNCTION FT_RgnStack( cAction, nTop, nLeft, nBottom, nRight )

   LOCAL nKeep

   DO CASE
   CASE cAction == "push"
      AAdd( s_aRegions, FT_SavRgn( nTop, nLeft, nBottom, nRight ) )
   CASE cAction == "pop" .OR. cAction == "pop all"
      nKeep := iif( cAction == "pop", Max( Len( s_aRegions ) - 1, 0 ), 0 )
      DO WHILE Len( s_aRegions ) > nKeep
         FT_RstRgn( ATail( s_aRegions ) )
         ASize( s_aRegions, Len( s_aRegions ) - 1 )
      ENDDO
   ENDCASE

   RETURN NIL

/* FT_PushVid(), FT_PopVid(): the screen, its size, the cursor and the
   color; both give the number of saved screens. */
FUNCTION FT_PushVid()

   AAdd( s_aVideo, { Row(), Col(), SetColor(), ;
      SaveScreen( 0, 0, MaxRow(), MaxCol() ), Set( _SET_CURSOR ), SetBlink(), ;
      NoSnow(), MaxRow() + 1, MaxCol() + 1, Set( _SET_SCOREBOARD ) } )

   RETURN Len( s_aVideo )

FUNCTION FT_PopVid()

   LOCAL aVideo := ATail( s_aVideo )

   IF aVideo != NIL
      IF aVideo[ 8 ] != MaxRow() + 1 .OR. aVideo[ 9 ] != MaxCol() + 1
         SetMode( aVideo[ 8 ], aVideo[ 9 ] )
      ENDIF
      Set( _SET_CURSOR, aVideo[ 5 ] )
      NoSnow( aVideo[ 7 ] )
      SetBlink( aVideo[ 6 ] )
      RestScreen( 0, 0, MaxRow(), MaxCol(), aVideo[ 4 ] )
      SetColor( aVideo[ 3 ] )
      SetPos( aVideo[ 1 ], aVideo[ 2 ] )
      Set( _SET_SCOREBOARD, aVideo[ 10 ] )
      ASize( s_aVideo, Len( s_aVideo ) - 1 )
   ENDIF

   RETURN Len( s_aVideo )

/* The cursor of a video page; there is one page. */
FUNCTION FT_SetVCur( nPage, nRow, nCol )

   SetPos( nRow, nCol )

   RETURN NIL

/* FT_GetVCur( [nPage] ) -> { nTopLine, nBottomLine, nRow, nCol } */
FUNCTION FT_GetVCur( nPage )

   LOCAL aLines := { 0, 0 }

   SWITCH SetCursor()
   CASE SC_NORMAL
      aLines := { 6, 7 }
      EXIT
   CASE SC_INSERT
      aLines := { 4, 7 }
      EXIT
   CASE SC_SPECIAL1
      aLines := { 0, 7 }
      EXIT
   CASE SC_SPECIAL2
      aLines := { 0, 3 }
   ENDSWITCH

   RETURN { aLines[ 1 ], aLines[ 2 ], Row(), Col() }

/* Video pages, modes and adapters: fixed values, as in Harbour. */
FUNCTION FT_GetVPg()
   RETURN 0

FUNCTION FT_SetVPg()
   RETURN NIL

FUNCTION FT_GetMode()
   RETURN 0

FUNCTION FT_SetMode()
   RETURN NIL

/* FT_Adapter(): 3 = VGA, 0 = monochrome */
FUNCTION FT_Adapter()
   RETURN iif( IsColor(), 3, 0 )

/* ----- boxes and messages -------------------------------------------- */

/* FT_XBox( [cJustify], [cWait], [cBorder], [cBorderColor], [cTextColor],
   [nRow], [nCol], cLine1 .. cLine8 ): "L" lines on the left, "W" waits
   for a key, "D" a double border; 99 centers the box. */
FUNCTION FT_XBox( cJustify, cWait, cBorder, cBorderColor, cTextColor, nRow, nCol, ;
   c1, c2, c3, c4, c5, c6, c7, c8 )

   LOCAL aLines := {}, xLine, nWidth := 0, nBottom, nRight, i
   LOCAL aAll := { c1, c2, c3, c4, c5, c6, c7, c8 }

   FOR i := 1 TO Min( PCount() - 7, 8 )
      xLine := aAll[ i ]
      xLine := iif( HB_ISSTRING( xLine ), AllTrim( Left( xLine, 74 ) ), "" )
      AAdd( aLines, xLine )
      nWidth := Max( nWidth, Len( xLine ) )
   NEXT

   nRow := iif( HB_ISNUMERIC( nRow ), nRow, 99 )
   nCol := iif( HB_ISNUMERIC( nCol ), nCol, 99 )
   nRow := iif( nRow == 99, Int( ( 24 - Len( aLines ) ) / 2 ), Min( nRow, 22 - Len( aLines ) ) )
   nCol := iif( nCol == 99, Int( ( 76 - nWidth ) / 2 ), Min( nCol, 74 - nWidth ) )
   nBottom := nRow + Len( aLines ) + 1
   nRight := nCol + nWidth + 3

   hb_Scroll( nRow, nCol, nBottom, nRight )
   SetColor( iif( HB_ISSTRING( cBorderColor ), cBorderColor, "N/W" ) )
   hb_DispBox( nRow, nCol, nBottom, nRight, iif( FirstIs( cBorder, "D" ), BOX_DOUBLE, BOX_SINGLE ) )
   hb_Shadow( nRow, nCol, nBottom, nRight )
   SetColor( iif( HB_ISSTRING( cTextColor ), cTextColor, "W/N" ) )
   FOR i := 1 TO Len( aLines )
      hb_DispOutAt( nRow + i, nCol + 2 + iif( FirstIs( cJustify, "L" ), 0, ;
         Int( ( nWidth - Len( aLines[ i ] ) ) / 2 ) ), aLines[ i ] )
   NEXT
   IF FirstIs( cWait, "W" )
      Inkey( 0 )
   ENDIF

   RETURN NIL

STATIC FUNCTION FirstIs( cText, cLetter )
   RETURN HB_ISSTRING( cText ) .AND. Upper( Left( cText, 1 ) ) == cLetter

/* FT_DispMsg( { aLines, aColors }, [cKeys], [nTop], [nLeft],
   [cBox | 1 | 2], [lShadow] ): a message; the last color is the one of
   the box and of the text in [brackets]. With one key .T. when it was the
   one pressed, with more of them waits for one and returns it; without
   keys the message stays. */
FUNCTION FT_DispMsg( aInfo, cKeys, nTop, nLeft, xBox, lShadow )

   LOCAL aLines := AClone( aInfo[ 1 ] ), aColors := AClone( aInfo[ 2 ] )
   LOCAL aMarks := {}, nWidth := 0, nRight, nBottom, nCol, i, x, y, aMark
   LOCAL cScreen, cColor, nCursor, nKey, xRet := .F.

   FOR i := 1 TO Len( aLines )
      DO WHILE ( x := At( "[", aLines[ i ] ) ) > 0 .AND. ( y := hb_At( "]", aLines[ i ], x ) ) > 0
         AAdd( aMarks, { i, x, y - 2 } )
         aLines[ i ] := Stuff( Stuff( aLines[ i ], y, 1, "" ), x, 1, "" )
      ENDDO
      nWidth := Max( nWidth, Len( aLines[ i ] ) )
   NEXT

   IF nLeft == NIL
      nLeft := Round( ( MaxCol() - nWidth ) / 2, 0 ) - 2
   ENDIF
   nTop := Int( iif( nTop == NIL, ( MaxRow() - Len( aLines ) - 2 ) / 2 + 1, nTop ) )
   nBottom := nTop + Len( aLines ) + 1
   nRight := nLeft + nWidth + 3
   IF xBox == NIL .OR. HB_ISNUMERIC( xBox )
      xBox := iif( xBox == 1, BOX_SINGLE, BOX_DOUBLE ) + " "
   ENDIF

   cScreen := SaveScreen( nTop, nLeft, nBottom + 1, nRight + 2 )
   nCursor := SetCursor( SC_NONE )
   cColor := SetColor( ATail( aColors ) )
   hb_DispBox( nTop, nLeft, nBottom, nRight, xBox, ATail( aColors ) )
   IF lShadow == NIL .OR. lShadow
      hb_Shadow( nTop, nLeft, nBottom, nRight )
   ENDIF
   FOR i := 1 TO Len( aLines )
      IF i > 1 .AND. i <= Len( aColors ) .AND. aColors[ i ] == NIL
         aColors[ i ] := aColors[ i - 1 ]
      ENDIF
      nCol := nLeft + 2 + Round( ( nWidth - Len( aLines[ i ] ) ) / 2, 0 )
      hb_DispOutAt( nTop + i, nCol, aLines[ i ], iif( i <= Len( aColors ), aColors[ i ], ATail( aColors ) ) )
      FOR EACH aMark IN aMarks
         IF aMark[ 1 ] == i
            FT_SetAttr( nTop + i, nCol + aMark[ 2 ] - 1, nTop + i, nCol + aMark[ 3 ] - 1, ;
               FT_Color2N( ATail( aColors ) ) )
         ENDIF
      NEXT
   NEXT

   IF cKeys != NIL
      IF Len( cKeys ) == 1
         xRet := Upper( hb_keyChar( FT_SInkey( 0 ) ) ) == cKeys
      ELSE
         DO WHILE Empty( hb_keyChar( nKey := FT_SInkey( 0 ) ) ) .OR. ;
               !( Upper( hb_keyChar( nKey ) ) $ Upper( cKeys ) )
         ENDDO
         xRet := nKey
      ENDIF
      RestScreen( nTop, nLeft, nBottom + 1, nRight + 2, cScreen )
   ENDIF
   SetColor( cColor )
   SetCursor( nCursor )

   RETURN xRet

/* FT_Pending( cMsg, [nRow], [nCol], [nWait], [cColor] ): a message on its
   line; one that comes right after another waits so that both are read.
   The arguments stay for the next calls. */
FUNCTION FT_Pending( cMsg, nRow, nCol, nWait, cColor )

   LOCAL nNow

   IF cMsg != NIL
      s_aPending[ 1 ] := iif( nRow == NIL, s_aPending[ 1 ], nRow )
      s_aPending[ 2 ] := iif( nCol == NIL, s_aPending[ 2 ], nCol )
      s_aPending[ 3 ] := iif( nWait == NIL, s_aPending[ 3 ], nWait )
      s_aPending[ 4 ] := iif( cColor == NIL, s_aPending[ 4 ], cColor )
      nNow := Seconds()
      IF s_aPending[ 5 ] == 0
         s_aPending[ 5 ] := nNow - Max( s_aPending[ 3 ], 0.1 )
      ENDIF
      IF nNow - s_aPending[ 5 ] < 0.1 .AND. nNow >= s_aPending[ 5 ] - s_aPending[ 3 ]
         Inkey( s_aPending[ 3 ] )
         nNow := Seconds()
      ENDIF
      s_aPending[ 5 ] := nNow
      hb_Scroll( s_aPending[ 1 ], 0, s_aPending[ 1 ], MaxCol() )
      hb_DispOutAt( s_aPending[ 1 ], s_aPending[ 2 ], cMsg, s_aPending[ 4 ] )
   ENDIF

   RETURN NIL

FUNCTION FT_Blink( cMsg, nRow, nCol )

   IF cMsg != NIL
      hb_DispOutAt( iif( nRow == NIL, Row(), nRow ), iif( nCol == NIL, Col(), nCol ), ;
         cMsg, BlinkColor() )
   ENDIF

   RETURN NIL

STATIC FUNCTION BlinkColor()

   LOCAL cColor := SetColor()

   RETURN iif( "*" $ Left( cColor, 4 ), cColor, "*" + cColor )

/* FT_BlinkW32( cMsg, [nRow], [nCol], [nSeconds] ) of xHarbour: a text
   that blinks while the program waits for a key, for windows without the
   blinking attribute. FT_BlinkW32Cancel() ends all of them. */
FUNCTION FT_BlinkW32( cMsg, nRow, nCol, nWait )

   IF cMsg != NIL
      s_nBlinkWait := iif( nWait == NIL, 1, nWait )
      s_nBlinkLast := NIL
      AAdd( s_aBlinks, { iif( nRow == NIL, Row(), nRow ), iif( nCol == NIL, Col(), nCol ), cMsg } )
      IF s_hBlink == NIL
         s_hBlink := hb_idleAdd( {|| FT_BlinkW32It() } )
      ENDIF
   ENDIF

   RETURN NIL

FUNCTION FT_BlinkW32Cancel()

   s_aBlinks := {}
   IF s_hBlink != NIL
      hb_idleDel( s_hBlink )
      s_hBlink := NIL
   ENDIF

   RETURN NIL

FUNCTION FT_BlinkW32It()

   LOCAL nNow := Seconds(), aBlink

   IF s_nBlinkLast == NIL .OR. nNow < s_nBlinkLast
      s_nBlinkLast := nNow
      s_lBlinkOff := .F.
   ENDIF
   IF nNow - s_nBlinkLast > s_nBlinkWait
      s_nBlinkLast := nNow
      FOR EACH aBlink IN s_aBlinks
         hb_DispOutAt( aBlink[ 1 ], aBlink[ 2 ], ;
            iif( s_lBlinkOff, Space( Len( aBlink[ 3 ] ) ), aBlink[ 3 ] ), BlinkColor() )
      NEXT
      s_lBlinkOff := ! s_lBlinkOff
   ENDIF

   RETURN NIL

/* FT_Calendar( [nRow], [nCol], [cColor], [lShadow], [lShowHelp] )
   -> { dDate, nMonth, nDay, nYear, cMonth, cDayOfWeek, nDayOfYear, cTime }
   Shows the date and the time until Esc; the keys move the date. */
FUNCTION FT_Calendar( nRow, nCol, cColor, lShadow, lHelp )

   LOCAL dDate := Date(), nKey := 0, cScreen, cOldColor, nCursor, cHelp, nHelpRow

   nRow := iif( nRow == NIL .OR. nRow < 1 .OR. nRow > 21, 1, nRow )
   nCol := iif( nCol == NIL .OR. nCol < 1 .OR. nCol > 63, 63, nCol )
   cOldColor := SetColor( iif( cColor == NIL, "W+/G", cColor ) )
   cColor := SetColor()
   cScreen := SaveScreen( nRow - 1, nCol - 1, nRow + 3, nCol + 17 )
   nCursor := SetCursor( SC_NONE )
   IF lShadow != NIL .AND. lShadow
      hb_DispBox( nRow - 1, nCol - 1, nRow + 2, nCol + 15, BOX_SINGLE )
      hb_Shadow( nRow - 1, nCol - 1, nRow + 2, nCol + 15 )
   ENDIF
   nHelpRow := iif( nRow > 10, nRow - 10, nRow + 6 )

   DO WHILE nKey != K_ESC
      SWITCH nKey
      CASE K_HOME
         dDate--
         EXIT
      CASE K_END
         dDate++
         EXIT
      CASE K_UP
         dDate := FT_MAdd( dDate, -1 )
         EXIT
      CASE K_DOWN
         dDate := FT_MAdd( dDate, 1 )
         EXIT
      CASE K_PGUP
         dDate := FT_MAdd( dDate, -12 )
         EXIT
      CASE K_PGDN
         dDate := FT_MAdd( dDate, 12 )
         EXIT
      CASE K_RIGHT
         dDate -= 7
         EXIT
      CASE K_LEFT
         dDate += 7
         EXIT
      CASE K_INS
         dDate := Date()
         EXIT
      CASE K_F1
         IF lHelp != NIL .AND. lHelp .AND. cHelp == NIL
            cHelp := SaveScreen( nHelpRow - 1, 1, nHelpRow + 7, 80 )
            FT_XBox( "L",,, cColor, cColor, nHelpRow, 1, ;
               "Home, Up_Arrow or PgUp keys page by day, month or year to a past date.", ;
               "End, Dn_Arrow or PgDn keys page by day, month or year to a future date.", ;
               "Left_Arrow or Right_Arrow keys page by week to a past or future date.", ;
               "Hit Ins to reset to today's date, F1 to get this help, ESC to quit." )
         ENDIF
      ENDSWITCH
      hb_DispOutAt( nRow, nCol, Left( CDoW( dDate ), 3 ) + " " + Str( Day( dDate ), 2 ) + " " + ;
         Left( CMonth( dDate ), 3 ) + " " + Str( Year( dDate ), 4 ) )
      hb_DispOutAt( nRow + 1, nCol, Str( FT_DoY( dDate ), 3 ) )
      DO WHILE .T.
         hb_DispOutAt( nRow + 1, nCol + 3, "    " + Time() )
         IF ( nKey := Inkey( 1 ) ) != 0
            EXIT
         ENDIF
      ENDDO
   ENDDO

   IF cHelp != NIL
      RestScreen( nHelpRow - 1, 1, nHelpRow + 7, 80, cHelp )
   ENDIF
   RestScreen( nRow - 1, nCol - 1, nRow + 3, nCol + 17, cScreen )
   SetCursor( nCursor )
   SetColor( cOldColor )

   RETURN { dDate, Month( dDate ), Day( dDate ), Year( dDate ), CMonth( dDate ), ;
      CDoW( dDate ), FT_DoY( dDate ), Time() }

/* ----- menus --------------------------------------------------------- */

/* FT_PickDay() -> the name of a day of the week chosen from a list. */
FUNCTION FT_PickDay()

   LOCAL aDays := { "SUNDAY", "MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY" }
   LOCAL nDay := 0, cScreen := SaveScreen( 8, 35, 16, 45 ), cColor := SetColor( "+w/r" )

   hb_DispBox( 8, 35, 16, 45, BOX_SINGLE + " " )
   DO WHILE nDay == 0
      nDay := AChoice( 9, 36, 15, 44, aDays )
   ENDDO
   RestScreen( 8, 35, 16, 45, cScreen )
   SetColor( cColor )

   RETURN aDays[ nDay ]

/* FT_Fill( aOption, cPrompt, bAction, lAvailable ): adds a line to a menu
   of FT_Menu1(). */
FUNCTION FT_Fill( aOption, cPrompt, bAction, lAvailable )

   AAdd( aOption[ 1 ], cPrompt )
   AAdd( aOption[ 2 ], bAction )
   AAdd( aOption[ 3 ], lAvailable )

   RETURN NIL

/* FT_Menu1( aBar, aOptions, aColors, [nTopRow], [lShadow] ): a menu bar
   with pull-down menus; aOptions[ n ] = { aPrompts, aActions, aAvailable },
   aColors = { border, box, bar, current, unselected }. Ends when an action
   returns .F. or after Esc and another Esc. */
FUNCTION FT_Menu1( aBar, aOptions, aColors, nTopRow, lShadow )

   LOCAL aBarCol := {}, aLast := Array( Len( aBar ) ), aKeys := {}, aBoxCol := {}, aWidth := {}
   LOCAL nMenu := 1, nChoice, nCol := 0, nKey, nBottom, nRight, lLoop := .T.
   LOCAL lCancel, cScreen, aOption, cText, i

   nTopRow := iif( nTopRow == NIL, 0, nTopRow )
   AFill( aLast, 1 )
   FOR i := 1 TO Len( aBar )
      AAdd( aBarCol, nCol )
      nCol += Len( aBar[ i ] ) + 1
      AAdd( aKeys, hb_keyNew( Left( LTrim( aBar[ i ] ), 1 ) ) )
   NEXT
   FOR i := 1 TO Len( aOptions )
      AAdd( aWidth, 1 )
      FOR EACH cText IN aOptions[ i, 1 ]
         aWidth[ i ] := Max( aWidth[ i ], Len( cText ) )
      NEXT
      AAdd( aBoxCol, iif( aBarCol[ i ] + aWidth[ i ] + 3 > MaxCol(), ;
         MaxCol() - 3 - aWidth[ i ], aBarCol[ i ] ) )
   NEXT

   SetColor( aColors[ 3 ] )
   hb_Scroll( nTopRow, 0, nTopRow )
   AEval( aBar, {| c, n | hb_DispOutAt( nTopRow, aBarCol[ n ], c ) } )
   lCancel := SetCancel( .F. )
   AltD( 0 )
   cScreen := SaveScreen()

   DO WHILE lLoop
      RestScreen( ,,,, cScreen )
      aOption := aOptions[ nMenu ]
      nBottom := nTopRow + 2 + Len( aOption[ 1 ] )
      nRight := aBoxCol[ nMenu ] + aWidth[ nMenu ] + 3
      SetColor( aColors[ 4 ] )
      hb_DispOutAt( nTopRow, aBarCol[ nMenu ], aBar[ nMenu ] )
      IF lShadow == NIL .OR. lShadow
         hb_Shadow( nTopRow + 1, aBoxCol[ nMenu ], nBottom, nRight )
      ENDIF
      hb_DispBox( nTopRow + 1, aBoxCol[ nMenu ], nBottom, nRight, BOX_DOUBLE + " ", aColors[ 1 ] )
      SetColor( aColors[ 2 ] + "," + aColors[ 4 ] + ",,," + aColors[ 5 ] )
      nChoice := AChoice( nTopRow + 2, aBoxCol[ nMenu ] + 2, nBottom, nRight - 2, ;
         aOption[ 1 ], aOption[ 3 ], {| nMode | MenuKey( nMode, aOption ) }, aLast[ nMenu ] )
      nKey := LastKey()
      DO CASE
      CASE nKey == K_RIGHT .OR. nKey == K_TAB
         nMenu := iif( nMenu == Len( aOptions ), 1, nMenu + 1 )
      CASE nKey == K_LEFT .OR. nKey == K_SH_TAB
         nMenu := iif( nMenu == 1, Len( aOptions ), nMenu - 1 )
      CASE nKey == K_ESC
         lLoop := ! MenuExit( aColors[ 1 ], aColors[ 2 ] )
      CASE nKey == K_HOME
         nMenu := 1
      CASE nKey == K_END
         nMenu := Len( aOptions )
      CASE nKey == K_ENTER
         aLast[ nMenu ] := nChoice
         IF nChoice > 0 .AND. aOption[ 2, nChoice ] != NIL
            SetCancel( lCancel )
            AltD( 1 )
            lLoop := Eval( aOption[ 2, nChoice ] )
            AltD( 0 )
            SetCancel( .F. )
         ENDIF
      OTHERWISE
         IF ( i := AScan( aKeys, nKey ) ) > 0
            nMenu := i
         ENDIF
      ENDCASE
   ENDDO

   SetCancel( lCancel )
   AltD( 1 )
   RestScreen( ,,,, cScreen )

   RETURN NIL

/* The K_ALT_ key of a letter. */
STATIC FUNCTION hb_keyNew( cLetter )

   LOCAL nAt := At( Upper( cLetter ), "ABCDEFGHIJKLMNOPQRSTUVWXYZ" )

   RETURN iif( nAt == 0, 0, { K_ALT_A, K_ALT_B, K_ALT_C, K_ALT_D, K_ALT_E, K_ALT_F, ;
      K_ALT_G, K_ALT_H, K_ALT_I, K_ALT_J, K_ALT_K, K_ALT_L, K_ALT_M, K_ALT_N, K_ALT_O, ;
      K_ALT_P, K_ALT_Q, K_ALT_R, K_ALT_S, K_ALT_T, K_ALT_U, K_ALT_V, K_ALT_W, K_ALT_X, ;
      K_ALT_Y, K_ALT_Z }[ nAt ] )

STATIC FUNCTION MenuKey( nMode, aOption )

   LOCAL cKey, nAt

   DO CASE
   CASE nMode == AC_HITTOP
      hb_keyPut( K_CTRL_END )
   CASE nMode == AC_HITBOTTOM
      hb_keyPut( K_CTRL_HOME )
   CASE nMode == AC_EXCEPT
      cKey := Upper( hb_keyChar( LastKey() ) )
      nAt := iif( cKey == "", 0, AScan( aOption[ 1 ], {| c | Left( c, 1 ) == cKey } ) )
      IF nAt == 0
         RETURN AC_SELECT
      ELSEIF aOption[ 3, nAt ]
         hb_keyPut( K_ENTER )
         RETURN AC_GOTO
      ENDIF
   ENDCASE

   RETURN AC_CONT

STATIC FUNCTION MenuExit( cBorder, cBox )

   LOCAL nTop := Int( MaxRow() / 2 - 1 ), nCursor := SetCursor( SC_NONE )
   LOCAL cScreen := SaveScreen( nTop, 24, nTop + 4, 57 ), nKey

   hb_Shadow( nTop, 24, nTop + 3, 55 )
   hb_DispBox( nTop, 24, nTop + 3, 55, BOX_DOUBLE + " ", cBorder )
   hb_DispOutAt( nTop + 1, 26, "Press ESCape To Confirm Exit", cBox )
   hb_DispOutAt( nTop + 2, 27, "Or Any Other Key To Resume", cBox )
   nKey := Inkey( 0 )
   RestScreen( nTop, 24, nTop + 4, 57, cScreen )
   SetCursor( nCursor )

   RETURN nKey == K_ESC

/* FT_Menu2( aMenu, [cColors] ): a menu in the middle of the screen;
   aMenu[ n ] = { cPrompt, [cMessage], [bAction] }. The last line and Esc
   end it. */
FUNCTION FT_Menu2( aMenu, cColors )

   LOCAL nChoice := 1, nWidth := 0, nTop, nLeft, cScreen, aItem, nRow, lAction
   LOCAL lWrap := Set( _SET_WRAP, .T. ), lCenter := Set( _SET_MCENTER, .T. )
   LOCAL nMessage := Set( _SET_MESSAGE ), cColor := SetColor( cColors )

   IF nMessage == 0
      Set( _SET_MESSAGE, MaxRow() )
   ENDIF
   AEval( aMenu, {| a | nWidth := Max( nWidth, Len( a[ 1 ] ) ) } )
   nLeft := Int( ( MaxCol() + 1 - nWidth ) / 2 )
   nTop := Int( ( MaxRow() + 1 - Len( aMenu ) - 2 ) / 2 )

   DO WHILE nChoice != 0 .AND. nChoice != Len( aMenu )
      cScreen := SaveScreen( nTop, nLeft - 1, nTop + Len( aMenu ) + 1, nLeft + nWidth )
      hb_DispBox( nTop, nLeft - 1, nTop + Len( aMenu ) + 1, nLeft + nWidth, BOX_SINGLE + " " )
      nRow := nTop
      FOR EACH aItem IN aMenu
         nRow++
         IF Len( aItem ) > 1 .AND. aItem[ 2 ] != NIL
            @ nRow, nLeft PROMPT PadR( aItem[ 1 ], nWidth ) MESSAGE aItem[ 2 ]
         ELSE
            @ nRow, nLeft PROMPT PadR( aItem[ 1 ], nWidth )
         ENDIF
      NEXT
      MENU TO nChoice
      RestScreen( nTop, nLeft - 1, nTop + Len( aMenu ) + 1, nLeft + nWidth, cScreen )
      lAction := nChoice > 0 .AND. Len( aMenu[ nChoice ] ) == 3
      IF lAction .AND. HB_ISBLOCK( aMenu[ nChoice, 3 ] )
         Eval( aMenu[ nChoice, 3 ] )
      ENDIF
   ENDDO

   Set( _SET_MESSAGE, nMessage )
   Set( _SET_MCENTER, lCenter )
   Set( _SET_WRAP, lWrap )
   SetColor( cColor )

   RETURN NIL

/* FT_Prompt(): shows a line of the menu that the next FT_MenuTo() runs;
   see ftmenuto.ch. */
FUNCTION FT_Prompt( nRow, nCol, cPrompt, cColor, nMsgRow, nMsgCol, cMsg, cMsgColor, ;
   nTrigger, cTrigColor, nHome, nEnd, nUp, nDown, nLeft, nRight, bExecute )

   cColor := iif( cColor == NIL, SetColor(), cColor )
   nTrigger := iif( nTrigger == NIL, 1, nTrigger )
   cTrigColor := iif( cTrigColor == NIL, cColor, cTrigColor )
   IF cMsg != NIL
      nMsgRow := iif( nMsgRow == NIL, Set( _SET_MESSAGE ), nMsgRow )
      IF nMsgCol == NIL
         nMsgCol := iif( Set( _SET_MCENTER ), Int( ( MaxCol() + 1 - Len( cPrompt ) ) / 2 ), 0 )
      ENDIF
      cMsgColor := iif( cMsgColor == NIL, cColor, cMsgColor )
   ENDIF
   AAdd( s_aPrompts, { nRow, nCol, cPrompt, cColor, nMsgRow, nMsgCol, cMsg, cMsgColor, ;
      nTrigger, cTrigColor, nHome, nEnd, nUp, nDown, nLeft, nRight, bExecute, ;
      Asc( Upper( SubStr( cPrompt, nTrigger, 1 ) ) ) } )
   PromptShow( ATail( s_aPrompts ), 0 )

   RETURN NIL

STATIC PROCEDURE PromptShow( aItem, nColor )

   DispBegin()
   hb_DispOutAt( aItem[ P_ROW ], aItem[ P_COL ], aItem[ P_TEXT ], hb_ColorIndex( aItem[ P_COLOR ], nColor ) )
   hb_DispOutAt( aItem[ P_ROW ], aItem[ P_COL ] - 1 + aItem[ P_TRIGGER ], ;
      SubStr( aItem[ P_TEXT ], aItem[ P_TRIGGER ], 1 ), hb_ColorIndex( aItem[ P_TRIGCOLOR ], nColor ) )
   DispEnd()

   RETURN

/* FT_MenuTo( [bGetSet], [cReadVar], [lCold] ) -> nChoice: runs the menu;
   with lCold a hot key only moves to its line. */
FUNCTION FT_MenuTo( bGetSet, cReadVar, lCold )

   LOCAL aMenu := s_aPrompts, aItem, nActive, nKey, bKey, nHot, cScreen, lDone := .F.
   LOCAL nCursor := SetCursor( SC_NONE ), nMsgRight

   s_aPrompts := {}
   cReadVar := iif( cReadVar == NIL, "", Upper( cReadVar ) )
   lCold := HB_ISLOGICAL( lCold ) .AND. lCold
   bGetSet := iif( bGetSet == NIL, {|| 1 }, bGetSet )
   nActive := Eval( bGetSet )
   IF ! HB_ISNUMERIC( nActive ) .OR. nActive < 1 .OR. nActive > Len( aMenu )
      nActive := 1
   ENDIF

   DO WHILE ! lDone
      Eval( bGetSet, nActive )
      aItem := aMenu[ nActive ]
      IF aItem[ P_MSG ] != NIL
         nMsgRight := aItem[ P_MSGCOL ] + Len( aItem[ P_MSG ] ) - 1
         cScreen := SaveScreen( aItem[ P_MSGROW ], aItem[ P_MSGCOL ], aItem[ P_MSGROW ], nMsgRight )
         hb_DispOutAt( aItem[ P_MSGROW ], aItem[ P_MSGCOL ], aItem[ P_MSG ], aItem[ P_MSGCOLOR ] )
      ENDIF
      PromptShow( aItem, 1 )

      nKey := Inkey( 0 )
      IF nKey >= Asc( "a" ) .AND. nKey <= Asc( "z" )
         nKey -= 32
      ENDIF
      DO CASE
      CASE ( bKey := SetKey( nKey ) ) != NIL
         Eval( bKey, ProcName( 1 ), ProcLine( 1 ), cReadVar )
      CASE nKey == K_ENTER
         IF aItem[ P_EXECUTE ] == NIL
            lDone := .T.
         ELSE
            Eval( aItem[ P_EXECUTE ] )
         ENDIF
      CASE nKey == K_ESC
         lDone := .T.
         nActive := 0
      CASE nKey == K_HOME
         nActive := iif( aItem[ P_HOME ] == NIL, 1, aItem[ P_HOME ] )
      CASE nKey == K_END
         nActive := iif( aItem[ P_END ] == NIL, Len( aMenu ), aItem[ P_END ] )
      CASE nKey == K_UP
         nActive := PromptNext( aMenu, nActive, aItem[ P_UP ], -1 )
      CASE nKey == K_DOWN
         nActive := PromptNext( aMenu, nActive, aItem[ P_DOWN ], 1 )
      CASE nKey == K_LEFT
         nActive := PromptNext( aMenu, nActive, aItem[ P_LEFT ], -1 )
      CASE nKey == K_RIGHT
         nActive := PromptNext( aMenu, nActive, aItem[ P_RIGHT ], 1 )
      CASE ( nHot := AScan( aMenu, {| a | a[ P_KEY ] == nKey } ) ) > 0
         nActive := nHot
         IF ! lCold
            hb_keyPut( K_ENTER )
         ENDIF
      ENDCASE

      IF ! lDone
         PromptShow( aItem, 0 )
         IF aItem[ P_MSG ] != NIL
            RestScreen( aItem[ P_MSGROW ], aItem[ P_MSGCOL ], aItem[ P_MSGROW ], nMsgRight, cScreen )
         ENDIF
      ENDIF
   ENDDO

   s_aPrompts := {}
   SetCursor( nCursor )
   Eval( bGetSet, nActive )

   RETURN nActive

/* The line where an arrow leads: the given one or the next one. */
STATIC FUNCTION PromptNext( aMenu, nActive, nGo, nStep )

   IF nGo != NIL
      RETURN iif( nGo > 0 .AND. nGo <= Len( aMenu ), nGo, nActive )
   ENDIF
   nActive += nStep
   IF nActive < 1
      RETURN iif( Set( _SET_WRAP ), Len( aMenu ), 1 )
   ELSEIF nActive > Len( aMenu )
      RETURN iif( Set( _SET_WRAP ), 1, Len( aMenu ) )
   ENDIF

   RETURN nActive

/* ----- browsers ------------------------------------------------------ */

/* Moves a browser by a key; .F. for other keys. */
STATIC FUNCTION BrowseKey( oBrw, nKey )

   SWITCH nKey
   CASE K_DOWN       ; oBrw:down()     ; EXIT
   CASE K_UP         ; oBrw:up()       ; EXIT
   CASE K_PGDN       ; oBrw:pageDown() ; EXIT
   CASE K_PGUP       ; oBrw:pageUp()   ; EXIT
   CASE K_CTRL_PGUP  ; oBrw:goTop()    ; EXIT
   CASE K_CTRL_PGDN  ; oBrw:goBottom() ; EXIT
   CASE K_RIGHT      ; oBrw:right()    ; EXIT
   CASE K_LEFT       ; oBrw:left()     ; EXIT
   CASE K_HOME       ; oBrw:home()     ; EXIT
   CASE K_END        ; oBrw:end()      ; EXIT
   CASE K_CTRL_LEFT  ; oBrw:panLeft()  ; EXIT
   CASE K_CTRL_RIGHT ; oBrw:panRight() ; EXIT
   CASE K_CTRL_HOME  ; oBrw:panHome()  ; EXIT
   CASE K_CTRL_END   ; oBrw:panEnd()   ; EXIT
   OTHERWISE
      RETURN .F.
   ENDSWITCH

   RETURN .T.

/* FT_ArEdit( nTop, nLeft, nBottom, nRight, aColumns, [@nElement],
   aHeadings, aBlocks, [bGet] ) -> the chosen element. Each element of
   aColumns is an array with the lines of a column. F7 deletes a line, F8
   inserts one; bGet( oBrowse, aColumns, nColumn, nElement ) edits a cell. */
FUNCTION FT_ArEdit( nTop, nLeft, nBottom, nRight, aColumns, nElem, aHeadings, aBlocks, bGet )

   LOCAL oBrw, nKey, aCol, xValue, lDone := .F., i
   LOCAL cScreen := SaveScreen( nTop, nLeft, nBottom, nRight )

   nElem := iif( nElem == NIL, 1, nElem )
   hb_DispBox( nTop, nLeft, nBottom, nRight, BOX_SINGLE )
   oBrw := TBrowseNew( nTop + 1, nLeft + 1, nBottom - 1, nRight - 1 )
   oBrw:headSep := SEP_HEAD
   oBrw:colSep := SEP_COL
   oBrw:footSep := SEP_FOOT
   oBrw:goTopBlock := {|| nElem := 1 }
   oBrw:goBottomBlock := {|| nElem := Len( aColumns[ 1 ] ) }
   oBrw:skipBlock := {| nSkip, nStart | nStart := nElem, ;
      nElem := Max( 1, Min( Len( aColumns[ 1 ] ), nElem + nSkip ) ), nElem - nStart }
   FOR i := 1 TO Len( aBlocks )
      oBrw:addColumn( TBColumnNew( aHeadings[ i ], aBlocks[ i ] ) )
   NEXT

   DO WHILE ! lDone
      DO WHILE ( nKey := Inkey() ) == 0 .AND. ! oBrw:stabilize()
      ENDDO
      IF nKey == 0
         nKey := Inkey( 0 )
      ENDIF
      DO CASE
      CASE BrowseKey( oBrw, nKey )
      CASE nKey == K_F7
         AEval( aColumns, {| a | hb_ADel( a, nElem, .T. ) } )
         nElem := Max( 1, Min( nElem, Len( aColumns[ 1 ] ) ) )
         oBrw:refreshAll()
      CASE nKey == K_F8
         FOR EACH aCol IN aColumns
            xValue := aCol[ nElem ]
            SWITCH ValType( xValue )
            CASE "C" ; xValue := Space( Len( xValue ) ) ; EXIT
            CASE "N" ; xValue := 0                      ; EXIT
            CASE "L" ; xValue := .F.                    ; EXIT
            CASE "D" ; xValue := hb_SToD( "" )          ; EXIT
            OTHERWISE
               xValue := NIL
            ENDSWITCH
            hb_AIns( aCol, nElem, xValue, .T. )
         NEXT
         oBrw:refreshAll()
      CASE nKey == K_ESC
         lDone := .T.
      CASE HB_ISBLOCK( bGet )
         IF nKey != K_ENTER
            hb_keyPut( nKey )
         ENDIF
         Eval( bGet, oBrw, aColumns, oBrw:colPos, nElem )
         hb_keyPut( iif( oBrw:colPos < oBrw:colCount, K_RIGHT, { K_HOME, K_DOWN } ) )
      CASE nKey == K_ENTER
         lDone := .T.
      ENDCASE
   ENDDO
   RestScreen( nTop, nLeft, nBottom, nRight, cScreen )

   RETURN aColumns[ oBrw:colPos, nElem ]

/* FT_BrwsWhl( aFields, bWhile, cKey, [nFreeze], [lSaveScreen],
   [cColors], [cShadow], [nTop], [nLeft], [nBottom], [nRight] ) -> the
   record chosen with Enter or 0. Browses the records from the key on
   while bWhile holds; aFields[ n ] = { cHeading, bField }. */
FUNCTION FT_BrwsWhl( aFields, bWhile, cKey, nFreeze, lSave, cColors, cShadow, ;
   nTop, nLeft, nBottom, nRight )

   LOCAL oBrw, oCol, aField, nKey, nRecord := 0, cScreen, cColor := SetColor(), nCursor
   LOCAL lKeep := PCount() > 6, cBack, lDone := .F.

   dbSeek( cKey )
   IF ! Found() .OR. LastRec() == 0
      RETURN 0
   ENDIF
   lSave := lSave == NIL .OR. lSave
   cColors := iif( cColors == NIL, "N/W, N/BG, B/W, B/BG, B/W, B/BG, R/W, B/R", cColors )
   nTop := iif( nTop == NIL, 2, nTop )
   nLeft := iif( nLeft == NIL, 2, nLeft )
   nBottom := iif( nBottom == NIL, MaxRow() - 2, nBottom )
   nRight := iif( nRight == NIL, MaxCol() - 2, nRight )

   oBrw := TBrowseDB( nTop, nLeft, nBottom, nRight )
   oBrw:headSep := SEP_HEAD
   oBrw:colSep := SEP_COL
   oBrw:footSep := SEP_FOOT
   oBrw:skipBlock := {| n | WhileSkip( n, bWhile ) }
   oBrw:goTopBlock := {|| dbSeek( cKey ) }
   oBrw:goBottomBlock := {|| WhileBottom( cKey ) }
   oBrw:colorSpec := cColors
   FOR EACH aField IN aFields
      oCol := TBColumnNew( aField[ 1 ], aField[ 2 ] )
      oCol:defColor := { 3, 4 }
      oBrw:addColumn( oCol )
   NEXT
   IF nFreeze != NIL .AND. nFreeze != 0
      oBrw:freeze := nFreeze
   ENDIF

   IF lSave
      cScreen := SaveScreen( 0, 0, MaxRow(), MaxCol() )
   ENDIF
   cBack := Left( cColors, At( ",", cColors + "," ) - 1 )
   IF ! lKeep
      SetColor( cBack )
      hb_Scroll()
   ENDIF
   hb_Scroll( nTop + 1, nLeft + 1, nBottom + 1, nRight + 1,,, iif( cShadow == NIL, "N/N", cShadow ) )
   hb_Scroll( nTop, nLeft, nBottom, nRight,,, cBack )
   SetColor( cColor )
   nCursor := SetCursor( SC_NONE )

   DO WHILE ! lDone
      nKey := 0
      DispBegin()
      DO WHILE nKey == 0 .AND. ! oBrw:stable
         oBrw:stabilize()
         nKey := Inkey()
      ENDDO
      DispEnd()
      IF oBrw:stable
         IF oBrw:hitTop .OR. oBrw:hitBottom
            Tone( 125, 0 )
         ENDIF
         DispBegin()
         oBrw:refreshCurrent()
         oBrw:forceStable()
         DispEnd()
         IF nKey == 0
            nKey := Inkey( 0 )
         ENDIF
      ENDIF
      IF ! BrowseKey( oBrw, nKey ) .AND. ( nKey == K_ESC .OR. nKey == K_ENTER )
         nRecord := iif( nKey == K_ENTER, RecNo(), 0 )
         lDone := .T.
      ENDIF
   ENDDO

   IF lSave
      RestScreen( 0, 0, MaxRow(), MaxCol(), cScreen )
   ENDIF
   SetCursor( nCursor )
   SetColor( cColor )

   RETURN nRecord

STATIC FUNCTION WhileSkip( nSkip, bWhile )

   LOCAL nDone := 0

   IF nSkip == 0 .OR. LastRec() == 0
      dbSkip( 0 )
   ENDIF
   DO WHILE nDone < nSkip .AND. ! Eof()
      dbSkip()
      IF Eof() .OR. ! Eval( bWhile )
         dbSkip( -1 )
         EXIT
      ENDIF
      nDone++
   ENDDO
   DO WHILE nDone > nSkip
      dbSkip( -1 )
      IF Bof()
         EXIT
      ELSEIF ! Eval( bWhile )
         dbSkip()
         EXIT
      ENDIF
      nDone--
   ENDDO

   RETURN nDone

/* The last record with the key: the one before the next higher key. */
STATIC PROCEDURE WhileBottom( cKey )

   dbSeek( Left( cKey, Len( cKey ) - 1 ) + Chr( Asc( Right( cKey, 1 ) ) + 1 ), .T. )
   dbSkip( -1 )

   RETURN

/* ----- keys ---------------------------------------------------------- */

/* FT_SInkey( [nSeconds] ): Inkey() that runs the blocks of SetKey(). */
FUNCTION FT_SInkey( nWait )

   LOCAL nKey, bKey

   IF PCount() == 0
      nKey := Inkey()
   ELSE
      nKey := Inkey( iif( nWait == NIL, 0, nWait ) )
   ENDIF
   IF ( bKey := SetKey( nKey ) ) != NIL
      Eval( bKey, ProcName( 1 ), ProcLine( 1 ), NIL )
   ENDIF

   RETURN nKey

FUNCTION FT_PutKey( nKey )

   IF HB_ISNUMERIC( nKey )
      hb_keyPut( nKey )
      RETURN .T.
   ENDIF

   RETURN .F.

FUNCTION FT_LastKey( nKey )
   RETURN hb_keySetLast( nKey )

FUNCTION FT_SetKeys( aKeys )
   RETURN hb_SetKeySave( aKeys )

/* The keys that are held or switched on; KbdStat() knows them. */
FUNCTION FT_Shift()
   RETURN hb_bitAnd( KbdStat(), 3 ) != 0

FUNCTION FT_Ctrl()
   RETURN hb_bitTest( KbdStat(), 2 )

FUNCTION FT_Alt()
   RETURN hb_bitTest( KbdStat(), 3 )

FUNCTION FT_NumLock( lOn )

   LOCAL lOld := hb_bitTest( KbdStat(), 5 )

   IF HB_ISLOGICAL( lOn )
      KSetNum( lOn )
   ENDIF

   RETURN lOld

FUNCTION FT_CapLock( lOn )

   LOCAL lOld := hb_bitTest( KbdStat(), 6 )

   IF HB_ISLOGICAL( lOn )
      KSetCaps( lOn )
   ENDIF

   RETURN lOld

/* ----- the mouse ----------------------------------------------------- */

/* The driver of the mouse counted in points of the screen, eight for a
   row and a column. */

FUNCTION FT_MInit()

   IF s_lMInit
      MSetBounds()
   ELSE
      s_lMInit := FT_MReset() != 0
   ENDIF

   RETURN s_lMInit

FUNCTION FT_MReset()

   FT_MHideCrs()
   MSetBounds()
   MSetPos( Int( ( MaxRow() + 1 ) / 2 ), Int( ( MaxCol() + 1 ) / 2 ) )

   RETURN iif( MPresent(), -1, 0 )

FUNCTION FT_MCursor( lShow )

   LOCAL lOld := s_lMCursor

   IF HB_ISLOGICAL( lShow )
      s_lMCursor := lShow
      MSetCursor( lShow )
   ENDIF

   RETURN lOld

FUNCTION FT_MShowCrs()

   FT_MCursor( .T. )

   RETURN NIL

FUNCTION FT_MHideCrs()

   FT_MCursor( .F. )

   RETURN NIL

/* The buttons: 1 left, 2 right, 4 middle. */
STATIC FUNCTION Buttons()
   RETURN iif( MLeftDown(), 1, 0 ) + iif( MRightDown(), 2, 0 ) + iif( hb_MMiddleDown(), 4, 0 )

FUNCTION FT_MGetPos( nX, nY )

   nX := MRow() * 8
   nY := MCol() * 8

   RETURN Buttons()

FUNCTION FT_MSetPos( nX, nY )
   RETURN MSetPos( Int( nX / 8 ), Int( nY / 8 ) )

FUNCTION FT_MGetCoord( nRow, nCol )

   nRow := MRow()
   nCol := MCol()

   RETURN Buttons()

FUNCTION FT_MSetCoord( nRow, nCol )
   RETURN MSetPos( nRow, nCol )

FUNCTION FT_MGetX()
   RETURN MRow()

FUNCTION FT_MGetY()
   RETURN MCol()

FUNCTION FT_MMickeys( nX, nY )

   nX := MRow() * 8
   nY := MCol() * 8

   RETURN NIL

FUNCTION FT_MInRegion( nTop, nLeft, nBottom, nRight )
   RETURN MRow() >= nTop .AND. MRow() <= nBottom .AND. MCol() >= nLeft .AND. MCol() <= nRight

FUNCTION FT_MXLimit( nMin, nMax )

   LOCAL nTop, nBottom

   hb_MGetBounds( @nTop,, @nBottom )
   MSetBounds( nTop, nMin, nBottom, nMax )

   RETURN NIL

FUNCTION FT_MYLimit( nMin, nMax )

   LOCAL nLeft, nRight

   hb_MGetBounds( , @nLeft,, @nRight )
   MSetBounds( nMin, nLeft, nMax, nRight )

   RETURN NIL

STATIC FUNCTION ButtonDown( nButton )

   SWITCH nButton
   CASE 1
      RETURN MRightDown()
   CASE 2
      RETURN hb_MMiddleDown()
   ENDSWITCH

   RETURN MLeftDown()

/* Whether the button (0 left, 1 right, 2 middle) went down or up since
   the last question; the driver counted it by itself. */
STATIC FUNCTION ButtonChange( nButton, lPress, nCount, nX, nY )

   LOCAL lWas, lNow

   nButton := iif( HB_ISNUMERIC( nButton ), Max( 0, Min( nButton, 2 ) ), 0 )
   Inkey()
   lWas := s_aMDown[ nButton + 1 ]
   lNow := ButtonDown( nButton )
   nCount := iif( lWas != lNow .AND. lNow == lPress, 1, 0 )
   IF nCount > 0 .OR. lNow != lPress
      s_aMDown[ nButton + 1 ] := lNow
   ENDIF
   nX := MRow() * 8
   nY := MCol() * 8

   RETURN Buttons()

FUNCTION FT_MButPrs( nButton, nCount, nX, nY )
   RETURN ButtonChange( nButton, .T., @nCount, @nX, @nY )

FUNCTION FT_MButRel( nButton, nCount, nX, nY )
   RETURN ButtonChange( nButton, .F., @nCount, @nX, @nY )

/* FT_MDblClk( [nClick], [nButton], [nInterval], [nRow], [nCol],
   [nStart] ): whether the button is pressed twice (nClick 1) or once more
   (nClick 0) at the place in the interval. */
FUNCTION FT_MDblClk( nClick, nButton, nInterval, nRow, nCol, nStart )

   LOCAL nCount, nX, nY, i

   nClick := iif( nClick == NIL, 1, nClick )
   nInterval := iif( nInterval == NIL, 0.5, nInterval )
   nRow := iif( nRow == NIL, MRow(), nRow )
   nCol := iif( nCol == NIL, MCol(), nCol )
   nStart := iif( nStart == NIL, Seconds(), nStart )

   FOR i := 1 TO iif( nClick == 0, 1, 2 )
      DO WHILE .T.
         FT_MButPrs( nButton, @nCount, @nX, @nY )
         IF nCount > 0
            EXIT
         ELSEIF Seconds() - nStart >= nInterval
            RETURN .F.
         ENDIF
         hb_idleSleep( 0.01 )
      ENDDO
      IF nX != nRow * 8 .OR. nY != nCol * 8
         RETURN .F.
      ENDIF
      nStart := Seconds()
   NEXT

   RETURN .T.

/* What only the driver knew: fixed values, as in Harbour. */
FUNCTION FT_MGetPage()
   RETURN 0

FUNCTION FT_MSetPage()
   RETURN NIL

FUNCTION FT_MDefCrs()
   RETURN NIL

FUNCTION FT_MConOff()
   RETURN NIL

FUNCTION FT_MGetSens( nHoriz, nVert, nDouble )

   nHoriz := nVert := nDouble := 0

   RETURN NIL

FUNCTION FT_MSetSens()
   RETURN NIL

FUNCTION FT_MVersion( nMinor, nType, nIRQ )

   nMinor := 20
   nType := 2
   nIRQ := 3

   RETURN 8

/* ----- a file on the screen ------------------------------------------ */

/* FT_DFSetup( cFile, [nTop], [nLeft], [nBottom], [nRight], [nStartLine],
   [nColor], [nHighlight], [cExitKeys | aExitKeys], [lBrowse], [nSkip],
   [nMargin], [nBuffer] ) -> nError: prepares FT_DispFile(). */
FUNCTION FT_DFSetup( cFile, nTop, nLeft, nBottom, nRight, nStart, nColor, nBright, ;
   xKeys, lBrowse, nSkip, nMargin )

   LOCAL cText, aLines, cLine

   IF ! hb_FileExists( cFile )
      RETURN 2
   ENDIF
   cText := hb_MemoRead( cFile )
   IF FError() != 0
      RETURN FError()
   ENDIF
   nMargin := iif( HB_ISNUMERIC( nMargin ), nMargin, 255 )
   IF Right( cText, 1 ) == Chr( 26 )
      cText := Left( cText, Len( cText ) - 1 )
   ENDIF
   aLines := hb_ATokens( StrTran( StrTran( cText, Chr( 13 ) + Chr( 10 ), Chr( 10 ) ), Chr( 13 ) ), Chr( 10 ) )
   IF Len( aLines ) > 1 .AND. ATail( aLines ) == ""
      ASize( aLines, Len( aLines ) - 1 )
   ENDIF
   FOR EACH cLine IN aLines
      cLine := PadR( TabExpand( cLine ), nMargin )
   NEXT

   s_aFile := { => }
   s_aFile[ "lines" ] := aLines
   s_aFile[ "top" ] := iif( HB_ISNUMERIC( nTop ), nTop, 0 )
   s_aFile[ "left" ] := iif( HB_ISNUMERIC( nLeft ), nLeft, 0 )
   s_aFile[ "height" ] := iif( HB_ISNUMERIC( nBottom ), nBottom, MaxRow() ) - s_aFile[ "top" ] + 1
   s_aFile[ "width" ] := iif( HB_ISNUMERIC( nRight ), nRight, MaxCol() ) - s_aFile[ "left" ] + 1
   s_aFile[ "color" ] := iif( HB_ISNUMERIC( nColor ), nColor, 7 )
   s_aFile[ "bright" ] := iif( HB_ISNUMERIC( nBright ), nBright, 15 )
   s_aFile[ "keys" ] := iif( HB_ISARRAY( xKeys ) .OR. HB_ISSTRING( xKeys ), xKeys, {} )
   s_aFile[ "browse" ] := HB_ISLOGICAL( lBrowse ) .AND. lBrowse
   s_aFile[ "skip" ] := iif( HB_ISNUMERIC( nSkip ), nSkip, 1 )
   s_aFile[ "margin" ] := nMargin
   s_aFile[ "first" ] := 1   /* the first line of the window */
   s_aFile[ "row" ] := 0     /* the current line in the window */
   s_aFile[ "col" ] := 0
   IF HB_ISNUMERIC( nStart )
      DO WHILE --nStart > 0
         FileMove( 1 )
      ENDDO
   ENDIF

   RETURN 0

/* FT_DispFile() -> the key that ended it: as a character when the keys
   were a string, else as its code. */
FUNCTION FT_DispFile()

   LOCAL nKey := 0, nLast, nPage, i

   IF s_aFile == NIL
      RETURN ""
   ENDIF
   nLast := Max( 1, Len( s_aFile[ "lines" ] ) - s_aFile[ "height" ] + 1 )
   nPage := s_aFile[ "margin" ] - s_aFile[ "width" ] + 1

   DO WHILE .T.
      DispBegin()
      FOR i := 0 TO s_aFile[ "height" ] - 1
         FileLine( i )
      NEXT
      DispEnd()
      SetPos( s_aFile[ "top" ] + s_aFile[ "row" ], s_aFile[ "left" ] )
      nKey := Inkey( 0 )

      SWITCH nKey
      CASE K_DOWN
         IF s_aFile[ "browse" ]
            s_aFile[ "row" ] := s_aFile[ "height" ] - 1
         ENDIF
         FileMove( 1 )
         EXIT
      CASE K_UP
         IF s_aFile[ "browse" ]
            s_aFile[ "row" ] := 0
         ENDIF
         FileMove( -1 )
         EXIT
      CASE K_LEFT
         s_aFile[ "col" ] -= s_aFile[ "skip" ]
         EXIT
      CASE K_RIGHT
         s_aFile[ "col" ] += s_aFile[ "skip" ]
         EXIT
      CASE K_CTRL_LEFT
         s_aFile[ "col" ] -= 16
         EXIT
      CASE K_CTRL_RIGHT
         s_aFile[ "col" ] += 16
         EXIT
      CASE K_HOME
         s_aFile[ "col" ] := 0
         EXIT
      CASE K_END
         s_aFile[ "col" ] := nPage
         EXIT
      CASE K_PGUP
         s_aFile[ "first" ] := Max( 1, s_aFile[ "first" ] - s_aFile[ "height" ] )
         EXIT
      CASE K_PGDN
         s_aFile[ "first" ] := Min( nLast, s_aFile[ "first" ] + s_aFile[ "height" ] )
         EXIT
      CASE K_CTRL_PGUP
         s_aFile[ "first" ] := 1
         s_aFile[ "row" ] := s_aFile[ "col" ] := 0
         EXIT
      CASE K_CTRL_PGDN
         s_aFile[ "first" ] := nLast
         s_aFile[ "row" ] := s_aFile[ "height" ] - 1
         s_aFile[ "col" ] := 0
         EXIT
      OTHERWISE
         IF nKey == K_ENTER .OR. nKey == K_ESC .OR. FileExit( nKey )
            FileLine( s_aFile[ "row" ], .T. )
            EXIT
         ENDIF
         nKey := 0
      ENDSWITCH
      s_aFile[ "col" ] := Max( 0, Min( nPage, s_aFile[ "col" ] ) )
      IF nKey == K_ENTER .OR. nKey == K_ESC .OR. FileExit( nKey )
         EXIT
      ENDIF
   ENDDO

   RETURN iif( HB_ISSTRING( s_aFile[ "keys" ] ), hb_keyChar( nKey ), nKey )

FUNCTION FT_DFClose()

   s_aFile := NIL

   RETURN NIL

STATIC FUNCTION FileExit( nKey )

   IF HB_ISSTRING( s_aFile[ "keys" ] )
      RETURN ! hb_keyChar( nKey ) == "" .AND. hb_keyChar( nKey ) $ s_aFile[ "keys" ]
   ENDIF

   RETURN AScan( s_aFile[ "keys" ], nKey ) > 0

/* A line of the window, the current one highlighted. */
STATIC PROCEDURE FileLine( nRow, lPlain )

   LOCAL nLine := s_aFile[ "first" ] + nRow, cText := ""

   IF nLine <= Len( s_aFile[ "lines" ] )
      cText := SubStr( s_aFile[ "lines" ][ nLine ], s_aFile[ "col" ] + 1 )
   ENDIF
   hb_DispOutAt( s_aFile[ "top" ] + nRow, s_aFile[ "left" ], PadR( cText, s_aFile[ "width" ] ), ;
      iif( nRow == s_aFile[ "row" ] .AND. ! s_aFile[ "browse" ] .AND. lPlain == NIL, ;
      s_aFile[ "bright" ], s_aFile[ "color" ] ) )

   RETURN

STATIC PROCEDURE FileMove( nStep )

   LOCAL nLast := Max( 1, Len( s_aFile[ "lines" ] ) - s_aFile[ "height" ] + 1 )

   IF s_aFile[ "row" ] + nStep >= 0 .AND. s_aFile[ "row" ] + nStep < s_aFile[ "height" ]
      s_aFile[ "row" ] += nStep
   ELSE
      s_aFile[ "first" ] := Max( 1, Min( nLast, s_aFile[ "first" ] + nStep ) )
   ENDIF

   RETURN
