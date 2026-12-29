/*
 * menusys.prg – the menus of Clipper 5.3: HBMenuItem, PopUpMenu,
 * TopBarMenu, MenuModal() and the menu message line (part of the
 * rHarbour library).
 *
 * Written for rHarbour after the behavior of Clipper 5.3 and xHarbour
 * (source/rtl/tmenuitm.prg, tpopup.prg, ttopbar.prg, mssgline.prg), with
 * HB_COMPAT_C53 and HB_EXTENSION on as in xHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/tmenuitm.prg,
 * tpopup.prg, ttopbar.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Jose Lalin <dezac@corevia.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "box.ch"
#include "button.ch"
#include "color.ch"
#include "getexit.ch"
#include "inkey.ch"
#include "setcurs.ch"

#define MENU_COLORS   "N/W,W/N,W+/W,W+/N,N+/W,W/N"

/* The deepest menu nesting kept by TopBarMenu:Modal(). */
#define MAX_LEVELS    16

/* MenuItem( cCaption, bData | oPopUp, nShortcut, cMessage, nID ) */
FUNCTION MenuItem( cCaption, xData, nShortcut, cMsg, nID )

   RETURN HBMenuItem():New( cCaption, xData, nShortcut, cMsg, nID )

CREATE CLASS HBMenuItem

   VAR ClassName INIT "MENUITEM"
   VAR Caption   INIT ""
   VAR Cargo
   VAR Checked   INIT .F.
   VAR Column    INIT 0
   VAR Data
   VAR Enabled
   VAR ID
   VAR Message
   VAR Row       INIT 0
   VAR Shortcut
   VAR Style     INIT HB_TMENUITEM_STYLE

   METHOD New( cCaption, xData, nShortcut, cMsg, nID )
   METHOD IsPopUp()

ENDCLASS

METHOD New( cCaption, xData, nShortcut, cMsg, nID ) CLASS HBMenuItem

   LOCAL lSeparator

   ::Caption  := iif( cCaption == NIL, "", cCaption )
   lSeparator := ( ::Caption == MENU_SEPARATOR )
   /* A separator has no action. */
   ::Data     := iif( lSeparator .AND. ValType( xData ) $ "BO", NIL, xData )
   ::Checked  := .F.
   ::Column   := 0
   ::Enabled  := ! lSeparator
   ::ID       := iif( nID == NIL, 0, nID )
   ::Message  := iif( cMsg == NIL, "", cMsg )
   ::Row      := 0
   ::Shortcut := iif( nShortcut == NIL, 0, nShortcut )
   ::Style    := HB_TMENUITEM_STYLE

   RETURN Self

METHOD IsPopUp() CLASS HBMenuItem

   RETURN ValType( ::Data ) == "O" .AND. ::Data:ClassName() == "POPUPMENU"

/* The caption without the accelerator mark. */
STATIC FUNCTION PlainCaption( oItem )

   RETURN StrTran( oItem:Caption, "&", "" )

/* The letter of a key as PopUpMenu:GetAccel() compares it: the low byte
   of the key code, as Chr() takes it. */
STATIC FUNCTION KeyLetter( nKey )

   LOCAL n := nKey % 256

   IF n < 0
      n += 256
   ENDIF

   RETURN Upper( Chr( n ) )

/* The letter of an Alt+letter key, "" for other keys. */
STATIC FUNCTION AltLetter( nKey )

   IF nKey >= K_ALT_Q .AND. nKey <= K_ALT_M
      /* The Alt+letter codes follow the keyboard rows (q w e r t …). */
      SWITCH nKey
      CASE K_ALT_A ; RETURN "A"
      CASE K_ALT_B ; RETURN "B"
      CASE K_ALT_C ; RETURN "C"
      CASE K_ALT_D ; RETURN "D"
      CASE K_ALT_E ; RETURN "E"
      CASE K_ALT_F ; RETURN "F"
      CASE K_ALT_G ; RETURN "G"
      CASE K_ALT_H ; RETURN "H"
      CASE K_ALT_I ; RETURN "I"
      CASE K_ALT_J ; RETURN "J"
      CASE K_ALT_K ; RETURN "K"
      CASE K_ALT_L ; RETURN "L"
      CASE K_ALT_M ; RETURN "M"
      CASE K_ALT_N ; RETURN "N"
      CASE K_ALT_O ; RETURN "O"
      CASE K_ALT_P ; RETURN "P"
      CASE K_ALT_Q ; RETURN "Q"
      CASE K_ALT_R ; RETURN "R"
      CASE K_ALT_S ; RETURN "S"
      CASE K_ALT_T ; RETURN "T"
      CASE K_ALT_U ; RETURN "U"
      CASE K_ALT_V ; RETURN "V"
      CASE K_ALT_W ; RETURN "W"
      CASE K_ALT_X ; RETURN "X"
      CASE K_ALT_Y ; RETURN "Y"
      CASE K_ALT_Z ; RETURN "Z"
      ENDSWITCH
   ENDIF

   RETURN ""

/* The position of the item whose accelerator ("&x") is cLetter. */
STATIC FUNCTION FindAccel( aItems, cLetter )

   LOCAL n, nAt, oItem

   IF ! Empty( cLetter )
      FOR n := 1 TO Len( aItems )
         oItem := aItems[ n ]
         nAt := At( "&", oItem:Caption )
         IF nAt > 0 .AND. oItem:Enabled .AND. Upper( SubStr( oItem:Caption, nAt + 1, 1 ) ) == cLetter
            RETURN n
         ENDIF
      NEXT
   ENDIF

   RETURN 0

