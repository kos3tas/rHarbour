/*
 * The list box control of Clipper 5.3 (part of the rHarbour library).
 *
 * Written for rHarbour from the documented behaviour of Clipper 5.3 and
 * xHarbour (source/rtl/listbox.prg at 13f796c). A list box shows items
 * (text and optional data) in a frame, optionally with a scroll bar; a
 * drop-down list box shows the selected item on its first row and opens
 * the list below it.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/listbox.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "button.ch"
#include "color.ch"
#include "inkey.ch"

#define ITEM_TEXT   1
#define ITEM_DATA   2

CREATE CLASS HBListBox

   EXPORTED:

   VAR ClassName  INIT "LISTBOX"
   VAR Buffer
   VAR CapCol
   VAR CapRow
   VAR Cargo
   VAR ColdBox
   VAR ColorSpec  INIT ""
   VAR DropDown   INIT .F.
   VAR FBlock
   VAR HasFocus   INIT .F.
   VAR HotBox
   VAR IsOpen     INIT .F.
   VAR ItemCount  INIT 0
   VAR Left       INIT 0
   VAR Message    INIT ""
   VAR SBlock
   VAR Style
   VAR TextValue  INIT ""
   VAR TopItem    INIT 0
   VAR Value      INIT 0
   VAR aItems     INIT {}
   VAR Top        INIT 0
   VAR Bottom     INIT 0
   VAR Right      INIT 0

   METHOD New( nTop, nLeft, nBottom, nRight, lDrop )
   METHOD AddItem( cText, xData )
   METHOD InsItem( nPos, cText, xData )
   METHOD DelItem( nPos )
   METHOD GetItem( nPos )
   METHOD GetText( nPos )
   METHOD GetData( nPos )
   METHOD SetItem( nPos, aItem )
   METHOD SetText( nPos, cText )
   METHOD SetData( nPos, xData )
   METHOD FindText( cText, nPos, lCaseSensitive, lExact )
   METHOD FindData( cText, nPos, lCaseSensitive, lExact )
   METHOD Select( xItem )
   METHOD NextItem()
   METHOD PrevItem()
   METHOD Scroll( nHit )
   METHOD Open()
   METHOD Close()
   METHOD Display()
   METHOD HitTest( nRow, nCol )
   METHOD SetFocus()
   METHOD KillFocus()
   ACCESS TypeOut INLINE ::ItemCount == 0
   ASSIGN TypeOut( x ) INLINE ::ItemCount == 0
   ACCESS Caption INLINE ::cCaption
   ASSIGN Caption( c ) INLINE ::SetCaption( c )
   ACCESS vScroll INLINE ::oScroll
   ASSIGN vScroll( o ) INLINE ::SetScroll( o )
   ACCESS nTop INLINE ::Top
   ASSIGN nTop( n ) INLINE ::SetTop( n )
   ACCESS nBottom INLINE ::Bottom
   ASSIGN nBottom( n ) INLINE ::SetBottom( n )
   ACCESS nRight INLINE ::Right
   ASSIGN nRight( n ) INLINE ::SetRight( n )
   ACCESS lDropDown INLINE ::DropDown
   ASSIGN lDropDown( l ) INLINE ::SetDropDown( l )
   ACCESS nTopItem INLINE ::TopItem
   ASSIGN nTopItem( n ) INLINE ::SetTopItem( n )

   HIDDEN:

   VAR cCaption   INIT ""
   VAR oScroll
   VAR cScreen
   VAR nCursor
   METHOD SetCaption( c )
   METHOD SetScroll( o )
   METHOD SetTop( n )
   METHOD SetBottom( n )
   METHOD SetRight( n )
   METHOD SetDropDown( l )
   METHOD SetTopItem( n )
   METHOD Rows( lDrop )
   METHOD ScrollPos()
   METHOD SaveUnder()
   METHOD Change( nNew )

ENDCLASS

METHOD New( nTop, nLeft, nBottom, nRight, lDrop ) CLASS HBListBox

   ::Top := nTop
   ::Left := nLeft
   ::Bottom := nBottom
   ::Right := nRight
   ::CapRow := nTop
   ::CapCol := nLeft
   ::ColdBox := Chr( 218 ) + Chr( 196 ) + Chr( 191 ) + Chr( 179 ) + ;
                Chr( 217 ) + Chr( 196 ) + Chr( 192 ) + Chr( 179 )
   ::HotBox := Chr( 201 ) + Chr( 205 ) + Chr( 187 ) + Chr( 186 ) + ;
               Chr( 188 ) + Chr( 205 ) + Chr( 200 ) + Chr( 186 )
   IF IsDefColor()
      ::ColorSpec := "W/N,W+/N,W+/N,N/W,W/N,W/N,W+/N,W/N"
   ELSE
      ::ColorSpec := GuiColorList( { CLR_UNSELECTED, CLR_UNSELECTED, CLR_UNSELECTED, ;
                                     CLR_ENHANCED, CLR_BORDER, CLR_STANDARD, CLR_BACKGROUND } )
   ENDIF
   ::DropDown := lDrop
   ::IsOpen := ! lDrop
   /* the drop-down button: Chr( 31 ) as in Clipper and xHarbour on
      Windows (xHarbour elsewhere changes it to Chr( 240 ) after New) */
   ::Style := Chr( 31 )
   ::SaveUnder()
   /* drawn once at creation, as in xHarbour */
   ::Display()

   RETURN Self

