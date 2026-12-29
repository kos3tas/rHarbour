/*
 * The controls of Clipper 5.3 for READ: check box, push button, radio
 * button and group, scroll bar (part of the rHarbour library).
 *
 * Written for rHarbour from the documented behaviour of Clipper 5.3 and
 * xHarbour (source/rtl/checkbox.prg, pushbtn.prg, radiobtn.prg,
 * radiogrp.prg, scrollbr.prg at 13f796c). As in xHarbour, ClassName() of
 * a control is the Clipper name (CHECKBOX, PUSHBUTTON, RADIOBUTTO,
 * SCROLLBAR); the radio group is HBRADIOGROUP.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/checkbox.prg,
 * pushbtn.prg, radiobtn.prg, radiogrp.prg) and were changed for rHarbour
 * in 2026:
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

/* The caption without its accelerator marker, and the marker position
   (0 when none or when "&" is the last character). */
STATIC FUNCTION SplitCaption( cCaption, nAmp )

   nAmp := At( "&", cCaption )
   IF nAmp == Len( cCaption )
      nAmp := 0
   ELSEIF nAmp > 0
      cCaption := Stuff( cCaption, nAmp, 1, "" )
   ENDIF

   RETURN cCaption

/* Width of a caption on screen. */
STATIC FUNCTION CaptionWidth( cCaption )

   LOCAL nLen := Len( cCaption ), nAmp := At( "&", cCaption )

   IF nAmp > 0 .AND. nAmp < nLen
      nLen--
   ENDIF

   RETURN nLen

/* A color list built from pairs of the current SetColor(). */
STATIC FUNCTION GuiColors( aIndex )

   LOCAL cColor := SetColor(), cList := "", i

   FOR i := 1 TO Len( aIndex )
      cList += iif( i > 1, ",", "" ) + __GUIColor( cColor, aIndex[ i ] + 1 )
   NEXT

   RETURN cList

/* Writes a text at a position with ?? (as Clipper's controls do). */
STATIC PROCEDURE OutAt( nRow, nCol, cText, cColor )

   IF cColor != NIL
      SetColor( cColor )
   ENDIF
   SetPos( nRow, nCol )
   ?? cText

   RETURN

/* ---------------------------------------------------------------- */

CREATE CLASS HBCheckBox

   EXPORTED:

   VAR ClassName  INIT "CHECKBOX"
   VAR Buffer     INIT .F.
   VAR Caption
   VAR CapRow
   VAR CapCol
   VAR Cargo
   VAR Col
   VAR ColorSpec
   VAR FBlock
   VAR HasFocus   INIT .F.
   VAR Message    INIT ""
   VAR Row
   VAR SBlock
   VAR Style
   VAR TypeOut    INIT .F.
   VAR lCursor

   METHOD New( nRow, nCol, cCaption )
   METHOD SetFocus()
   METHOD KillFocus()
   METHOD Select( lState )
   METHOD Display()
   METHOD HitTest( nRow, nCol )

ENDCLASS

METHOD New( nRow, nCol, cCaption ) CLASS HBCheckBox

   ::Row := nRow
   ::Col := nCol
   ::Caption := cCaption
   ::CapRow := nRow
   ::CapCol := nCol + 4
   ::Style := "[" + Chr( 251 ) + " ]"
   IF IsDefColor()
      ::ColorSpec := "W/N,W+/N,W/N,W+/N"
   ELSE
      ::ColorSpec := GuiColors( { CLR_UNSELECTED, CLR_ENHANCED, CLR_STANDARD, CLR_BACKGROUND } )
   ENDIF

   RETURN Self

METHOD SetFocus() CLASS HBCheckBox

   IF ! ::HasFocus
      ::lCursor := SetCursor( 0 )
      ::HasFocus := .T.
      ::Display()
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
   ENDIF

   RETURN Self

METHOD KillFocus() CLASS HBCheckBox

   IF ::HasFocus
      ::HasFocus := .F.
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
      ::Display()
      SetCursor( ::lCursor )
   ENDIF

   RETURN Self

/* Sets the state (or toggles it); a change redraws and runs the state block. */
METHOD Select( lState ) CLASS HBCheckBox

   LOCAL lOld := ::Buffer

   ::Buffer := iif( ValType( lState ) == "L", lState, ! ::Buffer )
   IF lOld != ::Buffer
      ::Display()
      IF ValType( ::SBlock ) == "B"
         Eval( ::SBlock )
      ENDIF
   ENDIF

   RETURN Self

METHOD HitTest( nRow, nCol ) CLASS HBCheckBox

   IF nRow == ::Row .AND. nCol >= ::Col .AND. nCol < ::Col + 3
      RETURN HTCLIENT
   ENDIF
   IF ValType( ::Caption ) == "C" .AND. nRow == ::CapRow .AND. ;
         nCol >= ::CapCol .AND. nCol < ::CapCol + CaptionWidth( ::Caption )
      RETURN HTCAPTION
   ENDIF

   RETURN HTNOWHERE

