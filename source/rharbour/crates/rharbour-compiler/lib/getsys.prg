/*
 * getsys.prg – READ: the HBGetList class, ReadModal(), the GET reader
 * functions and @ … GET support (part of the rHarbour library).
 *
 * Written for rHarbour after the behavior of Clipper 5.3 and xHarbour
 * (source/rtl/getsys.prg, tgetlist.prg, tgetint.prg, getlist.prg,
 * readvar.prg, readkey.prg, mssgline.prg), with HB_COMPAT_C53 on as in
 * xHarbour. The controls CHECKBOX, PUSHBUTTON and RADIOGROUP are read by
 * GuiReader() (guictrl.prg), LISTBOX (listbox.prg) too, TBROWSE by
 * TBReader(). The menu of READ MENU is a TopBarMenu (menusys.prg).
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/getsys.prg,
 * tgetlist.prg, tgetint.prg, getlist.prg, readvar.prg) and were changed
 * for rHarbour in 2026:
 *
 * Copyright 1999-2001 Antonio Linares <alinares@fivetech.com>
 * Copyright 1999 Ignacio Ortiz de Zuniga <ignacio@fivetech.com>
 * Copyright 2000 Ron Pinkas <Ron@Profit-Master.com>
 * Copyright 1999-2001 Viktor Szakats <viktor.szakats@syenar.hu>
 * Copyright 2001 Luiz Rafael Culik
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "getexit.ch"
#include "inkey.ch"
#include "setcurs.ch"

/* HitTest() results (button.ch). */
#define HIT_NOWHERE         0
#define HIT_CAPTION         -1025
#define HIT_CLIENT          -2049
#define HIT_DROPBUTTON      -4097
#define HIT_SCROLLFIRST     -3077
#define HIT_SCROLLLAST      -3073
#define HIT_CELL            -5121

/* TBrowse:ApplyKey() results (tbrowse.ch). */
#define TBR_EXIT            -1
#define TBR_EXCEPTION       1

#define SCORE_ROW       0
#define SCORE_COL       60

#define MSG_INSERT_ON   7
#define MSG_INSERT_OFF  8
#define MSG_BAD_DATE    9
#define MSG_RANGE_FROM  10
#define MSG_RANGE_TO    11

#define KEY_UNDO        K_CTRL_U

STATIC s_oActive
STATIC s_oLast
/* The format procedure of SET FORMAT TO: READ runs it first (Clipper). */
STATIC s_bFormat

CREATE CLASS HBGetList

   VAR aGetList
   VAR oGet
   VAR nPos
   VAR bFormat
   VAR lUpdated
   VAR lKillRead
   VAR lBumpTop
   VAR lBumpBot
   VAR nLastExitState
   VAR nLastPos
   VAR oActiveGet
   VAR cReadProcName
   VAR nReadProcLine
   VAR cVarName
   VAR lHasFocus
   VAR lInvalid
   VAR nSaveCursor
   VAR nHitCode
   VAR nNextGet
   VAR nMenuID

   METHOD New( GetList )
   METHOD Settle( nPos, lInit )
   METHOD Reader( oMenu, oGetMsg )
   METHOD GetApplyKey( nKey, oMenu, oGetMsg )
   METHOD GetPreValidate( oGet, oGetMsg )
   METHOD GetPostValidate( oGet, oGetMsg )
   METHOD GetDoSetKey( bKeyBlock )
   METHOD PostActiveGet()
   METHOD GetReadVar()
   METHOD SetFormat( bFormat, lSet )
   METHOD KillRead( lKill )
   METHOD GetActive( oGet )
   METHOD DateMsg()
   METHOD ShowScoreBoard()
   METHOD ReadUpdated( lUpdated )
   METHOD ReadVar( cNewVarName )
   METHOD ReadExit( lNew ) INLINE iif( ValType( lNew ) == "L", Set( _SET_EXIT, lNew ), Set( _SET_EXIT ) )
   METHOD SetFocus()
   METHOD Updated() INLINE ::lUpdated
   METHOD Accelerator( nKey, oGetMsg )
   METHOD HitTest( nMouseRow, nMouseCol, oGetMsg )
   METHOD GuiReader( oGet, oMenu, oGetMsg )
   METHOD GuiApplyKey( oGui, nKey, oMenu, oGetMsg )
   METHOD GuiPreValidate( oGui, oGetMsg )
   METHOD GuiPostValidate( oGui, oGetMsg )
   METHOD TBReader( oGet, oMenu, oGetMsg )
   METHOD TBApplyKey( oGet, oTB, nKey, oMenu, oGetMsg )
   METHOD LeaveValid( oGetMsg )
   METHOD EnterValid( oGet, oGetMsg )
   METHOD MenuClick( oMenu, oGetMsg )

ENDCLASS

METHOD New( GetList ) CLASS HBGetList

   ::aGetList := GetList
   ::lKillRead := .F.
   ::lBumpTop := .F.
   ::lBumpBot := .F.
   ::nLastExitState := 0
   ::nLastPos := 0
   ::cReadProcName := ""
   ::lUpdated := .F.
   ::nPos := 1
   ::oGet := iif( ValType( GetList ) == "A" .AND. Len( GetList ) >= 1, GetList[ 1 ], NIL )
   ::lHasFocus := .F.
   ::lInvalid := .F.
   ::nHitCode := 0
   ::nNextGet := 0
   ::nMenuID := 0

   RETURN Self

METHOD SetFocus() CLASS HBGetList

   __GetListSetActive( Self )
   __GetListLast( Self )
   ::aGetList[ ::nPos ]:SetFocus()

   RETURN Self

/* Edits the current GET until it is left. */
METHOD Reader( oMenu, oGetMsg ) CLASS HBGetList

   LOCAL oGet := ::oGet, nRow, nCol, nCursor, nKey

   ::lInvalid := .F.

   IF ::nLastExitState == GE_SHORTCUT .OR. ::nLastExitState == GE_MOUSEHIT .OR. ;
         ::GetPreValidate( oGet, oGetMsg )

      oGetMsg:Show( oGet )
      ::nHitCode := 0
      ::nLastExitState := 0
      oGet:SetFocus()

      DO WHILE oGet:ExitState == GE_NOEXIT .AND. ! ::lKillRead
         IF oGet:Buffer == NIL .OR. oGet:Buffer == "" .OR. oGet:TypeOut
            oGet:ExitState := GE_ENTER
         ENDIF

         DO WHILE oGet:ExitState == GE_NOEXIT .AND. ! ::lKillRead
            SetCursor( iif( ::nSaveCursor == SC_NONE, SC_NORMAL, ::nSaveCursor ) )
            nKey := Inkey( 0 )
            SetCursor( SC_NONE )
            ::GetApplyKey( nKey, oMenu, oGetMsg )
            oGetMsg:Show( oGet )
         ENDDO

         IF ::nLastExitState != GE_SHORTCUT .AND. ::nLastExitState != GE_MOUSEHIT .AND. ;
               ! ::GetPostValidate( oGet, oGetMsg )
            oGet:ExitState := GE_NOEXIT
         ENDIF
      ENDDO

      nRow := Row()
      nCol := Col()
      nCursor := SetCursor()
      oGet:KillFocus()
      SetCursor( nCursor )
      SetPos( nRow, nCol )
      oGetMsg:Erase()
   ENDIF

   RETURN Self

