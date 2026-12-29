/*
 * MemoEdit() and the text editor class HBEditor of the rHarbour library.
 *
 * Written for rHarbour from the documented behaviour of Clipper and
 * xHarbour (source/rtl/memoedit.prg, teditor.prg and ttextlin.prg at
 * 13f796c). The keys are Clipper's: rHarbour has no extended key codes
 * (HB_EXT_INKEY), so there is no text selection or clipboard.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/teditor.prg,
 * memoedit.prg, ttextlin.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Maurilio Longo <maurilio.longo@libero.it>
 * Copyright 2003 Lance Owens <servant@gnosis.org>
 * Copyright 2004 Giancarlo Niccolai <antispam /at/ niccolai /dot/ ws>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "inkey.ch"
#include "setcurs.ch"
#include "memoedit.ch"
#include "common.ch"

#define CLR_STANDARD   0
#define SOFT_CR        ( Chr( 141 ) + Chr( 10 ) )

/* One line of text: the text and whether a soft return ends it. */
CREATE CLASS HBTextLine

   EXPORTED:

   VAR cText
   VAR lSoftCR

   METHOD New( cLine, lSoftCR )

ENDCLASS

METHOD New( cLine, lSoftCR ) CLASS HBTextLine

   ::cText := iif( ValType( cLine ) == "C", cLine, "" )
   ::lSoftCR := iif( ValType( lSoftCR ) == "L", lSoftCR, .F. )

   RETURN Self

/* The editor: a window over an array of lines. */
CREATE CLASS HBEditor

   EXPORTED:

   VAR cFile          INIT ""
   VAR aText          INIT {}
   VAR nTop
   VAR nLeft
   VAR nBottom
   VAR nRight
   VAR nFirstCol      INIT 1      // first text column and row shown
   VAR nFirstRow      INIT 1
   VAR nRow           INIT 1      // cursor in the text
   VAR nCol           INIT 1
   VAR nPhysRow       INIT 0      // cursor on the screen
   VAR nPhysCol       INIT 0
   VAR nTextRow       INIT 0
   VAR nTextCol       INIT 0
   VAR nWndRow        INIT 0
   VAR nWndCol        INIT 0
   VAR nNumCols       INIT 1
   VAR nNumRows       INIT 1
   VAR nTabWidth      INIT 5
   VAR lEditAllow     INIT .T.
   VAR lSaved         INIT .F.    // left with Ctrl+W
   VAR lWordWrap      INIT .T.
   VAR nWordWrapCol   INIT 0
   VAR lChanged       INIT .F.
   VAR lExitEdit      INIT .F.
   VAR cColorSpec
   VAR lRightScroll   INIT .T.
   VAR nOrigCursor
   VAR ProcName       INIT ""
   VAR ProcLine       INIT 0
   VAR cInsLabel
   VAR lVerticalScroll INIT .T.
   VAR bKeyBlock
   VAR nLineLength

   METHOD New( cString, nTop, nLeft, nBottom, nRight, lEditMode, nLineLength, ;
               nTabSize, nTextRow, nTextCol, nWndRow, nWndCol )
   METHOD lInsert()
   METHOD _lInsert( lInsert )
   METHOD LoadText( cString )
   METHOD AddLine( cLine, lSoftCR )
   METHOD InsertLine( cLine, lSoftCR, nRow )
   METHOD RemoveLine( nRow )
   METHOD GetLine( nRow )
   METHOD LineLen( nRow )
   METHOD LastRow() INLINE Len( ::aText )
   METHOD SplitLine( nRow )
   METHOD GotoLine( nRow )
   METHOD GotoCol( nCol )
   METHOD GotoPos( nRow, nCol, lRefresh )
   METHOD GetText( lSoftCR )
   METHOD DelText()
   METHOD RefreshWindow()
   METHOD RefreshLine()
   METHOD RefreshColumn()
   METHOD LineColor( nRow )
   METHOD MoveCursor( nKey )
   METHOD InsertState( lInsState )
   METHOD DisplayInsert( lInsert )
   METHOD Edit( nPassedKey )
   METHOD KeyboardHook( nKey )
   METHOD IdleHook()
   METHOD Resize( nTop, nLeft, nBottom, nRight )
   METHOD SetColor( cColorString )
   METHOD SetPos( nRow, nCol )
   METHOD Row() INLINE ::nPhysRow
   METHOD Col() INLINE ::nPhysCol
   METHOD Down()
   METHOD PageDown()
   METHOD Bottom()
   METHOD GoBottom()
   METHOD Up()
   METHOD PageUp()
   METHOD Top()
   METHOD GoTop()
   METHOD Right()
   METHOD WordRight()
   METHOD End()
   METHOD Left()
   METHOD WordLeft()
   METHOD Home()
   METHOD K_Ascii( nKey )
   METHOD K_Return()
   METHOD K_Del()
   METHOD K_Bs()
   METHOD K_Tab()
   METHOD K_Mouse( nKey )
   METHOD K_Esc()
   METHOD DelTextRight( nRow )
   METHOD DelWordRight()
   METHOD GetCol( nRow, nCol )
   METHOD IsEmptyLine( nRow )

ENDCLASS

METHOD New( cString, nTop, nLeft, nBottom, nRight, lEditMode, nLineLength, ;
            nTabSize, nTextRow, nTextCol, nWndRow, nWndCol ) CLASS HBEditor

   cString := iif( ValType( cString ) $ "CM", cString, "" )
   nTop := iif( ValType( nTop ) == "N", nTop, 0 )
   nLeft := iif( ValType( nLeft ) == "N", nLeft, 0 )
   nBottom := iif( ValType( nBottom ) == "N", nBottom, MaxRow() )
   nRight := iif( ValType( nRight ) == "N", nRight, MaxCol() )
   nTextRow := iif( ValType( nTextRow ) == "N", nTextRow, 1 )
   nTextCol := iif( ValType( nTextCol ) == "N", nTextCol, 0 )
   nWndRow := iif( ValType( nWndRow ) == "N", nWndRow, 0 )
   nWndCol := iif( ValType( nWndCol ) == "N", nWndCol, 0 )

   IF nTop > nBottom .OR. nLeft > nRight
      Throw( ErrorNew( "BASE", 0, 1127, "Argument error: <nTop,nRight,nLeft,nBottom>", ProcName() ) )
   ENDIF

   ::cColorSpec := SetColor()
   ::nOrigCursor := SetCursor()
   ::nTop := Min( Max( 0, nTop ), MaxRow() )
   ::nLeft := Min( Max( 0, nLeft ), MaxCol() )
   ::nBottom := Max( 0, Min( MaxRow(), nBottom ) )
   ::nRight := Max( 0, Min( MaxCol(), nRight ) )
   ::nNumCols := ::nRight - ::nLeft + 1
   ::nNumRows := ::nBottom - ::nTop + 1

   IF ValType( nLineLength ) != "N"
      nLineLength := ::nNumCols
   ELSEIF nLineLength < 0
      nLineLength := 255
      ::lWordWrap := .F.
   ELSE
      nLineLength := Max( 6, nLineLength )
   ENDIF
   ::nLineLength := nLineLength
   ::nWordWrapCol := nLineLength - 1

   IF ValType( lEditMode ) == "L"
      ::lEditAllow := lEditMode
   ENDIF
   /* Twice: the insert state stays, the cursor shape and <insert> follow it. */
   IF ::lEditAllow
      ::InsertState( ! Set( _SET_INSERT ) )
      ::InsertState( ! Set( _SET_INSERT ) )
   ENDIF
   ::lChanged := .F.
   IF ValType( nTabSize ) == "N"
      ::nTabWidth := nTabSize
   ENDIF

   ::nTextRow := Max( 1, nTextRow )
   ::nTextCol := Max( 0, nTextCol )
   ::nWndRow := Max( 0, nWndRow )
   ::nWndCol := Max( 0, nWndCol )
   ::nFirstRow := Max( 1, ::nTextRow - ::nWndRow )
   ::nFirstCol := Max( 1, ::nTextCol - ::nWndCol )

   ::aText := TextToLines( cString, nLineLength )
   IF ::LastRow() == 0
      AAdd( ::aText, HBTextLine():New() )
   ENDIF
   ::nRow := Max( 1, Min( ::nTextRow, ::LastRow() ) )
   ::nCol := Max( 1, Min( Len( ::aText[ ::nRow ]:cText ), ::nTextCol + 1 ) )
   IF ::nFirstRow > ::LastRow()
      ::nFirstRow := ::LastRow()
   ENDIF
   IF ::nFirstCol > ::LineLen( ::nRow ) + 1
      ::nFirstCol := ::LineLen( ::nRow ) + 1
   ENDIF

   ::SetPos( ::nTop + ::nWndRow, ::nLeft + ::nWndCol )
   ::RefreshWindow()

   RETURN Self