/* The screen under the list (below the first row), restored by Close(). */
METHOD SaveUnder() CLASS HBListBox

   ::cScreen := SaveScreen( ::Top + 1, ::Left, ::Bottom, ::Right )

   RETURN Self

METHOD SetCaption( c ) CLASS HBListBox

   IF ValType( c ) == "C"
      ::cCaption := c
      ::CapRow := ::Top
      IF ::CapCol == NIL
         ::CapCol := ::Left - Len( c )
      ENDIF
   ENDIF

   RETURN ::cCaption

/* A scroll bar takes the number of items as its total. */
METHOD SetScroll( o ) CLASS HBListBox

   IF ValType( o ) == "O"
      ::oScroll := o
      o:Total := ::ItemCount
   ENDIF

   RETURN ::oScroll

METHOD SetTop( n ) CLASS HBListBox

   IF ValType( n ) == "N"
      ::Top := n
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Start := n + 1
      ENDIF
   ENDIF

   RETURN ::Top

METHOD SetBottom( n ) CLASS HBListBox

   IF ValType( n ) == "N"
      ::Bottom := n
      IF ValType( ::oScroll ) == "O"
         ::oScroll:End := n - 1
      ENDIF
   ENDIF

   RETURN ::Bottom

METHOD SetRight( n ) CLASS HBListBox

   IF ValType( n ) == "N"
      ::Right := n
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Offset := n
      ENDIF
   ENDIF

   RETURN ::Right

METHOD SetDropDown( l ) CLASS HBListBox

   IF ValType( l ) == "L"
      ::DropDown := l
      IF ! l
         ::IsOpen := .T.
      ENDIF
      ::Display()
   ENDIF

   RETURN ::DropDown

METHOD SetTopItem( n ) CLASS HBListBox

   IF ValType( n ) == "N" .AND. n > 0 .AND. n <= ::ItemCount
      n := Min( n, Max( 1, ::ItemCount - ::Rows( .F. ) + 1 ) )
      IF n != ::TopItem
         ::TopItem := n
         IF ValType( ::oScroll ) == "O"
            ::oScroll:Current := ::ScrollPos()
         ENDIF
         ::Display()
      ENDIF
   ENDIF

   RETURN ::TopItem

/* Rows for items inside the frame (without the drop-down row unless
   lDrop is .F.). */
