/*
 * clip53.prg – helper functions of Clipper 5.3 that its own browse, READ
 * and menu system use and programs call as well (part of the rHarbour
 * library).
 *
 * Written for rHarbour; the functions behave as those of xHarbour
 * (source/rtl/getsys.prg) and Harbour (source/rtl/color53.prg, gui.prg,
 * getsys53.prg, tbrowsys.prg, menusys.prg, einstvar.prg).
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (src/rtl/color53.prg, einstv52.prg)
 * and were changed for rHarbour in 2026:
 *
 * Copyright 2003 Walter Negro <anegro@overnet.com.ar>
 * Copyright 2007 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "common.ch"
#include "error.ch"
#include "set.ch"

/* The message line ShowGetMsg() has drawn last. */
STATIC s_oShown

/* ---- colour strings -------------------------------------------------- */

/* Position of the n-th colour of a colour string, 0 without it. */
FUNCTION GetPairPos( cColor, nPair )

   LOCAL nPos := 1, nComma, n

   FOR n := 2 TO nPair
      nComma := hb_At( ",", cColor, nPos )
      IF nComma == 0
         RETURN 0
      ENDIF
      nPos := nComma + 1
   NEXT

   RETURN nPos

FUNCTION GetPairLen( cColor, nPair )

   LOCAL nPos := GetPairPos( cColor, nPair ), nComma

   IF nPos == 0
      RETURN 0
   ENDIF
   nComma := hb_At( ",", cColor, nPos )

   RETURN iif( nComma == 0, Len( cColor ) + 1, nComma ) - nPos

/* The colour string with the n-th colour changed, "" without it. */
FUNCTION SetClrPair( cColor, nPair, cNew )

   LOCAL nPos := GetPairPos( cColor, nPair )

   IF nPos == 0
      RETURN ""
   ENDIF

   RETURN Left( cColor, nPos - 1 ) + cNew + SubStr( cColor, nPos + GetPairLen( cColor, nPair ) )

FUNCTION GetClrFore( cPair )

   LOCAL nSlash := At( "/", cPair )

   RETURN iif( nSlash == 0, "", Left( cPair, nSlash - 1 ) )

FUNCTION GetClrBack( cPair )

   LOCAL nSlash := At( "/", cPair )

   RETURN iif( nSlash == 0, "", SubStr( cPair, nSlash + 1 ) )

/*
 * ApplyDefau( cColor, xDefault1, ... ): fills the missing colours of a
 * control. A default is a colour or the number of a colour of SetColor().
 */
FUNCTION ApplyDefau( ... )

   LOCAL aArgs := hb_AParams(), cColor, cSet := SetColor(), cPair, cDefault, n
   LOCAL cFore, cBack

   IF Empty( aArgs )
      RETURN ""
   ENDIF
   cColor := aArgs[ 1 ]
   FOR n := 2 TO Len( aArgs )
      cDefault := aArgs[ n ]
      IF HB_ISNUMERIC( cDefault )
         cDefault := PairAt( cSet, cDefault )
      ENDIF
      cPair := PairAt( cColor, n - 1 )
      IF "/" $ cPair
         cFore := GetClrFore( cPair )
         cBack := GetClrBack( cPair )
         cDefault := iif( cFore == "", GetClrFore( cDefault ), cFore ) + "/" + ;
            iif( cBack == "", GetClrBack( cDefault ), cBack )
      ENDIF
      cColor := SetClrPair( cColor, n - 1, cDefault )
   NEXT

   RETURN cColor

STATIC FUNCTION PairAt( cColor, nPair )

   LOCAL nPos := GetPairPos( cColor, nPair )

   RETURN iif( nPos == 0, "", SubStr( cColor, nPos, GetPairLen( cColor, nPair ) ) )

/* Default colours of the controls: fixed ones while SetColor() has not
   been changed, otherwise taken from it. */

FUNCTION RadGrDefCo( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "W/N", "W/N", "W+/N" ), ;
      ApplyDefau( cColor, 3, 1, 4 ) )

FUNCTION RadItDefCo( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "W/N", "W+/N", "W+/N", "N/W", "W/N", "W/N", "W+/N" ), ;
      ApplyDefau( cColor, 5, 5, 2, 2, 1, 1, 4 ) )

FUNCTION ListBDefCo( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "W/N", "W+/N", "W+/N", "N/W", "W/N", "W/N", "W+/N" ), ;
      ApplyDefau( cColor, 5, 5, 5, 2, 3, 1, 4 ) )

FUNCTION ComboDefCo( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "W/N", "W+/N", "W+/N", "N/W", "W/N", "W/N", "W+/N", "W/N" ), ;
      ApplyDefau( cColor, 5, 5, 5, 2, 3, 1, 4, 1 ) )