METHOD lInsert() CLASS HBEditor
   RETURN Set( _SET_INSERT )

METHOD _lInsert( lInsert ) CLASS HBEditor
   IF ValType( lInsert ) == "L"
      Set( _SET_INSERT, lInsert )
   ENDIF
   RETURN Set( _SET_INSERT )

METHOD LoadText( cString ) CLASS HBEditor

   ::aText := TextToLines( cString, ::nLineLength )
   IF ::LastRow() == 0
      AAdd( ::aText, HBTextLine():New() )
   ENDIF
   ::lChanged := .F.
   ::GotoPos( 1, 1, .T. )

   RETURN Self

METHOD Resize( nTop, nLeft, nBottom, nRight ) CLASS HBEditor

   ::nTop := iif( ValType( nTop ) == "N", nTop, ::nTop )
   ::nLeft := iif( ValType( nLeft ) == "N", nLeft, ::nLeft )
   ::nBottom := iif( ValType( nBottom ) == "N", nBottom, ::nBottom )
   ::nRight := iif( ValType( nRight ) == "N", nRight, ::nRight )
   ::nNumCols := ::nRight - ::nLeft + 1
   ::nNumRows := ::nBottom - ::nTop + 1
   ::nFirstCol := 1
   ::nFirstRow := 1
   ::nRow := 1
   ::nCol := 1
   ::SetPos( ::nTop, ::nLeft )
   ::RefreshWindow()

   RETURN Self

/* Draws the visible lines; rows below the text are cleared. */
METHOD RefreshWindow() CLASS HBEditor

   LOCAL i, nLast, cLine
   LOCAL nOCol := ::Col(), nORow := ::Row()
   LOCAL nOCur := SetCursor( SC_NONE )

   DispBegin()
   nLast := Min( ::nNumRows - 1, ::LastRow() - 1 )
   FOR i := 0 TO nLast
      IF ::nFirstRow + i <= ::LastRow()
         cLine := SubStr( ::GetLine( ::nFirstRow + i ), ::nFirstCol, ::nNumCols )
      ELSE
         cLine := ""
      ENDIF
      DispOutAt( Min( ::nTop + i, ::nBottom ), ::nLeft, PadR( cLine, ::nNumCols ), ;
                 ::LineColor( ::nFirstRow + i ) )
   NEXT
   ScrollFixed( ::nTop + nLast + 1, ::nLeft, ::nBottom, ::nRight )
   DispEnd()
   SetCursor( nOCur )
   ::SetPos( nORow, nOCol )

   RETURN Self

METHOD RefreshLine() CLASS HBEditor

   LOCAL nOCol, nORow

   IF ::nRow <= ::LastRow()
      nOCol := ::Col()
      nORow := ::Row()
      DispBegin()
      DispOutAt( ::Row(), ::nLeft, PadR( SubStr( ::GetLine( ::nRow ), ::nFirstCol, ::nNumCols ), ::nNumCols ), ;
                 ::LineColor( ::nRow ) )
      DispEnd()
      ::SetPos( nORow, nOCol )
   ENDIF

   RETURN Self

METHOD RefreshColumn() CLASS HBEditor

   LOCAL i
   LOCAL nOCol := ::Col(), nORow := ::Row()
   LOCAL nOCur := SetCursor( SC_NONE )

   DispBegin()
   FOR i := 0 TO Min( ::nNumRows - 1, ::LastRow() - 1 )
      DispOutAt( ::nTop + i, nOCol, SubStr( ::GetLine( ::nFirstRow + i ), ::nCol, 1 ), ::LineColor( ::nFirstRow + i ) )
   NEXT
   DispEnd()
   SetCursor( nOCur )
   ::SetPos( nORow, nOCol )

   RETURN Self

METHOD LineColor( nRow ) CLASS HBEditor

   HB_SYMBOL_UNUSED( nRow )

   RETURN hb_ColorIndex( ::cColorSpec, CLR_STANDARD )

METHOD MoveCursor( nKey ) CLASS HBEditor

   DO CASE
   CASE nKey == K_DOWN
      ::Down()
   CASE nKey == K_PGDN
      ::PageDown()
   CASE nKey == K_CTRL_PGDN
      ::GoBottom()
   CASE nKey == K_UP
      ::Up()
   CASE nKey == K_PGUP
      ::PageUp()
   CASE nKey == K_CTRL_PGUP
      ::GoTop()
   CASE nKey == K_RIGHT
      ::Right()
   CASE nKey == K_CTRL_RIGHT
      ::WordRight()
   CASE nKey == K_LEFT
      ::Left()
   CASE nKey == K_CTRL_LEFT
      ::WordLeft()
   CASE nKey == K_HOME
      ::Home()
   CASE nKey == K_CTRL_HOME
      ::Top()
   CASE nKey == K_END
      ::End()
   CASE nKey == K_CTRL_END
      ::Bottom()
      ::End()
   OTHERWISE
      RETURN .F.
   ENDCASE

   RETURN .T.

/* Edits until Ctrl+W or Esc; with a key, handles only that key. */
METHOD Edit( nPassedKey ) CLASS HBEditor

   LOCAL nKey, lOnce := .F.

   DO WHILE ! ::lExitEdit .AND. ! lOnce
      IF nPassedKey == NIL
         IF NextKey() == 0
            ::IdleHook()
         ENDIF
         nKey := Inkey( 0, INKEY_ALL )
         IF ( ::bKeyBlock := SetKey( nKey ) ) != NIL
            Eval( ::bKeyBlock, ::ProcName, ::ProcLine, "", Self )
            LOOP
         ENDIF
      ELSE
         lOnce := .T.
         nKey := nPassedKey
      ENDIF

      DO CASE
      CASE nKey == K_LBUTTONUP .OR. nKey == K_MWFORWARD .OR. nKey == K_MWBACKWARD
         ::K_Mouse( nKey )
      CASE nKey == K_ALT_W
      CASE nKey == K_CTRL_W
         ::lSaved := .T.
         ::lExitEdit := .T.
         SetCursor( ::nOrigCursor )
      CASE nKey == K_CTRL_N
         IF ::lEditAllow
            ::lChanged := .T.
            ::Home()
            ::InsertLine( "", .F., ::nRow )
            ::RefreshLine()
            ::RefreshWindow()
         ENDIF
      CASE nKey == K_CTRL_T
         IF ::lEditAllow
            ::lChanged := .T.
            ::DelWordRight()
            ::RefreshLine()
         ENDIF
      CASE nKey == K_CTRL_Y
         IF ::lEditAllow
            ::lChanged := .T.
            IF ::LastRow() > 1 .AND. ::nRow < ::LastRow()
               ::RemoveLine( ::nRow )
               ::RefreshWindow()
               IF ::LastRow() > 0
                  ::Home()
                  ::RefreshLine()
               ENDIF
            ELSE
               ::aText[ ::nRow ]:cText := ""
               ::RefreshLine()
               ::Home()
               ::RefreshLine()
            ENDIF
         ENDIF
      CASE ::MoveCursor( nKey )
      CASE nKey == K_ESC
         ::K_Esc()
      CASE nKey == K_RETURN
         ::K_Return()
      CASE nKey == K_INS
         IF ::lEditAllow
            ::InsertState( ! ::lInsert() )
         ENDIF
      CASE nKey == K_DEL
         IF ::lEditAllow
            ::K_Del()
         ENDIF
      CASE nKey == K_TAB
         IF ::lEditAllow
            ::K_Tab()
         ENDIF
      CASE nKey == K_BS
         IF ::lEditAllow
            ::K_Bs()
         ELSE
            ::Left()
         ENDIF
      CASE nKey == K_CTRL_BS
         /* Chr( 127 ) is not typed */
      CASE nKey >= K_SPACE .AND. nKey < 256
         IF ::lEditAllow
            ::K_Ascii( nKey )
         ENDIF
      OTHERWISE
         ::KeyboardHook( nKey )
      ENDCASE
   ENDDO

   RETURN Self