/* The effect of one key on the current GET. */
METHOD GetApplyKey( nKey, oMenu, oGetMsg ) CLASS HBGetList

   LOCAL oGet := ::oGet, bKeyBlock, nHotItem, lPassword, cKey
   LOCAL nMouseRow, nMouseCol, nButton

   IF ( bKeyBlock := SetKey( nKey ) ) != NIL
      IF ::GetDoSetKey( bKeyBlock )
         RETURN Self
      ENDIF
   ENDIF

   IF ::aGetList != NIL .AND. ( nHotItem := ::Accelerator( nKey, oGetMsg ) ) != 0
      oGet:ExitState := GE_SHORTCUT
      ::nNextGet := nHotItem
      ::nLastExitState := GE_SHORTCUT
   ELSEIF ValType( oMenu ) != "O"
   ELSEIF ( nHotItem := oMenu:GetAccel( nKey ) ) != 0
      ::nMenuID := oMenu:ModalGet( nHotItem, oGetMsg )
      nKey := 0
   ELSEIF oMenu:IsShortcut( nKey )
      nKey := 0
   ENDIF

   lPassword := oGet:Password

   DO CASE
   CASE nKey == K_UP .OR. nKey == K_SH_TAB
      IF ! lPassword
         oGet:ExitState := GE_UP
      ENDIF
   CASE nKey == K_DOWN .OR. nKey == K_TAB
      IF ! lPassword
         oGet:ExitState := GE_DOWN
      ENDIF
   CASE nKey == K_ENTER
      oGet:ExitState := GE_ENTER
   CASE nKey == K_ESC
      IF Set( _SET_ESCAPE )
         oGet:Undo()
         oGet:ExitState := GE_ESCAPE
      ENDIF
   CASE nKey == K_PGUP .OR. nKey == K_PGDN .OR. nKey == K_CTRL_W
      IF ! lPassword
         oGet:ExitState := GE_WRITE
      ENDIF
   CASE nKey == K_CTRL_HOME
      IF ! lPassword
         oGet:ExitState := GE_TOP
      ENDIF
   CASE nKey == K_INS
      Set( _SET_INSERT, ! Set( _SET_INSERT ) )
      ::ShowScoreBoard()
   CASE nKey == KEY_UNDO
      oGet:Undo()
   CASE nKey == K_HOME
      IF ! lPassword
         oGet:Home()
      ENDIF
   CASE nKey == K_END
      IF ! lPassword
         oGet:End()
      ENDIF
   CASE nKey == K_RIGHT
      IF ! lPassword
         oGet:Right()
      ENDIF
   CASE nKey == K_LEFT
      IF ! lPassword
         oGet:Left()
      ENDIF
   CASE nKey == K_CTRL_RIGHT
      IF ! lPassword
         oGet:WordRight()
      ENDIF
   CASE nKey == K_CTRL_LEFT
      IF ! lPassword
         oGet:WordLeft()
      ENDIF
   CASE nKey == K_BS
      oGet:BackSpace()
   CASE nKey == K_DEL
      IF ! lPassword
         oGet:Delete()
      ENDIF
   CASE nKey == K_CTRL_T
      IF ! lPassword
         oGet:DelWordRight()
      ENDIF
   CASE nKey == K_CTRL_Y
      IF ! lPassword
         oGet:DelEnd()
      ENDIF
   CASE nKey == K_CTRL_BS
      IF ! lPassword
         oGet:DelWordLeft()
      ENDIF
   CASE nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
      /* A click in the GET moves the cursor there, a click in another
         GET goes to it after the VALID of this one and the WHEN of that. */
      IF ! lPassword
         nMouseRow := MRow()
         nMouseCol := MCol()
         nButton := 0
         IF ::MenuClick( oMenu, oGetMsg )
            nButton := 1
         ENDIF
         IF nButton != 0
         ELSEIF ( nButton := oGet:HitTest( nMouseRow, nMouseCol ) ) == HIT_CLIENT
            DO WHILE oGet:Col + oGet:Pos - 1 > nMouseCol
               oGet:Left()
               IF oGet:TypeOut
                  oGet:Home()
                  EXIT
               ENDIF
            ENDDO
            DO WHILE oGet:Col + oGet:Pos - 1 < nMouseCol
               oGet:Right()
               IF oGet:TypeOut
                  oGet:End()
                  EXIT
               ENDIF
            ENDDO
         ELSEIF nButton != HIT_NOWHERE
         ELSEIF ::aGetList != NIL .AND. ::HitTest( nMouseRow, nMouseCol, oGetMsg ) != 0
            oGet:ExitState := GE_MOUSEHIT
            ::nLastExitState := GE_MOUSEHIT
         ELSE
            oGet:ExitState := GE_NOEXIT
         ENDIF
      ENDIF
   CASE nKey >= 32 .AND. nKey <= 255
      /* After a failed VALID a number is typed anew. */
      IF ::lInvalid .AND. oGet:Type == "N"
         oGet:DelEnd()
         IF oGet:UnTransform() == 0
            oGet:Clear := .T.
         ENDIF
      ENDIF
      cKey := Chr( nKey )
      IF oGet:Type == "N" .AND. ( cKey == "." .OR. cKey == "," )
         oGet:Changed := .T.
         oGet:ToDecPos()
      ELSEIF oGet:Type == "N" .AND. cKey == "-" .AND. oGet:Minus
         /* one minus is enough */
      ELSE
         IF Set( _SET_INSERT )
            oGet:Insert( cKey )
         ELSE
            oGet:OverStrike( cKey )
         ENDIF
         IF oGet:TypeOut
            IF Set( _SET_BELL )
               ?? Chr( 7 )
            ENDIF
            IF ! Set( _SET_CONFIRM )
               oGet:ExitState := GE_ENTER
            ENDIF
            IF oGet:Type == "N" .AND. oGet:UnTransform() == 0
               oGet:Minus := .F.
               oGet:VarPut( 0 )
               oGet:Assign()
               oGet:UpdateBuffer()
            ENDIF
         ENDIF
      ENDIF
   ENDCASE

   /* A number left with a value of zero loses its minus sign. */
   IF oGet:ExitState != NIL .AND. oGet:ExitState > GE_NOEXIT .AND. oGet:Type == "N"
      IF oGet:UnTransform() == 0
         oGet:Minus := .F.
         oGet:VarPut( 0 )
         oGet:Buffer := StrTran( oGet:Buffer, "-", " " )
      ENDIF
      oGet:Assign()
      oGet:UpdateBuffer()
   ENDIF

   RETURN Self

/* The WHEN clause: .F. skips the GET. */
METHOD GetPreValidate( oGet, oGetMsg ) CLASS HBGetList

   LOCAL lUpdated, lWhen := .T., aMsg := { .F. }

   IF oGet == NIL
      oGet := ::oGet
   ENDIF
   IF ValType( oGetMsg ) == "O"
      aMsg := oGetMsg:aMsg
   ENDIF

   IF oGet:PreBlock != NIL
      oGet:Type := ValType( oGet:VarGet() )
      lUpdated := ::lUpdated
      lWhen := Eval( oGet:PreBlock, oGet, aMsg )
      IF ValType( oGet:Control ) != "O" .AND. ! lWhen
         oGet:Display()
      ENDIF
      ::ShowScoreBoard()
      ::lUpdated := lUpdated
      __GetListLast( Self )
   ENDIF

   IF ::lKillRead
      lWhen := .F.
      oGet:ExitState := GE_ESCAPE
   ELSEIF ! lWhen
      oGet:ExitState := GE_WHEN
   ELSE
      oGet:ExitState := GE_NOEXIT
   ENDIF

   RETURN lWhen