METHOD Rows( lDrop ) CLASS HBListBox

   LOCAL nRows := ::Bottom - ::Top + 1

   IF ! Empty( ::HotBox + ::ColdBox )
      nRows -= 2
   ENDIF
   IF lDrop .AND. ::DropDown
      nRows--
   ENDIF

   RETURN nRows

/* The scroll bar position for the top item. */
METHOD ScrollPos() CLASS HBListBox

   LOCAL nRows := ::Bottom - ::Top - iif( ::DropDown, 2, 1 )
   LOCAL nLen := ::oScroll:BarLength

   IF ::ItemCount == nRows
      RETURN 1
   ENDIF

   RETURN ( ( ::ItemCount - nLen ) * ::TopItem + nLen - nRows ) / ( ::ItemCount - nRows )

METHOD AddItem( cText, xData ) CLASS HBListBox

   IF ValType( cText ) == "C" .AND. ValType( xData ) $ "CU"
      AAdd( ::aItems, { cText, xData } )
      ::ItemCount++
      IF ::ItemCount == 1
         ::TopItem := 1
         IF ValType( ::oScroll ) == "O"
            ::oScroll:Total := ::ItemCount - ( ::Bottom - ::Top - 2 )
         ENDIF
         /* xHarbour draws the list when the first item comes */
         ::Display()
      ENDIF
   ENDIF

   RETURN Self

METHOD InsItem( nPos, cText, xData ) CLASS HBListBox

   IF ValType( cText ) == "C" .AND. ValType( nPos ) == "N" .AND. nPos >= 1 .AND. nPos <= ::ItemCount
      AIns( ::aItems, nPos, { cText, xData }, .T. )
      ::ItemCount++
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Total := ::ItemCount - ( ::Bottom - ::Top - 2 )
      ENDIF
   ENDIF

   RETURN Self

METHOD DelItem( nPos ) CLASS HBListBox

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ADel( ::aItems, nPos, .T. )
      ::ItemCount--
      IF ::Value > ::ItemCount
         ::Value := ::ItemCount
         ::TextValue := iif( ::Value == 0, "", ItemData( ::aItems[ ::Value ] ) )
         IF ValType( ::Buffer ) == "N"
            ::Buffer := ::ItemCount
         ELSEIF ::Buffer != NIL .AND. ::Value > 0
            ::Buffer := ::TextValue
         ENDIF
      ENDIF
      IF ::TopItem > ::ItemCount
         ::TopItem := ::ItemCount
      ENDIF
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Total := ::ItemCount - ( ::Bottom - ::Top - 2 )
      ENDIF
   ENDIF

   RETURN Self

METHOD GetItem( nPos ) CLASS HBListBox
   RETURN iif( nPos >= 1 .AND. nPos <= ::ItemCount, ::aItems[ nPos ], NIL )

METHOD GetText( nPos ) CLASS HBListBox
   RETURN iif( nPos >= 1 .AND. nPos <= ::ItemCount, ::aItems[ nPos, ITEM_TEXT ], NIL )

METHOD GetData( nPos ) CLASS HBListBox
   RETURN iif( nPos >= 1 .AND. nPos <= ::ItemCount, ::aItems[ nPos, ITEM_DATA ], NIL )

METHOD SetItem( nPos, aItem ) CLASS HBListBox

   IF nPos >= 1 .AND. nPos <= ::ItemCount .AND. Len( aItem ) == 2 .AND. ValType( aItem[ 1 ] ) == "C"
      ::aItems[ nPos ] := aItem
   ENDIF

   RETURN Self

METHOD SetText( nPos, cText ) CLASS HBListBox

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ::aItems[ nPos, ITEM_TEXT ] := cText
   ENDIF

   RETURN Self

METHOD SetData( nPos, xData ) CLASS HBListBox

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ::aItems[ nPos, ITEM_DATA ] := xData
   ENDIF

   RETURN Self

/* The first item from nPos (then from the start) whose text matches. */
METHOD FindText( cText, nPos, lCaseSensitive, lExact ) CLASS HBListBox
   RETURN FindItem( ::aItems, cText, nPos, lCaseSensitive, lExact, .T. )