/* Popup( nTop, nLeft, nBottom, nRight ) */
FUNCTION Popup( nTop, nLeft, nBottom, nRight )

   RETURN PopUpMenu():New( nTop, nLeft, nBottom, nRight )

CREATE CLASS PopUpMenu

   VAR ClassName INIT "POPUPMENU"
   VAR aItems    INIT {}
   VAR Border    INIT B_SINGLE + SEPARATOR_SINGLE
   VAR Bottom
   VAR Cargo
   VAR ColorSpec INIT MENU_COLORS
   VAR Current   INIT 0
   VAR ItemCount INIT 0
   VAR Left
   VAR Right
   VAR Top
   VAR Width     INIT 0
   VAR Shadowed  INIT .F.

   METHOD New( nTop, nLeft, nBottom, nRight )
   METHOD AddItem( oItem )
   METHOD Close( lClose )
   METHOD DelItem( nPos )
   METHOD Display()
   METHOD GetAccel( nKey )
   METHOD GetFirst()
   METHOD GetItem( nPos )
   METHOD GetLast()
   METHOD GetNext()
   METHOD GetPrev()
   METHOD GetShortct( nKey )
   METHOD HitTest( nRow, nCol )
   METHOD InsItem( nPos, oItem )
   METHOD IsOpen()
   METHOD Open()
   METHOD Select( nPos )
   METHOD SetItem( nPos, oItem )
   METHOD SetCoors( nRow, nCol, lTop )
   METHOD IsShortcut( nKey, nID )
   METHOD IsQuick( nKey, nID )

   PROTECTED:

   VAR lOpened   INIT .F.
   VAR cSaved    INIT ""

   METHOD Selectable( n )
   METHOD Widen( oItem )

ENDCLASS

/* Without coordinates (-1) the TopBarMenu places the popup under its
   item. */
METHOD New( nTop, nLeft, nBottom, nRight ) CLASS PopUpMenu

   ::aItems    := {}
   ::Border    := B_SINGLE + SEPARATOR_SINGLE
   ::Top       := iif( nTop == NIL, -1, nTop )
   ::Left      := iif( nLeft == NIL, -1, nLeft )
   ::Bottom    := iif( nBottom == NIL, 0, nBottom )
   ::Right     := iif( nRight == NIL, 0, nRight )
   ::ColorSpec := MENU_COLORS
   ::Current   := 0
   ::ItemCount := 0
   ::Width     := 0
   ::lOpened   := .F.
   ::cSaved    := ""
   ::Shadowed  := .F.

   RETURN Self

/* The width grows to the longest caption plus the frame and the marks. */
METHOD Widen( oItem ) CLASS PopUpMenu

   ::Width := Max( ::Width, Len( PlainCaption( oItem ) ) + 4 )

   RETURN Self

METHOD AddItem( oItem ) CLASS PopUpMenu

   AAdd( ::aItems, oItem )
   ::ItemCount++
   ::Widen( oItem )

   RETURN Self

METHOD InsItem( nPos, oItem ) CLASS PopUpMenu

   LOCAL n

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      AAdd( ::aItems, NIL )
      AIns( ::aItems, nPos )
      ::aItems[ nPos ] := oItem
      ::ItemCount++
      FOR n := 1 TO ::ItemCount
         ::Widen( ::aItems[ n ] )
      NEXT
   ENDIF

   RETURN Self

METHOD DelItem( nPos ) CLASS PopUpMenu

   LOCAL n

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ADel( ::aItems, nPos )
      ASize( ::aItems, Len( ::aItems ) - 1 )
      ::ItemCount--
      FOR n := 1 TO ::ItemCount
         ::Widen( ::aItems[ n ] )
      NEXT
   ENDIF

   RETURN Self

METHOD SetItem( nPos, oItem ) CLASS PopUpMenu

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ::aItems[ nPos ] := oItem
      ::Widen( oItem )
   ENDIF

   RETURN Self

METHOD GetItem( nPos ) CLASS PopUpMenu

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      RETURN ::aItems[ nPos ]
   ENDIF

   RETURN NIL

/* An enabled item that is not a separator. */
METHOD Selectable( n ) CLASS PopUpMenu

   RETURN ::aItems[ n ]:Enabled .AND. !( ::aItems[ n ]:Caption == MENU_SEPARATOR )

METHOD GetFirst() CLASS PopUpMenu

   LOCAL n

   FOR n := 1 TO ::ItemCount
      IF ::Selectable( n )
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD GetLast() CLASS PopUpMenu

   LOCAL n

   FOR n := ::ItemCount TO 1 STEP -1
      IF ::Selectable( n )
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD GetNext() CLASS PopUpMenu

   LOCAL n

   FOR n := ::Current + 1 TO ::ItemCount
      IF ::Selectable( n )
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD GetPrev() CLASS PopUpMenu

   LOCAL n

   FOR n := ::Current - 1 TO 1 STEP -1
      IF ::Selectable( n )
         RETURN n
      ENDIF
   NEXT

   RETURN 0

/* The enabled item whose accelerator is the letter of nKey. */
METHOD GetAccel( nKey ) CLASS PopUpMenu

   RETURN FindAccel( ::aItems, KeyLetter( nKey ) )

/* The enabled item whose shortcut is nKey; a shortcut given as a string
   becomes the code of its first character. */
