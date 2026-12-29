// Controls of Clipper 5.3: @ GET CHECKBOX, RADIOGROUP, PUSHBUTTON in READ,
// HitTest(), ScrollBar.
#include "inkey.ch"
PROCEDURE Main()
   LOCAL GetList := {}, lOk := .F., nRadio := 2, cRadio := "Blue", cName := "abc  "
   LOCAL aBtn, aBtn2, aG, o
   CLS
   aBtn := { RadioButto( 3, 22, "&Red" ), RadioButto( 4, 22, "&Green" ), RadioButto( 5, 22, "B&lue" ) }
   aBtn2 := { RadioButto( 3, 42, "&Red" ), RadioButto( 4, 42, "&Green" ), RadioButto( 5, 42, "B&lue" ) }
   @ 1, 2 GET cName
   @ 3, 2 GET lOk CHECKBOX CAPTION "&Agree" MESSAGE "check it"
   @ 2, 20, 6, 35 GET nRadio RADIOGROUP aBtn CAPTION "&Color"
   @ 2, 40, 6, 55 GET cRadio RADIOGROUP aBtn2
   @ 8, 2 GET lOk PUSHBUTTON CAPTION "&OK" STATE {|| QOut( "pressed" ) }
   KEYBOARD Chr( K_TAB ) + " " + Chr( K_TAB ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_TAB ) + "g" + Chr( K_TAB ) + Chr( K_ENTER ) + Chr( K_PGDN )
   aG := AClone( GetList )
   READ
   ? lOk, nRadio, cRadio, cName
   ? aBtn[ 1 ]:ClassName(), aBtn[ 3 ]:Data, aG[ 2 ]:Control:ClassName(), aG[ 3 ]:Control:ClassName()
   ? aG[ 3 ]:Control:HitTest( 2, 20 ), aG[ 3 ]:Control:HitTest( 4, 23 ), aG[ 3 ]:Control:HitTest( 2, 23 )
   o := aG[ 3 ]:Control
   ? o:HitTest( 6, 20 ), o:HitTest( 4, 20 ), o:HitTest( 4, 35 ), o:HitTest( 2, 35 ), o:HitTest( 4, 30 ), o:HitTest( 9, 9 )
   ? aG[ 2 ]:Control:HitTest( 3, 3 ), aG[ 2 ]:Control:HitTest( 3, 7 ), aG[ 5 ]:Control:HitTest( 8, 3 ), aG[ 5 ]:Control:HitTest( 8, 6 )
   o := ScrollBar( 2, 10, 70 )
   o:Total := 50
   o:Current := 25
   ? o:Display(), o:ThumbPos, o:BarLength, o:HitTest( 2, 70 ), o:HitTest( 10, 71 ), o:HitTest( 3, 70 ), o:HitTest( 8, 70 ), o:HitTest( 2 + o:ThumbPos, 70 )
   o:Current := 50
   ? o:Update(), o:ThumbPos, o:ClassName()
   o := ScrollBar( 5, 30, 12, , 2 )
   o:Total := 10
   o:Current := 3
   ? o:Display(), o:ThumbPos, o:HitTest( 12, 5 ), o:HitTest( 12, 30 ), o:HitTest( 11, 6 )
   o := PushButton( 1, 1, "&Go" )
   o:Style := "abc"
   ? o:Style, o:ColorSpec
   o:ColorSpec := "W/N,W/N"
   ? o:ColorSpec
   o := CheckBox( 1, 1 )
   ? o:Caption, o:ColorSpec, Len( o:Style )
RETURN