FUNCTION CheckDefCo( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "W/N", "W+/N", "W/N", "W+/N" ), ;
      ApplyDefau( cColor, 5, 2, 1, 4 ) )

FUNCTION ButtnDefCo( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "W/N", "N/W", "W+/N", "W+/N" ), ;
      ApplyDefau( cColor, 5, 2, 1, 4 ) )

FUNCTION MenuDefCol( cColor )
   RETURN iif( IsDefColor(), ;
      ApplyDefau( cColor, "N/W", "W/N", "W+/W", "W+/N", "N+/W", "W/N" ), ;
      ApplyDefau( cColor, 5, 2, 4, 2, 1, 3 ) )

/* ---- numbers and screen ------------------------------------------------ */

/* Number of digits of a number without leading spaces, 0 for others. */
FUNCTION LenNum( nNumber )
   RETURN iif( HB_ISNUMERIC( nNumber ), Len( LTrim( Str( nNumber ) ) ), 0 )

FUNCTION SetTypeahead( nKeys )
   RETURN Set( _SET_TYPEAHEAD, nKeys )

/* A graphic video mode is on; never in a text terminal. */
FUNCTION _IsGraphic()

   LOCAL nMode := Set( _SET_VIDEOMODE )

   RETURN HB_ISNUMERIC( nMode ) .AND. nMode != 0 .AND. nMode != 3

FUNCTION _SetVideoMode( nMode )

   HB_SYMBOL_UNUSED( nMode )

   RETURN 0

/* Number of the foreground colour; as in Clipper only capital letters
   are known. */
FUNCTION _GetNumCol( cColor )

   LOCAL nEnd

   FOR EACH nEnd IN { At( "/", cColor ), At( ",", cColor ) }
      IF nEnd > 0
         cColor := Left( cColor, nEnd - 1 )
      ENDIF
   NEXT

   RETURN AScan( { "B", "G", "BG", "R", "RB", "GR", "W", "N+", "B+", "G+", ;
      "BG+", "R+", "RB+", "GR+", "W+" }, {| c | c == cColor } )

/* Width of a menu item. */
FUNCTION __CapMetrics( oItem )
   RETURN __CapLength( oItem:Caption ) + iif( oItem:IsPopUp(), 3, 2 )

/* ---- READ, browses and menus ------------------------------------------- */

FUNCTION TApplyKey( nKey, oBrowse )
   RETURN oBrowse:ApplyKey( nKey )

/* aGetList is not used, as in xHarbour. */
PROCEDURE TBApplyKey( oGet, oBrowse, aGetList, nKey, oGetMsg )

   LOCAL oGetList := __GetListActive()

   HB_SYMBOL_UNUSED( aGetList )
   IF oGetList != NIL
      IF oGet != NIL
         oGetList:oGet := oGet
      ENDIF
      oGetList:TBApplyKey( oGet, oBrowse, nKey, NIL, oGetMsg )
   ENDIF

   RETURN

FUNCTION GuiPreValidate( oGet, oGui, oGetMsg )
   RETURN GuiGetPreValidate( oGet, oGui, oGetMsg )

FUNCTION GuiPostValidate( oGet, oGui, oGetMsg )
   RETURN GuiGetPostValidate( oGet, oGui, oGetMsg )

/* The message of a GET; xMsg is the message line of READ or the array
   { lOn, nRow, nLeft, nRight, cColor } of Clipper. */
PROCEDURE ShowGetMsg( oGet, xMsg )

   LOCAL oLine, oGetList := __GetListActive()

   IF oGetList != NIL .AND. ( oLine := MessageLine( xMsg ) ) != NIL
      IF oGet == NIL
         oGet := oGetList:oGet
      ENDIF
      s_oShown := oLine
      oLine:SaveScreen()
      oLine:Show( oGet )
   ENDIF

   RETURN

PROCEDURE EraseGetMsg( oGet, xMsg )

   LOCAL nRow := Row(), nCol := Col()

   HB_SYMBOL_UNUSED( oGet )
   IF __GetListActive() != NIL .AND. MessageLine( xMsg ) != NIL .AND. s_oShown != NIL
      s_oShown:RestScreen()
      s_oShown := NIL
   ENDIF
   SetPos( nRow, nCol )

   RETURN

STATIC FUNCTION MessageLine( xMsg )

   DO CASE
   CASE HB_ISOBJECT( xMsg )
      RETURN xMsg
   CASE HB_ISARRAY( xMsg ) .AND. Len( xMsg ) >= 4 .AND. HB_ISLOGICAL( xMsg[ 1 ] ) .AND. xMsg[ 1 ]
      RETURN GetMssgLine():New( xMsg[ 2 ], xMsg[ 3 ], xMsg[ 4 ], iif( Len( xMsg ) > 4, xMsg[ 5 ], NIL ) )
   ENDCASE

   RETURN NIL