METHOD GetShortct( nKey ) CLASS PopUpMenu

   LOCAL n, oItem

   FOR n := 1 TO ::ItemCount
      oItem := ::aItems[ n ]
      IF ValType( oItem:Shortcut ) == "C"
         oItem:Shortcut := Asc( oItem:Shortcut )
      ENDIF
      IF oItem:Enabled .AND. oItem:Shortcut == nKey
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD HitTest( nRow, nCol ) CLASS PopUpMenu

   LOCAL nItem

   IF nRow == ::Top
      RETURN iif( nCol == ::Left, HTTOPLEFT, iif( nCol == ::Right, HTTOPRIGHT, HTTOP ) )
   ELSEIF nRow == ::Bottom
      RETURN iif( nCol == ::Left, HTBOTTOMLEFT, iif( nCol == ::Right, HTBOTTOMRIGHT, HTBOTTOM ) )
   ELSEIF nRow > ::Top .AND. nRow < ::Bottom
      IF nCol > ::Left .AND. nCol < ::Right
         nItem := nRow - ::Top
         IF nItem <= ::ItemCount .AND. ::Selectable( nItem )
            RETURN nItem
         ENDIF
         RETURN HTSEPARATOR
      ELSEIF nCol == ::Left
         RETURN HTLEFT
      ELSEIF nCol == ::Right
         RETURN HTRIGHT
      ENDIF
   ENDIF

   RETURN HTNOWHERE

METHOD IsOpen() CLASS PopUpMenu

   RETURN ::lOpened

/* Opens the popup: a missing bottom or right edge follows from the items,
   the screen under it is saved. */
METHOD Open() CLASS PopUpMenu

   IF ! ::lOpened
      ::lOpened := .T.
      IF ::Bottom <= ::Top
         ::Bottom := ::Top + ::ItemCount + 1
      ENDIF
      IF ::Right <= ::Left
         ::Right := ::Left + ::Width - 1
      ENDIF
      ::cSaved := SaveScreen( ::Top, ::Left, ::Bottom, ::Right )
      ::Display()
   ENDIF

   RETURN Self

/* Closes the popup (and with lClose the open popup of its current item)
   and restores the screen. */
METHOD Close( lClose ) CLASS PopUpMenu

   LOCAL oItem

   IF ::lOpened
      IF lClose == NIL .OR. lClose
         oItem := ::GetItem( ::Current )
         IF oItem != NIL .AND. oItem:IsPopUp()
            oItem:Data:Close( .T. )
         ENDIF
      ENDIF
      ::Current := 0
      ::lOpened := .F.
      RestScreen( ::Top, ::Left, ::Bottom, ::Right, ::cSaved )
      ::cSaved := NIL
   ENDIF

   RETURN Self

/* Makes an enabled item current; the popup of the previous one closes. */
METHOD Select( nPos ) CLASS PopUpMenu

   LOCAL oItem

   IF nPos >= 1 .AND. nPos <= ::ItemCount .AND. nPos != ::Current .AND. ::aItems[ nPos ]:Enabled
      IF ::lOpened
         oItem := ::GetItem( ::Current )
         IF oItem != NIL .AND. oItem:IsPopUp()
            oItem:Data:Close()
         ENDIF
      ENDIF
      ::Current := nPos
   ENDIF

   RETURN Self

METHOD Display() CLASS PopUpMenu

   LOCAL n, oItem, nRow, nAt, cText, nColor

   DispBegin()

   IF ::Border == NIL
      ::Border := Space( 8 )
   ENDIF
   DispBox( ::Top, ::Left, ::Bottom, ::Right, Left( ::Border, 8 ) + " ", hb_ColorIndex( ::ColorSpec, 5 ) )
   IF ::Shadowed
      hb_Shadow( ::Top + 1, ::Left + 1, ::Bottom + 1, ::Right + 1 )
   ENDIF

   FOR n := 1 TO ::ItemCount
      oItem := ::aItems[ n ]
      nRow := ::Top + oItem:Row + n
      cText := PlainCaption( oItem )
      IF cText == MENU_SEPARATOR
         DispOutAt( nRow, ::Left, SubStr( ::Border, 9, 1 ) + ;
            Replicate( SubStr( ::Border, 10, 1 ), ::Right - ::Left - 1 ) + ;
            SubStr( ::Border, 11, 1 ), hb_ColorIndex( ::ColorSpec, 5 ) )
         LOOP
      ENDIF
      IF ! oItem:Enabled
         nColor := CLR_UNSELECTED
      ELSE
         nColor := iif( n == ::Current, CLR_ENHANCED, CLR_STANDARD )
      ENDIF
      DispOutAt( nRow, ::Left + 1, ;
         iif( oItem:Checked, Left( oItem:Style, 1 ), " " ) + ;
         PadR( cText + " ", ::Width - 4 ) + ;
         iif( oItem:IsPopUp(), SubStr( oItem:Style, 2, 1 ), " " ), ;
         hb_ColorIndex( ::ColorSpec, nColor ) )
      nAt := At( "&", oItem:Caption )
      IF nAt > 0
         IF oItem:Enabled
            nColor := iif( n == ::Current, CLR_BACKGROUND, CLR_BORDER )
         ENDIF
         DispOutAt( nRow, ::Left + nAt + 1, SubStr( cText, nAt, 1 ), hb_ColorIndex( ::ColorSpec, nColor ) )
      ENDIF
   NEXT

   DispEnd()

   RETURN Self

/* Places a popup without coordinates at nRow, nCol, within the screen
   (lTop: the popup of a top bar item, otherwise of a popup item, which
   moves one row down when it does not fit at the right); the popups of
   its items follow. */
