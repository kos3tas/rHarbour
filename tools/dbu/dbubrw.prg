/*
 * dbubrw.prg - the DBU table manager: the browser of a table, editing of
 * cells, the record card, searching and filters.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "memoedit.ch"
#include "dbinfo.ch"
#include "dbstruct.ch"
#include "tbrowse.ch"
#include "common.ch"
#include "dbu.ch"

/* The widest column of the browser. */
#define MAX_WIDTH    30

/* EditMemo() and its user function: .T. when the text is to be saved. */
STATIC s_lSaved := .F.

/* ------------------------------------------------------------------ */
/* Browser                                                             */
/* ------------------------------------------------------------------ */

/* Shows a table until a key that is a command; returns the key.
   bStable: called when the browser is up to date and no key waits, .T. from
   it draws the current row again. lPainted: the browser is on the screen. */
FUNCTION BrowseTable( hTab, bStable, lPainted )

   LOCAL oBrw, nKey, nField, nRow, nCol

   WSelect( 0 )
   dbSelectArea( hTab[ "alias" ] )
   IF hTab[ "brw" ] == NIL .OR. ! lPainted == .T.
      oBrw := PreparePane( hTab )
   ELSE
      oBrw := hTab[ "brw" ]
      oBrw:refreshCurrent()
   ENDIF

   DO WHILE .T.
      IF ! oBrw:stable
         oBrw:forceStable()
      ENDIF
      InfoLine( hTab, .T. )
      hTab[ "col" ] := oBrw:colPos
      Status( "F1 keys  F2 find  F4 order  F5 card  F6 filter  F7 structure  F10 menu" )
      IF bStable != NIL .AND. NextKey( INKEY_KEYBOARD ) == 0
         nRow := Row()
         nCol := Col()
         IF Eval( bStable )
            oBrw:refreshCurrent():forceStable()
         ELSE
            SetPos( nRow, nCol )
         ENDIF
      ENDIF
      nKey := WaitKey()
      nField := CurrentField( hTab )
      DO CASE
      CASE nKey == K_ENTER .AND. nField == 0
         RETURN K_F5
      CASE nKey == K_ENTER
         EditCell( hTab, oBrw, nField, 0 )
      CASE nKey > 32 .AND. nKey < 256 .AND. nKey != K_DEL .AND. nField > 0
         EditCell( hTab, oBrw, nField, nKey )
      CASE ( nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK ) .AND. ! OnPane( hTab )
         RETURN nKey
      CASE nKey == K_LDBLCLK .AND. OnCurrentCell( oBrw )
         IF nField == 0
            RETURN K_F5
         ENDIF
         EditCell( hTab, oBrw, nField, 0 )
      CASE oBrw:applyKey( nKey ) == TBR_EXCEPTION
         RETURN nKey
      ENDCASE
   ENDDO

   RETURN 0

/* The part of the screen for a table: { top, left, bottom, right }, its
   first line shows the name of the table. */
FUNCTION TablePane( hTab )

   RETURN iif( hTab[ "pane" ] == NIL, { 1, 0, MaxRow() - 1, MaxCol() }, hTab[ "pane" ] )

STATIC FUNCTION WholeScreen( aPane )

   RETURN aPane[ 1 ] == 1 .AND. aPane[ 2 ] == 0 .AND. aPane[ 3 ] == MaxRow() - 1 .AND. aPane[ 4 ] == MaxCol()

/* .T. when the mouse is on the rows of the browser. */
STATIC FUNCTION OnPane( hTab )

   LOCAL aPane := TablePane( hTab )

   RETURN MRow() > aPane[ 1 ] .AND. MRow() <= aPane[ 3 ] .AND. MCol() >= aPane[ 2 ] .AND. MCol() <= aPane[ 4 ]

/* The number of the field in the current column, 0 when it has none (the
   record number, a calculated column). */
FUNCTION CurrentField( hTab )

   LOCAL nCol := hTab[ "col" ] - 1

   IF nCol < 1
      RETURN 0
   ELSEIF hTab[ "columns" ] == NIL
      RETURN iif( nCol > FCount(), 0, nCol )
   ENDIF

   RETURN iif( nCol > Len( hTab[ "columns" ] ), 0, FieldPos( hTab[ "columns" ][ nCol ][ "expr" ] ) )

/* The browser of the current area, ready to draw all of its rows. */
STATIC FUNCTION PreparePane( hTab )

   LOCAL oBrw := hTab[ "brw" ], aPane := TablePane( hTab )

   IF oBrw == NIL
      oBrw := hTab[ "brw" ] := NewBrowser( hTab )
      oBrw:colPos := Max( 1, Min( hTab[ "col" ], oBrw:colCount ) )
      SetColor( CLR_DESK )
      Scroll( aPane[ 1 ], aPane[ 2 ], aPane[ 3 ], aPane[ 4 ] )
   ENDIF
   FillScreen( oBrw )

   RETURN oBrw:refreshAll()