METHOD KeyboardHook( nKey ) CLASS HBEditor

   HB_SYMBOL_UNUSED( nKey )

   RETURN Self

METHOD IdleHook() CLASS HBEditor
   RETURN Self

METHOD Down() CLASS HBEditor

   IF ::lVerticalScroll
      IF ::nRow < ::LastRow()
         ::GotoLine( ::nRow + 1 )
      ENDIF
   ELSEIF ::nFirstRow < ::LastRow() .AND. ::LastRow() > ::nNumRows
      ::nFirstRow++
      ::nRow++
      IF ::nRow > ::LastRow()
         ::nRow--
      ENDIF
      ::RefreshWindow()
   ELSEIF ::nRow < ::LastRow()
      ::GotoLine( ::nRow + 1 )
   ENDIF

   RETURN Self

METHOD PageDown() CLASS HBEditor

   LOCAL nJump := Min( ::nNumRows, ::LastRow() - ::nFirstRow - ( ::nPhysRow - ::nTop ) )

   IF ::lVerticalScroll
      IF nJump > ::LastRow() - ::nRow
         ::Bottom()
      ELSE
         ::nFirstRow := Min( ::nFirstRow + nJump, ::LastRow() )
         ::nRow := Min( ::nRow + nJump, ::LastRow() )
         ::RefreshWindow()
      ENDIF
   ELSE
      nJump := Min( nJump, ::LastRow() - ::nFirstRow + 1 )
      ::nFirstRow += nJump
      ::nRow += nJump
      ::RefreshWindow()
   ENDIF

   RETURN Self

METHOD Bottom() CLASS HBEditor

   ::GotoLine( Min( ::nFirstRow + ::nNumRows - 1, ::LastRow() ) )

   RETURN Self

METHOD GoBottom() CLASS HBEditor

   ::GotoPos( ::LastRow(), ::LineLen( ::LastRow() ) + 1, .T. )

   RETURN Self

METHOD Up() CLASS HBEditor

   IF ::lVerticalScroll
      IF ::nRow > 1
         ::GotoLine( ::nRow - 1 )
      ENDIF
   ELSEIF ::nFirstRow > 1
      ::nFirstRow--
      ::nRow := Max( ::nRow - 1, 1 )
      ::RefreshWindow()
   ELSEIF ::nRow > 1
      ::GotoLine( ::nRow - 1 )
   ENDIF

   RETURN Self

METHOD PageUp() CLASS HBEditor

   LOCAL nJump := Min( ::nNumRows, ::nFirstRow - 1 )

   IF ::lVerticalScroll
      IF nJump == 0
         ::GotoLine( 1 )
      ELSE
         ::nFirstRow := Max( ::nFirstRow - nJump, 1 )
         ::nRow := Max( ::nRow - nJump, 1 )
         ::RefreshWindow()
      ENDIF
   ELSE
      nJump := Min( nJump, ::nNumRows - 1 )
      ::nFirstRow -= nJump
      ::nRow -= nJump
      ::RefreshWindow()
   ENDIF

   RETURN Self

METHOD Top() CLASS HBEditor

   ::GotoPos( ::nFirstRow, 1, .T. )

   RETURN Self

METHOD GoTop() CLASS HBEditor

   ::GotoPos( 1, 1 )

   RETURN Self

METHOD Right() CLASS HBEditor

   IF ::lWordWrap
      IF ::nCol > ::nWordWrapCol .AND. ::nRow < ::LastRow()
         ::GotoPos( ::nRow + 1, 1, .T. )
      ELSE
         ::GotoPos( ::nRow, ::nCol + 1, .T. )
      ENDIF
   ELSEIF ::nCol < Max( ::nNumCols, ::nWordWrapCol + 1 )
      ::GotoPos( ::nRow, ::nCol + 1, .T. )
   ENDIF

   RETURN Self

/* The start of the next word; at the end of a wrapped line on the next line. */
METHOD WordRight() CLASS HBEditor

   LOCAL nMaxCol := Min( ::nWordWrapCol + 1, ::LineLen( ::nRow ) )

   IF ( ! ::lWordWrap .AND. ::IsEmptyLine( ::nRow ) ) .OR. ::LastRow() == 0 .OR. ;
         ( At( " ", ::aText[ ::nRow ]:cText ) == 0 .AND. ::LineLen( ::nRow ) >= ::nWordWrapCol )
      RETURN Self
   ENDIF

   DispBegin()
   DO WHILE ::nCol <= nMaxCol .AND. ! Empty( ::GetCol( ::nRow, ::nCol ) )
      ::Right()
      IF ::nCol > nMaxCol .OR. ( ! ::lWordWrap .AND. ::nCol >= nMaxCol )
         EXIT
      ENDIF
   ENDDO
   DO WHILE ::nCol <= nMaxCol .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
      ::Right()
      IF ::nCol > nMaxCol .OR. ( ! ::lWordWrap .AND. ::nCol >= nMaxCol )
         EXIT
      ENDIF
   ENDDO
   IF ! ::lWordWrap
      DO WHILE ::nCol > 1 .AND. ! Empty( ::GetCol( ::nRow, ::nCol ) )
         ::Left()
      ENDDO
      DO WHILE ::nCol < nMaxCol .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
         ::Right()
      ENDDO
   ENDIF
   IF ::lRightScroll
      IF ::lWordWrap
         IF ::nCol > nMaxCol .AND. ::nRow < ::LastRow()
            ::Down()
            ::Home()
            IF Empty( ::GetCol( ::nRow, ::nCol ) )
               ::WordRight()
            ENDIF
         ELSEIF ::nCol >= nMaxCol .AND. ::nRow == ::LastRow()
            IF ! Empty( ::GetCol( ::nRow, ::nCol ) )
               ::End()
            ENDIF
            ::WordLeft()
         ELSEIF ::nCol == 1 .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
            ::WordRight()
         ENDIF
      ELSEIF ::nCol > nMaxCol
         ::WordLeft()
      ENDIF
   ENDIF
   DispEnd()

   RETURN Self

METHOD End() CLASS HBEditor

   ::GotoCol( Min( ::LineLen( ::nRow ) + 1, Max( ::nNumCols, ::nWordWrapCol + 1 ) ) )

   RETURN Self

METHOD Left() CLASS HBEditor

   IF ::nCol == 1
      IF ::lWordWrap .AND. ::nRow > 1
         ::GotoPos( ::nRow - 1, Max( ::nNumCols, ::nWordWrapCol + 1 ), .T. )
      ENDIF
   ELSE
      ::GotoCol( ::nCol - 1 )
   ENDIF

   RETURN Self