/* The same for the data (the text when an item has no data). */
METHOD FindData( cText, nPos, lCaseSensitive, lExact ) CLASS HBListBox
   RETURN FindItem( ::aItems, cText, nPos, lCaseSensitive, lExact, .F. )

/* Selects an item by number or by its data. */
METHOD Select( xItem ) CLASS HBListBox

   LOCAL nPos, nFirst

   IF ValType( xItem ) == "C"
      nPos := ::FindData( xItem )
      IF ! ValType( ::Buffer ) $ "CU"
         ::Buffer := nPos
      ELSEIF ::Value == 0 .OR. nPos == 0
         ::Buffer := xItem
      ELSE
         ::Buffer := ItemData( ::aItems[ nPos ] )
      ENDIF
   ELSEIF ValType( xItem ) != "N" .OR. xItem < 1 .OR. xItem > ::ItemCount .OR. xItem == ::Value
      RETURN ::Value
   ELSE
      nPos := xItem
      IF ValType( ::Buffer ) $ "NU"
         ::Buffer := nPos
      ELSE
         ::Buffer := ItemData( ::aItems[ nPos ] )
      ENDIF
   ENDIF

   ::Value := nPos
   ::TextValue := iif( nPos == 0, "", ItemData( ::aItems[ nPos ] ) )
   nFirst := ::Value - ::Rows( .F. ) + 1
   IF ::TopItem <= nFirst
      ::TopItem := nFirst
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Current := ::ScrollPos()
      ENDIF
   ELSEIF ::Value != 0 .AND. ::TopItem > ::Value
      ::TopItem := ::Value
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Current := ::ScrollPos()
      ENDIF
   ENDIF
   ::Display()
   IF ValType( ::SBlock ) == "B"
      Eval( ::SBlock )
   ENDIF

   RETURN ::Value

/* Moves the selection; the list scrolls to keep it visible. */
METHOD Change( nNew ) CLASS HBListBox

   LOCAL nFirst

   IF nNew != ::Value
      ::Value := nNew
      ::TextValue := iif( nNew == 0, "", ItemData( ::aItems[ nNew ] ) )
      IF ValType( ::Buffer ) == "N"
         ::Buffer := nNew
      ELSEIF ::Buffer != NIL .AND. nNew > 0
         ::Buffer := ::TextValue
      ENDIF
      nFirst := nNew - ::Rows( .T. ) + 1
      IF ::TopItem > nNew
         ::TopItem := nNew
      ELSEIF ::TopItem <= nFirst
         ::TopItem := nFirst
      ENDIF
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Current := ::ScrollPos()
      ENDIF
      ::Display()
      IF ValType( ::SBlock ) == "B"
         Eval( ::SBlock )
      ENDIF
   ENDIF

   RETURN Self

/* Next and previous item; they stop at the ends. */
METHOD NextItem() CLASS HBListBox

   IF ::HasFocus .AND. ::ItemCount > 0
      ::Change( Min( ::Value + 1, ::ItemCount ) )
   ENDIF

   RETURN Self

METHOD PrevItem() CLASS HBListBox

   IF ::HasFocus .AND. ::ItemCount > 0
      ::Change( iif( ::Value <= 1, 1, ::Value - 1 ) )
   ENDIF

   RETURN Self