/* Draws a table that is not the current one. */
PROCEDURE ShowPane( hTab )

   LOCAL oBrw, aPane := TablePane( hTab ), nRow

   dbSelectArea( hTab[ "alias" ] )
   IF Eof()
      /* A relation found nothing: the browser would show other records. */
      SetColor( CLR_DESK )
      Scroll( aPane[ 1 ], aPane[ 2 ], aPane[ 3 ], aPane[ 4 ] )
      hTab[ "brw" ] := NIL
   ELSE
      oBrw := PreparePane( hTab )
      oBrw:forceStable()
      nRow := Row()
      oBrw:deHilite()
      ColorWin( nRow, aPane[ 2 ], nRow, aPane[ 4 ], "W+/BG" )
   ENDIF
   InfoLine( hTab, .F. )

   RETURN

/* The current table stops being current; its browser stays drawn. */
PROCEDURE LeavePane( hTab )

   LOCAL aPane := TablePane( hTab ), nRow

   dbSelectArea( hTab[ "alias" ] )
   hTab[ "brw" ]:forceStable()
   nRow := Row()
   hTab[ "brw" ]:deHilite()
   IF ! Eof()
      ColorWin( nRow, aPane[ 2 ], nRow, aPane[ 4 ], "W+/BG" )
   ENDIF
   InfoLine( hTab, .F. )

   RETURN

/* After a jump, moves the current row so that the records around it fill
   the screen. */
STATIC PROCEDURE FillScreen( oBrw )

   LOCAL nRec := RecNo(), nRows := oBrw:rowCount, nAfter := 0, nBefore := 0

   IF Eof()
      dbGoBottom()
      IF Eof()
         RETURN
      ENDIF
      nRec := RecNo()
   ENDIF
   DO WHILE nAfter < nRows - 1
      dbSkip()
      IF Eof()
         EXIT
      ENDIF
      nAfter++
   ENDDO
   dbGoto( nRec )
   DO WHILE nBefore < nRows - 1
      dbSkip( -1 )
      IF Bof()
         EXIT
      ENDIF
      nBefore++
   ENDDO
   dbGoto( nRec )
   /* At least as low as the records after it leave rows free, but not
      lower than the records before it can fill. */
   oBrw:rowPos := Min( Max( oBrw:rowPos, nRows - nAfter ), nBefore + 1 )

   RETURN

STATIC FUNCTION OnCurrentCell( oBrw )

   LOCAL nRow := oBrw:rowPos

   oBrw:applyKey( K_LBUTTONDOWN )
   oBrw:forceStable()

   RETURN oBrw:rowPos == nRow .OR. MRow() == Row()

STATIC FUNCTION NewBrowser( hTab )

   LOCAL aPane := TablePane( hTab ), oBrw, oCol, aField, nWidth, hCol, nField

   oBrw := TBrowseDB( aPane[ 1 ] + 1, aPane[ 2 ], aPane[ 3 ], aPane[ 4 ] )

   oBrw:colorSpec := CLR_BROWSE
   oBrw:headSep := Chr( 196 ) + Chr( 194 ) + Chr( 196 )
   oBrw:colSep := " " + Chr( 179 ) + " "

   nWidth := Max( 5, Len( LTrim( Str( LastRec() ) ) ) + 1 )
   oCol := TBColumnNew( "Number", {|| RecordMark( nWidth ) } )
   oCol:defColor := { 3, 2 }
   oCol:colorBlock := {|| iif( Deleted(), { 5, 2 }, { 3, 2 } ) }
   oBrw:addColumn( oCol )
   IF hTab[ "columns" ] == NIL
      FOR EACH aField IN dbStruct()
         oBrw:addColumn( FieldColumn( HB_EnumIndex(), aField ) )
      NEXT
   ELSE
      FOR EACH hCol IN hTab[ "columns" ]
         nField := FieldPos( hCol[ "expr" ] )
         oCol := iif( nField > 0, FieldColumn( nField, dbStruct()[ nField ] ), ExprColumn( hCol[ "expr" ], hCol[ "width" ] ) )
         IF ! hCol[ "head" ] == ""
            oCol:heading := hCol[ "head" ]
         ENDIF
         IF hCol[ "width" ] > 0
            oCol:width := hCol[ "width" ]
         ENDIF
         oBrw:addColumn( oCol )
      NEXT
   ENDIF
   oBrw:freeze := 1

   RETURN oBrw

/* The first column: the record number, "*" for a deleted record. */
STATIC FUNCTION RecordMark( nWidth )

   IF Eof()
      RETURN Space( nWidth + 1 )
   ENDIF

   RETURN iif( Deleted(), "*", " " ) + Str( RecNo(), nWidth )

