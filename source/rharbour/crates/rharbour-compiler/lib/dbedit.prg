/*
 * dbedit.prg – DbEdit() of the rHarbour library.
 *
 * Written for rHarbour; it behaves as DbEdit() of xHarbour
 * (source/rtl/dbedit.prg with HB_COMPAT_C53 and HB_EXTENSION):
 *  - the user function may be a name or a block and gets a third
 *    argument, the TBrowse object; it is called once with DE_INIT
 *    before the first key and with DE_EXCEPT for every key
 *  - a column may be a block or { xColumn, bColorBlock }
 *  - Ctrl+Up and Ctrl+Down move the current column
 *  - pre and post blocks (arguments 13 and 14) go to the columns
 *  - the user function may return DE_APPEND (append mode of Clipper)
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/dbedit.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2003 Mauricio Abre <maurifull@datafull.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "dbedit.ch"
#include "inkey.ch"
#include "setcurs.ch"
#include "tbrowse.ch"

// Append mode: an undocumented value of Clipper, not in dbedit.ch.
#define DE_APPEND       3

FUNCTION DbEdit( nTop, nLeft, nBottom, nRight, axColumns, xUserFunc, ;
                 xPictures, xHeaders, xHeadSep, xColSep, xFootSep, ;
                 xFootings, xPreBlock, xPostBlock )

   LOCAL oBrw, nCursor, bUser, nRet, nKey, lExcept, lAppend
   LOCAL nCount, nCol

   IF ! Used()
      Throw( ErrorNew( "DBCMD", 0, 2001, ProcName(), "Workarea not in use" ) )
   ELSEIF Eof() .AND. LastRec() > 0
      dbGoBottom()
   ENDIF

   IF nTop == NIL
      nTop := 0
   ENDIF
   IF nLeft == NIL
      nLeft := 0
   ENDIF
   IF nRight == NIL
      nRight := MaxCol()
   ENDIF
   IF nBottom == NIL
      nBottom := MaxRow()
   ENDIF
   // Single lines: double line glyphs are missing in many code pages.
   IF xHeadSep == NIL
      xHeadSep := Chr( 196 ) + Chr( 194 ) + Chr( 196 )
   ENDIF
   IF xColSep == NIL
      xColSep := " " + Chr( 179 ) + " "
   ENDIF
   IF xFootings == NIL
      xFootings := ""
   ENDIF

   IF Empty( axColumns ) .OR. ! HB_IsArray( axColumns )
      nCount := FCount()
      axColumns := Array( nCount )
      FOR nCol := 1 TO nCount
         axColumns[ nCol ] := FieldName( nCol )
      NEXT
   ENDIF

   DE_CheckArg( nTop, "N", "<nTop>" )
   DE_CheckArg( nLeft, "N", "<nLeft>" )
   DE_CheckArg( nBottom, "N", "<nBottom>" )
   DE_CheckArg( nRight, "N", "<nRight>" )

   nTop    := Max( 0, nTop )
   nLeft   := Max( 0, nLeft )
   nBottom := Min( MaxRow(), nBottom )
   nRight  := Min( MaxCol(), nRight )

   DE_CheckArg( xUserFunc, "CBL", "<xUserFunc>" )
   IF ( HB_IsString( xUserFunc ) .AND. Empty( xUserFunc ) ) .OR. ;
      ( HB_IsLogical( xUserFunc ) .AND. xUserFunc )
      xUserFunc := NIL
   ENDIF
   DE_CheckArg( xPictures, "CA", "<acColumnSayPictures|cColumnSayPicture>" )
   DE_CheckArg( xHeaders, "CA", "<acColumnHeaders|cColumnHeader>" )
   DE_CheckArg( xHeadSep, "CA", "<acHeadingSeparators|cHeadingSeparator>" )
   DE_CheckArg( xColSep, "CA", "<acColumnSeparators|cColumnSeparator>" )
   DE_CheckArg( xFootSep, "CA", "<acFootingSeparators|cFootingSeparator>" )
   DE_CheckArg( xFootings, "CA", "<acColumnFootings|cColumnFooting>" )
   DE_CheckArg( xPreBlock, "B", "<bPreBlockBlock>" )
   DE_CheckArg( xPostBlock, "B", "<bPostBlockBlock>" )

   IF HB_IsBlock( xPreBlock )
      xPreBlock := AFill( Array( Len( axColumns ) ), xPreBlock )
   ENDIF
   IF HB_IsBlock( xPostBlock )
      xPostBlock := AFill( Array( Len( axColumns ) ), xPostBlock )
   ENDIF

   nCursor := SetCursor( SC_NONE )
   IF xFootSep == NIL .AND. ! Empty( xFootings )
      xFootSep := Chr( 196 ) + Chr( 193 ) + Chr( 196 )
   ENDIF

   DispBegin()

   oBrw := TBrowseDB( nTop, nLeft, nBottom, nRight )
   oBrw:Cargo := .F.                       // append mode
   oBrw:SkipBlock := {| n | DE_Skip( n, oBrw ) }
   IF HB_IsString( xHeadSep )
      oBrw:HeadSep := xHeadSep
   ENDIF
   IF HB_IsString( xFootSep )
      oBrw:FootSep := xFootSep
   ENDIF
   IF HB_IsString( xColSep )
      oBrw:ColSep := xColSep
   ENDIF
   oBrw:SetKey( K_CTRL_UP, {| o | DE_MoveCol( o, -1 ), TBR_CONTINUE } )
   oBrw:SetKey( K_CTRL_DOWN, {| o | DE_MoveCol( o, 1 ), TBR_CONTINUE } )

   nCount := Len( axColumns )
   FOR nCol := 1 TO nCount
      IF ! Empty( axColumns[ nCol ] )
         oBrw:AddColumn( DE_Column( axColumns[ nCol ], nCol, xPictures, ;
            xHeaders, xHeadSep, xColSep, xFootSep, xFootings, xPreBlock, ;
            xPostBlock ) )
      ENDIF
   NEXT

   DispEnd()

   IF nCount == 1
      oBrw:SetKey( K_LEFT, NIL )
      oBrw:SetKey( K_RIGHT, NIL )
   ENDIF

   IF Empty( xUserFunc )
      // Without a user function (or with .F.) Esc and Enter end the
      // browse.
      bUser := {|| iif( HB_IsNumeric( nKey ) .AND. ;
         Chr( LastKey() ) $ Chr( K_ESC ) + Chr( K_ENTER ), DE_ABORT, DE_CONT ) }
   ELSE
      IF HB_IsBlock( xUserFunc )
         bUser := xUserFunc
      ELSE
         bUser := &( "{| m, c, o | " + xUserFunc + "( m, c, o ) }" )
      ENDIF
      oBrw:SetKey( K_ESC, NIL )
   ENDIF

   nRet := DE_Call( bUser, DE_INIT, oBrw )
   oBrw:ForceStable()
   oBrw:DeHilite()
   IF HB_IsLogical( xUserFunc )
      nRet := DE_ABORT
   ENDIF

   nKey := 0
   lAppend := oBrw:Cargo
   lExcept := .F.

   DO WHILE nRet != DE_ABORT
      IF nRet == DE_CONT
         oBrw:RefreshCurrent()
      ELSEIF nRet == DE_REFRESH
         oBrw:RefreshAll()
         IF lAppend
            lAppend := .F.
            oBrw:Cargo := .F.
            oBrw:GoBottom()
         ENDIF
         nRet := DE_CONT
      ENDIF
      oBrw:ForceStable()

      IF nRet == DE_CONT
         IF lExcept
            lExcept := .F.
            IF LastKey() == K_ENTER
               oBrw:RefreshCurrent()
            ENDIF
         ELSEIF DE_IsEmpty()
            nRet := DE_Call( bUser, DE_EMPTY, oBrw )
         ELSEIF oBrw:HitTop
            oBrw:HitTop := .F.
            nRet := DE_Call( bUser, DE_HITTOP, oBrw )
         ELSEIF oBrw:HitBottom
            oBrw:HitBottom := .F.
            nRet := DE_Call( bUser, DE_HITBOTTOM, oBrw )
         ENDIF
         IF NextKey() == 0
            // The idle call cannot end the browse.
            DE_Call( bUser, DE_IDLE, oBrw )
            nRet := DE_CONT
         ENDIF
      ENDIF

      IF nRet == DE_ABORT
         EXIT
      ELSEIF nRet == DE_REFRESH
         LOOP
      ELSEIF nRet == DE_APPEND .AND. ! oBrw:Cargo
         oBrw:Cargo := .T.
         lAppend := .T.
         IF ! Eof() .OR. ! DE_IsEmpty()
            oBrw:Down()
         ENDIF
         oBrw:RefreshCurrent()
         oBrw:ForceStable()
         nRet := DE_CONT
      ENDIF

      oBrw:Hilite()
      nKey := iif( NextKey() == 0, Inkey( 0 ), Inkey() )
      IF nKey != 0
         nRet := DE_Call( bUser, DE_EXCEPT, oBrw )
         IF nRet == DE_ABORT
            EXIT
         ENDIF
         IF oBrw:ApplyKey( nKey ) == TBR_EXIT
            EXIT
         ENDIF
         IF HB_IsBlock( SetKey( nKey ) )
            Eval( SetKey( nKey ), ProcName( 1 ), ProcLine( 1 ), "" )
         ENDIF
         lExcept := ! DE_IsMoveKey( nKey )
      ENDIF
   ENDDO

   SetCursor( nCursor )
   SetPos( Row(), 0 )

   RETURN .T.

// Argument check of xHarbour: error 1127 with the description and the
// operation swapped.
STATIC PROCEDURE DE_CheckArg( xValue, cTypes, cName )

   IF xValue != NIL .AND. ! ValType( xValue ) $ cTypes
      Throw( ErrorNew( "BASE", 0, 1127, ;
         "Argument type error <" + ValType( xValue ) + ">", ;
         "DBEDIT " + cName ) )
   ENDIF

   RETURN

STATIC FUNCTION DE_Column( xColumn, nIndex, xPictures, xHeaders, xHeadSep, ;
                           xColSep, xFootSep, xFootings, xPreBlock, xPostBlock )

   LOCAL xData := iif( HB_IsArray( xColumn ), xColumn[ 1 ], xColumn )
   LOCAL bData, xHeading, oCol

   IF HB_IsBlock( xData )
      bData := xData
   ELSE
      bData := &( "{|| " + xData + " }" )
   ENDIF
   IF HB_IsMemo( Eval( bData ) )
      bData := {|| "  <Memo>  " }
   ENDIF

   xHeading := xColumn
   IF HB_IsString( xHeaders )
      xHeading := xHeaders
   ELSEIF HB_IsArray( xHeaders ) .AND. nIndex <= Len( xHeaders ) .AND. ;
          xHeaders[ nIndex ] != NIL
      xHeading := xHeaders[ nIndex ]
   ENDIF
   IF HB_IsBlock( xHeading )
      xHeading := "<block>"
   ENDIF

   oCol := TBColumnNew( xHeading, bData )
   IF HB_IsArray( xColumn )
      oCol:ColorBlock := xColumn[ 2 ]
   ENDIF
   IF HB_IsArray( xColSep )
      oCol:ColSep := xColSep[ nIndex ]
   ENDIF
   IF HB_IsArray( xHeadSep )
      oCol:HeadSep := xHeadSep[ nIndex ]
   ENDIF
   IF HB_IsArray( xFootSep )
      oCol:FootSep := xFootSep[ nIndex ]
   ENDIF
   IF HB_IsArray( xFootings )
      oCol:Footing := xFootings[ nIndex ]
   ELSEIF HB_IsString( xFootings )
      oCol:Footing := xFootings
   ENDIF
   IF HB_IsArray( xPictures ) .AND. nIndex <= Len( xPictures )
      oCol:Picture := xPictures[ nIndex ]
   ELSEIF HB_IsString( xPictures )
      oCol:Picture := xPictures
   ENDIF
   IF HB_IsArray( xPreBlock )
      oCol:PreBlock := DE_LogicBlock( xPreBlock[ nIndex ] )
   ENDIF
   IF HB_IsArray( xPostBlock )
      oCol:PostBlock := DE_LogicBlock( xPostBlock[ nIndex ] )
   ENDIF

   RETURN oCol

STATIC FUNCTION DE_LogicBlock( xValue )

   IF HB_IsLogical( xValue )
      RETURN iif( xValue, {|| .T. }, {|| .F. } )
   ENDIF

   RETURN xValue

// Calls the user function and keeps the browse in step with what it did
// to the work area.
STATIC FUNCTION DE_Call( bUser, nMode, oBrw )

   LOCAL nRet := DE_CONT, nKey, nRec, nLastRec, lDeleted

   IF nMode == DE_INIT
      // Keys typed ahead are handled before the DE_INIT call.
      nKey := NextKey()
      IF nKey == K_ENTER .OR. nKey == K_ESC
         Inkey()
         RETURN DE_ABORT
      ENDIF
      DO WHILE nKey != 0
         Inkey()
         oBrw:ApplyKey( nKey )
         nRet := DE_Result( Eval( bUser, DE_EXCEPT, oBrw:ColPos, oBrw ) )
         IF nRet == DE_ABORT
            EXIT
         ENDIF
         IF nRet == DE_REFRESH
            oBrw:RefreshAll()
            oBrw:ForceStable()
         ELSEIF nRet == DE_CONT
            oBrw:RefreshCurrent()
            oBrw:ForceStable()
         ENDIF
         nKey := NextKey()
      ENDDO
      IF nRet != DE_ABORT
         nRet := DE_Result( Eval( bUser, DE_INIT, oBrw:ColPos, oBrw ) )
      ENDIF
      RETURN nRet
   ENDIF

   IF nMode == DE_EXCEPT
      oBrw:DeHilite()
      oBrw:ColorRect( { oBrw:RowPos, oBrw:ColPos, oBrw:RowPos, oBrw:ColPos }, { 1, 2 } )
   ELSEIF nMode == DE_IDLE .OR. nMode == DE_EMPTY
      // Drops the keys typed ahead and clears LastKey().
      KEYBOARD Chr( 0 )
      Inkey()
   ENDIF

   lDeleted := Deleted()
   nRec     := RecNo()
   nLastRec := LastRec()

   nRet := DE_Result( Eval( bUser, nMode, oBrw:ColPos, oBrw ) )

   IF nRet == DE_ABORT .OR. nRet == DE_APPEND
      RETURN nRet
   ENDIF

   IF nLastRec != LastRec() .OR. Deleted() != lDeleted .OR. nRec != RecNo()
      IF LastRec() > nLastRec                     // appended
         nKey := NextKey()
         IF ( nKey != 0 .AND. ! DE_IsMoveKey( nKey ) ) .OR. ;
            OrdKeyNo() < oBrw:RowPos
            oBrw:GoTop()
         ENDIF
      ELSEIF LastRec() < nLastRec                 // packed
         oBrw:RowPos := 1
      ELSEIF Deleted() .AND. LastRec() != 0
         IF Set( _SET_DELETED )
            DO WHILE ! Eof() .AND. Deleted()
               dbSkip()
            ENDDO
         ELSE
            DE_SyncRow( oBrw )
         ENDIF
      ELSEIF nRec != RecNo()                      // moved
         DE_SyncRow( oBrw )
      ENDIF
      IF Eof() .AND. LastRec() > 0
         dbGoBottom()
      ENDIF
      nRet := DE_REFRESH
   ENDIF

   RETURN nRet

STATIC FUNCTION DE_Result( xRet )

   IF ! HB_IsNumeric( xRet ) .OR. xRet < DE_ABORT .OR. xRet > DE_APPEND
      RETURN DE_CONT
   ENDIF

   RETURN xRet

// Skip block that goes one record past the end in append mode.
STATIC FUNCTION DE_Skip( nSkip, oBrw )

   LOCAL nDone := 0

   IF nSkip == 0 .OR. LastRec() == 0
      dbSkip( 0 )
   ELSEIF nSkip > 0
      IF ! Eof()
         DO WHILE nDone < nSkip
            dbSkip( 1 )
            nDone++
            IF Eof() .AND. ! oBrw:Cargo
               dbSkip( -1 )
               nDone--
               EXIT
            ENDIF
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

STATIC PROCEDURE DE_MoveCol( oBrw, nStep )

   LOCAL nPos := oBrw:ColPos, nOther := nPos + nStep, oCol

   IF nOther >= 1 .AND. nOther <= oBrw:ColCount
      oCol := oBrw:GetColumn( nPos )
      oBrw:SetColumn( nPos, oBrw:GetColumn( nOther ) )
      oBrw:SetColumn( nOther, oCol )
      oBrw:ColPos := nOther
      oBrw:Invalidate()
   ENDIF

   RETURN

STATIC FUNCTION DE_IsEmpty()

   IF LastRec() == 0
      RETURN .T.
   ELSEIF ! Empty( dbFilter() )
      RETURN Eof() .OR. RecNo() > LastRec()
   ELSEIF IndexOrd() == 0
      RETURN ( Eof() .OR. RecNo() > LastRec() ) .AND. Bof()
   ENDIF

   RETURN OrdKeyNo() == 0

STATIC FUNCTION DE_IsMoveKey( nKey )

   RETURN AScan( { K_LEFT, K_RIGHT, K_CTRL_LEFT, K_CTRL_RIGHT, K_UP, K_DOWN, ;
                   K_HOME, K_END, K_CTRL_HOME, K_CTRL_END, K_PGUP, K_PGDN, ;
                   K_CTRL_PGUP, K_CTRL_PGDN }, nKey ) != 0

// Puts the cursor row on the row of the current record after the user
// function moved the record pointer.
STATIC PROCEDURE DE_SyncRow( oBrw )

   LOCAL nRec := RecNo(), nKeyNo, nDeleted := 0, lDeleted

   IF IndexOrd() == 0
      IF nRec < oBrw:RowCount
         oBrw:RowPos := nRec
      ENDIF
      RETURN
   ENDIF

   nKeyNo := OrdKeyNo()
   dbSkip( -1 )
   IF Bof()
      oBrw:RowPos := 1
      RETURN
   ENDIF
   lDeleted := Set( _SET_DELETED, .F. )
   IF lDeleted
      dbGoTop()
      DO WHILE ! Eof() .AND. RecNo() != nRec
         IF Deleted()
            nDeleted++
         ENDIF
         dbSkip()
      ENDDO
   ENDIF
   dbGoto( nRec )
   oBrw:RowPos := nKeyNo - nDeleted
   Set( _SET_DELETED, lDeleted )

   RETURN
