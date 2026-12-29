// rharbour-test: args --gt dump
// Alert() once CT windows started: a CT window in the middle of the screen,
// buttons chosen by arrows, Tab, Enter, the first letter or Esc. The screens
// were compared with real xHarbour (GTTRM) in a terminal; this test checks
// the answers and that the window closes.
#include "inkey.ch"
PROCEDURE Main()
   CtwInit()
   SetColor( "W/B" )
   CLS
   @ 0, 0 SAY "screen below"
   WOpen( 3, 5, 12, 40, .T. )
   WBox()
   ? "in window"
   __Keyboard( { K_RIGHT, K_ENTER } )
   ? Alert( "First line;second line", { "Yes", "No", "Maybe" } )
   __Keyboard( { K_TAB, K_TAB, K_TAB, K_ENTER } )
   ?? Alert( "Tab", { "Yes", "No", "Maybe" } )
   __Keyboard( { Asc( "m" ) } )
   ?? Alert( "Letter", { "Yes", "No", "Maybe" } )
   __Keyboard( { K_ESC } )
   ?? Alert( "Esc", { "Yes", "No" } )
   ?? WSelect(), WNum(), Row(), Col()
   RETURN