STATIC FUNCTION FieldColumn( nField, aField )

   LOCAL oCol, bBlock, nLen := aField[ DBS_LEN ], cKind := DbuKind( aField[ DBS_TYPE ] )

   DO CASE
   CASE aField[ DBS_TYPE ] == "M"
      bBlock := {|| MemoStart( DbuText( FieldGet( nField ) ), 20 ) }
   CASE cKind == "T"
      bBlock := {|| PadR( DbuStamp( FieldGet( nField ) ), 23 ) }
   CASE cKind == "L"
      bBlock := {|| iif( Eof(), " ", iif( FieldGet( nField ), "T", "F" ) ) }
   CASE cKind == "C" .AND. nLen > MAX_WIDTH
      bBlock := {|| Left( FieldGet( nField ), MAX_WIDTH ) }
   OTHERWISE
      bBlock := {|| FieldGet( nField ) }
   ENDCASE
   oCol := TBColumnNew( aField[ DBS_NAME ], bBlock )
   oCol:colorBlock := {|| iif( Deleted(), { 5, 2 }, { 1, 2 } ) }

   RETURN oCol

/* A calculated column. What cannot be calculated shows as "?". */
STATIC FUNCTION ExprColumn( cExpr, nWidth )

   LOCAL bExpr, xValue, lRight := .F., oCol

   TRY
      bExpr := &( "{||" + cExpr + "}" )
      xValue := Eval( bExpr )
   CATCH
      bExpr := iif( bExpr == NIL, {|| "?" }, bExpr )
   END
   lRight := ( ValType( xValue ) == "N" )
   IF nWidth == 0
      nWidth := Min( MAX_WIDTH, Max( iif( lRight, 10, 5 ), Len( ExprText( bExpr ) ) ) )
   ENDIF
   oCol := TBColumnNew( cExpr, {|| iif( lRight, PadL( LTrim( ExprText( bExpr ) ), nWidth ), PadR( ExprText( bExpr ), nWidth ) ) } )
   oCol:colorBlock := {|| iif( Deleted(), { 5, 2 }, { 3, 2 } ) }

   RETURN oCol

STATIC FUNCTION ExprText( bExpr )

   LOCAL cText

   TRY
      cText := DbuText( Eval( bExpr ) )
   CATCH
      cText := "?"
   END

   RETURN StrTran( StrTran( cText, Chr( 13 ) ), Chr( 10 ), " " )

/* The first line of a memo as a preview. */
STATIC FUNCTION MemoStart( cMemo, nWidth )

   LOCAL cLine := Left( cMemo, nWidth + 1 )

   cLine := StrTran( StrTran( cLine, Chr( 13 ) ), Chr( 10 ), " " )

   RETURN PadR( iif( Len( cMemo ) > nWidth, Left( cLine, nWidth - 1 ) + Chr( 175 ), cLine ), nWidth )

/* The line above the browser: the table and how it is shown. */
STATIC PROCEDURE InfoLine( hTab, lActive )

   LOCAL cText := " " + hTab[ "alias" ] + "  " + hTab[ "page" ], cOrder := OrdSetFocus(), cRight
   LOCAL nRow := Row(), nCol := Col(), aPane := TablePane( hTab ), nWidth := aPane[ 4 ] - aPane[ 2 ] + 1

   IF ! Empty( cOrder )
      cText += "  order " + cOrder
   ENDIF
   IF dbInfo( DBI_ISREADONLY )
      cText += "  read-only"
   ENDIF
   IF ! Empty( hTab[ "filter" ] )
      cText += "  filter " + hTab[ "filter" ]
   ENDIF
   IF LastRec() == 0
      cRight := "  empty table "
   ELSEIF Eof()
      cRight := "  no record matches "
   ELSE
      cRight := "  record " + LTrim( Str( RecNo() ) ) + " of " + LTrim( Str( LastRec() ) ) + " "
   ENDIF
   cRight := Right( cRight, nWidth )
   DispOutAt( aPane[ 1 ], aPane[ 2 ], PadR( cText, nWidth - Len( cRight ) ) + cRight, ;
      iif( ! lActive, "N/W", iif( WholeScreen( aPane ), "GR+/B", "GR+/R" ) ) )
   SetPos( nRow, nCol )

   RETURN

/* ------------------------------------------------------------------ */
/* Editing                                                             */
/* ------------------------------------------------------------------ */

/* .T. when the current record can be changed; locks it. */
FUNCTION LockRecord( hTab )

   IF dbInfo( DBI_ISREADONLY )
      Message( "The table is read-only." )
      RETURN .F.
   ENDIF
   IF ! hTab[ "excl" ] .AND. ! RLock()
      Message( "Another program is editing the record." )
      RETURN .F.
   ENDIF

   RETURN .T.