/* Scrolls the list after a hit on its scroll bar. */
METHOD Scroll( nHit ) CLASS HBListBox

   LOCAL nRows := ::Rows( .T. ), nTop := ::TopItem, nKey, nMax, nRow, nLen

   nMax := Max( 1, ::ItemCount - nRows + 1 )
   DO CASE
   CASE nHit == HTSCROLLUNITDEC
      nTop--
   CASE nHit == HTSCROLLUNITINC
      nTop++
   CASE nHit == HTSCROLLBLOCKDEC
      nTop -= nRows
   CASE nHit == HTSCROLLBLOCKINC
      nTop += nRows
   CASE nHit == HTSCROLLTHUMBDRAG .AND. ValType( ::oScroll ) == "O"
      /* the thumb follows the mouse until the button is released */
      DO WHILE ( nKey := Inkey( 0 ) ) != K_LBUTTONUP
         IF nKey == K_MOUSEMOVE
            nLen := ::oScroll:BarLength
            nRow := Min( Max( MRow() - ::oScroll:Start, 1 ), nLen )
            nTop := iif( nLen > 1, 1 + Round( ( nRow - 1 ) * ( nMax - 1 ) / ( nLen - 1 ), 0 ), 1 )
            ::SetTopItem( nTop )
         ENDIF
      ENDDO
      RETURN Self
   OTHERWISE
      RETURN Self
   ENDCASE
   nTop := Max( 1, Min( nTop, nMax ) )
   IF nTop != ::TopItem
      ::TopItem := nTop
      IF ValType( ::oScroll ) == "O"
         ::oScroll:Current := ::ScrollPos()
      ENDIF
      ::Display()
   ENDIF

   RETURN Self

/* Opens a drop-down list (the screen under it is kept for Close()). */
METHOD Open() CLASS HBListBox

   IF ! ::IsOpen
      ::SaveUnder()
      ::IsOpen := .T.
      ::Display()
   ENDIF

   RETURN Self

METHOD Close() CLASS HBListBox

   IF ::IsOpen
      RestScreen( ::Top + 1, ::Left, ::Bottom, ::Right, ::cScreen )
      ::IsOpen := .F.
      ::cScreen := NIL
   ENDIF

   RETURN Self

METHOD Display() CLASS HBListBox

   LOCAL cOldColor := SetColor(), nRow := Row(), nCol := Col()
   LOCAL nTop := ::Top, nLeft := ::Left, nWidth := ::Right - ::Left + 1
   LOCAL cBox, cColor, cSelColor, cDropColor, nLast, i, cCaption, nAmp

   IF ::HasFocus
      cBox := ::HotBox
      cColor := __GUIColor( ::ColorSpec, 3 )
      cSelColor := __GUIColor( ::ColorSpec, 4 )
      cDropColor := __GUIColor( ::ColorSpec, iif( ::IsOpen, 2, 4 ) )
   ELSE
      cBox := ::ColdBox
      cColor := __GUIColor( ::ColorSpec, 1 )
      cSelColor := __GUIColor( ::ColorSpec, 2 )
      cDropColor := cSelColor
   ENDIF

   DispBegin()
   nLast := ::TopItem + ::Bottom - ::Top
   IF ::DropDown
      SetColor( cDropColor )
      SetPos( nTop++, nLeft )
      ?? PadR( iif( ::Value == 0, "", ::aItems[ ::Value, ITEM_TEXT ] ), nWidth - 1 )
      SetColor( __GUIColor( ::ColorSpec, 8 ) )
      ?? Left( ::Style, 1 )
      nLast--
   ENDIF
   IF ::IsOpen
      IF ! Empty( cBox )
         SetColor( __GUIColor( ::ColorSpec, 5 ) )
         Scroll( nTop, nLeft, ::Bottom, ::Right )
         DispBox( nTop, nLeft, ::Bottom, ::Right, cBox )
         IF ValType( ::oScroll ) == "O"
            ::oScroll:Display()
         ENDIF
         nTop++
         nLeft++
         nWidth -= 2
         nLast -= 2
      ENDIF
      FOR i := Max( ::TopItem, 1 ) TO Min( nLast, ::ItemCount )
         SetColor( iif( i == ::Value, cSelColor, cColor ) )
         SetPos( nTop++, nLeft )
         ?? PadR( ::aItems[ i, ITEM_TEXT ], nWidth )
      NEXT
   ENDIF
   IF ! Empty( ::cCaption )
      cCaption := ::cCaption
      nAmp := At( "&", cCaption )
      IF nAmp == Len( cCaption )
         nAmp := 0
      ELSEIF nAmp > 0
         cCaption := Stuff( cCaption, nAmp, 1, "" )
      ENDIF
      /* the caption ends one column left of CapCol + its width */
      SetColor( __GUIColor( ::ColorSpec, 6 ) )
      SetPos( ::CapRow, ::CapCol - 1 )
      ?? cCaption
      IF nAmp != 0
         SetColor( __GUIColor( ::ColorSpec, 7 ) )
         SetPos( ::CapRow, ::CapCol + nAmp - 2 )
         ?? SubStr( cCaption, nAmp, 1 )
      ENDIF
   ENDIF
   DispEnd()
   SetColor( cOldColor )
   SetPos( nRow, nCol )

   RETURN Self