/* Assigns the edited value and checks the VALID clause. */
METHOD GetPostValidate( oGet, oGetMsg ) CLASS HBGetList

   LOCAL lUpdated, lValid := .T., aMsg := { .F. }, nCursor, xValue

   IF oGet == NIL
      oGet := ::oGet
   ENDIF
   IF ValType( oGetMsg ) == "O"
      aMsg := oGetMsg:aMsg
   ENDIF

   IF oGet:ExitState == GE_ESCAPE
      RETURN .T.
   ENDIF

   IF oGet:BadDate
      oGet:TypeOut := .F.
      ::DateMsg()
      ::ShowScoreBoard()
      RETURN .F.
   ENDIF

   IF oGet:Changed
      oGet:Assign()
      ::lUpdated := .T.
   ENDIF

   nCursor := SetCursor()
   oGet:Reset()
   SetCursor( nCursor )

   IF oGet:PostBlock != NIL
      xValue := oGet:VarGet()
      lUpdated := ::lUpdated
      SetPos( oGet:Row, oGet:Col + iif( oGet:Buffer == NIL, 0, Len( oGet:Buffer ) ) )
      lValid := Eval( oGet:PostBlock, oGet, aMsg )
      IF ValType( lValid ) != "L"
         lValid := .F.
      ENDIF
      SetPos( oGet:Row, oGet:Col )
      IF ValType( xValue ) != ValType( oGet:VarGet() ) .OR. ! oGet:VarGet() == xValue
         oGet:VarPut( oGet:VarGet() )
      ENDIF
      oGet:UpdateBuffer()
      ::ShowScoreBoard()
      ::lUpdated := iif( oGet:Changed, .T., lUpdated )
      __GetListLast( Self )
      IF ::lKillRead
         oGet:ExitState := GE_ESCAPE
         lValid := .T.
      ENDIF
   ENDIF

   ::lInvalid := ! lValid

   RETURN lValid

/* Runs a SET KEY block during READ. */
METHOD GetDoSetKey( bKeyBlock ) CLASS HBGetList

   LOCAL oGet := ::oGet, lUpdated, lSetKey

   IF oGet:Changed
      oGet:Assign()
      ::lUpdated := .T.
   ENDIF

   lUpdated := ::lUpdated
   lSetKey := Eval( bKeyBlock, ::cReadProcName, ::nReadProcLine, ::ReadVar() )
   IF ValType( lSetKey ) != "L"
      lSetKey := .T.
   ENDIF
   ::ShowScoreBoard()
   oGet:UpdateBuffer()
   ::lUpdated := lUpdated
   __GetListLast( Self )

   IF ::lKillRead
      oGet:ExitState := GE_ESCAPE
   ENDIF

   RETURN lSetKey

/* The next GET to edit after the exit state of the current one; 0 ends
   READ. */
METHOD Settle( nPos, lInit ) CLASS HBGetList

   LOCAL nExitState

   IF nPos == NIL
      nPos := ::nPos
   ENDIF

   IF nPos == 0
      nExitState := GE_DOWN
   ELSEIF nPos > 0 .AND. lInit
      nExitState := GE_NOEXIT
   ELSE
      nExitState := ::aGetList[ nPos ]:ExitState
   ENDIF

   IF nExitState == GE_ESCAPE .OR. nExitState == GE_WRITE
      RETURN 0
   ENDIF

   IF nExitState != GE_WHEN
      ::nLastPos := nPos
      ::lBumpTop := .F.
      ::lBumpBot := .F.
   ELSEIF ::nLastExitState != 0
      nExitState := ::nLastExitState
   ELSEIF ::nNextGet < ::nLastPos
      nExitState := GE_UP
   ELSE
      nExitState := GE_DOWN
   ENDIF

   IF nExitState == NIL
      nExitState := 0
   ENDIF

   DO CASE
   CASE nExitState == GE_UP
      nPos--
   CASE nExitState == GE_DOWN
      nPos++
   CASE nExitState == GE_TOP
      nPos := 1
      ::lBumpTop := .T.
      nExitState := GE_DOWN
   CASE nExitState == GE_BOTTOM
      nPos := Len( ::aGetList )
      ::lBumpBot := .T.
      nExitState := GE_UP
   CASE nExitState == GE_ENTER
      nPos++
   CASE nExitState == GE_SHORTCUT .OR. nExitState == GE_MOUSEHIT
      RETURN ::nNextGet
   ENDCASE

   IF nPos == 0
      IF ! ::ReadExit() .AND. ! ::lBumpBot
         ::lBumpTop := .T.
         nPos := ::nLastPos
         nExitState := GE_DOWN
      ENDIF
   ELSEIF nPos == Len( ::aGetList ) + 1
      IF ! ::ReadExit() .AND. nExitState != GE_ENTER .AND. ! ::lBumpTop
         ::lBumpBot := .T.
         nPos := ::nLastPos
         nExitState := GE_UP
      ELSE
         nPos := 0
      ENDIF
   ENDIF

   ::nLastExitState := nExitState
   IF nPos != 0
      ::aGetList[ nPos ]:ExitState := nExitState
   ENDIF

   RETURN nPos

METHOD PostActiveGet() CLASS HBGetList

   ::GetActive( ::oGet )
   ::ReadVar( ::GetReadVar() )
   ::ShowScoreBoard()

   RETURN Self

/* The name ReadVar() returns: upper case, with the subscripts. */
METHOD GetReadVar() CLASS HBGetList

   LOCAL cName := Upper( ::oGet:Name ), n, xIndex

   IF ::oGet:SubScript != NIL
      FOR n := 1 TO Len( ::oGet:SubScript )
         xIndex := ::oGet:SubScript[ n ]
         DO CASE
         CASE ValType( xIndex ) == "N"
            cName += "[" + LTrim( Str( xIndex ) ) + "]"
         CASE ValType( xIndex ) == "C"
            cName += "[" + iif( '"' $ xIndex, "'" + xIndex + "'", '"' + xIndex + '"' ) + "]"
         OTHERWISE
            cName += "[]"
         ENDCASE
      NEXT
   ENDIF

   RETURN cName

METHOD SetFormat( bFormat, lSet ) CLASS HBGetList

   LOCAL bOld := ::bFormat

   IF bFormat != NIL .OR. lSet
      ::bFormat := bFormat
   ENDIF

   RETURN bOld

METHOD KillRead( lKill ) CLASS HBGetList

   LOCAL lOld := ::lKillRead

   IF PCount() > 0
      ::lKillRead := lKill
   ENDIF

   RETURN lOld

METHOD GetActive( oGet ) CLASS HBGetList

   LOCAL oOld := ::oActiveGet

   IF PCount() > 0
      ::oActiveGet := oGet
   ENDIF

   RETURN oOld

METHOD ShowScoreBoard() CLASS HBGetList

   LOCAL nRow, nCol, nCursor

   IF Set( _SET_SCOREBOARD )
      nRow := Row()
      nCol := Col()
      nCursor := SetCursor( SC_NONE )
      DispOutAt( SCORE_ROW, SCORE_COL, NationMsg( iif( Set( _SET_INSERT ), MSG_INSERT_ON, MSG_INSERT_OFF ) ) )
      SetCursor( nCursor )
      SetPos( nRow, nCol )
   ENDIF

   RETURN Self