METHOD SetCoors( nRow, nCol, lTop ) CLASS PopUpMenu

   LOCAL n, nShift

   IF ::Top == -1 .OR. ::Left == -1
      ::Top    := nRow
      ::Left   := nCol
      ::Bottom := nRow + ::ItemCount + 1
      ::Right  := nCol + ::Width - 1

      IF ::Right > MaxCol()
         nShift := ::Right - MaxCol()
         ::Left -= nShift
         ::Right -= nShift
         IF ! lTop
            ::Top++
            ::Bottom++
         ENDIF
      ENDIF
      IF ::Left < 0
         ::Right -= ::Left
         ::Left := 0
      ENDIF
      IF ::Bottom > MaxRow()
         nShift := ::Bottom - MaxRow()
         ::Top -= nShift
         ::Bottom -= nShift
      ENDIF
      IF ::Top < 0
         ::Bottom -= ::Top
         ::Top := 0
      ENDIF

      FOR n := 1 TO ::ItemCount
         IF ::aItems[ n ]:IsPopUp()
            ::aItems[ n ]:Data:SetCoors( nRow + n, ::Right + 1, .F. )
         ENDIF
      NEXT
   ENDIF

   RETURN Self

/* Runs the item whose shortcut is nKey, looking from the current item
   into the popups of the items too; nID gets the ID of the item. */
METHOD IsShortcut( nKey, nID ) CLASS PopUpMenu

   LOCAL nItem, oItem, n

   IF ( nItem := ::GetShortct( nKey ) ) > 0
      oItem := ::GetItem( nItem )
      IF oItem:Enabled .AND. ! oItem:IsPopUp()
         ::Select( nItem )
         Eval( oItem:Data, oItem )
         nID := oItem:ID
         RETURN .T.
      ENDIF
   ELSEIF ::ItemCount > 0
      nItem := Max( ::Current, 1 )
      FOR n := 1 TO ::ItemCount
         oItem := ::GetItem( nItem )
         IF oItem:Enabled .AND. oItem:IsPopUp() .AND. oItem:Data:IsQuick( nKey, @nID )
            RETURN .T.
         ENDIF
         nItem := iif( nItem == ::ItemCount, 1, nItem + 1 )
      NEXT
   ENDIF

   RETURN .F.

/* IsShortcut() of a popup of an item: from the first item. */
METHOD IsQuick( nKey, nID ) CLASS PopUpMenu

   RETURN QuickShortcut( Self, nKey, @nID )

/* The shortcut search shared by PopUpMenu:IsQuick() and
   TopBarMenu:IsQuick(). */
STATIC FUNCTION QuickShortcut( oMenu, nKey, nID )

   LOCAL nItem, oItem

   IF ( nItem := oMenu:GetShortct( nKey ) ) == 0
      FOR nItem := 1 TO oMenu:ItemCount
         oItem := oMenu:GetItem( nItem )
         IF oItem:Enabled .AND. oItem:IsPopUp() .AND. oItem:Data:IsQuick( nKey, @nID )
            RETURN .T.
         ENDIF
      NEXT
   ELSE
      oItem := oMenu:GetItem( nItem )
      IF ! oItem:IsPopUp() .AND. oItem:Enabled
         oMenu:Select( nItem )
         Eval( oItem:Data, oItem )
         nID := oItem:ID
         RETURN .T.
      ENDIF
   ENDIF

   RETURN .F.

/* MenuModal( oTopBar, nSelection, nMsgRow, nMsgLeft, nMsgRight, cMsgColor, GetList ) */
FUNCTION MenuModal( oTopMenu, nSelection, nMsgRow, nMsgLeft, nMsgRight, cMsgColor, GetList )

   RETURN oTopMenu:Modal( nSelection, nMsgRow, nMsgLeft, nMsgRight, cMsgColor, GetList )

/* TopBar( nRow, nLeft, nRight ) */
FUNCTION TopBar( nRow, nLeft, nRight )

   IF ValType( nRow ) == "N" .AND. ValType( nLeft ) == "N" .AND. ValType( nRight ) == "N"
      RETURN TopBarMenu():New( nRow, nLeft, nRight )
   ENDIF

   RETURN NIL

CREATE CLASS TopBarMenu

   VAR ClassName INIT "TOPBARMENU"
   VAR aItems    INIT {}
   VAR Cargo
   VAR ColorSpec INIT MENU_COLORS
   VAR Current   INIT 0
   VAR ItemCount INIT 0
   VAR Left
   VAR Right
   VAR Row

   /* The state of Modal(): the active menu, the open menus by level. */
   VAR oMenu
   VAR aMenuList
   VAR nMenuLevel
   VAR lOldMsgFlag
   VAR cOldMessage

   METHOD New( nRow, nLeft, nRight )
   METHOD AddItem( oItem )
   METHOD DelItem( nPos )
   METHOD Display()
   METHOD GetAccel( nKey )
   METHOD GetFirst()
   METHOD GetItem( nPos )
   METHOD GetLast()
   METHOD GetNext()
   METHOD GetPrev()
   METHOD GetShortct( nKey )
   METHOD HitTest( nRow, nCol )
   METHOD InsItem( nPos, oItem )
   METHOD Select( nPos )
   METHOD SetItem( nPos, oItem )

   METHOD ModalGet( nSelect, oMsg )
   METHOD Modal( nSelection, nMsgRow, nMsgLeft, nMsgRight, cMsgColor, GetList )
   METHOD IsShortcut( nKey, nID )
   METHOD IsQuick( nKey, nID )
   METHOD PushMenu( lSelect )
   METHOD PopMenu()
   METHOD PopChild( nNewLevel )
   METHOD PopAll()
   METHOD Execute()
   METHOD MHitTest( oNewMenu, nNewLevel, nNewItem )
   METHOD RestoreCursor()

   PROTECTED:

   VAR nOldRow
   VAR nOldCol
   VAR nOldCursor

   METHOD ItemKey( nKey, oMsg, GetList, nReturn )
   METHOD MouseDown( oMsg, GetList, nReturn )
   METHOD MouseMove( oMsg )
   METHOD Run( oMsg, nReturn )

ENDCLASS