METHOD Display() CLASS HBCheckBox

   LOCAL cOldColor := SetColor(), nRow := Row(), nCol := Col()
   LOCAL cStyle := ::Style, cCaption, nAmp

   DispBegin()
   OutAt( ::Row, ::Col + 1, SubStr( cStyle, iif( ::Buffer, 2, 3 ), 1 ), ;
          __GUIColor( ::ColorSpec, iif( ::HasFocus, 2, 1 ) ) )
   OutAt( ::Row, ::Col, Left( cStyle, 1 ), __GUIColor( ::ColorSpec, 3 ) )
   OutAt( ::Row, ::Col + 2, Right( cStyle, 1 ) )
   IF ! Empty( ::Caption )
      cCaption := SplitCaption( ::Caption, @nAmp )
      OutAt( ::CapRow, ::CapCol, cCaption, iif( ::HasFocus, __GUIColor( ::ColorSpec, 4 ), NIL ) )
      IF ! ::HasFocus .AND. nAmp != 0
         OutAt( ::CapRow, ::CapCol + nAmp - 1, SubStr( cCaption, nAmp, 1 ), __GUIColor( ::ColorSpec, 4 ) )
      ENDIF
   ENDIF
   DispEnd()
   SetColor( cOldColor )
   SetPos( nRow, nCol )

   RETURN Self

FUNCTION CheckBox( nRow, nCol, cCaption )
   RETURN HBCheckBox():New( nRow, nCol, iif( cCaption == NIL, "", cCaption ) )

/* @ GET … CHECKBOX */
FUNCTION _CheckBox_( lValue, cCaption, cMessage, cColor, bFBlock, bSBlock, cStyle )

   LOCAL oCheck := HBCheckBox():New( Row(), Col(), cCaption )

   oCheck:Select( lValue )
   oCheck:Caption := cCaption
   IF cColor != NIL
      oCheck:ColorSpec := cColor
   ENDIF
   oCheck:Message := cMessage
   IF cStyle != NIL
      oCheck:Style := cStyle
   ENDIF
   oCheck:FBlock := bFBlock
   oCheck:SBlock := bSBlock

   RETURN oCheck

/* ---------------------------------------------------------------- */

CREATE CLASS HBPushButton

   EXPORTED:

   VAR ClassName  INIT "PUSHBUTTON"
   VAR Buffer     INIT .F.
   VAR Caption
   VAR Cargo
   VAR Col
   VAR FBlock
   VAR HasFocus   INIT .F.
   VAR Message    INIT ""
   VAR Row
   VAR SBlock
   VAR TypeOut    INIT .F.

   METHOD New( nRow, nCol, cCaption )
   METHOD SetFocus()
   METHOD KillFocus()
   METHOD Select( nKey )
   METHOD Display()
   METHOD HitTest( nRow, nCol )
   ACCESS ColorSpec INLINE ::cColor
   ASSIGN ColorSpec( xColor ) INLINE ::SetColorSpec( xColor )
   ACCESS Style INLINE ::cStyle
   ASSIGN Style( xStyle ) INLINE ::SetStyle( xStyle )

   HIDDEN:

   VAR cColor
   VAR cStyle
   VAR lCursor
   METHOD SetColorSpec( xColor )
   METHOD SetStyle( xStyle )

ENDCLASS

METHOD New( nRow, nCol, cCaption ) CLASS HBPushButton

   ::Row := nRow
   ::Col := nCol
   ::Caption := iif( cCaption == NIL, "", cCaption )
   ::Style := "<>"
   IF IsDefColor()
      ::ColorSpec := "W/N,N/W,W+/N,W+/N"
   ELSE
      ::ColorSpec := GuiColors( { CLR_UNSELECTED, CLR_ENHANCED, CLR_STANDARD, CLR_BACKGROUND } )
   ENDIF

   RETURN Self

/* A color list needs 4 pairs and not more than 5; NIL leaves it. */
METHOD SetColorSpec( xColor ) CLASS HBPushButton

   IF xColor != NIL
      IF ValType( xColor ) == "C" .AND. ! Empty( __GUIColor( xColor, 4 ) ) .AND. ;
            Empty( __GUIColor( xColor, 6 ) )
         ::cColor := xColor
      ELSE
         ::cColor := NIL
      ENDIF
   ENDIF

   RETURN ::cColor

/* A style has 0, 2 (left and right) or 8 characters (a box). */
METHOD SetStyle( xStyle ) CLASS HBPushButton

   IF xStyle != NIL
      IF ValType( xStyle ) == "C" .AND. AScan( { 0, 2, 8 }, Len( xStyle ) ) > 0
         ::cStyle := xStyle
      ELSE
         ::cStyle := NIL
      ENDIF
   ENDIF

   RETURN ::cStyle

METHOD SetFocus() CLASS HBPushButton

   IF ! ::HasFocus
      ::lCursor := SetCursor( 0 )
      ::HasFocus := .T.
      ::Display()
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
   ENDIF

   RETURN Self

