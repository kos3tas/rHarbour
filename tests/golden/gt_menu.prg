// rharbour-test: args --gt dump --codepage CS852
// MENU TO, AChoice() and Alert() on the screen according to xHarbour (menuto.prg,
// achoice.prg, hbgtcore.c). KEYBOARD supplies the keys; the driver DUMP prints
// the screen at the end. The screen matches xHarbour with GTTRM.
#include "inkey.ch"
#include "achoice.ch"

MEMVAR nLine

PROCEDURE Main()
   LOCAL n, a, s
   PUBLIC nLine := 14

   SetColor( "W/N,N/W,,,W+/N" )
   CLS
   @ 0, 0 SAY "MENU TO"
   SET MESSAGE TO 4
   @ 1, 2 PROMPT "Folder" MESSAGE "Working on files"
   @ 1, 12 PROMPT "Modify" MESSAGE {|| "Code: " + ReadVar() }
   @ 1, 22 PROMPT "Leave"
   __Keyboard( { K_RIGHT, K_RIGHT, K_RIGHT, K_LEFT } )
   SET KEY K_F2 TO Show
   __Keyboard( { K_RIGHT, K_RIGHT, K_F2, K_RIGHT, K_ENTER } )
   n := 1
   MENU TO n
   @ 2, 40 SAY "n = " + LTrim( Str( n ) ) + " " + Str( Row(), 2 ) + Str( Col(), 3 )
   SET KEY K_F2 TO

   // AChoice() with a scrolled window and unselectable items
   a := { "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta", "Iota", "Kappa" }
   s := { .T., .F., .T., .T., "1 == 2", .T., .T., .T., .T., .T. }
   @ 5, 0 SAY "AChoice"
   @ 6, 0 TO 11, 12
   __Keyboard( { K_DOWN, K_DOWN, K_DOWN, K_PGDN, "e", K_ENTER } )
   n := AChoice( 7, 1, 10, 11, a, s )
   @ 12, 0 SAY "n = " + LTrim( Str( n ) )

   // AChoice() with a user function
   __Keyboard( { K_END, K_UP, K_ENTER } )
   n := AChoice( 7, 20, 10, 30, a, , "Udf", 5, 1 )
   @ 12, 20 SAY "n = " + LTrim( Str( n ) )

   // Alert() with keys
   __Keyboard( { K_RIGHT, K_RIGHT, K_ENTER } )
   n := Alert( "Save changes?", { "Yes", "No", "Back" } )
   __Keyboard( { "b" } )
   n := n * 10 + Alert( "Save changes?", { "Yes", "No", "Back" } )
   n := n * 10 + Alert( "No key now" )
   @ 12, 40 SAY "alert " + LTrim( Str( n ) )
   Inkey( 0 )
RETURN

PROCEDURE Show( p, l, v )
   @ 3, 40 SAY "F2 " + p + " " + v
RETURN

FUNCTION Udf( nMode, nItem, nRow )
   @ nLine++, 20 SAY Str( nMode, 1 ) + Str( nItem, 3 ) + Str( nRow, 3 ) + Str( LastKey(), 5 )
   IF nMode == AC_EXCEPT
      RETURN IIf( LastKey() == K_ENTER, AC_SELECT, AC_CONT )
   ENDIF
RETURN AC_CONT