/* The start of the previous word, across lines when wrapping. */
METHOD WordLeft() CLASS HBEditor

   IF ( ! ::lWordWrap .AND. ::IsEmptyLine( ::nRow ) ) .OR. ::LastRow() == 0
      RETURN Self
   ENDIF

   DispBegin()
   IF ::lWordWrap .AND. ::nCol == 1 .AND. ::nRow > 1
      ::Up()
      ::End()
      DO WHILE ::nCol == 1 .AND. ::nRow > 1 .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
         ::Up()
         IF ! ::IsEmptyLine( ::nRow )
            ::End()
            EXIT
         ENDIF
      ENDDO
   ENDIF
   DO WHILE ::nCol > 1 .AND. ! Empty( ::GetCol( ::nRow, ::nCol ) )
      ::Left()
   ENDDO
   DO WHILE ::nCol > 1 .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
      ::Left()
   ENDDO
   DO WHILE ::nCol > 1 .AND. ! Empty( ::GetCol( ::nRow, ::nCol - 1 ) )
      ::Left()
   ENDDO
   IF ! ::lWordWrap .AND. ::nCol < ::LineLen( ::nRow ) .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
      ::WordRight()
   ELSEIF ::lWordWrap .AND. ::nCol == 1 .AND. ::nRow == 1 .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
      ::WordRight()
   ELSEIF ::lWordWrap .AND. ::nCol == 1 .AND. ::nRow > 1
      DO WHILE ::nCol == 1 .AND. ::nRow > 1 .AND. Empty( ::GetCol( ::nRow, ::nCol ) )
         ::Up()
         IF ! ::IsEmptyLine( ::nRow )
            ::End()
            ::WordLeft()
            EXIT
         ENDIF
      ENDDO
   ENDIF
   DispEnd()

   RETURN Self

METHOD Home() CLASS HBEditor

   ::GotoCol( 1 )

   RETURN Self

/* Mouse: a click moves the cursor, the wheel scrolls by lines. */
METHOD K_Mouse( nKey ) CLASS HBEditor

   LOCAL nRow, nCol, nJump

   DO CASE
   CASE nKey == K_LBUTTONUP
      nRow := MRow()
      nCol := MCol()
      IF nRow >= ::nTop .AND. nRow <= ::nBottom .AND. nCol >= ::nLeft .AND. nCol <= ::nRight
         nJump := nRow - ::nPhysRow
         IF ::nRow + nJump <= ::LastRow()
            ::GotoPos( Max( 1, ::nRow + nJump ), Max( 1, ::nCol + ( nCol - ::nPhysCol ) ), .T. )
         ENDIF
      ENDIF
   CASE nKey == K_MWFORWARD
      ::Up()
   CASE nKey == K_MWBACKWARD
      ::Down()
   ENDCASE

   RETURN Self

/* A typed character, inserted or overwriting; a long line wraps. */
METHOD K_Ascii( nKey ) CLASS HBEditor

   LOCAL oLine

   IF ! ::lEditAllow .OR. ::nCol > ::nWordWrapCol + 1
      RETURN Self
   ENDIF
   IF ::LastRow() == 0
      ::AddLine( "", .F. )
   ENDIF
   oLine := ::aText[ ::nRow ]
   IF ::nCol > Len( oLine:cText ) + 1
      oLine:cText += Space( ::nCol - Len( oLine:cText ) )
   ENDIF
   IF ::lInsert() .OR. ::nCol > Len( oLine:cText )
      oLine:cText := Stuff( oLine:cText, ::nCol, 0, Chr( nKey ) )
   ELSE
      oLine:cText := Stuff( oLine:cText, ::nCol, 1, Chr( nKey ) )
   ENDIF
   ::lChanged := .T.
   IF ::lWordWrap .AND. ::LineLen( ::nRow ) > ::nWordWrapCol
      ::SplitLine( ::nRow )
   ELSE
      ::RefreshLine()
   ENDIF
   ::Right()

   RETURN Self

/* Backspace: deletes left of the cursor; at column 1 joins the line to the
   previous one when wrapping. */
METHOD K_Bs() CLASS HBEditor

   LOCAL oLine

   IF ! ::lEditAllow
      ::Left()
      RETURN Self
   ENDIF

   IF ::nCol == 1
      IF ::lWordWrap .AND. ::nRow > 1 .AND. ::nRow <= ::LastRow()
         ::nCol := Min( ::LineLen( ::nRow - 1 ) + 1, ::nWordWrapCol )
         ::nRow--
         oLine := ::aText[ ::nRow ]
         oLine:lSoftCR := ::aText[ ::nRow + 1 ]:lSoftCR
         IF Right( oLine:cText, 1 ) == " "
            oLine:cText := Left( oLine:cText, Len( oLine:cText ) - 1 )
         ENDIF
         oLine:cText += ::aText[ ::nRow + 1 ]:cText
         ::RemoveLine( ::nRow + 1 )
         IF ::LineLen( ::nRow ) > ::nWordWrapCol
            ::SplitLine( ::nRow )
         ENDIF
         oLine := ::aText[ ::nRow ]
         IF Len( oLine:cText ) >= ::nWordWrapCol
            oLine:cText := Left( oLine:cText, Len( oLine:cText ) - 1 ) + " "
            ::nCol := Min( ::nCol + 1, ::nWordWrapCol + 1 )
         ENDIF
         IF ! Empty( oLine:cText )
            ::GotoPos( ::nRow, ::nCol, .T. )
         ELSE
            ::GotoPos( ::nRow, 1, .T. )
         ENDIF
      ENDIF
      IF ::nCol == 1 .AND. Empty( ::aText[ ::nRow ]:cText ) .AND. ::nRow + 1 <= ::LastRow()
         ::aText[ ::nRow ]:cText := ""
         ::aText[ ::nRow ]:lSoftCR := .T.
      ENDIF
   ELSEIF ::nCol >= ::nFirstCol
      ::aText[ ::nRow ]:cText := Stuff( ::aText[ ::nRow ]:cText, ::nCol - 1, 1, "" )
      ::GotoCol( ::nCol - 1 )
      ::RefreshLine()
   ENDIF
   ::lChanged := .T.

   RETURN Self

/* Del: deletes under the cursor; at the end of a line (or in a wrapped
   paragraph) joins the next line. */
METHOD K_Del() CLASS HBEditor

   LOCAL lMerge := .F., nCurRow, nCurCol, oLine

   IF ! ::lEditAllow
      RETURN Self
   ENDIF

   oLine := ::aText[ ::nRow ]
   IF ::nCol > Len( oLine:cText )
      lMerge := .T.
   ELSE
      oLine:cText := Stuff( oLine:cText, ::nCol, 1, "" )
      ::lChanged := .T.
      IF oLine:lSoftCR
         IF Right( oLine:cText, 1 ) != " "
            oLine:cText += " "
         ENDIF
         IF ::IsEmptyLine( ::nRow ) .AND. ::nCol == 1
            ::RemoveLine( ::nRow )
         ENDIF
         lMerge := .T.
      ELSE
         ::RefreshLine()
      ENDIF
   ENDIF

   IF lMerge
      ::lChanged := .T.
      nCurRow := ::nRow
      nCurCol := ::nCol
      IF ::nRow + 1 <= ::LastRow()
         ::aText[ ::nRow ]:cText += ::aText[ ::nRow + 1 ]:cText
         ::aText[ ::nRow ]:lSoftCR := ::aText[ ::nRow + 1 ]:lSoftCR
         ::RemoveLine( ::nRow + 1 )
         IF ::LineLen( ::nRow ) > ::nWordWrapCol
            ::SplitLine( ::nRow )
         ENDIF
      ENDIF
      ::GotoPos( nCurRow, nCurCol, .T. )
      ::RefreshWindow()
   ENDIF

   RETURN Self