/* Ends the change of a record: writes it for the other programs, too. */
PROCEDURE ReleaseRecord( hTab )

   hTab[ "changed" ] := .T.
   dbCommit()
   IF ! hTab[ "excl" ]
      dbUnlock()
   ENDIF

   RETURN

STATIC PROCEDURE EditCell( hTab, oBrw, nField, nKey )

   LOCAL lSaved := .F.

   IF Eof()
      IF LastRec() == 0 .AND. Ask( "The table is empty. Add a record?" )
         AppendRecord( hTab )
         oBrw:refreshAll()
      ENDIF
      RETURN
   ENDIF
   Guard( {|| lSaved := EditField( hTab, nField, Row(), Col(), TablePane( hTab )[ 4 ] - Col() + 1, CLR_BROWSE, nKey ) } )
   SetCursor( SC_NONE )
   IF lSaved .AND. ! Empty( hTab[ "relations" ] )
      /* The related records follow only a move. */
      dbSkip( 0 )
   ENDIF
   IF lSaved .AND. ! Empty( OrdSetFocus() )
      /* The record may have moved. */
      oBrw:refreshAll()
   ELSE
      oBrw:refreshCurrent()
   ENDIF
   DO CASE
   CASE LastKey() == K_DOWN
      oBrw:down()
   CASE LastKey() == K_UP
      oBrw:up()
   ENDCASE

   RETURN

/* Edits a field of the current record at a place of the screen; nKey is
   the first character typed, or 0. Returns .T. when the field changed. */
FUNCTION EditField( hTab, nField, nRow, nCol, nWidth, cColor, nKey )

   LOCAL aField := dbStruct()[ nField ], cType := aField[ DBS_TYPE ], cKind := DbuKind( cType )
   LOCAL GetList := {}, xOld := FieldGet( nField ), xValue := xOld, cPicture, nLen, lExit, lLoss, lOk

   IF cType == "="
      Message( "A field of the type = is filled by the database itself." )
      RETURN .F.
   ENDIF
   IF dbInfo( DBI_ISREADONLY ) .AND. ! cType == "M"
      Message( "The table is read-only." )
      RETURN .F.
   ENDIF

   DO CASE
   CASE cType == "M" .AND. ! DbuIsText( xOld )
      /* An array written by a program: to look at only. */
      ShowText( "Memo " + aField[ DBS_NAME ] + iif( hb_isArray( xOld ), ", an array of a program", "" ) + " (read-only)", DbuValueLines( xOld ) )
      RETURN .F.
   CASE cType == "M"
      xValue := EditMemo( aField[ DBS_NAME ], xOld, dbInfo( DBI_ISREADONLY ) )
      IF xValue == NIL .OR. xValue == xOld
         RETURN .F.
      ENDIF
      RETURN SaveField( hTab, nField, xValue )
   CASE cKind == "C"
      nLen := aField[ DBS_LEN ]
      IF nLen > Min( nWidth, MAX_WIDTH )
         cPicture := "@S" + LTrim( Str( Min( nWidth, MAX_WIDTH ) ) )
      ENDIF
   CASE cKind == "T"
      xValue := PadR( DbuStamp( xOld ), 23 )
      cPicture := "@S" + LTrim( Str( Min( nWidth, 23 ) ) )
   CASE cType $ "NF"
      cPicture := NumberPicture( aField[ DBS_LEN ], aField[ DBS_DEC ] )
   ENDCASE

   Status( "Enter saves  arrows save and go to another row  Ins insert mode  Esc back" )
   lExit := Set( _SET_EXIT, .T. )
   SetCursor( SC_NORMAL )
   IF nKey != 0
      hb_KeyPut( nKey )
   ENDIF
   DO WHILE .T.
      GetList := {}
      @ nRow, nCol GET xValue PICTURE cPicture COLOR SubStr( cColor, At( ",", cColor ) + 1 )
      ReadModal( GetList )
      lOk := .T.
      IF cKind == "T" .AND. LastKey() != K_ESC
         DbuToStamp( xValue, @lOk )
         IF ! lOk
            Message( "A date and time is written like this: 2026-12-22 13:45:00" )
            SetCursor( SC_NORMAL )
            LOOP
         ENDIF
      ENDIF
      EXIT
   ENDDO
   Set( _SET_EXIT, lExit )
   SetCursor( SC_NONE )

   IF LastKey() == K_ESC
      RETURN .F.
   ENDIF
   IF cKind == "T"
      xValue := DbuToStamp( xValue )
   ENDIF
   IF xValue == xOld
      RETURN .F.
   ENDIF
   xValue := DbuConvert( xValue, aField, @lLoss )
   IF lLoss
      Message( "The value does not fit in the field." )
      RETURN .F.
   ENDIF

   RETURN SaveField( hTab, nField, xValue )