METHOD New( nRow, nLeft, nRight ) CLASS TopBarMenu

   ::aItems    := {}
   ::ColorSpec := MENU_COLORS
   ::Current   := 0
   ::ItemCount := 0
   ::Row       := nRow
   ::Left      := nLeft
   ::Right     := nRight

   RETURN Self

/* Items stand one after another, two columns apart. */
METHOD AddItem( oItem ) CLASS TopBarMenu

   LOCAL oLast

   IF ::ItemCount == 0
      oItem:Column := ::Left
   ELSE
      oLast := ATail( ::aItems )
      oItem:Column := oLast:Column + Len( PlainCaption( oLast ) ) + 2
   ENDIF
   AAdd( ::aItems, oItem )
   ::ItemCount++

   RETURN Self

/* The items from nPos on move to the right. */
METHOD InsItem( nPos, oItem ) CLASS TopBarMenu

   LOCAL n, oPrev

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      AAdd( ::aItems, NIL )
      AIns( ::aItems, nPos )
      ::aItems[ nPos ] := oItem
      ::ItemCount++
      FOR n := nPos TO ::ItemCount
         IF n == 1
            ::aItems[ n ]:Column := ::Left
         ELSE
            oPrev := ::aItems[ n - 1 ]
            ::aItems[ n ]:Column := oPrev:Column + Len( PlainCaption( oPrev ) ) + 2
         ENDIF
      NEXT
   ENDIF

   RETURN Self

/* The columns of the other items stay (as in Clipper and xHarbour). */
METHOD DelItem( nPos ) CLASS TopBarMenu

   IF nPos >= 1 .AND. nPos <= Len( ::aItems )
      ADel( ::aItems, nPos )
      ASize( ::aItems, Len( ::aItems ) - 1 )
      ::ItemCount--
   ENDIF

   RETURN Self

METHOD SetItem( nPos, oItem ) CLASS TopBarMenu

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ::aItems[ nPos ] := oItem
   ENDIF

   RETURN Self

METHOD GetItem( nPos ) CLASS TopBarMenu

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      RETURN ::aItems[ nPos ]
   ENDIF

   RETURN NIL

METHOD GetFirst() CLASS TopBarMenu

   LOCAL n

   FOR n := 1 TO ::ItemCount
      IF ::aItems[ n ]:Enabled
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD GetLast() CLASS TopBarMenu

   LOCAL n

   FOR n := ::ItemCount TO 1 STEP -1
      IF ::aItems[ n ]:Enabled
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD GetNext() CLASS TopBarMenu

   LOCAL n

   FOR n := ::Current + 1 TO ::ItemCount
      IF ::aItems[ n ]:Enabled
         RETURN n
      ENDIF
   NEXT

   RETURN 0

METHOD GetPrev() CLASS TopBarMenu

   LOCAL n

   FOR n := ::Current - 1 TO 1 STEP -1
      IF ::aItems[ n ]:Enabled
         RETURN n
      ENDIF
   NEXT

   RETURN 0

/* The top bar answers Alt+letter. */
METHOD GetAccel( nKey ) CLASS TopBarMenu

   RETURN FindAccel( ::aItems, AltLetter( nKey ) )

/* The item whose shortcut is nKey (enabled or not). */
METHOD GetShortct( nKey ) CLASS TopBarMenu

   LOCAL n

   FOR n := 1 TO ::ItemCount
      IF ::aItems[ n ]:Shortcut == nKey
         RETURN n
      ENDIF
   NEXT

   RETURN 0

/* The enabled item at nRow, nCol, otherwise HTNOWHERE. The hit area of
   an item is as long as its caption with the "&" plus one column. */
METHOD HitTest( nRow, nCol ) CLASS TopBarMenu

   LOCAL n, oItem

   IF nRow == ::Row
      FOR n := 1 TO ::ItemCount
         oItem := ::aItems[ n ]
         IF nCol >= oItem:Column .AND. nCol <= oItem:Column + Len( oItem:Caption ) .AND. oItem:Enabled
            RETURN n
         ENDIF
      NEXT
   ENDIF

   RETURN HTNOWHERE

/* Makes an enabled item current; the popup of the previous one closes.
   Selecting the current item again, a disabled one or none leaves no
   item current. */
METHOD Select( nPos ) CLASS TopBarMenu

   LOCAL oItem

   IF nPos >= 1 .AND. nPos <= ::ItemCount .AND. nPos != ::Current .AND. ::aItems[ nPos ]:Enabled
      oItem := ::GetItem( ::Current )
      IF oItem != NIL .AND. oItem:IsPopUp()
         oItem:Data:Close()
      ENDIF
      ::Current := nPos
   ELSE
      ::Current := 0
   ENDIF

   RETURN Self

/* Draws the bar and the open popup of the current item; places the
   popups without coordinates under their items. */
METHOD Display() CLASS TopBarMenu

   LOCAL nRow := Row(), nCol := Col(), lMouse := MSetCursor( .F. )
   LOCAL n, oItem, nAt, nColor

   DispBegin()

   DispOutAt( ::Row, ::Left, Space( ::Right - ::Left + 1 ), hb_ColorIndex( ::ColorSpec, CLR_STANDARD ) )
   FOR n := 1 TO ::ItemCount
      oItem := ::aItems[ n ]
      IF ! oItem:Enabled
         nColor := CLR_UNSELECTED
      ELSE
         nColor := iif( n == ::Current, CLR_ENHANCED, CLR_STANDARD )
      ENDIF
      DispOutAt( ::Row, oItem:Column, " " + PlainCaption( oItem ) + " ", hb_ColorIndex( ::ColorSpec, nColor ) )
      nAt := At( "&", oItem:Caption )
      IF nAt > 0
         /* Disabled or not (as in xHarbour). */
         DispOutAt( ::Row, oItem:Column + nAt, SubStr( oItem:Caption, nAt + 1, 1 ), ;
            hb_ColorIndex( ::ColorSpec, iif( n == ::Current, CLR_BACKGROUND, CLR_BORDER ) ) )
      ENDIF
      IF oItem:IsPopUp()
         oItem:Data:SetCoors( ::Row + 1, oItem:Column, .T. )
      ENDIF
   NEXT

   oItem := ::GetItem( ::Current )
   IF oItem != NIL .AND. oItem:IsPopUp() .AND. oItem:Data:IsOpen()
      oItem:Data:Display()
   ENDIF

   DevPos( nRow, nCol )
   MSetCursor( lMouse )

   DispEnd()

   RETURN Self