/* "Invalid date" on the scoreboard until a key is pressed. */
METHOD DateMsg() CLASS HBGetList

   LOCAL nRow, nCol, nCursor

   IF Set( _SET_SCOREBOARD )
      nCursor := Max( 1, SetCursor( SC_NONE ) )
      nRow := ::oGet:Row
      nCol := ::oGet:Col
      DispOutAt( SCORE_ROW, SCORE_COL, NationMsg( MSG_BAD_DATE ) )
      ::oGet:Home()
      SetPos( nRow, nCol )
      SetCursor( nCursor )
      DO WHILE NextKey() == 0
      ENDDO
      DispOutAt( SCORE_ROW, SCORE_COL, Space( Len( NationMsg( MSG_BAD_DATE ) ) ) )
      SetPos( nRow, nCol )
      SetCursor( nCursor )
   ENDIF

   RETURN Self

METHOD ReadVar( cNewVarName ) CLASS HBGetList

   LOCAL cOld := ::cVarName

   IF ValType( cNewVarName ) == "C"
      ::cVarName := cNewVarName
   ENDIF

   RETURN cOld

METHOD ReadUpdated( lUpdated ) CLASS HBGetList

   LOCAL lOld := ::lUpdated

   IF PCount() > 0
      ::lUpdated := lUpdated
   ENDIF

   RETURN lOld

/* Alt+letter jumps to the GET whose caption has that accelerator (&). */
METHOD Accelerator( nKey, oGetMsg ) CLASS HBGetList

   LOCAL cKey, nFrom, nTo, nRound, n, oGet, cCaption, nAt

   DO CASE
   CASE nKey >= K_ALT_Q .AND. nKey <= K_ALT_P
      cKey := SubStr( "qwertyuiop", nKey - K_ALT_Q + 1, 1 )
   CASE nKey >= K_ALT_A .AND. nKey <= K_ALT_L
      cKey := SubStr( "asdfghjkl", nKey - K_ALT_A + 1, 1 )
   CASE nKey >= K_ALT_Z .AND. nKey <= K_ALT_M
      cKey := SubStr( "zxcvbnm", nKey - K_ALT_Z + 1, 1 )
   CASE nKey >= K_ALT_1 .AND. nKey <= K_ALT_0
      cKey := SubStr( "1234567890", nKey - K_ALT_1 + 1, 1 )
   OTHERWISE
      RETURN 0
   ENDCASE

   nFrom := ::nPos + 1
   nTo := Len( ::aGetList )
   FOR nRound := 1 TO 2
      FOR n := nFrom TO nTo
         oGet := ::aGetList[ n ]
         IF ValType( oGet:Control ) == "O" .AND. oGet:Control:ClassName() != "TBROWSE"
            cCaption := oGet:Control:Caption
         ELSE
            cCaption := oGet:Caption
         ENDIF
         nAt := At( "&", cCaption )
         IF nAt > 0 .AND. nAt < Len( cCaption ) .AND. Lower( SubStr( cCaption, nAt + 1, 1 ) ) == cKey
            IF ! ::LeaveValid( oGetMsg )
               RETURN 0
            ENDIF
            ::EnterValid( oGet, oGetMsg )
            RETURN n
         ENDIF
      NEXT
      nFrom := 1
      nTo := ::nPos - 1
   NEXT

   RETURN 0

/* The GET under the mouse, if the VALID of the active GET and the WHEN
   of the hit one let the reader go there; 0 otherwise. */
METHOD HitTest( nMouseRow, nMouseCol, oGetMsg ) CLASS HBGetList

   LOCAL n

   ::nNextGet := 0
   FOR n := 1 TO Len( ::aGetList )
      IF ( ::nHitCode := ::aGetList[ n ]:HitTest( nMouseRow, nMouseCol ) ) != HIT_NOWHERE
         ::nNextGet := n
         EXIT
      ENDIF
   NEXT
   IF ::nNextGet != 0
      IF ! ::LeaveValid( oGetMsg ) .OR. ! ::EnterValid( ::aGetList[ ::nNextGet ], oGetMsg )
         ::nNextGet := 0
      ENDIF
   ENDIF

   RETURN ::nNextGet

/* VALID of the active GET (of its control when it has one). */
METHOD LeaveValid( oGetMsg ) CLASS HBGetList

   LOCAL oGet := ::aGetList[ ::nPos ]

   IF ValType( oGet:Control ) == "O"
      RETURN ::GuiPostValidate( oGet:Control, oGetMsg )
   ENDIF

   RETURN ::GetPostValidate( oGet, oGetMsg )

/* WHEN of the GET to go to. */
METHOD EnterValid( oGet, oGetMsg ) CLASS HBGetList

   IF ValType( oGet:Control ) == "O"
      RETURN ::GuiPreValidate( oGet:Control, oGetMsg )
   ENDIF

   RETURN ::GetPreValidate( oGet, oGetMsg )

/* The reader of a GET with a control (CHECKBOX, PUSHBUTTON, RADIOGROUP):
   the control gets the focus and the keys until the GET is left; the
   variable then gets the control's value. */
METHOD GuiReader( oGet, oMenu, oGetMsg ) CLASS HBGetList

   LOCAL oGui

   IF ValType( oGet:Control ) != "O"
      RETURN Self
   ENDIF
   IF ::nLastExitState == GE_SHORTCUT .OR. ::nLastExitState == GE_MOUSEHIT .OR. ;
         ::GetPreValidate( oGet, oGetMsg )

      oGetMsg:Show( oGet )
      ::nLastExitState := 0
      oGui := oGet:Control
      oGui:Select( oGet:VarGet() )
      oGui:SetFocus()

      /* a mouse click that brought the reader here acts on the control */
      IF oGet:ExitState == GE_NOEXIT
         DO CASE
         CASE ::nHitCode > 0
            oGui:Select( ::nHitCode )
         CASE ::nHitCode == HIT_CAPTION
            oGui:Select()
         CASE ::nHitCode == HIT_CLIENT
            oGui:Select( K_LBUTTONDOWN )
         CASE ::nHitCode == HIT_DROPBUTTON
            oGui:Open()
         CASE ::nHitCode >= HIT_SCROLLFIRST .AND. ::nHitCode <= HIT_SCROLLLAST
            oGui:Scroll( ::nHitCode )
         ENDCASE
      ENDIF
      ::nHitCode := 0

      DO WHILE oGet:ExitState == GE_NOEXIT .AND. ! ::lKillRead
         IF oGui:TypeOut
            oGet:ExitState := GE_ENTER
         ENDIF
         DO WHILE oGet:ExitState == GE_NOEXIT .AND. ! ::lKillRead
            ::GuiApplyKey( oGui, Inkey( 0 ), oMenu, oGetMsg )
            oGetMsg:Show( oGet )
         ENDDO
         IF ::nLastExitState != GE_SHORTCUT .AND. ::nLastExitState != GE_MOUSEHIT .AND. ;
               ! ::GuiPostValidate( oGui, oGetMsg )
            oGet:ExitState := GE_NOEXIT
         ENDIF
      ENDDO

      IF oGui:ClassName() $ "LISTBOX_HBRADIOGROUP" .AND. ValType( oGet:VarGet() ) == "N"
         oGet:VarPut( oGui:Value )
      ELSE
         oGet:VarPut( oGui:Buffer )
      ENDIF
      oGui:KillFocus()
      oGetMsg:Erase()
      IF oGui:ClassName() == "LISTBOX" .AND. oGui:DropDown .AND. oGui:IsOpen
         oGui:Close()
      ENDIF
   ENDIF

   RETURN Self