/* Tab: inserts spaces up to the tab width. */
METHOD K_Tab() CLASS HBEditor

   LOCAL lHardCR, i

   IF ! ::lEditAllow
      RETURN Self
   ENDIF

   IF ::nCol < ::nWordWrapCol - ::nTabWidth - ::nTabWidth
      IF ::lInsert() .OR. ::nCol == ::LineLen( ::nRow )
         ::aText[ ::nRow ]:cText := Stuff( ::aText[ ::nRow ]:cText, ::nCol, 0, Space( ::nTabWidth ) )
      ENDIF
      ::lChanged := .T.
      ::lRightScroll := .F.
      FOR i := 1 TO ::nTabWidth
         IF ::nCol < ::nWordWrapCol - ::nTabWidth - ::nTabWidth
            ::Right()
            ::RefreshLine()
         ELSE
            EXIT
         ENDIF
      NEXT
      ::lRightScroll := .T.
      IF ::LineLen( ::nRow ) > ::nWordWrapCol .AND. ::aText[ ::nRow ]:lSoftCR
         lHardCR := ! ::aText[ ::nRow + 1 ]:lSoftCR .OR. ::nRow == ::LastRow() - 1
         ::aText[ ::nRow ]:cText += ::GetLine( ::nRow + 1 )
         ::RemoveLine( ::nRow + 1 )
         ::aText[ ::nRow ]:lSoftCR := ! lHardCR
         ::SplitLine( ::nRow )
         ::RefreshWindow()
      ENDIF
   ENDIF

   RETURN Self

/* Enter: splits the line in insert mode, otherwise goes to the next line. */
METHOD K_Return() CLASS HBEditor

   IF ::LastRow() == 0 .AND. ! ::lInsert()
      RETURN Self
   ENDIF
   IF ::lEditAllow
      IF ::lInsert()
         IF ::LastRow() == 0
            ::AddLine( "", .F. )
         ENDIF
         IF ::nRow == ::LastRow() .AND. ::nCol > ::LineLen( ::nRow )
            ::AddLine( "", .F. )
         ELSE
            ::InsertLine( SubStr( ::aText[ ::nRow ]:cText, ::nCol ), .F., ::nRow + 1 )
         ENDIF
         ::aText[ ::nRow ]:cText := Left( ::aText[ ::nRow ]:cText, ::nCol - 1 )
      ELSEIF ::nRow == ::LastRow()
         ::AddLine( "", .F. )
      ENDIF
      ::aText[ ::nRow ]:lSoftCR := .F.
   ENDIF
   IF ::nRow < ::LastRow()
      ::GotoPos( ::nRow + 1, 1, .T. )
   ENDIF
   ::lChanged := .T.

   RETURN Self

/* Esc: leaves without saving; changed text asks first when SET SCOREBOARD
   is ON. */
METHOD K_Esc() CLASS HBEditor

   LOCAL cScreen, nCurRow, nCurCol, nCursor, nKey

   ::lExitEdit := .T.
   IF ::lEditAllow .AND. ::lChanged .AND. Set( _SET_SCOREBOARD )
      nCurCol := ::Col()
      nCurRow := ::Row()
      cScreen := SaveScreen( 0, 60, 0, 77 )
      nCursor := SetCursor( SC_NORMAL )
      DevPos( 0, 60 )
      DevOut( "(Abort Edit? Y/N)" )
      nKey := Inkey( 0 )
      Inkey()
      RestScreen( 0, 60, 0, 77, cScreen )
      SetCursor( nCursor )
      SetPos( nCurRow, nCurCol )
      ::lExitEdit := ( Upper( Chr( nKey ) ) == "Y" )
   ENDIF
   IF ::lExitEdit
      SetCursor( ::nOrigCursor )
   ENDIF

   RETURN Self

METHOD AddLine( cLine, lSoftCR ) CLASS HBEditor

   AAdd( ::aText, HBTextLine():New( cLine, lSoftCR ) )

   RETURN Self

METHOD InsertLine( cLine, lSoftCR, nRow ) CLASS HBEditor

   nRow := iif( ValType( nRow ) == "N", nRow, ::nRow )
   lSoftCR := iif( ValType( lSoftCR ) == "L", lSoftCR, .F. )
   IF nRow > ::LastRow()
      IF Len( cLine ) == 0
         lSoftCR := .F.
      ENDIF
      ::AddLine( cLine, lSoftCR )
   ELSE
      AIns( ::aText, nRow, HBTextLine():New( cLine, lSoftCR ), .T. )
   ENDIF

   RETURN Self

METHOD RemoveLine( nRow ) CLASS HBEditor

   ADel( ::aText, iif( ValType( nRow ) == "N", nRow, ::nRow ), .T. )

   RETURN Self

/* The text of a line; tabs expand when the text cannot be edited. */
METHOD GetLine( nRow ) CLASS HBEditor

   nRow := iif( ValType( nRow ) == "N", nRow, ::nRow )
   IF nRow > 0 .AND. nRow <= ::LastRow()
      IF ::lEditAllow .OR. Empty( ::nTabWidth )
         RETURN ::aText[ nRow ]:cText
      ENDIF
      RETURN ExpandTabs( ::aText[ nRow ]:cText, ::nTabWidth )
   ENDIF

   RETURN ""

METHOD LineLen( nRow ) CLASS HBEditor

   nRow := iif( ValType( nRow ) == "N", nRow, ::nRow )

   RETURN iif( nRow >= 1 .AND. nRow <= ::LastRow(), Len( ::aText[ nRow ]:cText ), 0 )

METHOD GetCol( nRow, nCol ) CLASS HBEditor

   IF nRow > 0 .AND. nRow <= ::LastRow() .AND. nCol > 0 .AND. ;
         nCol <= Min( ::nWordWrapCol + 1, ::LineLen( nRow ) )
      RETURN SubStr( ::aText[ nRow ]:cText, nCol, 1 )
   ENDIF

   RETURN ""

METHOD IsEmptyLine( nRow ) CLASS HBEditor

   IF nRow > 0 .AND. nRow <= ::LastRow()
      RETURN Empty( ::aText[ nRow ]:cText )
   ENDIF

   RETURN .T.

METHOD DelTextRight( nRow ) CLASS HBEditor

   nRow := iif( ValType( nRow ) == "N", nRow, ::nRow )
   IF ::lEditAllow .AND. nRow > 0 .AND. nRow <= ::LastRow()
      ::lChanged := .T.
      ::aText[ nRow ]:cText := Left( ::aText[ nRow ]:cText, ::nCol - 1 )
      ::RefreshLine()
   ENDIF

   RETURN Self

/* Ctrl+T: deletes the word right of the cursor and the blanks before it. */
METHOD DelWordRight() CLASS HBEditor

   LOCAL nCol := ::nCol, nCutCol := 0, nSpacesPre := 0, cText

   IF ! ::lEditAllow
      RETURN Self
   ENDIF
   ::lChanged := .T.
   cText := SubStr( ::aText[ ::nRow ]:cText, nCol )
   DO WHILE Left( cText, 1 ) == " " .AND. Len( cText ) > 0
      cText := SubStr( cText, 2 )
      nSpacesPre++
   ENDDO
   DO WHILE nCutCol <= 1 .AND. nCol < ::LineLen( ::nRow ) - 1
      nCutCol := At( " ", SubStr( ::aText[ ::nRow ]:cText, nCol ) )
      IF nCutCol <= 1 .AND. nCol < ::LineLen( ::nRow ) - 1
         nCol++
      ELSEIF nCutCol <= 1 .AND. nCol >= ::LineLen( ::nRow )
         nCutCol := nCol - ::nCol
         EXIT
      ENDIF
   ENDDO
   IF nCutCol == 0 .AND. ::LineLen( ::nRow ) >= ::nCol
      nCutCol := ::LineLen( ::nRow ) - ::nCol + 1
   ENDIF
   IF nCutCol > 0
      ::aText[ ::nRow ]:cText := Stuff( ::aText[ ::nRow ]:cText, ::nCol, nSpacesPre + nCutCol, " " )
      IF ::lWordWrap .AND. ::aText[ ::nRow ]:lSoftCR
         ::SplitLine( ::nRow )
      ELSE
         ::aText[ ::nRow ]:lSoftCR := .F.
      ENDIF
   ENDIF

   RETURN Self