STATIC FUNCTION SaveField( hTab, nField, xValue )

   LOCAL hStep

   IF ! LockRecord( hTab )
      RETURN .F.
   ENDIF
   hStep := UndoStep( hTab, "edit of the field " + FieldName( nField ) + " in the record " + LTrim( Str( RecNo() ) ) )
   DbuUndoPut( hStep, nField, xValue )
   ReleaseRecord( hTab )
   DbuUndoKeep( hTab[ "undo" ], hStep )

   RETURN .T.

STATIC FUNCTION NumberPicture( nLen, nDec )

   IF nDec > 0
      RETURN Replicate( "9", nLen - nDec - 1 ) + "." + Replicate( "9", nDec )
   ENDIF

   RETURN Replicate( "9", nLen )

/* Edits a memo in a window; returns the text, NIL when it was not saved. */
STATIC FUNCTION EditMemo( cName, cText, lReadOnly )

   LOCAL cNew, nOld := WSelect(), lInsert

   Window( MaxRow() - 6, MaxCol() - 11, "Memo " + cName, CLR_FORM )
   Status( iif( lReadOnly, "Arrows scroll  Esc back", "F2 or Ctrl+W saves  Ins insert mode  Esc back" ) )
   SetCursor( SC_NORMAL )
   lInsert := ReadInsert( .T. )
   s_lSaved := .F.
   cNew := MemoEdit( cText, 0, 1, MaxRow(), MaxCol() - 1, ! lReadOnly, "DbuMemoKey" )
   ReadInsert( lInsert )
   SetCursor( SC_NONE )
   WClose()
   WSelect( nOld )

   RETURN iif( s_lSaved, cNew, NIL )

/* The user function of MemoEdit(). */
FUNCTION DbuMemoKey( nMode )

   LOCAL nKey := LastKey()

   IF nMode == ME_UNKEY .OR. nMode == ME_UNKEYX
      DO CASE
      CASE nKey == K_F2 .OR. nKey == K_CTRL_W
         s_lSaved := .T.
         RETURN K_CTRL_W
      CASE nKey == K_ESC
         IF nMode == ME_UNKEYX
            IF Ask( "The text has changed. Save it?" )
               s_lSaved := .T.
               RETURN K_CTRL_W
            ENDIF
         ENDIF
         RETURN K_ESC
      ENDCASE
   ENDIF

   RETURN ME_DEFAULT

/* ------------------------------------------------------------------ */
/* Records                                                             */
/* ------------------------------------------------------------------ */

/* A new record of a table limited by a relation belongs to the record of
   the other table: the value for its key field. nField (by reference) gets
   the field number, 0 without such a relation or with a calculated key. */
STATIC FUNCTION RelationKey( hTab, nField )

   LOCAL hFrom, hRel

   nField := 0
   FOR EACH hFrom IN Tables()
      FOR EACH hRel IN hFrom[ "relations" ]
         IF hRel[ "into" ] == hTab[ "alias" ] .AND. hRel[ "only" ] .AND. ! ( hFrom[ "alias" ] )->( Eof() )
            nField := FieldPos( AllTrim( OrdKey( hRel[ "order" ] ) ) )
            RETURN ( hFrom[ "alias" ] )->( &( hRel[ "expr" ] ) )
         ENDIF
      NEXT
   NEXT

   RETURN NIL

PROCEDURE AppendRecord( hTab )

   LOCAL xKey, nField, nRec, hStep

   IF dbInfo( DBI_ISREADONLY )
      Message( "The table is read-only." )
      RETURN
   ENDIF
   xKey := RelationKey( hTab, @nField )
   dbAppend()
   IF NetErr()
      Message( "A record cannot be added now, another program uses the table." )
      RETURN
   ENDIF
   IF nField > 0
      nRec := RecNo()
      FieldPut( nField, xKey )
      dbGoto( nRec )
   ENDIF
   hStep := UndoStep( hTab, "adding the record " + LTrim( Str( RecNo() ) ) )
   DbuUndoAppended( hStep, RecNo(), RecNo() )
   ReleaseRecord( hTab )
   DbuUndoKeep( hTab[ "undo" ], hStep )
   IF ! Empty( hTab[ "filter" ] ) .AND. ! Eval( &( "{||" + hTab[ "filter" ] + "}" ) )
      Message( "The record " + LTrim( Str( RecNo() ) ) + " is added, but it does not match the filter." )
   ENDIF

   RETURN

PROCEDURE DeleteRecord( hTab )

   LOCAL hStep

   IF Eof() .OR. ! LockRecord( hTab )
      RETURN
   ENDIF
   hStep := UndoStep( hTab, iif( Deleted(), "recalling", "deleting" ) + " the record " + LTrim( Str( RecNo() ) ) )
   DbuUndoDelete( hStep, ! Deleted() )
   ReleaseRecord( hTab )
   DbuUndoKeep( hTab[ "undo" ], hStep )
   IF Set( _SET_DELETED ) .AND. Deleted()
      dbSkip()
      IF Eof()
         dbGoBottom()
      ENDIF
   ENDIF

   RETURN

