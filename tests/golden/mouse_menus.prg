// The mouse in MENU TO, AChoice() and READ without a mouse: the stream
// driver keeps the mouse at row 0 and column 0, so the menus, lists and
// GETs under test start there. Output of real xHarbour (GTCGI).
#include "inkey.ch"
#include "achoice.ch"

MEMVAR nMode, nLast

PROCEDURE Main()
   LOCAL n, a := { "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta" }
   LOCAL c1, c2, GetList := {}
   PRIVATE nMode := -1, nLast := -1
   SET EVENTMASK TO INKEY_ALL
   ? MRow(), MCol()
   // MENU TO: a click selects the prompt under the mouse and ends the menu
   n := 3
   Prompts()
   __Keyboard( { K_LBUTTONDOWN } )
   MENU TO n
   ? "menu click", n
   // a mouse move selects only, Enter ends
   n := 2
   Prompts()
   __Keyboard( { K_MOUSEMOVE, K_ENTER } )
   MENU TO n
   ? "menu move", n
   // a click outside the prompts ends with the current prompt
   n := 2
   @ 5, 10 PROMPT "First"
   @ 6, 10 PROMPT "Second"
   __Keyboard( { K_LDBLCLK } )
   MENU TO n
   ? "menu outside", n
   // AChoice(): a click moves to the item, a double click chooses it
   __Keyboard( { K_LBUTTONDOWN, K_ENTER } )
   ? "achoice click", AChoice( 0, 0, 3, 10, a, , , 3, 2 )
   __Keyboard( { K_LDBLCLK } )
   ? "achoice dblclk", AChoice( 0, 0, 3, 10, a, , , 3, 2 )
   // the wheel pages like PgDn and PgUp
   __Keyboard( { K_MWBACKWARD, K_ENTER } )
   ? "achoice wheel down", AChoice( 0, 0, 3, 10, a )
   __Keyboard( { K_MWBACKWARD, K_MWFORWARD, K_ENTER } )
   ? "achoice wheel up", AChoice( 5, 0, 8, 10, a )
   // a click outside the list does nothing
   __Keyboard( { K_LDBLCLK, K_ENTER } )
   ? "achoice outside", AChoice( 5, 0, 8, 10, a, , , 2 )
   // a double click with a user function: LastKey() is Enter
   __Keyboard( { K_LDBLCLK } )
   ? "achoice udf", AChoice( 0, 0, 3, 10, a, , "Udf", 3, 2 ), nMode, nLast
   // READ: a click in another GET goes there
   c1 := "first     "
   c2 := "second    "
   @ 2, 0 GET c1
   @ 0, 0 GET c2
   __Keyboard( { K_LBUTTONDOWN, Asc( "X" ), K_ENTER } )
   READ
   ? "read hit", c1, c2
   // a click in the active GET moves the cursor
   c1 := "first     "
   @ 0, 0 GET c1
   __Keyboard( { K_RIGHT, K_RIGHT, K_LBUTTONDOWN, Asc( "Y" ), K_ENTER } )
   READ
   ? "read same", c1
   // a failed VALID keeps the active GET
   c1 := "          "
   c2 := "second    "
   @ 2, 0 GET c1 VALID ! Empty( c1 )
   @ 0, 0 GET c2
   __Keyboard( { K_LBUTTONDOWN, Asc( "Z" ), K_ENTER, K_ENTER } )
   READ
   ? "read valid", c1, c2
   // a WHEN of .F. keeps the active GET
   c1 := "first     "
   c2 := "second    "
   @ 2, 0 GET c1
   @ 0, 0 GET c2 WHEN .F.
   __Keyboard( { K_LBUTTONDOWN, Asc( "W" ), K_ENTER } )
   READ
   ? "read when", c1, c2
   ?
   RETURN

STATIC PROCEDURE Prompts()
   @ 0, 0 PROMPT "One"
   @ 1, 0 PROMPT "Two"
   @ 2, 0 PROMPT "Three"
   RETURN

FUNCTION Udf( nM )
   IF nM == AC_EXCEPT
      nMode := nM
      nLast := LastKey()
      RETURN AC_ABORT
   ENDIF
   RETURN AC_CONT