METHOD GotoLine( nRow ) CLASS HBEditor

   LOCAL lRefresh := .F.

   IF nRow > 0 .AND. nRow <= ::LastRow()
      IF nRow < ::nFirstRow
         ::nFirstRow := nRow
         lRefresh := .T.
      ELSEIF nRow - ::nFirstRow >= ::nNumRows
         ::nFirstRow := Max( 1, nRow - ::nNumRows + 1 )
         lRefresh := .T.
      ENDIF
      ::nRow := nRow
      IF lRefresh
         ::RefreshWindow()
      ENDIF
      ::SetPos( ::nTop + nRow - ::nFirstRow, ::nLeft + ::nCol - ::nFirstCol )
   ENDIF

   RETURN Self

METHOD GotoCol( nCol ) CLASS HBEditor

   IF nCol >= 1
      nCol := Max( 1, Min( nCol, Max( ::nNumCols, ::nWordWrapCol + 1 ) ) )
      IF nCol < ::nFirstCol
         ::nFirstCol := nCol
         ::RefreshWindow()
      ELSEIF nCol - ::nFirstCol >= ::nNumCols
         ::nFirstCol := Max( 1, nCol - ::nNumCols + 1 )
         ::RefreshWindow()
      ENDIF
      ::nCol := nCol
      ::SetPos( ::Row(), ::nLeft + nCol - ::nFirstCol )
   ENDIF

   RETURN Self

METHOD GotoPos( nRow, nCol, lRefresh ) CLASS HBEditor

   lRefresh := ( ValType( lRefresh ) == "L" .AND. lRefresh )
   DispBegin()
   IF nRow > 0 .AND. nRow <= ::LastRow()
      IF nRow < ::nFirstRow
         ::nFirstRow := nRow
         lRefresh := .T.
      ELSEIF nRow - ::nFirstRow >= ::nNumRows
         ::nFirstRow := Max( 1, nRow - ::nNumRows + 1 )
         lRefresh := .T.
      ENDIF
      ::nRow := nRow
   ENDIF
   IF nCol >= 1
      nCol := Max( 1, Min( nCol, Max( ::nNumCols, ::nWordWrapCol + 1 ) ) )
      IF nCol < ::nFirstCol
         ::nFirstCol := nCol
         lRefresh := .T.
      ELSEIF nCol - ::nFirstCol >= ::nNumCols
         ::nFirstCol := Max( 1, nCol - ::nNumCols + 1 )
         lRefresh := .T.
      ENDIF
      ::nCol := nCol
   ENDIF
   DispEnd()
   IF lRefresh
      ::RefreshWindow()
   ENDIF
   ::SetPos( ::nTop + nRow - ::nFirstRow, ::nLeft + nCol - ::nFirstCol )

   RETURN Self

/* Wraps the paragraph starting at nRow again after a line grew longer than
   the wrap column; the cursor follows the word it was in. */
METHOD SplitLine( nRow ) CLASS HBEditor

   LOCAL nFirstSpace, nCurSpace, cLine, cPart, nStartRow, nPosInWord

   IF ! ::lWordWrap
      RETURN Self
   ENDIF
   ::lRightScroll := .F.

   cLine := ::GetLine( nRow )
   nFirstSpace := 0
   nCurSpace := At( " ", cLine )
   DO WHILE nCurSpace <= ::nCol .AND. nCurSpace > 0
      nFirstSpace := nCurSpace
      nCurSpace := At( " ", cLine, nCurSpace + 1 )
   ENDDO
   nPosInWord := iif( ::nCol > nFirstSpace, ::nCol - nFirstSpace, 1 )
   nStartRow := nRow
   cLine := TakeParagraph( Self, nRow )

   DO WHILE Len( cLine ) >= ::nWordWrapCol
      nFirstSpace := ::nWordWrapCol + 1
      DO WHILE nFirstSpace > 1 .AND. SubStr( cLine, nFirstSpace, 1 ) != " "
         nFirstSpace--
      ENDDO
      IF nFirstSpace > 1
         cPart := Left( cLine, nFirstSpace )
      ELSE
         cPart := Left( cLine, Min( ::nWordWrapCol + 1, ::nNumCols ) )
      ENDIF
      IF Right( cPart, 1 ) != " " .AND. nFirstSpace > 1 .AND. Len( cPart ) < ::nNumCols
         cPart += " "
      ENDIF
      ::InsertLine( cPart, .T., nStartRow++ )
      cLine := SubStr( cLine, Len( cPart ) + 1 )
   ENDDO
   IF nStartRow + 1 <= ::LastRow()
      IF ::LineLen( nStartRow + 1 ) == 0 .OR. Len( AllTrim( cLine ) ) > 0
         ::InsertLine( Trim( cLine ), .F., nStartRow )
      ENDIF
   ELSE
      ::InsertLine( Trim( cLine ), .F., nStartRow )
   ENDIF

   cLine := ::GetLine( nRow )
   IF Len( cLine ) < ::nCol
      nCurSpace := At( " ", cLine )
      DO WHILE nCurSpace > 0 .AND. nCurSpace <= ::nCol
         nCurSpace := At( " ", cLine, nCurSpace + 1 )
      ENDDO
      IF nCurSpace == 0
         ::nFirstCol := 1
         ::GotoPos( nRow + 1, nPosInWord, .T. )
      ELSEIF nCurSpace == ::nCol
         ::GotoPos( nRow + 1, 1, .T. )
      ELSE
         ::RefreshWindow()
      ENDIF
   ELSE
      ::RefreshWindow()
   ENDIF
   ::lRightScroll := .T.

   RETURN Self

METHOD SetColor( cColorString ) CLASS HBEditor

   LOCAL cOld := ::cColorSpec

   IF cColorString != NIL
      ::cColorSpec := cColorString
   ENDIF

   RETURN cOld

METHOD SetPos( nRow, nCol ) CLASS HBEditor

   ::nPhysRow := iif( ValType( nRow ) == "N", nRow, ::nPhysRow )
   ::nPhysCol := iif( ValType( nCol ) == "N", nCol, ::nPhysCol )
   SetPos( ::nPhysRow, ::nPhysCol )

   RETURN ::nPhysRow

METHOD InsertState( lInsState ) CLASS HBEditor

   IF ::lEditAllow .AND. ValType( lInsState ) == "L" .AND. ::lInsert() != lInsState
      Set( _SET_INSERT, lInsState )
      SetCursor( iif( lInsState, SC_INSERT, SC_NORMAL ) )
      ::DisplayInsert( lInsState )
   ENDIF

   RETURN Self

/* <insert> on the scoreboard row while insert mode is on. */
METHOD DisplayInsert( lInsert ) CLASS HBEditor

   LOCAL nCurRow, nCurCol, nCursor

   IF Set( _SET_SCOREBOARD )
      nCurCol := Col()
      nCurRow := Row()
      nCursor := SetCursor( SC_NONE )
      IF lInsert
         IF ::cInsLabel == NIL
            ::cInsLabel := SaveScreen( 0, 60, 0, 67 )
         ENDIF
         DevPos( 0, 60 )
         DevOut( "<insert>" )
      ELSEIF ::cInsLabel != NIL
         RestScreen( 0, 60, 0, 67, ::cInsLabel )
         ::cInsLabel := NIL
      ENDIF
      SetCursor( nCursor )
      SetPos( nCurRow, nCurCol )
   ENDIF

   RETURN NIL

/* The text; lines end with the system line end, wrapped lines with a soft
   return when lSoftCR is .T. (nothing otherwise). */
METHOD GetText( lSoftCR ) CLASS HBEditor

   LOCAL cString := "", cSoft := "", cEOL := hb_OSNewLine(), i

   IF ValType( lSoftCR ) == "L" .AND. lSoftCR
      cSoft := SOFT_CR
   ENDIF
   FOR i := 1 TO ::LastRow() - 1
      cString += ::aText[ i ]:cText + iif( ::lWordWrap .AND. ::aText[ i ]:lSoftCR, cSoft, cEOL )
   NEXT
   IF ::LastRow() > 0
      cString += ::aText[ ::LastRow() ]:cText
   ENDIF

   RETURN cString