METHOD KillFocus() CLASS HBPushButton

   IF ::HasFocus
      ::HasFocus := .F.
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
      ::Display()
      SetCursor( ::lCursor )
   ENDIF

   RETURN Self

/* Presses the button: shown pressed while the key is held, then the
   state block runs. */
METHOD Select( nKey ) CLASS HBPushButton

   LOCAL nNext

   IF ::HasFocus
      ::Buffer := .T.
      ::Display()
      IF ValType( nKey ) == "N"
         IF nKey == K_SPACE
            Inkey( 0.4 )
            nNext := nKey
            DO WHILE nNext == K_SPACE
               nNext := Inkey( 0.1 )
            ENDDO
         ELSE
            DO WHILE Inkey( 0 ) == nKey
            ENDDO
         ENDIF
      ENDIF
      IF ValType( ::SBlock ) == "B"
         Eval( ::SBlock )
      ENDIF
      ::Buffer := .F.
      ::Display()
   ENDIF

   RETURN Self

METHOD HitTest( nRow, nCol ) CLASS HBPushButton

   LOCAL nWidth := CaptionWidth( ::Caption ), nRows := 1

   IF Len( ::Style ) == 2
      nWidth += 2
   ELSEIF Len( ::Style ) == 8
      nWidth += 2
      nRows := 3
   ENDIF
   IF nRow >= ::Row .AND. nCol >= ::Col .AND. nRow < ::Row + nRows .AND. nCol < ::Col + nWidth
      RETURN HTCLIENT
   ENDIF

   RETURN HTNOWHERE

METHOD Display() CLASS HBPushButton

   LOCAL cOldColor := SetColor(), nRow := Row(), nCol := Col()
   LOCAL cStyle := ::Style, cCaption, nAmp, nTextRow := ::Row, nTextCol := ::Col

   DispBegin()
   SetColor( __GUIColor( ::ColorSpec, iif( ::Buffer, 3, iif( ::HasFocus, 2, 1 ) ) ) )
   cCaption := SplitCaption( ::Caption, @nAmp )
   IF ! Empty( cStyle )
      nTextCol++
      IF Len( cStyle ) == 2
         OutAt( ::Row, ::Col, Left( cStyle, 1 ) )
         OutAt( ::Row, ::Col + Len( cCaption ) + 1, Right( cStyle, 1 ) )
      ELSE
         nTextRow++
         DispBox( ::Row, ::Col, ::Row + 2, ::Col + Len( cCaption ) + 1, cStyle )
      ENDIF
   ENDIF
   IF ! Empty( cCaption )
      OutAt( nTextRow, nTextCol, cCaption )
      IF nAmp != 0
         OutAt( nTextRow, nTextCol + nAmp - 1, SubStr( cCaption, nAmp, 1 ), __GUIColor( ::ColorSpec, 4 ) )
      ENDIF
   ENDIF
   DispEnd()
   SetColor( cOldColor )
   SetPos( nRow, nCol )

   RETURN Self

FUNCTION PushButton( nRow, nCol, cCaption )

   IF ValType( nRow ) == "N" .AND. ValType( nCol ) == "N"
      RETURN HBPushButton():New( nRow, nCol, cCaption )
   ENDIF

   RETURN NIL

/* @ GET … PUSHBUTTON */
FUNCTION _PushButt_( cCaption, cMessage, cColor, bFBlock, bSBlock, cStyle )

   LOCAL oButton := PushButton( Row(), Col(), cCaption )

   IF oButton != NIL
      oButton:Caption := iif( cCaption == NIL, "", cCaption )
      oButton:ColorSpec := cColor
      oButton:Message := cMessage
      oButton:Style := cStyle
      oButton:FBlock := bFBlock
      oButton:SBlock := bSBlock
   ENDIF

   RETURN oButton

/* ---------------------------------------------------------------- */

CREATE CLASS HBRadioButton

   EXPORTED:

   VAR ClassName  INIT "RADIOBUTTO"
   VAR Buffer     INIT .F.
   VAR CapRow
   VAR CapCol
   VAR Caption
   VAR Cargo
   VAR Col
   VAR ColorSpec
   VAR FBlock
   VAR HasFocus   INIT .F.
   VAR Row
   VAR SBlock
   VAR Style
   VAR pData

   METHOD New( nRow, nCol, cCaption, xData )
   METHOD SetFocus()
   METHOD KillFocus()
   METHOD Select( lState )
   METHOD Display()
   METHOD HitTest( nRow, nCol )
   METHOD IsAccel( xKey )
   METHOD SetData( xData )
   ACCESS Data INLINE ::SetData()
   ASSIGN Data( xData ) INLINE iif( xData != NIL, ::SetData( xData ), NIL )

ENDCLASS