/* The scroll bar parts, the frame parts, the number of the item hit,
   the drop-down row and button, or the caption. */
METHOD HitTest( nRow, nCol ) CLASS HBListBox

   LOCAL nHit, nTop := ::Top + iif( ::DropDown, 1, 0 ), nFrame := 0

   IF ::IsOpen
      IF ValType( ::oScroll ) == "O" .AND. ( nHit := ::oScroll:HitTest( nRow, nCol ) ) != 0
         RETURN nHit
      ENDIF
      IF ! Empty( ::HotBox + ::ColdBox )
         DO CASE
         CASE nRow == nTop
            DO CASE
            CASE nCol == ::Left
               RETURN HTTOPLEFT
            CASE nCol == ::Right
               RETURN HTTOPRIGHT
            CASE nCol > ::Left .AND. nCol < ::Right
               RETURN HTTOP
            ENDCASE
         CASE nRow == ::Bottom
            DO CASE
            CASE nCol == ::Left
               RETURN HTBOTTOMLEFT
            CASE nCol == ::Right
               RETURN HTBOTTOMRIGHT
            CASE nCol > ::Left .AND. nCol < ::Right
               RETURN HTBOTTOM
            ENDCASE
         CASE ( nCol == ::Left .OR. nCol == ::Right ) .AND. nRow > nTop .AND. nRow < ::Bottom
            RETURN iif( nCol == ::Left, HTLEFT, HTRIGHT )
         ENDCASE
         nFrame := 1
      ENDIF
      IF nRow >= nTop + nFrame .AND. nRow <= ::Bottom - nFrame .AND. ;
            nCol >= ::Left + nFrame .AND. nCol <= ::Right - nFrame
         RETURN ::TopItem + nRow - ( nTop + nFrame )
      ENDIF
   ENDIF
   IF ::DropDown .AND. nRow == ::Top .AND. nCol >= ::Left .AND. nCol <= ::Right
      RETURN iif( nCol == ::Right, HTDROPBUTTON, HTCLIENT )
   ENDIF
   IF ! Empty( ::cCaption ) .AND. nRow == ::CapRow .AND. nCol >= ::CapCol .AND. ;
         nCol < ::CapCol + __CapLength( ::cCaption )
      RETURN HTCAPTION
   ENDIF

   RETURN HTNOWHERE

METHOD SetFocus() CLASS HBListBox

   IF ! ::HasFocus
      ::nCursor := SetCursor( 0 )
      ::HasFocus := .T.
      ::Display()
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
   ENDIF

   RETURN Self

METHOD KillFocus() CLASS HBListBox

   IF ::HasFocus
      ::HasFocus := .F.
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
      DispBegin()
      IF ::DropDown .AND. ::IsOpen
         ::Close()
      ENDIF
      ::Display()
      DispEnd()
      SetCursor( ::nCursor )
   ENDIF

   RETURN Self

/* The data of an item, its text when it has none. */
STATIC FUNCTION ItemData( aItem )
   RETURN iif( aItem[ ITEM_DATA ] == NIL, aItem[ ITEM_TEXT ], aItem[ ITEM_DATA ] )