METHOD DelText() CLASS HBEditor

   ::aText := { HBTextLine():New() }
   ::lChanged := .T.
   ::GotoPos( 1, 1, .T. )

   RETURN Self

/* Joins the lines of a paragraph (soft returns) starting at nRow and
   removes them. */
STATIC FUNCTION TakeParagraph( oEditor, nRow )

   LOCAL cLine := ""

   DO WHILE nRow <= oEditor:LastRow() .AND. oEditor:aText[ nRow ]:lSoftCR
      cLine += oEditor:aText[ nRow ]:cText
      oEditor:RemoveLine( nRow )
      IF oEditor:LastRow() <= 0
         EXIT
      ENDIF
   ENDDO
   IF nRow <= oEditor:LastRow() .AND. oEditor:LastRow() > 0
      cLine += oEditor:aText[ nRow ]:cText
      oEditor:RemoveLine( nRow )
   ENDIF

   RETURN cLine

/* The line end a text uses: CR, LF or CR LF, else the system one. */
STATIC FUNCTION TextEOL( cString )

   LOCAL nCR := At( Chr( 13 ), cString ), nLF := At( Chr( 10 ), cString )

   DO CASE
   CASE nCR > 0 .AND. nLF == 0
      RETURN Chr( 13 )
   CASE nCR == 0 .AND. nLF > 0
      RETURN Chr( 10 )
   CASE nCR > 0 .AND. nLF == nCR + 1
      RETURN Chr( 13 ) + Chr( 10 )
   ENDCASE

   RETURN hb_OSNewLine()

/* Splits a text into lines: soft returns are dropped, lines longer than
   nWidth are wrapped at the last blank (soft returns between the parts). */
STATIC FUNCTION TextToLines( cString, nWidth )

   LOCAL aLines := {}, cEOL, nEOL, nPos, nAt, cLine, nBlank, cPart, lAdded := .F.

   cString := StrTran( cString, SOFT_CR, "" )
   cEOL := TextEOL( cString )
   nEOL := Len( cEOL )
   IF ! Right( cString, nEOL ) == cEOL
      cString += cEOL
      lAdded := .T.
   ENDIF
   nPos := 1
   DO WHILE nPos <= Len( cString )
      nAt := At( cEOL, cString, nPos )
      cLine := SubStr( cString, nPos, nAt - nPos )
      nPos := nAt + nEOL
      IF nEOL > 1
         cLine := StrTran( cLine, SubStr( cEOL, 2 ), "" )
      ENDIF
      IF Len( cLine ) > nWidth
         DO WHILE Len( cLine ) > nWidth
            nBlank := RAt( " ", Left( cLine, nWidth + 1 ) )
            IF nBlank > 1
               cPart := Left( cLine, nBlank )
               cLine := SubStr( cLine, nBlank + 1 )
            ELSE
               cPart := Left( cLine, nWidth )
               cLine := SubStr( cLine, nWidth + 1 )
            ENDIF
            AAdd( aLines, HBTextLine():New( cPart, .T. ) )
         ENDDO
         IF Len( cLine ) > 0
            AAdd( aLines, HBTextLine():New( cLine, .F. ) )
         ENDIF
      ELSE
         AAdd( aLines, HBTextLine():New( cLine, .F. ) )
      ENDIF
   ENDDO
   /* A text ending with a line end has an empty last line. */
   IF ! lAdded
      AAdd( aLines, HBTextLine():New( "", .F. ) )
   ENDIF

   RETURN aLines

STATIC FUNCTION ExpandTabs( cText, nTab )

   LOCAL cOut := "", i, c

   FOR i := 1 TO Len( cText )
      c := SubStr( cText, i, 1 )
      IF c == Chr( 9 )
         cOut += Space( nTab - ( Len( cOut ) % nTab ) )
      ELSE
         cOut += c
      ENDIF
   NEXT

   RETURN cOut

/* The editor of MemoEdit(): keys a user function may reconfigure. */
CREATE CLASS TMemoEditor INHERIT HBEditor

   EXPORTED:

   VAR xUserFunction
   VAR aEditKeys
   VAR aConfigurableKeys
   VAR aMouseKeys

   METHOD MemoInit( xUDF )
   METHOD Edit()
   METHOD KeyboardHook( nKey )
   METHOD ExistUdf() INLINE ValType( ::xUserFunction ) == "C"
   METHOD HandleUdf( nKey, nUdfReturn, lEdited )
   METHOD CallUdf( nMode )

ENDCLASS

METHOD MemoInit( xUDF ) CLASS TMemoEditor

   LOCAL nUdfReturn

   ::aEditKeys := { K_DOWN, K_UP, K_LEFT, K_RIGHT, K_CTRL_LEFT, K_CTRL_RIGHT, ;
                    K_HOME, K_END, K_CTRL_HOME, K_CTRL_END, K_PGUP, K_PGDN, ;
                    K_CTRL_PGUP, K_CTRL_PGDN, K_RETURN, K_ENTER, K_DEL, K_BS, ;
                    K_CTRL_BS, K_TAB, K_SH_TAB }
   ::aConfigurableKeys := { K_CTRL_N, K_CTRL_Y, K_CTRL_T, K_CTRL_B, K_CTRL_W }
   ::aMouseKeys := { K_LBUTTONUP, K_MWFORWARD, K_MWBACKWARD }
   ::xUserFunction := xUDF

   /* ME_INIT until the user function returns ME_DEFAULT (or NIL). */
   IF ::ExistUdf()
      DO WHILE .T.
         nUdfReturn := ::CallUdf( ME_INIT )
         IF nUdfReturn == NIL .OR. nUdfReturn == ME_DEFAULT
            EXIT
         ENDIF
         ::HandleUdf( nUdfReturn, nUdfReturn, .F. )
      ENDDO
   ENDIF

   RETURN Self

STATIC FUNCTION IsAscii( nKey )
   RETURN nKey >= 32 .AND. nKey <= 255

STATIC FUNCTION InList( nKey, aKeys )
   RETURN AScan( aKeys, nKey ) > 0

METHOD Edit() CLASS TMemoEditor

   LOCAL nKey, nUdfReturn, nNextKey := 0, lUdf := ::ExistUdf(), lUdfEsc

   /* Without editing Esc leaves at once, as in Clipper and Harbour (xHarbour
      asks the user function): functions that stuff Esc to leave rely on it. */
   lUdfEsc := lUdf .AND. ::lEditAllow

   IF NextKey() == 0 .AND. lUdf
      ::CallUdf( ME_IDLE )
   ENDIF

   DO WHILE ! ::lExitEdit
      IF nNextKey == 0
         nKey := Inkey( 0 )
      ELSE
         nKey := nNextKey
         nNextKey := 0
      ENDIF
      IF ( ::bKeyBlock := SetKey( nKey ) ) != NIL
         Eval( ::bKeyBlock, ::ProcName, ::ProcLine, ReadVar() )
         /* A key the block stuffed is handled next. */
         nNextKey := NextKey()
         IF nNextKey != 0
            Inkey()
         ENDIF
      ENDIF

      IF ::bKeyBlock == NIL
         IF InList( nKey, ::aEditKeys ) .OR. IsAscii( nKey ) .OR. ;
               InList( nKey, ::aConfigurableKeys ) .OR. ;
               ( nKey == K_INS .AND. ! lUdf ) .OR. ( nKey == K_ESC .AND. ! lUdfEsc )
            ::Super:Edit( nKey )
         ELSEIF ( ! InList( nKey, ::aConfigurableKeys ) .AND. ( nKey > 255 .OR. nKey < 0 ) ) .OR. ;
               ( nKey == K_INS .AND. ::lEditAllow .AND. lUdf ) .OR. ( nKey == K_ESC .AND. lUdfEsc )
            ::KeyboardHook( nKey )
         ENDIF
      ENDIF

      IF lUdf .AND. ( InList( nKey, ::aEditKeys ) .OR. IsAscii( nKey ) .OR. ;
            InList( nKey, ::aConfigurableKeys ) .OR. nKey == K_F1 )
         IF NextKey() == 0 .AND. ! InList( nKey, ::aConfigurableKeys ) .AND. nKey != K_F1
            nUdfReturn := ::CallUdf( ME_IDLE )
         ELSEIF ! InList( nKey, ::aConfigurableKeys )
            nUdfReturn := ::CallUdf( iif( ::lChanged, ME_UNKEYX, ME_UNKEY ) )
         ELSE
            nUdfReturn := ::CallUdf( ME_UNKEY )
         ENDIF
         ::HandleUdf( nKey, nUdfReturn, ::bKeyBlock == NIL )
      ENDIF
   ENDDO

   RETURN Self