/* The effect of one key on a GET with a control. */
METHOD GuiApplyKey( oGui, nKey, oMenu, oGetMsg ) CLASS HBGetList

   LOCAL oGet := ::oGet, bKeyBlock, nHotItem, cClass, nButton, lClose

   IF ( bKeyBlock := SetKey( nKey ) ) != NIL
      IF ::GetDoSetKey( bKeyBlock )
         RETURN Self
      ENDIF
   ENDIF

   IF ( nHotItem := ::Accelerator( nKey, oGetMsg ) ) != 0
      oGet:ExitState := GE_SHORTCUT
      ::nNextGet := nHotItem
   ELSEIF ValType( oMenu ) != "O"
   ELSEIF ( nHotItem := oMenu:GetAccel( nKey ) ) != 0
      ::nMenuID := oMenu:ModalGet( nHotItem, oGetMsg )
      nKey := 0
   ELSEIF oMenu:IsShortcut( nKey )
      nKey := 0
   ENDIF

   cClass := oGui:ClassName()
   IF nKey == 0
   ELSEIF cClass == "HBRADIOGROUP"
      IF nKey == K_UP
         oGui:PrevItem()
         nKey := 0
      ELSEIF nKey == K_DOWN
         oGui:NextItem()
         nKey := 0
      ELSEIF ( nHotItem := oGui:GetAccel( nKey ) ) != 0
         oGui:Select( nHotItem )
      ENDIF
      IF ValType( oGet:VarGet() ) == "N"
         oGet:VarPut( oGui:Value )
      ENDIF
   ELSEIF cClass == "CHECKBOX"
      IF nKey == K_SPACE
         oGui:Select()
      ENDIF
   ELSEIF cClass == "PUSHBUTTON"
      IF nKey == K_SPACE
         oGui:Select( K_SPACE )
      ELSEIF nKey == K_ENTER
         oGui:Select()
         nKey := 0
      ENDIF
   ELSEIF cClass == "LISTBOX"
      IF nKey == K_UP
         oGui:PrevItem()
         nKey := 0
      ELSEIF nKey == K_DOWN
         oGui:NextItem()
         nKey := 0
      ELSEIF nKey == K_SPACE
         IF oGui:DropDown .AND. ! oGui:IsOpen
            oGui:Open()
            nKey := 0
         ENDIF
      ELSEIF nKey > 0 .AND. nKey < 256 .AND. ;
            ( nButton := oGui:FindText( Chr( nKey ), oGui:Value + 1, .F., .F. ) ) != 0
         /* a character selects the next item starting with it */
         oGui:Select( nButton )
      ENDIF
      IF ValType( oGet:VarGet() ) == "N"
         oGet:VarPut( oGui:Value )
      ENDIF
   ENDIF

   DO CASE
   CASE nKey == K_UP .OR. nKey == K_SH_TAB
      oGet:ExitState := GE_UP
   CASE nKey == K_DOWN .OR. nKey == K_TAB
      oGet:ExitState := GE_DOWN
   CASE nKey == K_ENTER
      oGet:ExitState := GE_ENTER
   CASE nKey == K_ESC
      IF Set( _SET_ESCAPE )
         oGet:ExitState := GE_ESCAPE
      ENDIF
   CASE nKey == K_PGUP .OR. nKey == K_PGDN .OR. nKey == K_CTRL_W
      oGet:ExitState := GE_WRITE
   CASE nKey == K_CTRL_HOME
      oGet:ExitState := GE_TOP
   CASE ( nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK ) .AND. ::MenuClick( oMenu, oGetMsg )
   CASE nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
      lClose := .T.
      IF ( nButton := oGui:HitTest( MRow(), MCol() ) ) == HIT_NOWHERE
         IF ::HitTest( MRow(), MCol(), oGetMsg ) != 0
            oGet:ExitState := GE_MOUSEHIT
            ::nLastExitState := GE_MOUSEHIT
         ELSE
            oGet:ExitState := GE_NOEXIT
         ENDIF
      ELSEIF nButton >= HIT_CLIENT
         oGui:Select( nButton )
      ELSEIF nButton == HIT_DROPBUTTON
         IF ! oGui:IsOpen
            oGui:Open()
            lClose := .F.
         ENDIF
      ELSEIF nButton >= HIT_SCROLLFIRST .AND. nButton <= HIT_SCROLLLAST
         oGui:Scroll( nButton )
         lClose := .F.
      ENDIF
      IF lClose .AND. cClass == "LISTBOX" .AND. oGui:DropDown .AND. oGui:IsOpen
         oGui:Close()
         oGui:Display()
      ENDIF
   ENDCASE

   RETURN Self

/* The reader of @ GET … TBROWSE: the browse has the keys; keys it does
   not handle leave the GET as in a GET. */
METHOD TBReader( oGet, oMenu, oGetMsg ) CLASS HBGetList

   LOCAL oTB, nKey, lAutoLite, nCursor, nResult

   IF ValType( oGet:Control ) != "O"
      RETURN Self
   ENDIF
   IF ::nLastExitState == GE_SHORTCUT .OR. ::nLastExitState == GE_MOUSEHIT .OR. ;
         ::GetPreValidate( oGet, oGetMsg )

      oGetMsg:Show( oGet )
      ::nLastExitState := 0
      nCursor := SetCursor( SC_NONE )
      oTB := oGet:Control
      lAutoLite := oTB:AutoLite
      oTB:AutoLite := .T.
      oTB:Hilite()
      /* a click on a cell that brought the reader here moves to it */
      IF oGet:ExitState == GE_NOEXIT .AND. ::nHitCode == HIT_CELL
         oTB:RowPos := oTB:mRowPos
         oTB:ColPos := oTB:mColPos
         oTB:Invalidate()
      ENDIF
      ::nHitCode := 0

      DO WHILE oGet:ExitState == GE_NOEXIT .AND. ! ::lKillRead
         DO WHILE oGet:ExitState == GE_NOEXIT .AND. ! ::lKillRead
            nKey := 0
            DO WHILE ! oTB:Stabilize() .AND. nKey == 0
               nKey := Inkey()
            ENDDO
            IF nKey == 0
               nKey := Inkey( 0 )
            ENDIF
            nResult := oTB:ApplyKey( nKey )
            IF nResult == TBR_EXIT
               oGet:ExitState := GE_ESCAPE
               EXIT
            ELSEIF nResult == TBR_EXCEPTION
               ::TBApplyKey( oGet, oTB, nKey, oMenu, oGetMsg )
               oGetMsg:Show( oGet )
            ENDIF
         ENDDO
         IF ::nLastExitState != GE_SHORTCUT .AND. ::nLastExitState != GE_MOUSEHIT .AND. ;
               ! ::GetPostValidate( oGet, oGetMsg )
            oGet:ExitState := GE_NOEXIT
         ENDIF
      ENDDO

      oTB:AutoLite := lAutoLite
      oTB:DeHilite()
      oGetMsg:Erase()
      SetCursor( nCursor )
   ENDIF

   RETURN Self

