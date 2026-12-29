// Wait states according to xHarbour (setkey.c, setfunc.prg, wait.prg,
// inkey.c, menuto.prg, achoice.prg, alert.prg) on the GTCGI stream:
// Inkey( 0 ) without keys returns Enter. The output matches xHarbour with GTCGI.
#include "inkey.ch"
#include "achoice.ch"

MEMVAR nChoice

PROCEDURE Main()
   LOCAL c, b, n, a

   // SET KEY and SetKey()
   SET KEY K_F2 TO ShowHelp
   ? ValType( SetKey( K_F2 ) ), ValType( SetKey( K_F3 ) )
   b := SetKey( K_F2, {|| QOut( "block F2" ) } )
   ? ValType( b ), ValType( SetKey( K_F2, b ) ), ValType( SetKey( K_F2 ) )
   ? SetKey( 0, b ), SetKey( "x" ), SetKey()

   // WAIT: a SET KEY key runs its block and the waiting goes on
   __Keyboard( { K_F2, "w" } )
   WAIT "Press:" TO c
   ? "[" + c + "]", Len( c )
   KEYBOARD Chr( K_LEFT )
   WAIT TO c
   ? Asc( c ), Len( c )
   WAIT
   ? LastKey()

   // SET FUNCTION: a key types a text
   SET FUNCTION 3 TO "abc"
   __Keyboard( { K_F3 } )
   ? Inkey(), Inkey()
   __Keyboard( { K_F3 } )
   WAIT "" TO c
   ? c, Inkey(), Inkey(), Inkey()
   SET FUNCTION 3 TO
   ? SetKey( K_F3 )

   // Inkey() blocks
   SetInkeyAfterBlock( {|k| IIf( k == Asc( "x" ), 0, k + 1000 ) } )
   SetInkeyBeforeBlock( {|| QQOut( " before" ) } )
   KEYBOARD "xa"
   ? Inkey( 0 ), LastKey(), NextKey()
   ? ValType( SetInkeyAfterBlock( NIL ) ), ValType( SetInkeyBeforeBlock( 5 ) )
   ? ValType( SetInkeyBeforeBlock() ), ValType( SetInkeyAfterBlock() )

   // MENU TO on a stream
   nChoice := 2
   SET MESSAGE TO 22 CENTER
   @ 5, 10 PROMPT "First" MESSAGE "message 1"
   @ 6, 10 PROMPT "Second"
   @ 7, 10 PROMPT "Third"
   KEYBOARD Chr( K_DOWN )
   MENU TO nChoice
   ? "choice", nChoice
   n := 9
   MENU TO n
   ? "no items", n
   @ 1, 1 PROMPT "Yes"
   @ 2, 1 PROMPT "No"
   KEYBOARD "n"
   SET MESSAGE TO
   MENU TO n
   ? "hot key", n, ReadVar()
   @ 1, 1 PROMPT "Yes"
   __Keyboard( { K_F2, K_ESC } )
   MENU TO nUnknown
   ? "esc", nUnknown, Type( "nUnknown" )

   // AChoice() on a stream
   a := { "Alpha", "Beta", "Gamma", "" , "Delta" }
   KEYBOARD Chr( K_DOWN ) + Chr( K_DOWN )
   ? AChoice( 1, 1, 3, 10, a )
   KEYBOARD "b"
   ? AChoice( 1, 1, 3, 10, a, { .T., .F., .T. } )
   ? AChoice( 1, 1, 3, 10, {} ), AChoice( 1, 1, 3, 10, a, .F. )
   KEYBOARD Chr( K_ESC )
   ? AChoice( 1, 1, 3, 10, a, , "Udf" )

   // Alert() on a stream: the message and the buttons on a line, returns 1
   ? Alert( "Hello;world", { "Yes", "No" } )
   ? Alert( { "line 1", 2, "line 3" }, { "", "OK" } )
   ? Alert( 12.5 ), Alert( .T. ), Alert()
   ?
RETURN

PROCEDURE ShowHelp( p, l, v )
   ? "ShowHelp", p, l, "[" + v + "]"
RETURN

FUNCTION Udf( nMode, nItem, nRow )
   ? "udf", nMode, nItem, nRow, LastKey()
RETURN IIf( nMode == AC_EXCEPT, AC_ABORT, AC_CONT )