/* A step to note changes in, NIL when the program keeps none. */
FUNCTION UndoStep( hTab, cText )

   RETURN iif( hTab[ "undo" ] == NIL, NIL, DbuUndoStep( cText ) )

/* Takes the last change back, or does it again (lAgain). Returns .F. when
   there is nothing more or the user stopped it. */
FUNCTION UndoChange( hTab, lAgain )

   LOCAL hStep := DbuUndoNext( hTab[ "undo" ], lAgain ), nLost, lForce := .F., hRet, cText, nRec := RecNo(), lEnd := Eof()

   IF hStep == NIL
      Message( iif( lAgain, "There is nothing to redo.", "There is nothing to undo." ) )
      RETURN .F.
   ENDIF
   IF dbInfo( DBI_ISREADONLY )
      Message( "The table is read-only." )
      RETURN .F.
   ENDIF
   IF ( nLost := DbuUndoConflicts( hTab[ "undo" ], lAgain ) ) > 0
      cText := iif( lAgain, "Redo: ", "Undo: " ) + hStep[ "text" ] + ;
         ";Values changed by another program in the meantime: " + LTrim( Str( nLost ) )
      SWITCH Alert( cText, { " Only the others ", " Overwrite them, too ", " Back " }, "W+/BG" )
      CASE 1
         EXIT
      CASE 2
         lForce := .T.
         EXIT
      DEFAULT
         RETURN .F.
      END
   ENDIF
   hRet := DbuUndo( hTab[ "undo" ], lAgain, lForce, {|| hTab[ "excl" ] .OR. RLock() } )
   hTab[ "changed" ] := .T.
   dbCommit()
   IF ! hTab[ "excl" ]
      dbUnlock()
   ENDIF
   IF hRet[ "changed" ] == 0
      IF lEnd
         dbGoBottom()
      ELSE
         dbGoto( nRec )
      ENDIF
   ENDIF
   IF hRet[ "locked" ] > 0
      Message( "Values held by another program and left unchanged: " + LTrim( Str( hRet[ "locked" ] ) ) )
   ENDIF
   /* The record must be one of those shown. */
   IF ( Set( _SET_DELETED ) .AND. Deleted() ) .OR. ( ! Empty( hTab[ "filter" ] ) .AND. ! Eof() .AND. ! &( hTab[ "filter" ] ) )
      dbSkip()
      IF Eof()
         dbGoBottom()
      ENDIF
   ENDIF

   RETURN .T.

/* The changes, the last one first; the chosen one and all after it go. */
PROCEDURE UndoHistory( hTab )

   LOCAL aItems := {}, aDone := hTab[ "undo" ][ "done" ], n, nItem

   FOR n := Len( aDone ) TO 1 STEP -1
      AAdd( aItems, PadR( aDone[ n ][ "text" ], 56 ) + Str( Len( aDone[ n ][ "items" ] ), 7 ) )
   NEXT
   IF Len( aItems ) == 0
      Message( "There is nothing to undo." )
      RETURN
   ENDIF
   nItem := Choose( "History of changes of " + hTab[ "alias" ] + ", number of values", aItems, 1, "Enter takes back the chosen change and all newer ones  Esc back" )
   IF nItem > 1 .AND. ! Ask( "Take back the last changes: " + LTrim( Str( nItem ) ) + "?" )
      RETURN
   ENDIF
   DO WHILE nItem > 0 .AND. UndoChange( hTab, .F. )
      nItem--
   ENDDO

   RETURN