/* A key the browse of @ GET … TBROWSE did not handle. */
METHOD TBApplyKey( oGet, oTB, nKey, oMenu, oGetMsg ) CLASS HBGetList

   LOCAL bKeyBlock, nHotItem

   IF ( bKeyBlock := SetKey( nKey ) ) != NIL
      IF ::GetDoSetKey( bKeyBlock )
         RETURN Self
      ENDIF
   ENDIF

   IF ( nHotItem := ::Accelerator( nKey, oGetMsg ) ) != 0
      oGet:ExitState := GE_SHORTCUT
      ::nNextGet := nHotItem
   ELSEIF ValType( oMenu ) != "O"
   ELSEIF ( nHotItem := oMenu:GetAccel( nKey ) ) != 0
      ::nMenuID := oMenu:ModalGet( nHotItem, oGetMsg )
      nKey := 0
   ELSEIF oMenu:IsShortcut( nKey )
      nKey := 0
   ENDIF

   DO CASE
   CASE nKey == K_TAB
      oGet:ExitState := GE_DOWN
   CASE nKey == K_SH_TAB
      oGet:ExitState := GE_UP
   CASE nKey == K_ENTER
      IF ! oTB:Stable
         oTB:ForceStable()
      ENDIF
      oGet:ExitState := GE_ENTER
   CASE nKey == K_ESC
      IF Set( _SET_ESCAPE )
         oGet:ExitState := GE_ESCAPE
      ENDIF
   CASE nKey == K_CTRL_W
      oGet:ExitState := GE_WRITE
   CASE ( nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK ) .AND. ::MenuClick( oMenu, oGetMsg )
   CASE nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
      IF oTB:HitTest( MRow(), MCol() ) == HIT_NOWHERE
         IF ::HitTest( MRow(), MCol(), oGetMsg ) != 0
            oGet:ExitState := GE_MOUSEHIT
            ::nLastExitState := GE_MOUSEHIT
         ELSE
            oGet:ExitState := GE_NOEXIT
         ENDIF
      ENDIF
   ENDCASE

   RETURN Self

/* WHEN of a GET with a control. */
METHOD GuiPreValidate( oGui, oGetMsg ) CLASS HBGetList

   LOCAL oGet := ::oGet, lUpdated, lWhen := .T., xValue, aMsg := { .F. }

   IF ValType( oGetMsg ) == "O"
      aMsg := oGetMsg:aMsg
   ENDIF
   IF oGet:PreBlock != NIL
      xValue := oGet:VarGet()
      oGet:Type := ValType( xValue )
      lUpdated := ::lUpdated
      lWhen := Eval( oGet:PreBlock, oGet, aMsg )
      IF ValType( xValue ) != ValType( oGet:VarGet() ) .OR. ! oGet:VarGet() == xValue
         oGet:VarPut( oGet:VarGet() )
      ELSEIF oGui:ClassName() != "TBROWSE"
         oGet:Display()
      ENDIF
      ::ShowScoreBoard()
      ::lUpdated := lUpdated
      __GetListLast( Self )
   ENDIF

   DO CASE
   CASE ::lKillRead
      lWhen := .F.
      oGet:ExitState := GE_ESCAPE
   CASE ! lWhen
      oGet:ExitState := GE_WHEN
   OTHERWISE
      oGet:ExitState := GE_NOEXIT
   ENDCASE

   RETURN lWhen

/* VALID of a GET with a control: the control's value goes to the
   variable first. */
METHOD GuiPostValidate( oGui, oGetMsg ) CLASS HBGetList

   LOCAL oGet := ::oGet, lUpdated, lValid := .T., xOld, xNew, xValue, aMsg := { .F. }

   IF ValType( oGetMsg ) == "O"
      aMsg := oGetMsg:aMsg
   ENDIF
   IF oGet:ExitState == GE_ESCAPE
      RETURN .T.
   ENDIF
   IF oGet:BadDate()
      oGet:TypeOut := .F.
      ::DateMsg()
      ::ShowScoreBoard()
      RETURN .F.
   ENDIF
   IF oGet:Changed
      oGet:Assign()
      ::lUpdated := .T.
   ENDIF
   oGet:Reset():Display()

   IF oGui:ClassName() != "TBROWSE"
      xOld := oGet:VarGet()
      IF oGui:ClassName() $ "LISTBOX_HBRADIOGROUP" .AND. ValType( xOld ) == "N"
         xNew := oGui:Value
      ELSE
         xNew := oGui:Buffer
      ENDIF
      IF ! xOld == xNew
         oGet:VarPut( xNew )
         ::lUpdated := .T.
      ENDIF
   ENDIF

   IF oGet:PostBlock != NIL
      xValue := oGet:VarGet()
      lUpdated := ::lUpdated
      lValid := Eval( oGet:PostBlock, oGet, aMsg )
      SetPos( oGet:Row, oGet:Col )
      IF ValType( xValue ) != ValType( oGet:VarGet() ) .OR. ! oGet:VarGet() == xValue
         oGet:VarPut( oGet:VarGet() )
      ENDIF
      oGet:UpdateBuffer()
      ::ShowScoreBoard()
      IF oGui:ClassName() != "TBROWSE"
         oGui:Select( oGet:VarGet() )
      ENDIF
      ::lUpdated := lUpdated
      __GetListLast( Self )
      IF ::lKillRead
         oGet:ExitState := GE_ESCAPE
         lValid := .T.
      ENDIF
   ENDIF

   RETURN lValid

/* A click on an item of the top bar of READ MENU opens the menu with that
   item. */
METHOD MenuClick( oMenu, oGetMsg ) CLASS HBGetList

   LOCAL nItem

   IF ValType( oMenu ) == "O" .AND. oMenu:ClassName() == "TOPBARMENU" .AND. ;
         ( nItem := oMenu:HitTest( MRow(), MCol() ) ) != 0
      ::nMenuID := oMenu:ModalGet( nItem, oGetMsg )
      RETURN .T.
   ENDIF

   RETURN .F.

/* Accelerator( aGetList, nKey, oGetMsg ): the accelerator of the active
   READ; aGetList is not used. */
FUNCTION Accelerator( aGetList, nKey, oGetMsg )

   LOCAL oGetList := __GetListActive()

   ( aGetList )
   IF oGetList != NIL
      RETURN oGetList:Accelerator( nKey, oGetMsg )
   ENDIF

   RETURN 0

/* HitTest( aGetList, nRow, nCol, oGetMsg ): the hit test of the active
   READ; aGetList is not used. */
FUNCTION HitTest( aGetList, nMouseRow, nMouseCol, oGetMsg )

   LOCAL oGetList := __GetListActive()

   ( aGetList )
   IF oGetList != NIL
      RETURN oGetList:HitTest( nMouseRow, nMouseCol, oGetMsg )
   ENDIF

   RETURN 0