FUNCTION ShowMsg( xMsg, lMode )

   HB_SYMBOL_UNUSED( xMsg )
   HB_SYMBOL_UNUSED( lMode )

   RETURN .F.

/* ReadStats( nItem, [xNew] ): the state of the active READ by the numbers
   of Clipper's Getsys. */
FUNCTION ReadStats( nItem, xNew )

   LOCAL aNames := { "lUpdated", "bFormat", "lKillRead", "lBumpTop", "lBumpBot", ;
      "nLastExitState", "nLastPos", "oActiveGet", "cVarName", "cReadProcName", ;
      "nReadProcLine", "nNextGet", "nHitCode", "nPos", "", "nMenuID", "nSaveCursor" }
   LOCAL oGetList := __GetListActive(), xOld

   IF oGetList != NIL .AND. HB_ISNUMERIC( nItem ) .AND. nItem >= 1 .AND. ;
         nItem <= Len( aNames ) .AND. ! aNames[ nItem ] == ""
      xOld := __objSendMsg( oGetList, aNames[ nItem ] )
      IF PCount() > 1
         __objSendMsg( oGetList, "_" + aNames[ nItem ], xNew )
      ENDIF
   ENDIF

   RETURN xOld

/* Runs the menu item with the shortcut nKey; its number goes to nID. */
FUNCTION IsShortcut( oMenu, nKey, nID )
   RETURN oMenu:IsShortcut( nKey, @nID )

FUNCTION IsQuick( oMenu, nKey, nID )
   RETURN oMenu:IsQuick( nKey, @nID )

/* Clipper 5.3 has these for its browse windows; no version of Harbour
   makes them do anything. */

PROCEDURE TBAddCol()
   RETURN

PROCEDURE TBBBlock()
   RETURN

PROCEDURE TBClose()
   RETURN

PROCEDURE TBCreate()
   RETURN

PROCEDURE TBDelCol()
   RETURN

PROCEDURE TBDisplay()
   RETURN

PROCEDURE TBEditCell()
   RETURN

PROCEDURE TBFBlock()
   RETURN

PROCEDURE TBGoBot()
   RETURN

PROCEDURE TBGoTop()
   RETURN

PROCEDURE TBInsCol()
   RETURN

PROCEDURE TBModal()
   RETURN

PROCEDURE TBSBlock()
   RETURN

PROCEDURE TBSkip()
   RETURN

/* ---- values of instance variables ---------------------------------------- */

/* _eInstVar( oObject, cName, xValue, cType, nSubCode, [bValid] ): the value
   when it has the type and passes the block, otherwise error nSubCode;
   the error block may give another value. */
FUNCTION _eInstVar( oObject, cName, xValue, cType, nSubCode, bValid )
   RETURN __eInstVar53( oObject, cName, xValue, cType, nSubCode, bValid )

FUNCTION __eInstVar53( oObject, cName, xValue, cType, nSubCode, bValid )

   IF ! ValType( xValue ) == cType .OR. ;
         ( bValid != NIL .AND. ! Eval( bValid, oObject, xValue ) )
      RETURN InstVarError( oObject, cName, xValue, cType, nSubCode )
   ENDIF

   RETURN xValue

/* The same with limits; with both only the upper one counts, as in
   Clipper 5.2. */
FUNCTION __eInstVar52( oObject, cName, xValue, cType, nSubCode, xMin, xMax )

   LOCAL lGood := ValType( xValue ) == cType

   IF lGood
      IF xMax != NIL
         lGood := xValue <= xMax
      ELSEIF xMin != NIL
         lGood := xValue >= xMin
      ENDIF
   ENDIF

   RETURN iif( lGood, xValue, InstVarError( oObject, cName, xValue, cType, nSubCode ) )

STATIC FUNCTION InstVarError( oObject, cName, xValue, cType, nSubCode )

   LOCAL oError := ErrorNew()

   oError:Description := hb_langErrMsg( EG_ARG )
   oError:GenCode := EG_ARG
   oError:Severity := ES_ERROR
   oError:CanSubstitute := .T.
   oError:SubSystem := oObject:ClassName()
   oError:Operation := cName
   oError:SubCode := nSubCode
   oError:Args := { xValue }
   xValue := Eval( ErrorBlock(), oError )
   IF ! ValType( xValue ) == cType
      __errInHandler()
   ENDIF

   RETURN xValue

/* Whether SetColor() still has the colours of the start. */
FUNCTION IsDefColor()
   RETURN Upper( SetColor() ) == "W/N,N/W,N/N,N/N,N/W"