METHOD New( nRow, nCol, cCaption, xData ) CLASS HBRadioButton

   ::Row := nRow
   ::Col := nCol
   ::Caption := cCaption
   ::CapRow := nRow
   ::CapCol := nCol + 4
   ::Style := "(* )"
   IF IsDefColor()
      ::ColorSpec := "W/N,W+/N,W+/N,N/W,W/N,W/N,W+/N"
   ELSE
      ::ColorSpec := GuiColors( { CLR_UNSELECTED, CLR_UNSELECTED, CLR_ENHANCED, ;
                                  CLR_ENHANCED, CLR_STANDARD, CLR_STANDARD, CLR_BACKGROUND } )
   ENDIF
   ::Data := xData

   RETURN Self

METHOD SetFocus() CLASS HBRadioButton

   IF ! ::HasFocus
      ::HasFocus := .T.
      ::Display()
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
   ENDIF

   RETURN Self

METHOD KillFocus() CLASS HBRadioButton

   IF ::HasFocus
      ::HasFocus := .F.
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
      ::Display()
   ENDIF

   RETURN Self

/* Sets the state (or toggles it); a change runs the state block (the
   group redraws the button). */
METHOD Select( lState ) CLASS HBRadioButton

   LOCAL lOld := ::Buffer

   ::Buffer := iif( ValType( lState ) == "L", lState, ! ::Buffer )
   IF lOld != ::Buffer .AND. ValType( ::SBlock ) == "B"
      Eval( ::SBlock )
   ENDIF

   RETURN Self

METHOD Display() CLASS HBRadioButton

   LOCAL cOldColor := SetColor(), nRow := Row(), nCol := Col()
   LOCAL cStyle := ::Style, cCaption, nAmp

   DispBegin()
   SetColor( __GUIColor( ::ColorSpec, iif( ::Buffer, 4, 2 ) ) )
   SetPos( ::Row, ::Col )
   ?? Left( cStyle, 1 )
   ?? SubStr( cStyle, iif( ::Buffer, 2, 3 ), 1 )
   ?? Right( cStyle, 1 )
   IF ! Empty( ::Caption )
      cCaption := SplitCaption( ::Caption, @nAmp )
      OutAt( ::CapRow, ::CapCol, cCaption, __GUIColor( ::ColorSpec, 5 ) )
      IF nAmp != 0
         OutAt( ::CapRow, ::CapCol + nAmp - 1, SubStr( cCaption, nAmp, 1 ), ;
                __GUIColor( ::ColorSpec, iif( ::HasFocus, 7, 6 ) ) )
      ENDIF
   ENDIF
   DispEnd()
   SetColor( cOldColor )
   SetPos( nRow, nCol )

   RETURN Self

/* .T. when the key (a code or a character) is the caption's accelerator. */
METHOD IsAccel( xKey ) CLASS HBRadioButton

   LOCAL nAmp

   IF ValType( xKey ) == "N"
      xKey := Chr( xKey )
   ELSEIF ValType( xKey ) != "C"
      RETURN .F.
   ENDIF
   nAmp := At( "&", ::Caption )

   RETURN nAmp > 0 .AND. nAmp < Len( ::Caption ) .AND. ;
          Lower( SubStr( ::Caption, nAmp + 1, 1 ) ) == Lower( xKey )

METHOD HitTest( nRow, nCol ) CLASS HBRadioButton

   IF nRow == ::Row .AND. nCol >= ::Col .AND. nCol < ::Col + 3
      RETURN HTCLIENT
   ENDIF
   IF nRow == ::CapRow .AND. nCol >= ::CapCol .AND. nCol < ::CapCol + CaptionWidth( ::Caption )
      RETURN HTCLIENT
   ENDIF

   RETURN HTNOWHERE

/* The data of the button: the given string, or the caption without "&". */
METHOD SetData( xData ) CLASS HBRadioButton

   IF PCount() > 0
      ::pData := iif( xData == NIL .OR. ValType( xData ) == "C", xData, "" )
   ENDIF
   IF ::pData == NIL
      RETURN __Caption( ::Caption )
   ENDIF

   RETURN ::pData

FUNCTION RadioButto( nRow, nCol, cCaption, xData )

   IF ValType( nRow ) == "N" .AND. ValType( nCol ) == "N"
      RETURN HBRadioButton():New( nRow, nCol, iif( cCaption == NIL, "", cCaption ), xData )
   ENDIF

   RETURN NIL

/* The caption without its accelerator marker. */
FUNCTION __Caption( cCaption )

   LOCAL nAmp := At( "&", cCaption )

   IF nAmp > 0
      cCaption := Stuff( cCaption, nAmp, 1, "" )
   ENDIF

   RETURN cCaption

/* ---------------------------------------------------------------- */