METHOD IsShortcut( nKey, nID ) CLASS TopBarMenu

   RETURN QuickShortcut( Self, nKey, @nID )

METHOD IsQuick( nKey, nID ) CLASS TopBarMenu

   RETURN QuickShortcut( Self, nKey, @nID )

/* The menu of READ MENU: Modal() with the message line of READ. */
METHOD ModalGet( nSelect, oMsg ) CLASS TopBarMenu

   RETURN ::Modal( nSelect, oMsg:Row, oMsg:Left, oMsg:Right, oMsg:Color )

/* Lets the user choose from the menu. nSelection is the top bar item to
   start with; with 0 the first key chooses it (any other key the first
   item). Returns the ID of the item run, 0 for a disabled item, -1 after
   Esc or when the user left for a GET of GetList. */
METHOD Modal( nSelection, nMsgRow, nMsgLeft, nMsgRight, cMsgColor, GetList ) CLASS TopBarMenu

   LOCAL nReturn := 0, oMsg, cColor, nKey, nMask, bKey, oItem
   LOCAL lMore := .T., lLeftDown, nSave, nItem, lSub, oHit, nLevel

   ::nOldRow := Row()
   ::nOldCol := Col()
   ::nOldCursor := SetCursor( SC_NONE )

   oMsg := MenuMssgLine():New( nMsgRow, nMsgLeft, nMsgRight, cMsgColor )
   IF oMsg:Flag
      cColor := SetColor( oMsg:Color )
      /* As @ … CLEAR TO: the cursor goes to the message line. */
      Scroll( oMsg:Row, oMsg:Left, oMsg:Row, oMsg:Right )
      SetPos( oMsg:Row, oMsg:Left )
      SetColor( cColor )
      oMsg:SaveScreen()
   ENDIF

   ::Display()

   nSelection := iif( ValType( nSelection ) == "N", nSelection, 0 )
   DO WHILE nSelection <= 0
      nMask := Set( _SET_EVENTMASK, INKEY_KEYBOARD + INKEY_LDOWN )
      nKey := Inkey( 0 )
      Set( _SET_EVENTMASK, nMask )
      IF nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
         nSelection := ::HitTest( MRow(), MCol() )
      ELSEIF ( nSelection := ::GetAccel( nKey ) ) != 0
      ELSEIF ::IsShortcut( nKey, @nReturn )
         LeaveModal( Self, oMsg, .F. )
         RETURN nReturn
      ELSE
         nSelection := 1
      ENDIF
   ENDDO

   ::Select( nSelection )
   ::Display()

   oItem := ::GetItem( nSelection )
   IF oItem == NIL .OR. ! oItem:Enabled
      LeaveModal( Self, oMsg, .F. )
      RETURN 0
   ENDIF

   ::oMenu := Self
   ::aMenuList := Array( MAX_LEVELS )
   ::nMenuLevel := 1
   ::aMenuList[ 1 ] := Self

   lLeftDown := MLeftDown()
   IF lLeftDown
      /* Started by a click on the item (READ MENU): its popup opens as
         after a click in the menu, so that releasing the button does not
         end the menu. */
      ::PushMenu( .T. )
   ENDIF
   oMsg:Show( Self, .T. )

   DO WHILE lMore
      nKey := Inkey( 0 )
      IF ( bKey := SetKey( nKey ) ) != NIL
         Eval( bKey, ProcName( 1 ), ProcLine( 1 ), "" )
         LOOP
      ENDIF

      DO CASE
      CASE nKey == K_MOUSEMOVE
         IF lLeftDown
            ::MouseMove( oMsg )
         ENDIF

      CASE nKey == K_DOWN
         IF ::oMenu:ClassName() == "TOPBARMENU"
            IF ::PushMenu( .T. )
               oMsg:Show( Self, .T. )
            ENDIF
         ELSE
            nItem := ::oMenu:GetNext()
            ::oMenu:Select( iif( nItem == 0, ::oMenu:GetFirst(), nItem ) )
            ::oMenu:Display()
            oMsg:Show( Self, .T. )
         ENDIF

      CASE nKey == K_UP
         IF ::oMenu:ClassName() != "TOPBARMENU"
            nItem := ::oMenu:GetPrev()
            ::oMenu:Select( iif( nItem == 0, ::oMenu:GetLast(), nItem ) )
            ::oMenu:Display()
            oMsg:Show( Self, .T. )
         ENDIF

      CASE nKey == K_LEFT .OR. nKey == K_RIGHT
         /* Left and right move along the top bar; an open popup closes
            and the popup of the new item opens. */
         IF ( lSub := ::nMenuLevel > 1 )
            ::PopMenu()
         ENDIF
         IF ::oMenu:ClassName() == "TOPBARMENU"
            IF nKey == K_LEFT
               nItem := ::oMenu:GetPrev()
               nItem := iif( nItem == 0, ::oMenu:GetLast(), nItem )
            ELSE
               nItem := ::oMenu:GetNext()
               nItem := iif( nItem == 0, ::oMenu:GetFirst(), nItem )
            ENDIF
            ::oMenu:Select( nItem )
            ::oMenu:Display()
            IF lSub
               ::PushMenu( .T. )
            ENDIF
         ENDIF
         oMsg:Show( Self, .T. )

      CASE nKey == K_ENTER
         IF ::PushMenu( .T. )
            oMsg:Show( Self, .T. )
         ELSE
            nSave := ::Current
            oMsg:Show( Self, .F. )
            nReturn := ::Execute()
            IF nSave == 0
               nSave := 1
               ::Current := 0
            ENDIF
            ::Select( nSave )
            ::Current := 0
            lMore := .F.
         ENDIF

      CASE nKey == K_ESC
         IF ::PopMenu()
            ::oMenu:Display()
            oMsg:Show( Self, .T. )
         ELSE
            IF ::oMenu:ClassName() == "POPUPMENU"
               ::oMenu:Close()
            ENDIF
            nReturn := -1
            lMore := .F.
         ENDIF

      CASE nKey == K_LBUTTONDOWN
         lMore := ::MouseDown( oMsg, GetList, @nReturn )
         lLeftDown := .T.

      CASE nKey == K_LBUTTONUP
         lLeftDown := .F.
         IF ::MHitTest( @oHit, @nLevel, @nItem ) .AND. nLevel == ::nMenuLevel .AND. nItem == ::oMenu:Current
            lMore := ::Run( oMsg, @nReturn )
         ENDIF

      OTHERWISE
         lMore := ::ItemKey( nKey, oMsg, GetList, @nReturn )
      ENDCASE
   ENDDO

   LeaveModal( Self, oMsg, .T. )

   RETURN nReturn

