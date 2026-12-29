// Mouse functions without a mouse (the stream driver): MPresent(), MRow(), MCol(),
// MSetCursor(), MShow()/MHide(), MSetPos(), MLeftDown(), MRightDown(), MDblClk(),
// MSaveState()/MRestState(), NumButtons(), SetMouse(), mouse keys and SET EVENTMASK.
// Output of real xHarbour (GTCGI).
#include "inkey.ch"
PROCEDURE Main()
   LOCAL cState
   ? MPresent(), MRow(), MCol(), MRow( .T. ), MCol( .T. ), NumButtons()
   ? MSetCursor(), MSetCursor( .T. ), MSetCursor(), MSetCursor( "x" ), MSetCursor()
   MHide()
   ? MSetCursor()
   MShow()
   ? MSetCursor()
   MSetPos( 5, 7 )
   ? MRow(), MCol(), MLeftDown(), MRightDown()
   ? MDblClk(), MDblClk( 300 ), MDblClk(), MDblClk( 0 ), MDblClk( -5 ), MDblClk()
   cState := MSaveState()
   ? Len( cState ), Asc( SubStr( cState, 9, 1 ) ), Asc( SubStr( cState, 21, 1 ) ) == MaxRow(), Asc( SubStr( cState, 25, 1 ) )
   MSetCursor( .F. )
   MRestState( cState )
   ? MSetCursor()
   MRestState( "short" )
   ? SetMouse(), SetMouse( .F. ), SetMouse( , 3 ), SetMouse()
   MSetBounds( 1, 1, 5, 5 )
   ? Len( MSaveState() ), Asc( SubStr( MSaveState(), 13, 1 ) )
   ? Set( _SET_EVENTMASK ), INKEY_KEYBOARD, INKEY_ALL
   // a mouse key outside the event mask is dropped
   __Keyboard( { K_LBUTTONDOWN, Asc( "a" ) } )
   ? NextKey(), NextKey(), Inkey(), LastKey()
   __Keyboard( { K_LBUTTONDOWN } )
   ? Inkey( 0, INKEY_ALL ), LastKey()
   SET EVENTMASK TO INKEY_ALL
   __Keyboard( { K_MOUSEMOVE, K_RBUTTONDOWN } )
   ? Inkey(), Inkey(), LastKey()
   RETURN