CREATE CLASS HBRadioGroup

   EXPORTED:

   VAR Bottom
   VAR Buffer
   VAR CapCol
   VAR CapRow
   VAR Caption
   VAR Cargo
   VAR ColdBox
   VAR ColorSpec  INIT ""
   VAR FBlock
   VAR HasFocus   INIT .F.
   VAR HotBox
   VAR ItemCount  INIT 0
   VAR Left
   VAR Message    INIT ""
   VAR Right
   VAR aItems     INIT {}
   VAR lCursor    INIT 0
   VAR TextValue  INIT ""
   VAR Top
   VAR TypeOut    INIT .F.
   VAR Value      INIT 0

   METHOD New( nTop, nLeft, nBottom, nRight )
   METHOD AddItem( oButton )
   METHOD DelItem( nPos )
   METHOD InsItem( nPos, oButton )
   METHOD GetItem( nPos )
   METHOD GetAccel( xKey )
   METHOD Display()
   METHOD HitTest( nRow, nCol )
   METHOD SetFocus()
   METHOD KillFocus()
   METHOD NextItem()
   METHOD PrevItem()
   METHOD Select( xValue )
   METHOD SetColor( cColor )
   METHOD SetStyle( cStyle )
   METHOD Change( nPos )

ENDCLASS

METHOD New( nTop, nLeft, nBottom, nRight ) CLASS HBRadioGroup

   ::Top := nTop
   ::Left := nLeft
   ::Bottom := nBottom
   ::Right := nRight
   ::CapRow := nTop
   ::CapCol := nLeft + 2
   /* B_SINGLE when the group is inactive, B_DOUBLE with the focus */
   ::ColdBox := Chr( 218 ) + Chr( 196 ) + Chr( 191 ) + Chr( 179 ) + ;
                Chr( 217 ) + Chr( 196 ) + Chr( 192 ) + Chr( 179 )
   ::HotBox := Chr( 201 ) + Chr( 205 ) + Chr( 187 ) + Chr( 186 ) + ;
               Chr( 188 ) + Chr( 205 ) + Chr( 200 ) + Chr( 186 )
   IF IsDefColor()
      ::ColorSpec := "W/N,W/N,W+/N"
   ELSE
      ::ColorSpec := GuiColors( { CLR_BORDER, CLR_STANDARD, CLR_BACKGROUND } )
   ENDIF

   RETURN Self

METHOD AddItem( oButton ) CLASS HBRadioGroup

   IF ValType( oButton ) == "O" .AND. Left( oButton:ClassName(), 10 ) == "RADIOBUTTO"
      AAdd( ::aItems, oButton )
      ::ItemCount++
   ENDIF

   RETURN Self

METHOD DelItem( nPos ) CLASS HBRadioGroup

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      ADel( ::aItems, nPos, .T. )
      ::ItemCount--
   ENDIF
   IF ::HasFocus .AND. ::ItemCount < ::Value
      ::Value := ::ItemCount
      ::TextValue := iif( ::Value > 0, ::aItems[ ::Value ]:Data, "" )
      ::Buffer := iif( ValType( ::Buffer ) == "N", ::Value, ::TextValue )
   ENDIF

   RETURN Self

METHOD InsItem( nPos, oButton ) CLASS HBRadioGroup

   IF ValType( oButton ) == "O" .AND. Left( oButton:ClassName(), 10 ) == "RADIOBUTTO" .AND. ;
         nPos >= 1 .AND. nPos <= ::ItemCount
      AIns( ::aItems, nPos, oButton, .T. )
      ::ItemCount++
   ENDIF

   RETURN iif( nPos >= 1 .AND. nPos <= ::ItemCount, ::aItems[ nPos ], NIL )

METHOD GetItem( nPos ) CLASS HBRadioGroup

   IF nPos >= 1 .AND. nPos <= ::ItemCount
      RETURN ::aItems[ nPos ]
   ENDIF

   RETURN NIL

/* The button whose accelerator is the key, 0 when none. */
METHOD GetAccel( xKey ) CLASS HBRadioGroup

   LOCAL i

   IF ValType( xKey ) == "N"
      xKey := Chr( xKey )
   ELSEIF ValType( xKey ) != "C"
      RETURN 0
   ENDIF
   FOR i := 1 TO ::ItemCount
      IF ::aItems[ i ]:IsAccel( xKey )
         RETURN i
      ENDIF
   NEXT

   RETURN 0

/* The frame (double with the focus), the caption and the buttons. */
METHOD Display() CLASS HBRadioGroup

   LOCAL cOldColor := SetColor(), nRow := Row(), nCol := Col()
   LOCAL cBox, cOther, cCaption, nAmp, i

   DispBegin()
   cBox := iif( ::HasFocus, ::HotBox, ::ColdBox )
   cOther := iif( ::HasFocus, ::ColdBox, ::HotBox )
   SetColor( __GUIColor( ::ColorSpec, 1 ) )
   IF ! Empty( cBox )
      DispBox( ::Top, ::Left, ::Bottom, ::Right, cBox )
   ELSEIF ! Empty( cOther )
      DispBox( ::Top, ::Left, ::Bottom, ::Right, cOther )
   ENDIF
   IF ! Empty( ::Caption )
      cCaption := SplitCaption( ::Caption, @nAmp )
      OutAt( ::CapRow, ::CapCol, cCaption, __GUIColor( ::ColorSpec, 2 ) )
      IF nAmp != 0
         OutAt( ::CapRow, ::CapCol + nAmp - 1, SubStr( cCaption, nAmp, 1 ), __GUIColor( ::ColorSpec, 3 ) )
      ENDIF
   ENDIF
   FOR i := 1 TO ::ItemCount
      ::aItems[ i ]:Display()
   NEXT
   DispEnd()
   SetColor( cOldColor )
   SetPos( nRow, nCol )

   RETURN Self