/* The end of Modal(): the message line, the popups, the cursor. */
STATIC PROCEDURE LeaveModal( oTop, oMsg, lPopAll )

   IF oMsg:Flag
      oMsg:RestScreen()
   ENDIF
   IF lPopAll
      oTop:PopAll()
   ENDIF
   oTop:RestoreCursor()

   RETURN

/* Back to where the cursor was before Modal(). */
METHOD RestoreCursor() CLASS TopBarMenu

   SetPos( ::nOldRow, ::nOldCol )
   SetCursor( ::nOldCursor )

   RETURN Self

/* Runs the current item of the active menu and ends Modal(). */
METHOD Run( oMsg, nReturn ) CLASS TopBarMenu

   oMsg:Show( Self, .F. )
   nReturn := ::Execute()

   RETURN .F.

/* Other keys in Modal(): the accelerator of the active menu, a shortcut,
   the accelerator of a GET, the accelerator of the top bar. .F. ends
   Modal(). */
METHOD ItemKey( nKey, oMsg, GetList, nReturn ) CLASS TopBarMenu

   LOCAL nItem

   IF ( nItem := ::oMenu:GetAccel( nKey ) ) != 0
      IF ::oMenu:GetItem( nItem ):Enabled
         ::oMenu:Select( nItem )
         ::oMenu:Display()
         IF ! ::PushMenu( .T. )
            RETURN ::Run( oMsg, @nReturn )
         ENDIF
         oMsg:Show( Self, .T. )
      ENDIF
   ELSEIF ::IsShortcut( nKey, @nReturn )
      IF nReturn != 0
         RETURN .F.
      ENDIF
   ELSEIF GetList != NIL .AND. ( nItem := Accelerator( GetList, nKey, oMsg ) ) != 0
      GetActive():ExitState := GE_SHORTCUT
      __GetListActive():nNextGet := nItem
      IF ::oMenu:ClassName() == "POPUPMENU"
         ::PopMenu()
      ENDIF
      nReturn := -1
      RETURN .F.
   ELSEIF ( nItem := ::GetAccel( nKey ) ) != 0
      IF ::GetItem( nItem ):Enabled
         ::PopAll()
         ::oMenu:Select( nItem )
         ::Display()
         IF ! ::GetItem( nItem ):IsPopUp()
            RETURN ::Run( oMsg, @nReturn )
         ENDIF
         ::PushMenu( .T. )
         oMsg:Show( Self, .T. )
      ENDIF
   ENDIF

   RETURN .T.

/* A click in Modal(): on an item it selects it (and opens its popup),
   on a GET of GetList it leaves the menu for the GET, elsewhere it
   closes the active popup. .F. ends Modal(). */
METHOD MouseDown( oMsg, GetList, nReturn ) CLASS TopBarMenu

   LOCAL oHit, nLevel, nItem, nCurrent, oItem

   IF ! ::MHitTest( @oHit, @nLevel, @nItem )
      IF GetList != NIL .AND. HitTest( GetList, MRow(), MCol(), oMsg ) != 0
         GetActive():ExitState := GE_MOUSEHIT
         __GetListActive():nLastExitState := GE_MOUSEHIT
         IF ::oMenu:ClassName() == "POPUPMENU"
            ::PopMenu()
         ENDIF
         nReturn := -1
         RETURN .F.
      ENDIF
      IF ::oMenu:ClassName() == "POPUPMENU"
         ::PopMenu()
      ENDIF
   ELSEIF nLevel == ::nMenuLevel
      ::oMenu:Select( nItem )
      ::oMenu:Display()
      ::PushMenu( .T. )
      oMsg:Show( Self, .T. )
   ELSE
      /* A click in a menu of a lower level closes the menus above it. */
      ::nMenuLevel := nLevel
      ::oMenu := ::aMenuList[ nLevel ]
      nCurrent := ::oMenu:Current
      oItem := ::oMenu:GetItem( nCurrent )
      IF oItem != NIL .AND. oItem:IsPopUp()
         oItem:Data:Close()
      ENDIF
      IF nCurrent != nItem
         ::oMenu:Select( nItem )
         ::oMenu:Display()
         ::PushMenu( .T. )
      ENDIF
      oMsg:Show( Self, .T. )
   ENDIF

   RETURN .T.

