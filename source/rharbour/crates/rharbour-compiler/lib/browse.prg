/*
 * browse.prg – Browse() of the rHarbour library.
 *
 * Written for rHarbour; it behaves as Browse() of xHarbour
 * (source/rtl/browse.prg): a frame with a status line, all fields of the
 * current work area, Enter or a character key edits the current cell
 * with a GET, Del deletes or recalls the record, Down on the last record
 * appends a new one and Ins switches the insert mode. A memo field is
 * edited with MemoEdit() in a framed window and saved with Ctrl+W.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/browse.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 Antonio Linares <alinares@fivetech.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "dbinfo.ch"

// State shared with the skip block and the GET.
#define BR_EMPTY    1
#define BR_BOTTOM   2
#define BR_APPEND   3

FUNCTION Browse( nTop, nLeft, nBottom, nRight )

   LOCAL aState, oBrw, cScreen, nCursor, nCol, cField
   LOCAL nKey := 0, lExit := .F., lRefresh := .F., lPending
   LOCAL lShared, lReadOnly, bAction

   IF ! Used()
      RETURN .F.
   ENDIF

   lShared   := dbInfo( DBI_SHARED )
   lReadOnly := dbInfo( DBI_ISREADONLY )
   aState    := { BR_IsEmpty(), BR_IsBottom(), .F. }

   IF PCount() < 4
      nTop    := 1
      nLeft   := 0
      nBottom := MaxRow()
      nRight  := MaxCol()
   ENDIF

   nCursor := SetCursor( SC_NONE )
   cScreen := SaveScreen( nTop, nLeft, nBottom, nRight )

   DispBegin()
   DispBox( nTop, nLeft, nBottom, nRight )
   DispOutAt( nTop + 3, nLeft, Chr( 198 ) )
   DispOutAt( nTop + 3, nRight, Chr( 181 ) )
   DispOutAt( nTop + 1, nLeft + 1, Space( nRight - nLeft - 1 ) )

   oBrw := TBrowseDB( nTop + 2, nLeft + 1, nBottom - 1, nRight - 1 )
   oBrw:HeadSep := " " + Chr( 205 )
   oBrw:SkipBlock := {| n | BR_Skip( n, aState ) }
   FOR nCol := 1 TO FCount()
      cField := FieldName( nCol )
      IF HB_IsMemo( FieldGet( nCol ) )
         oBrw:AddColumn( TBColumnNew( cField, {|| " <Memo> " } ) )
      ELSE
         oBrw:AddColumn( TBColumnNew( cField, FieldBlock( cField ) ) )
      ENDIF
   NEXT

   IF Eof()
      dbGoTop()
   ENDIF
   oBrw:ForceStable()
   DispEnd()

   // An empty table starts in append mode.
   lPending := aState[ BR_EMPTY ]
   IF lPending
      nKey := K_DOWN
   ENDIF

   DO WHILE ! lExit
      IF lPending
         lPending := .F.
      ELSE
         oBrw:Stabilize()
         BR_Status( oBrw, aState )
         oBrw:ForceStable()
         IF Eof()
            // The new record: the whole row shows the selected colour.
            BR_CursorOn()
            oBrw:ColorRect( { oBrw:RowPos, 1, oBrw:RowPos, oBrw:ColCount }, { 2, 1 } )
         ELSE
            SetCursor( SC_NONE )
         ENDIF
         nKey := Inkey( 0 )
         IF ( bAction := SetKey( nKey ) ) != NIL
            Eval( bAction, ProcName( 1 ), ProcLine( 1 ), "" )
            LOOP
         ENDIF
      ENDIF

      aState[ BR_BOTTOM ] := BR_IsBottom()
      aState[ BR_EMPTY ]  := BR_IsEmpty()

      DO CASE
      CASE nKey == K_DOWN .OR. nKey == K_PGDN
         IF ! Eof()
            aState[ BR_APPEND ] := aState[ BR_BOTTOM ] .OR. aState[ BR_EMPTY ]
            IF aState[ BR_APPEND ] .AND. lReadOnly
               Tone( 261.70, 0.1 )
            ELSEIF aState[ BR_APPEND ] .OR. nKey == K_DOWN
               oBrw:Down()
            ELSE
               oBrw:PageDown()
            ENDIF
         ENDIF
      CASE nKey == K_UP
         IF Eof()
            oBrw:RefreshCurrent()
            lRefresh := .T.
         ENDIF
         oBrw:Up()
      CASE nKey == K_PGUP .OR. nKey == K_CTRL_PGUP
         IF Eof()
            oBrw:RefreshCurrent()
            oBrw:Up()
            lRefresh := .T.
         ELSEIF nKey == K_PGUP
            oBrw:PageUp()
         ELSE
            oBrw:GoTop()
         ENDIF
      CASE nKey == K_CTRL_PGDN
         IF Eof()
            lRefresh := .T.
         ENDIF
         oBrw:GoBottom()
      CASE nKey == K_ESC
         lExit := .T.
      CASE nKey == K_END
         oBrw:End()
      CASE nKey == K_HOME
         oBrw:Home()
      CASE nKey == K_LEFT
         oBrw:Left()
      CASE nKey == K_RIGHT
         oBrw:Right()
      CASE nKey == K_CTRL_LEFT
         oBrw:PanLeft()
      CASE nKey == K_CTRL_RIGHT
         oBrw:PanRight()
      CASE nKey == K_CTRL_HOME
         oBrw:PanHome()
      CASE nKey == K_CTRL_END
         oBrw:PanEnd()
      CASE nKey == K_INS
         BR_ToggleInsert()
      CASE nKey == K_DEL
         IF lReadOnly
            Tone( 261.70, 0.1 )
         ELSEIF ! Eof() .AND. iif( lShared, RLock(), .T. )
            IF Deleted()
               dbRecall()
            ELSE
               dbDelete()
            ENDIF
            IF lShared
               dbUnlock()
            ENDIF
            lRefresh := .T.
         ENDIF
      CASE nKey == K_ENTER
         IF lReadOnly
            Tone( 261.70, 0.1 )
         ELSE
            nKey := BR_Edit( oBrw, lShared, aState )
            lRefresh := .T.
            lPending := nKey != 0
         ENDIF
      OTHERWISE
         // Any other key starts editing with that key.
         IF lReadOnly
            Tone( 261.70, 0.1 )
         ELSE
            KEYBOARD Chr( K_ENTER ) + Chr( nKey )
         ENDIF
      ENDCASE

      IF lRefresh
         aState[ BR_APPEND ] := .F.
         BR_Refresh( oBrw, .T. )
         lRefresh := .F.
         SetCursor( SC_NONE )
      ENDIF
   ENDDO

   RestScreen( nTop, nLeft, nBottom, nRight, cScreen )
   SetCursor( nCursor )

   RETURN .T.

// Status line above the browse: deleted mark, record number or <new>.
STATIC PROCEDURE BR_Status( oBrw, aState )

   LOCAL nRow := oBrw:nTop - 1, nRight := oBrw:nRight

   DispBegin()
   DispOutAt( nRow, nRight - 27, "Record " )
   IF aState[ BR_EMPTY ]
      DispOutAt( nRow, nRight - 20, "<none>               " )
   ELSEIF Eof()
      DispOutAt( nRow, nRight - 40, Space( 9 ) )
      DispOutAt( nRow, nRight - 20, Space( 16 ) + "<new>" )
   ELSE
      DispOutAt( nRow, nRight - 40, iif( Deleted(), "<Deleted>", Space( 9 ) ) )
      DispOutAt( nRow, nRight - 20, ;
         PadR( LTrim( Str( RecNo() ) ) + "/" + LTrim( Str( LastRec() ) ), 16 ) + ;
         iif( oBrw:HitTop, "<bof>", Space( 5 ) ) )
   ENDIF
   DispEnd()

   RETURN

// Edits the current cell; returns the key to handle next (0 = none).
STATIC FUNCTION BR_Edit( oBrw, lShared, aState )

   LOCAL lScore, lExitSet, bIns, nCursor, cKeyExpr, xKeyOld, cForExpr
   LOCAL oCol, xData, cPicture, oGet, lSave, lMemo, lOk, lMoved := .F., nNext

   oBrw:HitTop := .F.
   oBrw:HitBottom := .F.
   BR_Status( oBrw, aState )
   oBrw:ForceStable()

   lScore   := Set( _SET_SCOREBOARD, .F. )
   lExitSet := Set( _SET_EXIT, .T. )
   bIns     := SetKey( K_INS, {|| BR_ToggleInsert() } )
   nCursor  := BR_CursorOn()

   cKeyExpr := IndexKey( 0 )
   IF ! Empty( cKeyExpr )
      xKeyOld := &cKeyExpr
   ENDIF

   oCol := oBrw:GetColumn( oBrw:ColPos )
   lMemo := HB_IsMemo( FieldGet( FieldPos( oCol:Heading ) ) )
   IF lMemo
      xData := BR_EditMemo( oBrw, oCol )
      lSave := ( LastKey() == K_CTRL_W )
      oBrw:RefreshAll()
   ELSE
      xData := Eval( oCol:Block )
      IF HB_IsString( xData ) .AND. Len( xData ) > oBrw:nRight - oBrw:nLeft - 2
         cPicture := "@S" + LTrim( Str( oBrw:nRight - oBrw:nLeft - 2 ) )
      ENDIF
      oGet := GetNew( Row(), Col(), ;
         {| x | iif( PCount() == 0, xData, xData := x ) }, ;
         "mGetVar", cPicture, oBrw:ColorSpec )
      lSave := ReadModal( { oGet } )
   ENDIF

   IF lSave
      IF Eof()
         dbAppend()
         lOk := ! NetErr()
         aState[ BR_APPEND ] := .F.
      ELSE
         lOk := iif( lShared, RLock(), .T. )
      ENDIF
      IF lOk
         IF lMemo
            FieldPut( FieldPos( oCol:Heading ), xData )
         ELSE
            Eval( oCol:Block, xData )
         ENDIF
         IF ! Eof() .AND. ! Empty( cForExpr := OrdFor( IndexOrd() ) ) .AND. ;
            ! &cForExpr
            dbGoTop()
         ENDIF
         // A changed key moves the record in the index.
         IF ! Eof() .AND. ! Empty( cKeyExpr ) .AND. xKeyOld != &cKeyExpr
            lMoved := .T.
         ENDIF
         IF lShared
            dbUnlock()
         ENDIF
      ENDIF
   ENDIF

   IF lMoved
      BR_Refresh( oBrw, .F. )
      nNext := 0
   ELSE
      oBrw:RefreshCurrent()
      nNext := BR_NextKey( Eof(), oBrw, aState )
   ENDIF

   SetCursor( nCursor )
   Set( _SET_SCOREBOARD, lScore )
   Set( _SET_EXIT, lExitSet )
   SetKey( K_INS, bIns )

   RETURN nNext

// Edits a memo field in a framed window inside the browse (at least 10
// rows and columns, else a window of nearly the whole screen).
STATIC FUNCTION BR_EditMemo( oBrw, oCol )

   LOCAL nTop := oBrw:nTop + 5, nLeft := oBrw:nLeft + 10
   LOCAL nBottom := oBrw:nBottom - 5, nRight := oBrw:nRight - 10
   LOCAL cScreen, cColor, xData

   IF nBottom - nTop <= 10
      nTop := 5
      nBottom := MaxRow() - 5
   ENDIF
   IF nRight - nLeft <= 10
      nLeft := 10
      nRight := MaxCol() - 10
   ENDIF
   xData := FieldGet( FieldPos( oCol:Heading ) )
   cScreen := SaveScreen( nTop, nLeft, nBottom, nRight )
   cColor := SetColor( SubStr( oBrw:ColorSpec, At( ",", oBrw:ColorSpec ) + 1 ) )
   DispBegin()
   Scroll( nTop, nLeft, nBottom, nRight )
   DispBox( nTop, nLeft, nBottom, nRight )
   DispOutAt( nTop, nLeft + 1, PadC( "[ " + oCol:Heading + " ]", nRight - nLeft - 2, Chr( 196 ) ) )
   DispEnd()
   xData := MemoEdit( xData, nTop + 1, nLeft + 1, nBottom - 1, nRight - 1, .T. )
   SetColor( cColor )
   RestScreen( nTop, nLeft, nBottom, nRight, cScreen )

   RETURN xData

// The key that follows the edit: PgUp/PgDn move one row, Enter or a
// character moves to the next cell (to the next row after the last
// column: an xHarbour extension).
STATIC FUNCTION BR_NextKey( lEof, oBrw, aState )

   LOCAL nKey := LastKey()

   DO CASE
   CASE nKey == K_PGDN
      RETURN iif( lEof, 0, K_DOWN )
   CASE nKey == K_PGUP
      RETURN iif( lEof, 0, K_UP )
   CASE nKey == K_ENTER .OR. ( nKey >= K_SPACE .AND. nKey <= 255 )
      IF oBrw:ColPos < oBrw:ColCount
         RETURN K_RIGHT
      ELSEIF ! aState[ BR_BOTTOM ] .AND. ! aState[ BR_EMPTY ]
         oBrw:PanHome()
         RETURN K_DOWN
      ENDIF
      RETURN 0
   CASE nKey == K_UP .OR. nKey == K_DOWN
      RETURN nKey
   ENDCASE

   RETURN 0

STATIC PROCEDURE BR_Refresh( oBrw, lAll )

   LOCAL nRec := RecNo()

   IF lAll
      oBrw:RefreshAll()
   ENDIF
   IF ! oBrw:Stable
      oBrw:ForceStable()
   ENDIF
   IF Eof()
      DO WHILE RecNo() != nRec .AND. ! Bof()
         oBrw:Up()
         oBrw:ForceStable()
      ENDDO
   ENDIF

   RETURN

// Skip block that goes one record past the end in append mode.
STATIC FUNCTION BR_Skip( nSkip, aState )

   LOCAL nDone := 0

   IF aState[ BR_EMPTY ]
      RETURN 0
   ENDIF
   IF nSkip == 0
      dbSkip( 0 )
   ELSEIF nSkip > 0
      IF ! Eof()
         DO WHILE nDone < nSkip
            dbSkip()
            IF Eof()
               IF aState[ BR_APPEND ]
                  nDone++
               ELSE
                  dbSkip( -1 )
               ENDIF
               EXIT
            ENDIF
            nDone++
         ENDDO
      ENDIF
   ELSE
      DO WHILE nDone > nSkip
         dbSkip( -1 )
         IF Bof()
            EXIT
         ENDIF
         nDone--
      ENDDO
   ENDIF

   RETURN nDone

STATIC FUNCTION BR_IsBottom()

   LOCAL nRec, lBottom := Eof()

   IF ! lBottom
      nRec := RecNo()
      dbSkip()
      lBottom := Eof()
      dbGoto( nRec )
   ENDIF

   RETURN lBottom

STATIC FUNCTION BR_IsEmpty()

   IF IndexOrd() == 0
      RETURN LastRec() == 0
   ENDIF

   RETURN Bof() .AND. Eof()

STATIC FUNCTION BR_CursorOn()

   RETURN SetCursor( iif( ReadInsert(), SC_INSERT, SC_NORMAL ) )

STATIC PROCEDURE BR_ToggleInsert()

   SetCursor( iif( ReadInsert( ! ReadInsert() ), SC_NORMAL, SC_INSERT ) )

   RETURN