/* The frame parts, the caption, the number of the button hit, or the
   inside of the group. */
METHOD HitTest( nRow, nCol ) CLASS HBRadioGroup

   LOCAL i

   IF ! Empty( ::ColdBox + ::HotBox )
      DO CASE
      CASE nRow == ::Top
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
      CASE nCol == ::Left .OR. nCol == ::Right
         IF nRow > ::Top .AND. nRow < ::Bottom
            RETURN iif( nCol == ::Left, HTLEFT, HTRIGHT )
         ENDIF
         RETURN HTNOWHERE
      ENDCASE
   ENDIF
   IF ! Empty( ::Caption ) .AND. nRow == ::CapRow .AND. nCol >= ::CapCol .AND. ;
         nCol < ::CapCol + CaptionWidth( ::Caption )
      RETURN HTCAPTION
   ENDIF
   IF nRow >= ::Top .AND. nRow <= ::Bottom .AND. nCol >= ::Left .AND. nCol <= ::Right
      FOR i := 1 TO ::ItemCount
         IF ::aItems[ i ]:HitTest( nRow, nCol ) != HTNOWHERE
            RETURN i
         ENDIF
      NEXT
      RETURN HTCLIENT
   ENDIF

   RETURN HTNOWHERE

METHOD SetFocus() CLASS HBRadioGroup

   LOCAL i

   IF ! ::HasFocus
      ::lCursor := SetCursor( 0 )
      ::HasFocus := .T.
      DispBegin()
      FOR i := 1 TO ::ItemCount
         ::aItems[ i ]:SetFocus()
      NEXT
      ::Display()
      DispEnd()
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
   ENDIF

   RETURN Self

METHOD KillFocus() CLASS HBRadioGroup

   LOCAL i

   IF ::HasFocus
      ::HasFocus := .F.
      IF ValType( ::FBlock ) == "B"
         Eval( ::FBlock )
      ENDIF
      DispBegin()
      FOR i := 1 TO ::ItemCount
         ::aItems[ i ]:KillFocus()
      NEXT
      ::Display()
      DispEnd()
      SetCursor( ::lCursor )
   ENDIF

   RETURN Self

/* Next and previous button, round. */
METHOD NextItem() CLASS HBRadioGroup

   IF ::HasFocus .AND. ::ItemCount > 0
      ::Change( iif( ::Value == ::ItemCount, 1, ::Value + 1 ) )
   ENDIF

   RETURN Self

METHOD PrevItem() CLASS HBRadioGroup

   IF ::HasFocus .AND. ::ItemCount > 0
      ::Change( iif( ::Value <= 1, iif( ::Value == 0, 1, ::ItemCount ), ::Value - 1 ) )
   ENDIF

   RETURN Self

/* Selects a button by number or by its data; a string that no button has
   only goes to the buffer. */
METHOD Select( xValue ) CLASS HBRadioGroup

   LOCAL i

   IF ValType( xValue ) == "C"
      FOR i := 1 TO ::ItemCount
         IF ::aItems[ i ]:Data == xValue
            IF ::Buffer == NIL
               ::Buffer := ""
            ENDIF
            ::Change( i )
            RETURN Self
         ENDIF
      NEXT
      ::Buffer := xValue
   ELSEIF ValType( xValue ) == "N" .AND. xValue >= 1 .AND. xValue <= ::ItemCount
      IF ::Buffer == NIL
         ::Buffer := 0
      ENDIF
      ::Change( xValue )
   ENDIF

   RETURN Self

/* Moves the selection to button nPos. */
METHOD Change( nPos ) CLASS HBRadioGroup

   IF nPos != ::Value
      DispBegin()
      IF ::Value > 0
         ::aItems[ ::Value ]:Select( .F. )
         ::aItems[ ::Value ]:Display()
      ENDIF
      IF nPos > 0
         ::aItems[ nPos ]:Select( .T. )
         ::aItems[ nPos ]:Display()
      ENDIF
      DispEnd()
      ::Value := nPos
      ::TextValue := ::aItems[ nPos ]:Data
      ::Buffer := iif( ValType( ::Buffer ) == "N", nPos, ::TextValue )
   ENDIF

   RETURN Self

METHOD SetColor( cColor ) CLASS HBRadioGroup

   LOCAL i

   FOR i := 1 TO ::ItemCount
      ::aItems[ i ]:ColorSpec := cColor
   NEXT

   RETURN Self

METHOD SetStyle( cStyle ) CLASS HBRadioGroup

   LOCAL i

   FOR i := 1 TO ::ItemCount
      ::aItems[ i ]:Style := cStyle
   NEXT

   RETURN Self