/* READ: edits the GETs of GetList; .T. when a value was changed. */
FUNCTION ReadModal( GetList, nPos, oMenu, nMsgRow, nMsgLeft, nMsgRight, cMsgColor )

   LOCAL oGetList, oSaved, oGetMsg, cColor

   IF ValType( s_bFormat ) == "B"
      Eval( s_bFormat )
   ENDIF

   IF Empty( GetList )
      SetPos( MaxRow() - 1, 0 )
      RETURN .F.
   ENDIF

   nPos := iif( ValType( nPos ) == "N", nPos, 0 )

   oGetList := HBGetList():New( GetList )
   oGetList:cReadProcName := ProcName( 1 )
   oGetList:nReadProcLine := ProcLine( 1 )
   oGetList:nSaveCursor := SetCursor( SC_NONE )
   oGetList:nNextGet := nPos

   oSaved := __GetListActive()
   __GetListSetActive( oGetList )
   __GetListLast( oGetList )

   oGetList:nPos := oGetList:Settle( nPos, .T. )

   oGetMsg := GetMssgLine():New( nMsgRow, nMsgLeft, nMsgRight, cMsgColor )
   IF oGetMsg:Flag
      cColor := SetColor( oGetMsg:Color )
      Scroll( oGetMsg:Row, oGetMsg:Left, oGetMsg:Row, oGetMsg:Right )
      SetColor( cColor )
      oGetMsg:SaveScreen()
   ENDIF

   oGetList:nHitCode := 0
   oGetList:nMenuID := 0

   DO WHILE oGetList:nPos != 0
      oGetList:oGet := oGetList:aGetList[ oGetList:nPos ]
      oGetList:PostActiveGet()
      IF ValType( oGetList:oGet:Reader ) == "B"
         Eval( oGetList:oGet:Reader, oGetList:oGet, oGetList, oMenu, oGetMsg )
      ELSE
         oGetList:Reader( oMenu, oGetMsg )
      ENDIF
      oGetList:nPos := oGetList:Settle( , .F. )
   ENDDO

   IF oGetMsg:Flag
      oGetMsg:RestScreen()
   ENDIF

   __GetListSetActive( oSaved )
   SetPos( MaxRow() - 1, 0 )
   SetCursor( oGetList:nSaveCursor )

   RETURN oGetList:lUpdated

/* The reader of @ GET … TBROWSE. */
PROCEDURE TBReader( oGet, oGetList, oMenu, oGetMsg )

   oGetList:TBReader( oGet, oMenu, oGetMsg )

   RETURN

/* The reader of @ GET … CHECKBOX, LISTBOX, PUSHBUTTON and RADIOGROUP. */
PROCEDURE GuiReader( oGet, oGetList, oMenu, oGetMsg )

   oGetList:GuiReader( oGet, oMenu, oGetMsg )

   RETURN

PROCEDURE GuiApplyKey( oGet, nKey, oMenu, oGetMsg )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      oGetList:GuiApplyKey( oGetList:oGet:Control, nKey, oMenu, oGetMsg )
   ENDIF

   RETURN

FUNCTION GuiGetPreValidate( oGet, oGui, oGetMsg )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      RETURN oGetList:GuiPreValidate( oGui, oGetMsg )
   ENDIF

   RETURN .F.

FUNCTION GuiGetPostValidate( oGet, oGui, oGetMsg )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      RETURN oGetList:GuiPostValidate( oGui, oGetMsg )
   ENDIF

   RETURN .F.

/* As in xHarbour, GetReader() only sends :Reader to the GET. */
PROCEDURE GetReader( oGet )

   oGet:Reader()

   RETURN

FUNCTION GetActive( oGet )

   STATIC s_oDefault

   LOCAL oGetList := __GetListActive()

   IF oGetList == NIL
      IF PCount() >= 1
         s_oDefault := oGet
      ENDIF
      RETURN s_oDefault
   ENDIF
   IF PCount() >= 1
      RETURN oGetList:GetActive( oGet )
   ENDIF

   RETURN oGetList:GetActive()

PROCEDURE GetDoSetKey( bKeyBlock, oGet )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      oGetList:GetDoSetKey( bKeyBlock )
   ENDIF

   RETURN

PROCEDURE GetApplyKey( oGet, nKey )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      oGetList:GetApplyKey( nKey )
   ENDIF

   RETURN

FUNCTION GetPreValidate( oGet )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      RETURN oGetList:GetPreValidate()
   ENDIF

   RETURN .F.

FUNCTION GetPostValidate( oGet )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      RETURN oGetList:GetPostValidate()
   ENDIF

   RETURN .F.

FUNCTION ReadUpdated( lUpdated )

   LOCAL oGetList := __GetListLast()

   IF oGetList != NIL
      IF PCount() >= 1
         RETURN oGetList:ReadUpdated( lUpdated )
      ENDIF
      RETURN oGetList:ReadUpdated()
   ENDIF

   RETURN .F.

FUNCTION Updated()

   LOCAL oGetList := __GetListLast()

   IF oGetList != NIL
      RETURN oGetList:lUpdated
   ENDIF

   RETURN .F.

FUNCTION ReadKill( lKill )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF PCount() >= 1
         RETURN oGetList:KillRead( lKill )
      ENDIF
      RETURN oGetList:KillRead()
   ENDIF

   RETURN .F.

PROCEDURE __KillRead()

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      oGetList:KillRead( .T. )
   ENDIF

   RETURN

PROCEDURE __SetFormat( bFormat )

   LOCAL oGetList := __GetListActive()

   s_bFormat := iif( ValType( bFormat ) == "B", bFormat, NIL )

   IF oGetList != NIL
      IF ValType( bFormat ) == "B"
         oGetList:SetFormat( bFormat, .T. )
      ELSE
         oGetList:SetFormat( , .T. )
      ENDIF
   ENDIF

   RETURN

FUNCTION ReadFormat( bFormat )

   LOCAL oGetList := __GetListActive()

   IF oGetList != NIL
      IF PCount() >= 1
         RETURN oGetList:SetFormat( bFormat, .T. )
      ENDIF
      RETURN oGetList:SetFormat( , .F. )
   ENDIF

   RETURN NIL

/* The VALID block of @ … GET … RANGE: shows "Range: low - high" on the
   scoreboard until a key is pressed. */
FUNCTION RangeCheck( oGet, xDummy, xLow, xHigh )

   LOCAL xValue, cMessage, nRow, nCol, nAt

   ( xDummy )

   IF ! oGet:Changed
      RETURN .T.
   ENDIF

   xValue := oGet:VarGet()
   IF xValue >= xLow .AND. xValue <= xHigh
      RETURN .T.
   ENDIF

   IF Set( _SET_SCOREBOARD )
      cMessage := Left( NationMsg( MSG_RANGE_FROM ) + LTrim( Transform( xLow, "" ) ) + ;
         NationMsg( MSG_RANGE_TO ) + LTrim( Transform( xHigh, "" ) ), MaxCol() )
      nAt := Min( 60, MaxCol() - Len( cMessage ) )
      nRow := Row()
      nCol := Col()
      DispOutAt( SCORE_ROW, nAt, cMessage )
      SetPos( nRow, nCol )
      DO WHILE NextKey() == 0
      ENDDO
      DispOutAt( SCORE_ROW, nAt, Space( Len( cMessage ) ) )
      SetPos( nRow, nCol )
   ENDIF

   RETURN .F.

FUNCTION ReadVar( cVarName )

   STATIC s_cVarName := ""

   LOCAL cOld

   IF __GetListActive() != NIL
      RETURN __GetListActive():ReadVar( cVarName )
   ENDIF

   cOld := s_cVarName
   IF ValType( cVarName ) == "C"
      s_cVarName := cVarName
   ENDIF

   RETURN cOld