/* Searches the items from nPos to the end, then from the start. Without
   lExact the comparison follows SET EXACT. */
STATIC FUNCTION FindItem( aItems, cText, nPos, lCase, lExact, lByText )

   LOCAL lOldExact, nFound := 0, nFrom, nCount, nRound, nRounds := 1, bMatch

   IF ValType( lExact ) == "L"
      lOldExact := Set( _SET_EXACT, lExact )
   ENDIF
   IF ValType( nPos ) == "N"
      nRounds := 2
   ELSE
      nPos := 1
   ENDIF
   IF ValType( lCase ) != "L"
      lCase := .T.
   ENDIF
   IF lCase
      bMatch := {| a | ItemKey( a, lByText ) = cText }
   ELSE
      bMatch := {| a | Lower( ItemKey( a, lByText ) ) = Lower( cText ) }
   ENDIF
   nFrom := nPos
   nCount := Len( aItems ) - nPos + 1
   FOR nRound := 1 TO nRounds
      IF nCount > 0
         nFound := AScan( aItems, bMatch, nFrom, nCount )
      ENDIF
      IF nFound > 0
         EXIT
      ENDIF
      nCount := nPos - 1
      nFrom := 1
   NEXT
   IF lOldExact != NIL
      Set( _SET_EXACT, lOldExact )
   ENDIF

   RETURN nFound

STATIC FUNCTION ItemKey( aItem, lByText )
   RETURN iif( lByText, aItem[ ITEM_TEXT ], ItemData( aItem ) )

STATIC FUNCTION GuiColorList( aIndex )

   LOCAL cColor := SetColor(), cList := "", i

   FOR i := 1 TO Len( aIndex )
      cList += iif( i > 1, ",", "" ) + __GUIColor( cColor, aIndex[ i ] + 1 )
   NEXT

   RETURN cList

FUNCTION ListBox( nTop, nLeft, nBottom, nRight, lDrop )

   IF ValType( nTop ) == "N" .AND. ValType( nLeft ) == "N" .AND. ;
         ValType( nBottom ) == "N" .AND. ValType( nRight ) == "N"
      RETURN HBListBox():New( nTop, nLeft, nBottom, nRight, iif( ValType( lDrop ) == "L", lDrop, .F. ) )
   ENDIF

   RETURN NIL

/* @ GET … LISTBOX: items are strings or { cText [, cData] }. */
FUNCTION _ListBox_( nTop, nLeft, nBottom, nRight, xValue, aItems, cCaption, cMessage, ;
                    cColor, bFBlock, bSBlock, lDrop, lScroll )

   LOCAL oList, i, xItem

   xValue := iif( xValue == NIL, 1, xValue )
   lDrop := iif( ValType( lDrop ) == "L", lDrop, .F. )
   cCaption := iif( cCaption == NIL, "", cCaption )
   oList := ListBox( nTop, nLeft, nBottom, nRight, lDrop )
   IF oList != NIL
      IF ValType( cCaption ) == "C"
         oList:CapCol := NIL
         oList:Caption := cCaption
         oList:CapCol := nLeft - __CapLength( cCaption )
      ENDIF
      IF cColor != NIL
         oList:ColorSpec := cColor
      ENDIF
      oList:Message := cMessage
      oList:FBlock := bFBlock
      oList:SBlock := bSBlock
      FOR i := 1 TO Len( aItems )
         xItem := aItems[ i ]
         IF ValType( xItem ) != "A"
            oList:AddItem( xItem )
         ELSEIF Len( xItem ) == 1
            oList:AddItem( xItem[ 1 ] )
         ELSE
            oList:AddItem( xItem[ 1 ], xItem[ 2 ] )
         ENDIF
      NEXT
      IF lScroll == .T.
         oList:vScroll := ScrollBar( nTop + iif( lDrop, 2, 1 ), nBottom - 1, nRight, , 1 )
      ENDIF
      oList:Select( xValue )
   ENDIF

   RETURN oList