FUNCTION RadioGroup( nTop, nLeft, nBottom, nRight )

   IF ValType( nTop ) == "N" .AND. ValType( nLeft ) == "N" .AND. ;
         ValType( nBottom ) == "N" .AND. ValType( nRight ) == "N"
      RETURN HBRadioGroup():New( nTop, nLeft, nBottom, nRight )
   ENDIF

   RETURN NIL

/* @ GET … RADIOGROUP */
FUNCTION _RadioGrp_( nTop, nLeft, nBottom, nRight, xValue, aItems, cCaption, cMessage, ;
                     cColor, bFBlock )

   LOCAL oGroup := RadioGroup( nTop, nLeft, nBottom, nRight ), i

   IF oGroup != NIL
      oGroup:Caption := iif( cCaption == NIL, "", cCaption )
      oGroup:ColorSpec := cColor
      oGroup:Message := cMessage
      oGroup:FBlock := bFBlock
      FOR i := 1 TO Len( aItems )
         oGroup:AddItem( aItems[ i ] )
      NEXT
      oGroup:Select( xValue )
   ENDIF

   RETURN oGroup

/* ---------------------------------------------------------------- */

CREATE CLASS HBScrollBar

   EXPORTED:

   VAR ClassName  INIT "SCROLLBAR"
   VAR BarLength
   VAR Cargo
   VAR ColorSpec
   VAR SBlock
   VAR Style

   METHOD New( nStart, nEnd, nOffset, bSBlock, nOrient )
   METHOD Display()
   METHOD HitTest( nRow, nCol )
   METHOD Update()
   ACCESS Current INLINE ::nCurrent
   ASSIGN Current( n ) INLINE ::SetCurrent( n )
   ACCESS End INLINE ::nEnd
   ASSIGN End( n ) INLINE ::SetEnd( n )
   ACCESS Offset INLINE ::nOffset
   ASSIGN Offset( n ) INLINE iif( ValType( n ) == "N", ::nOffset := n, ::nOffset )
   ACCESS Orient INLINE ::nOrient
   ASSIGN Orient( n ) INLINE iif( n == 1 .OR. n == 2, ::nOrient := n, ::nOrient )
   ACCESS Start INLINE ::nStart
   ASSIGN Start( n ) INLINE ::SetStart( n )
   ACCESS ThumbPos INLINE ::nThumbPos
   ASSIGN ThumbPos( n ) INLINE ::SetThumbPos( n )
   ACCESS Total INLINE ::nTotal
   ASSIGN Total( n ) INLINE iif( ValType( n ) == "N" .AND. n >= 2, ::nTotal := n, ::nTotal )

   HIDDEN:

   VAR nCurrent   INIT 0
   VAR nEnd       INIT 0
   VAR nOffset    INIT 0
   VAR nOrient    INIT 0
   VAR nStart     INIT 0
   VAR nThumbPos  INIT 1
   VAR nTotal     INIT 100
   METHOD SetCurrent( n )
   METHOD SetEnd( n )
   METHOD SetStart( n )
   METHOD SetThumbPos( n )
   METHOD CalcThumb()

ENDCLASS

METHOD New( nStart, nEnd, nOffset, bSBlock, nOrient ) CLASS HBScrollBar

   ::BarLength := nEnd - nStart - 1
   ::Current := 1
   ::ColorSpec := GuiColors( { CLR_UNSELECTED, CLR_ENHANCED } )
   ::End := nEnd
   ::Offset := nOffset
   ::Orient := nOrient
   ::SBlock := bSBlock
   ::Start := nStart
   IF nOrient == 1
      ::Style := Chr( 24 ) + Chr( 176 ) + Chr( 178 ) + Chr( 25 )
   ELSEIF nOrient == 2
      ::Style := Chr( 27 ) + Chr( 176 ) + Chr( 178 ) + Chr( 26 )
   ENDIF
   ::ThumbPos := 1
   ::Total := 1

   RETURN Self

METHOD SetCurrent( n ) CLASS HBScrollBar

   IF ValType( n ) == "N" .AND. n <= ::nTotal
      ::nCurrent := n
   ENDIF

   RETURN ::nCurrent

METHOD SetEnd( n ) CLASS HBScrollBar

   IF ValType( n ) == "N" .AND. n >= ::nStart
      ::nEnd := n
      ::BarLength := n - ::nStart - 1
   ENDIF

   RETURN ::nEnd

METHOD SetStart( n ) CLASS HBScrollBar

   IF ValType( n ) == "N" .AND. n <= ::nEnd
      ::nStart := n
      ::BarLength := ::nEnd - n - 1
   ENDIF

   RETURN ::nStart

METHOD SetThumbPos( n ) CLASS HBScrollBar

   IF ValType( n ) == "N"
      ::nThumbPos := iif( n < 1, 1, Min( n, ::BarLength ) )
   ENDIF

   RETURN ::nThumbPos

/* Places the thumb from Current and Total; .F. when the bar is too short
   or there is nothing to scroll. */