/* The Clipper 5 code of the key that ended READ (+256 when updated). */
FUNCTION ReadKey()

   LOCAL nKey := LastKey()

   DO CASE
   CASE nKey == K_UP
      nKey := 4
   CASE nKey == K_DOWN
      nKey := 5
   CASE nKey == K_PGUP
      nKey := 6
   CASE nKey == K_PGDN
      nKey := 7
   CASE nKey == K_CTRL_PGUP
      nKey := 34
   CASE nKey == K_CTRL_PGDN
      nKey := 35
   CASE nKey == K_ESC
      nKey := 12
   CASE nKey == K_CTRL_W
      nKey := 14
   CASE nKey == K_ENTER .OR. nKey >= K_SPACE
      nKey := 15
   OTHERWISE
      RETURN 0
   ENDCASE

   IF Updated()
      nKey += 256
   ENDIF

   RETURN nKey

FUNCTION ReadExit( lExit )

   IF ValType( lExit ) == "L"
      RETURN Set( _SET_EXIT, lExit )
   ENDIF

   RETURN Set( _SET_EXIT )

FUNCTION ReadInsert( lInsert )

   IF ValType( lInsert ) == "L"
      RETURN Set( _SET_INSERT, lInsert )
   ENDIF

   RETURN Set( _SET_INSERT )

PROCEDURE __GetListSetActive( oGetList )

   IF s_oActive != NIL
      s_oActive:lHasFocus := .F.
   ENDIF
   s_oActive := oGetList
   IF s_oActive != NIL
      s_oActive:lHasFocus := .T.
   ENDIF

   RETURN

FUNCTION __GetListActive()

   RETURN s_oActive

FUNCTION __GetListLast( oGetList )

   IF oGetList != NIL
      s_oLast := oGetList
   ENDIF

   RETURN s_oLast

/* The GET of @ … GET for a variable (the compiler turns _GET_() into
   this); without a block the name is resolved now. */
FUNCTION __Get( bSetGet, cVarName, cPicture, bValid, bWhen )

   LOCAL oGet

   IF bSetGet == NIL
      IF Upper( Left( cVarName, 3 ) ) == "M->"
         cVarName := SubStr( cVarName, 4 )
         bSetGet := {| x | iif( x == NIL, __mvGet( cVarName ), __mvPut( cVarName, x ) ) }
      ELSEIF FieldPos( cVarName ) > 0
         bSetGet := &( "{|_1| IIF( _1 == NIL, FIELD->" + cVarName + ", FIELD->" + cVarName + " := _1 ) }" )
      ELSEIF __mvExist( cVarName )
         bSetGet := {| x | iif( x == NIL, __mvGet( cVarName ), __mvPut( cVarName, x ) ) }
      ELSE
         bSetGet := &( "{|_1| IIF( _1 == NIL, " + cVarName + ", " + cVarName + " := _1 ) }" )
      ENDIF
   ENDIF

   oGet := Get():New( , , bSetGet, cVarName, cPicture )
   oGet:PreBlock := bWhen
   oGet:PostBlock := bValid

   RETURN oGet

/* The GET of @ … GET for an array element: bGetArray returns the array,
   aIndex holds the subscripts. */
FUNCTION __GetA( bGetArray, cVarName, cPicture, bValid, bWhen, aIndex )

   LOCAL oGet

   IF bGetArray == NIL
      IF Upper( Left( cVarName, 3 ) ) == "M->"
         cVarName := SubStr( cVarName, 4 )
         bGetArray := {|| __mvGet( cVarName ) }
      ELSEIF FieldPos( cVarName ) > 0
         bGetArray := &( "{|| FIELD->" + cVarName + " }" )
      ELSEIF __mvExist( cVarName )
         bGetArray := {|| __mvGet( cVarName ) }
      ELSE
         bGetArray := &( "{|| " + cVarName + " }" )
      ENDIF
   ENDIF

   oGet := Get():New( , , bGetArray, cVarName, cPicture )
   oGet:SubScript := aIndex
   oGet:PreBlock := bWhen
   oGet:PostBlock := bValid

   RETURN oGet

/* Width of a caption without its accelerator marker. */
FUNCTION __CapLength( cCaption )

   LOCAL nLen, nAt

   IF cCaption == NIL
      cCaption := ""
   ENDIF
   nLen := Len( cCaption )
   nAt := At( "&", cCaption )
   IF nAt > 0 .AND. nAt < nLen
      nLen--
   ENDIF

   RETURN nLen

/* The texts of the Clipper nation module, English. */
FUNCTION NationMsg( nMsg )

   STATIC s_aMsg := { "Database Files    # Records    Last Update     Size", ;
      "Do you want more samples?", "Page No.", "** Subtotal **", ;
      "* Subsubtotal *", "*** Total ***", "Ins", "   ", "Invalid date", ;
      "Range: ", " - ", "Y/N", "INVALID EXPRESSION" }

   IF ValType( nMsg ) == "N" .AND. nMsg >= 1 .AND. nMsg <= Len( s_aMsg )
      RETURN s_aMsg[ nMsg ]
   ENDIF

   RETURN ""

/* The n-th color pair of a color string. */
FUNCTION GetClrPair( cColor, nPair )

   RETURN hb_ColorIndex( cColor, nPair - 1 )

/* A message line of READ … MSG AT. */
CREATE CLASS MssgLine

   VAR Flag
   VAR Row
   VAR Left
   VAR Right
   VAR Color
   VAR aMsg

   METHOD New( nRow, nLeft, nRight, cColor )
   METHOD SaveScreen()
   METHOD Show( cMsg )
   METHOD RestScreen()
   MESSAGE Erase() METHOD RestScreen()

   PROTECTED:

   VAR ScreenSaved

ENDCLASS

METHOD New( nRow, nLeft, nRight, cColor ) CLASS MssgLine

   ::Row := nRow
   ::Left := nLeft
   ::Right := nRight
   ::Color := cColor
   ::Flag := ValType( nRow ) == "N" .AND. ValType( nLeft ) == "N" .AND. ValType( nRight ) == "N"
   IF ValType( cColor ) != "C"
      ::Color := GetClrPair( SetColor(), 1 )
   ENDIF
   ::aMsg := { ::Flag, nRow, nLeft, nRight, ::Color, , , , , }

   RETURN Self

METHOD SaveScreen() CLASS MssgLine

   ::ScreenSaved := SaveScreen( ::Row, ::Left, ::Row, ::Right )

   RETURN Self

METHOD RestScreen() CLASS MssgLine

   IF ::ScreenSaved != NIL
      RestScreen( ::Row, ::Left, ::Row, ::Right, ::ScreenSaved )
   ENDIF

   RETURN Self

METHOD Show( cMsg ) CLASS MssgLine

   LOCAL nRow, nCol

   IF ::Right == NIL
      RETURN Self
   ENDIF
   nRow := Row()
   nCol := Col()
   /* An @ … SAY (moves the cursor), not DispOutAt(): the stream drivers
      show the difference. */
   DevPos( ::Row, ::Left )
   DevOut( PadC( cMsg, ::Right - ::Left + 1 ), ::Color )
   SetPos( nRow, nCol )

   RETURN Self

CREATE CLASS GetMssgLine FROM MssgLine

   METHOD Show( oGet )

ENDCLASS

METHOD Show( oGet ) CLASS GetMssgLine

   LOCAL cMsg := iif( ValType( oGet:Control ) == "O", oGet:Control:Message, oGet:Message )

   IF ! Empty( cMsg )
      ::Super:Show( cMsg )
   ENDIF

   RETURN Self