/* A key HBEditor does not know goes to the user function. */
METHOD KeyboardHook( nKey ) CLASS TMemoEditor

   LOCAL nUdfReturn

   IF ::ExistUdf()
      nUdfReturn := ::CallUdf( iif( ::lChanged, ME_UNKEYX, ME_UNKEY ) )
      ::HandleUdf( nKey, nUdfReturn, .F. )
   ENDIF

   RETURN Self

/* Does what the user function asked for. */
METHOD HandleUdf( nKey, nUdfReturn, lEdited ) CLASS TMemoEditor

   nUdfReturn := iif( ValType( nUdfReturn ) == "N", nUdfReturn, ME_DEFAULT )
   lEdited := ( ValType( lEdited ) == "L" .AND. lEdited )

   DO CASE
   CASE nUdfReturn == ME_DEFAULT
      IF ! lEdited .AND. ( IsAscii( nKey ) .OR. nKey == K_ALT_W .OR. nKey == K_CTRL_W .OR. ;
            nKey == K_ESC .OR. nKey == K_INS .OR. InList( nKey, ::aMouseKeys ) )
         ::Super:Edit( nKey )
      ENDIF
   CASE nUdfReturn == ME_IGNORE
      ::DisplayInsert( ::lInsert() )
   CASE nUdfReturn == ME_DATA
      IF ! lEdited .AND. ( IsAscii( nKey ) .OR. nKey == K_ESC .OR. nKey == K_INS )
         ::Super:Edit( nKey )
      ENDIF
   CASE nUdfReturn == ME_TOGGLEWRAP
      ::lWordWrap := ! ::lWordWrap
   CASE nUdfReturn == ME_TOGGLESCROLL
      ::lVerticalScroll := ! ::lVerticalScroll
   CASE nUdfReturn == ME_WORDRIGHT
      ::WordRight()
   CASE nUdfReturn == ME_BOTTOMRIGHT
      ::Bottom()
      ::End()
   CASE nUdfReturn == ME_PASTE
      /* no clipboard */
   OTHERWISE
      /* 1 to 31: the action of that key */
      IF ! lEdited .AND. nUdfReturn >= 1 .AND. nUdfReturn <= 31
         ::Super:Edit( nUdfReturn )
      ENDIF
   ENDCASE

   RETURN Self

/* Calls the user function with the mode, line, column and the editor. */
METHOD CallUdf( nMode ) CLASS TMemoEditor

   LOCAL nCurRow := ::Row(), nCurCol := ::Col(), xResult, cFunc

   IF ::ExistUdf()
      cFunc := ::xUserFunction
      xResult := &cFunc( nMode, ::nRow, ::nCol - 1, Self )
      ::SetPos( nCurRow, nCurCol )
   ENDIF

   RETURN xResult

/* MemoEdit( [cString], [nTop], [nLeft], [nBottom], [nRight], [lEditMode],
             [cUserFunction], [nLineLength], [nTabSize], [nTextBuffRow],
             [nTextBuffColumn], [nWindowRow], [nWindowColumn] ) */
FUNCTION MemoEdit( cString, nTop, nLeft, nBottom, nRight, lEditMode, xUDF, ;
                   nLineLength, nTabSize, nTextBuffRow, nTextBuffColumn, ;
                   nWindowRow, nWindowColumn )

   LOCAL oEd

   cString := iif( cString == NIL, "", cString )
   nTop := iif( nTop == NIL, 0, nTop )
   nLeft := iif( nLeft == NIL, 0, nLeft )
   nBottom := iif( nBottom == NIL, MaxRow(), nBottom )
   nRight := iif( nRight == NIL, MaxCol(), nRight )
   lEditMode := iif( lEditMode == NIL, .T., lEditMode )
   /* Clipper 5.2e inserts 3 spaces for Tab. */
   nTabSize := iif( nTabSize == NIL, 3, nTabSize )
   nTextBuffRow := iif( nTextBuffRow == NIL, 1, nTextBuffRow )
   nTextBuffColumn := iif( nTextBuffColumn == NIL, 0, nTextBuffColumn )
   nWindowRow := iif( nWindowRow == NIL, 0, nWindowRow )
   nWindowColumn := iif( nWindowColumn == NIL, nTextBuffColumn, nWindowColumn )

   ArgCheck( ValType( cString ) $ "CM", "<cString>" )
   ArgCheck( ValType( nTop ) == "N", "<nTop>" )
   ArgCheck( ValType( nLeft ) == "N", "<nLeft>" )
   ArgCheck( ValType( nRight ) == "N", "<nRight>" )
   ArgCheck( ValType( nBottom ) == "N", "<nBottom>" )
   ArgCheck( ValType( lEditMode ) == "L", "<lEditMode>" )
   ArgCheck( xUDF == NIL .OR. ValType( xUDF ) $ "CL", "<cUserFunction>" )
   ArgCheck( nLineLength == NIL .OR. ValType( nLineLength ) == "N", "<nLineLength>" )
   ArgCheck( ValType( nTabSize ) == "N", "<nTabSize>" )
   ArgCheck( ValType( nTextBuffRow ) == "N", "<nTextBuffRow>" )
   ArgCheck( ValType( nTextBuffColumn ) == "N", "<nTextBuffColumn>" )
   ArgCheck( ValType( nWindowRow ) == "N", "<nWindowRow>" )
   ArgCheck( ValType( nWindowColumn ) == "N", "<nWindowColumn>" )
   IF nTop > nBottom .OR. nLeft > nRight
      Throw( ErrorNew( "BASE", 0, 1127, "<nTop,nLeft,nRight,nBottom> Argument error", ProcName() ) )
   ENDIF
   IF ValType( xUDF ) == "C" .AND. Empty( xUDF )
      xUDF := NIL
   ENDIF

   /* Clipper turns tabs into spaces. */
   oEd := TMemoEditor():New( StrTran( cString, Chr( K_TAB ), Space( nTabSize ) ), ;
                             nTop, nLeft, nBottom, nRight, lEditMode, nLineLength, nTabSize, ;
                             nTextBuffRow, nTextBuffColumn, nWindowRow, nWindowColumn )
   oEd:ProcName := ProcName( 1 )
   oEd:ProcLine := ProcLine( 1 )
   oEd:MemoInit( xUDF )
   oEd:RefreshWindow()

   /* A logical user function only shows the text. */
   IF ValType( xUDF ) != "L"
      oEd:Edit()
      IF oEd:lSaved
         cString := oEd:GetText( .T. )
      ENDIF
   ELSE
      SetPos( Min( nBottom, MaxRow() ), 0 )
   ENDIF

   RETURN cString

STATIC PROCEDURE ArgCheck( lOk, cName )

   IF ! lOk
      Throw( ErrorNew( "BASE", 0, 1127, cName + " Argument type error", "MEMOEDIT" ) )
   ENDIF

   RETURN