METHOD CalcThumb() CLASS HBScrollBar

   IF ::BarLength < 2 .OR. ::nTotal < 2
      RETURN .F.
   ENDIF
   IF ::nCurrent > 1
      ::ThumbPos := Max( 1, Min( ::BarLength, Round( ::nCurrent / ::nTotal * ::BarLength, 0 ) ) )
   ELSE
      ::ThumbPos := 1
   ENDIF

   RETURN .T.

METHOD Display() CLASS HBScrollBar

   LOCAL cOldColor := SetColor(), nRow := Row(), nCol := Col()
   LOCAL cStyle := ::Style, cColor1, cColor2, i

   IF ! ::CalcThumb()
      RETURN .F.
   ENDIF
   cColor1 := __GUIColor( ::ColorSpec, 1 )
   cColor2 := __GUIColor( ::ColorSpec, 2 )
   DispBegin()
   IF ::nOrient == 1
      SetColor( cColor1 )
      FOR i := ::nStart + 1 TO ::nEnd - 1
         DispOutAt( i, ::nOffset, SubStr( cStyle, 2, 1 ) )
      NEXT
      SetColor( cColor2 )
      DispOutAt( ::nStart, ::nOffset, Left( cStyle, 1 ) )
      DispOutAt( ::nStart + ::nThumbPos, ::nOffset, SubStr( cStyle, 3, 1 ) )
      DispOutAt( ::nEnd, ::nOffset, SubStr( cStyle, 4, 1 ) )
   ELSE
      DispOutAt( ::nOffset, ::nStart + 1, Replicate( SubStr( cStyle, 2, 1 ), ::nEnd - 1 - ::nStart ), cColor1 )
      SetColor( cColor2 )
      DispOutAt( ::nOffset, ::nStart, Left( cStyle, 1 ) )
      DispOutAt( ::nOffset, ::nStart + ::nThumbPos, SubStr( cStyle, 3, 1 ) )
      DispOutAt( ::nOffset, ::nEnd, SubStr( cStyle, 4, 1 ) )
   ENDIF
   DispEnd()
   SetColor( cOldColor )
   SetPos( nRow, nCol )

   RETURN .T.

METHOD HitTest( nRow, nCol ) CLASS HBScrollBar

   LOCAL nPos, nAt

   IF ::nOrient == 1
      /* a vertical bar also answers in the column right of it */
      IF nCol != ::nOffset .AND. nCol != ::nOffset + 1
         RETURN HTNOWHERE
      ENDIF
      nPos := nRow
   ELSEIF ::nOrient == 2
      IF nRow != ::nOffset
         RETURN HTNOWHERE
      ENDIF
      nPos := nCol
   ELSE
      RETURN HTNOWHERE
   ENDIF
   nAt := ::nStart + ::nThumbPos
   DO CASE
   CASE nPos < ::nStart .OR. nPos > ::nEnd
      RETURN HTNOWHERE
   CASE nPos == ::nStart
      RETURN HTSCROLLUNITDEC
   CASE nPos == ::nEnd
      RETURN HTSCROLLUNITINC
   CASE nPos < nAt
      RETURN HTSCROLLBLOCKDEC
   CASE nPos > nAt
      RETURN HTSCROLLBLOCKINC
   ENDCASE

   RETURN HTSCROLLTHUMBDRAG

/* Moves the thumb after Current changed; .T. when it moved. */
METHOD Update() CLASS HBScrollBar

   LOCAL nOld := ::nThumbPos, nRow, nCol

   IF ! ::CalcThumb() .OR. nOld == ::nThumbPos
      RETURN .F.
   ENDIF
   nRow := Row()
   nCol := Col()
   DispBegin()
   IF ::nOrient == 1
      DispOutAt( ::nStart + nOld, ::nOffset, SubStr( ::Style, 2, 1 ), __GUIColor( ::ColorSpec, 1 ) )
      DispOutAt( ::nStart + ::nThumbPos, ::nOffset, SubStr( ::Style, 3, 1 ), __GUIColor( ::ColorSpec, 2 ) )
   ELSE
      DispOutAt( ::nOffset, ::nStart + nOld, SubStr( ::Style, 2, 1 ), __GUIColor( ::ColorSpec, 1 ) )
      DispOutAt( ::nOffset, ::nStart + ::nThumbPos, SubStr( ::Style, 3, 1 ), __GUIColor( ::ColorSpec, 2 ) )
   ENDIF
   DispEnd()
   SetPos( nRow, nCol )

   RETURN .T.

FUNCTION ScrollBar( nStart, nEnd, nOffset, bSBlock, nOrient )

   IF ValType( nStart ) != "N" .OR. ValType( nEnd ) != "N" .OR. ValType( nOffset ) != "N"
      RETURN NIL
   ENDIF
   IF nOrient == NIL
      nOrient := 1
   ENDIF
   IF nOrient != 1 .AND. nOrient != 2
      RETURN NIL
   ENDIF

   RETURN HBScrollBar():New( nStart, nEnd, nOffset, bSBlock, nOrient )