/* Moving the mouse with the left button down selects the items under
   it. */
METHOD MouseMove( oMsg ) CLASS TopBarMenu

   LOCAL oHit, nLevel, nItem

   IF ! ::MHitTest( @oHit, @nLevel, @nItem )
   ELSEIF nLevel != ::nMenuLevel
      IF nItem != oHit:Current .AND. oHit:GetItem( nItem ):Enabled
         ::oMenu := oHit
         ::PopChild( nLevel )
         ::oMenu:Select( nItem )
         ::oMenu:Display()
         ::PushMenu( .T. )
         oMsg:Show( Self, .T. )
      ENDIF
   ELSEIF nItem != oHit:Current
      ::PopChild( ::nMenuLevel )
      IF ::oMenu:GetItem( nItem ):Enabled
         ::oMenu:Select( nItem )
         ::oMenu:Display()
         ::PushMenu( .T. )
         oMsg:Show( Self, .T. )
      ENDIF
   ENDIF

   RETURN Self

/* Opens the popup of the current item of the active menu, which becomes
   the active menu (with lSelect its first item current). */
METHOD PushMenu( lSelect ) CLASS TopBarMenu

   LOCAL oItem := ::oMenu:GetItem( ::oMenu:Current )

   IF oItem != NIL .AND. oItem:IsPopUp()
      ::oMenu := oItem:Data
      ::aMenuList[ ++::nMenuLevel ] := ::oMenu
      ::oMenu:Select( iif( ValType( lSelect ) == "L" .AND. lSelect, ::oMenu:GetFirst(), 0 ) )
      IF ! ::oMenu:IsOpen()
         ::oMenu:Open()
      ENDIF
      RETURN .T.
   ENDIF

   RETURN .F.

/* Closes the active popup; the menu below becomes active. */
METHOD PopMenu() CLASS TopBarMenu

   IF ::nMenuLevel > 1
      ::oMenu:Select( 0 )
      ::oMenu:Close( .T. )
      ::oMenu := ::aMenuList[ --::nMenuLevel ]
      RETURN .T.
   ENDIF

   RETURN .F.

/* Closes the popup of the current item of the active menu. */
METHOD PopChild( nNewLevel ) CLASS TopBarMenu

   LOCAL oItem := ::oMenu:GetItem( ::oMenu:Current )

   IF oItem != NIL .AND. oItem:IsPopUp()
      oItem:Data:Close()
      ::nMenuLevel := nNewLevel
      RETURN .T.
   ENDIF

   RETURN .F.

/* Closes all popups; the top bar becomes active. */
METHOD PopAll() CLASS TopBarMenu

   IF ::aMenuList[ 2 ] != NIL
      ::aMenuList[ 2 ]:Close()
   ENDIF
   ::nMenuLevel := 1
   ::oMenu := ::aMenuList[ 1 ]

   RETURN .T.

/* Runs the block of the current item of the active menu (with the cursor
   as before Modal()) and closes its popup. Returns the ID of the item, 0
   when it opens a popup. */
METHOD Execute() CLASS TopBarMenu

   LOCAL oItem := ::oMenu:GetItem( ::oMenu:Current ), nCurrent := 1

   IF oItem != NIL .AND. ! oItem:IsPopUp()
      SetPos( ::nOldRow, ::nOldCol )
      SetCursor( ::nOldCursor )
      Eval( oItem:Data, oItem )
      SetCursor( SC_NONE )
      IF ::PopMenu()
         nCurrent := ::oMenu:Current
      ENDIF
      ::oMenu:Select( nCurrent )
      RETURN oItem:ID
   ENDIF

   RETURN 0

/* The menu, its level and the enabled item under the mouse, from the
   active menu down to the top bar. */
METHOD MHitTest( oNewMenu, nNewLevel, nNewItem ) CLASS TopBarMenu

   FOR nNewLevel := ::nMenuLevel TO 1 STEP -1
      oNewMenu := ::aMenuList[ nNewLevel ]
      nNewItem := oNewMenu:HitTest( MRow(), MCol() )
      IF nNewItem < 0
         RETURN .F.
      ELSEIF nNewItem > 0 .AND. oNewMenu:GetItem( nNewItem ):Enabled
         RETURN .T.
      ENDIF
   NEXT

   RETURN .F.

/* The message line of a menu: shows the message of the current item of
   the active menu. */
CREATE CLASS MenuMssgLine FROM MssgLine

   METHOD Show( oMenu, lMode )

ENDCLASS

/* Erases the last message; with lMode shows the message of the current
   item. */
METHOD Show( oMenu, lMode ) CLASS MenuMssgLine

   LOCAL lMouse := MSetCursor( .F. ), cMsg, nCurrent

   IF ValType( oMenu:lOldMsgFlag ) == "L" .AND. oMenu:lOldMsgFlag
      ::RestScreen()
   ENDIF
   IF lMode
      IF ::Flag .AND. ( nCurrent := oMenu:oMenu:Current ) != 0
         cMsg := oMenu:oMenu:GetItem( nCurrent ):Message
         IF ! Empty( cMsg )
            ::Super:Show( cMsg )
         ENDIF
      ENDIF
      oMenu:cOldMessage := cMsg
      oMenu:lOldMsgFlag := ::Flag
   ENDIF
   MSetCursor( lMouse )

   RETURN .T.