/* F5: the fields of a record one under another. */
PROCEDURE RecordCard( hTab )

   LOCAL aStruct := dbStruct(), oBrw, nItem := 1, nKey, nOld := WSelect(), lChar

   IF Eof()
      RETURN
   ENDIF
   Window( Len( aStruct ), MaxCol() - 7, "Record card", CLR_FORM )
   oBrw := TBrowseNew( 0, 0, MaxRow(), MaxCol() )
   oBrw:colorSpec := CLR_FORM
   oBrw:colSep := " "
   oBrw:goTopBlock := {|| nItem := 1 }
   oBrw:goBottomBlock := {|| nItem := Len( aStruct ) }
   oBrw:skipBlock := {| n | SkipArray( n, @nItem, Len( aStruct ) ) }
   oBrw:addColumn( TBColumnNew( NIL, {|| " " + PadR( aStruct[ nItem, DBS_NAME ], 11 ) + FieldKind( aStruct[ nItem ] ) } ) )
   oBrw:addColumn( TBColumnNew( NIL, {|| PadR( CardText( FieldGet( nItem ) ), MaxCol() - 27 ) } ) )
   oBrw:getColumn( 1 ):defColor := { 3, 3 }
   oBrw:freeze := 1
   oBrw:colPos := 2

   DO WHILE .T.
      oBrw:forceStable()
      Status( "The record " + LTrim( Str( RecNo() ) ) + iif( Deleted(), " (deleted)", "" ) + ;
         "  Enter edits  + next  - previous  Esc back" )
      nKey := WaitKey()
      oBrw:colPos := 2
      lChar := nKey > 32 .AND. nKey < 256 .AND. nKey != K_DEL
      DO CASE
      CASE nKey == K_ESC
         EXIT
      CASE nKey == Asc( "+" ) .OR. nKey == Asc( "-" )
         dbSkip( iif( nKey == Asc( "+" ), 1, -1 ) )
         IF Eof()
            dbGoBottom()
         ENDIF
         oBrw:refreshAll()
      CASE nKey == K_ENTER .OR. nKey == K_LDBLCLK .OR. lChar
         Guard( {|| EditField( hTab, nItem, Row(), Col(), MaxCol() - Col(), CLR_FORM, iif( lChar, nKey, 0 ) ) } )
         oBrw:refreshAll()
         IF LastKey() == K_DOWN .OR. LastKey() == K_ENTER
            oBrw:down()
         ELSEIF LastKey() == K_UP
            oBrw:up()
         ENDIF
      CASE nKey != K_LEFT .AND. nKey != K_RIGHT
         oBrw:applyKey( nKey )
      ENDCASE
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN

STATIC FUNCTION FieldKind( aField )

   RETURN PadR( aField[ DBS_TYPE ] + " " + LTrim( Str( aField[ DBS_LEN ] ) ) + ;
      iif( aField[ DBS_DEC ] > 0, "," + LTrim( Str( aField[ DBS_DEC ] ) ), "" ), 6 )

STATIC FUNCTION CardText( xValue )

   xValue := DbuText( xValue )

   RETURN StrTran( StrTran( Left( xValue, 200 ), Chr( 13 ) ), Chr( 10 ), " " )

/* The skip block of a browser over an array. */
FUNCTION SkipArray( nSkip, nItem, nItems )

   LOCAL nNew := Max( 1, Min( nItems, nItem + nSkip ) ), nDone := nNew - nItem

   nItem := nNew

   RETURN nDone

/* ------------------------------------------------------------------ */
/* Searching                                                           */
/* ------------------------------------------------------------------ */

/* F2: by the index, a text in a column or in all of them, a condition. */
PROCEDURE FindRecord( hTab )

   LOCAL aItems := {}, aKinds := {}, nField := CurrentField( hTab ), nItem, cText, cExpr

   IF ! Empty( OrdSetFocus() )
      AAdd( aItems, "By the index " + OrdSetFocus() + " (fast)" )
      AAdd( aKinds, "seek" )
   ENDIF
   IF nField > 0
      AAdd( aItems, "Text in the column " + FieldName( nField ) )
      AAdd( aKinds, "column" )
   ENDIF
   AAdd( aItems, "Text in all columns" )
   AAdd( aKinds, "all" )
   AAdd( aItems, "Condition" )
   AAdd( aKinds, "condition" )
   nItem := Choose( "Find", aItems )
   IF nItem == 0
      RETURN
   ENDIF

   DO CASE
   CASE aKinds[ nItem ] == "seek"
      SeekKey( hTab )
   CASE aKinds[ nItem ] == "condition"
      cExpr := AskExpr( "Find by a condition", "Condition",, "L" )
      IF cExpr != NIL .AND. ! cExpr == ""
         hTab[ "search" ] := &( "{||" + cExpr + "}" )
         FindNext( hTab, .T. )
      ENDIF
   OTHERWISE
      cText := AskText( aItems[ nItem ], "Text",, 100 )
      IF cText != NIL .AND. ! cText == ""
         cText := Upper( cText )
         IF aKinds[ nItem ] == "all"
            hTab[ "search" ] := {|| AnyField( cText ) }
         ELSE
            hTab[ "search" ] := {|| cText $ Upper( DbuText( FieldGet( nField ) ) ) }
         ENDIF
         FindNext( hTab, .T. )
      ENDIF
   ENDCASE

   RETURN

STATIC FUNCTION AnyField( cText )

   LOCAL n

   FOR n := 1 TO FCount()
      IF cText $ Upper( DbuText( FieldGet( n ) ) )
         RETURN .T.
      ENDIF
   NEXT

   RETURN .F.

/* SEEK by the current order; the nearest record when none matches. */
STATIC PROCEDURE SeekKey( hTab )

   LOCAL cKey := OrdKey(), xKey, cText, lOk, nRec := RecNo()

   xKey := &( cKey )
   cText := AskText( "Find by the index " + OrdSetFocus(), "Key",, 100 )
   IF cText == NIL .OR. cText == ""
      RETURN
   ENDIF
   DO CASE
   CASE ValType( xKey ) == "N"
      xKey := DbuToNumber( cText, @lOk )
   CASE ValType( xKey ) == "D"
      xKey := DbuToDate( cText, @lOk )
   CASE ValType( xKey ) == "L"
      xKey := DbuToLogical( cText, @lOk )
   CASE ValType( xKey ) == "T"
      xKey := DbuToStamp( cText, @lOk )
   OTHERWISE
      lOk := .T.
      xKey := iif( "UPPER(" $ Upper( StrTran( cKey, " " ) ), Upper( cText ), cText )
   ENDCASE
   IF ! lOk
      Message( "The text cannot be converted to the type of the key: " + cKey )
      RETURN
   ENDIF
   IF ! dbSeek( xKey, .T. )
      IF Eof()
         dbGoto( nRec )
         Message( "The key was not found, it would be after the last record." )
      ELSE
         Message( "The key was not found, showing the nearest record." )
      ENDIF
   ENDIF
   HB_SYMBOL_UNUSED( hTab )

   RETURN

/* F3: the next record of the last search; goes on from the first record
   after the last one. lHere: the current record counts, too. */
PROCEDURE FindNext( hTab, lHere )

   LOCAL bSearch := hTab[ "search" ], nRec := RecNo(), nDone := 0, lWrapped := .F.

   IF lHere == .T. .AND. ! Eof() .AND. Eval( bSearch )
      RETURN
   ENDIF
   dbSkip()
   DO WHILE .T.
      IF Eof()
         IF lWrapped
            EXIT
         ENDIF
         lWrapped := .T.
         dbGoTop()
         IF Eof()
            EXIT
         ENDIF
      ENDIF
      IF Eval( bSearch )
         IF lWrapped
            Message( iif( RecNo() == nRec, "There is no other match in the table.", "The search went on from the beginning of the table." ) )
         ENDIF
         RETURN
      ENDIF
      IF lWrapped .AND. RecNo() == nRec
         EXIT
      ENDIF
      dbSkip()
      IF ++nDone % 1000 == 0
         Progress( nDone, LastRec() )
         IF Inkey() == K_ESC
            EXIT
         ENDIF
      ENDIF
   ENDDO
   dbGoto( nRec )
   Message( "Not found." )

   RETURN

PROCEDURE GotoRecord( hTab )

   LOCAL cText, nRec, lOk

   HB_SYMBOL_UNUSED( hTab )
   cText := AskText( "Go to record", "Record number (1 to " + LTrim( Str( LastRec() ) ) + ")",, 10 )
   IF cText == NIL .OR. cText == ""
      RETURN
   ENDIF
   nRec := DbuToNumber( cText, @lOk )
   IF ! lOk .OR. nRec < 1 .OR. nRec > LastRec() .OR. nRec != Int( nRec )
      Message( "There is no such record in the table." )
      RETURN
   ENDIF
   dbGoto( nRec )

   RETURN

/* ------------------------------------------------------------------ */
/* Filter                                                              */
/* ------------------------------------------------------------------ */

PROCEDURE AskFilter( hTab )

   LOCAL cExpr := AskExpr( "Filter", "Condition (an empty one clears the filter)", hTab[ "filter" ], "L" )

   IF cExpr != NIL
      SetTableFilter( hTab, cExpr )
   ENDIF

   RETURN

PROCEDURE FilterByCell( hTab )

   LOCAL nField := CurrentField( hTab ), xValue

   IF nField == 0 .OR. Eof()
      Message( "Go to the column by which to filter." )
      RETURN
   ENDIF
   IF dbStruct()[ nField, DBS_TYPE ] == "M"
      Message( "A memo cannot be used here, use Filter with a condition." )
      RETURN
   ENDIF
   xValue := FieldGet( nField )
   IF ValType( xValue ) == "C"
      xValue := RTrim( xValue )
      IF xValue == ""
         SetTableFilter( hTab, "Empty( " + FieldName( nField ) + " )" )
         RETURN
      ENDIF
      SetTableFilter( hTab, "RTrim( " + FieldName( nField ) + " ) == " + DbuLiteral( xValue ) )
   ELSE
      SetTableFilter( hTab, FieldName( nField ) + " = " + DbuLiteral( xValue ) )
   ENDIF

   RETURN

/* Sets the filter; the current record stays when it matches. */
PROCEDURE SetTableFilter( hTab, cExpr )

   LOCAL nRec := RecNo()

   IF Empty( cExpr )
      dbClearFilter()
   ELSE
      dbSetFilter( &( "{||" + cExpr + "}" ), cExpr )
   ENDIF
   hTab[ "filter" ] := cExpr
   IF nRec > LastRec() .OR. ( ! Empty( cExpr ) .AND. ! &( cExpr ) )
      dbGoTop()
      IF Eof() .AND. LastRec() > 0
         Message( "No record matches the filter." )
      ENDIF
   ENDIF

   RETURN
