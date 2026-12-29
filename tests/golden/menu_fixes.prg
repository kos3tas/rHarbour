// rharbour-test: args --gt dump
// MenuModal(): where rHarbour differs from xHarbour on purpose (see
// docs/terminal.md). The output is rHarbour's own: xHarbour fails at the
// accelerator of a GET from the menu and leaves the cursor hidden after a
// shortcut.
#include "inkey.ch"
#include "setcurs.ch"

PROCEDURE Main()
   LOCAL oTop, oFile, GetList := {}, cA := "aaaa", cB := "bbbb", nRet := 0
   oTop := TopBar( 0, 0, 59 )
   oFile := Popup()
   oFile:AddItem( MenuItem( "&New", {|| QOut( "new" ) }, K_F3, "Create a file", 11 ) )
   oTop:AddItem( MenuItem( "&File", oFile ) )

   /* A shortcut as the first key: the cursor comes back. */
   SetCursor( SC_NORMAL )
   SetPos( 5, 7 )
   hb_KeyPut( K_F3 )
   nRet := MenuModal( oTop, 0 )
   ? nRet, SetCursor() == SC_NORMAL

   /* The accelerator of a GET from the menu (GetList given). */
   SetPos( 10, 0 )
   @ 10, 2 GET cA CAPTION "&A"
   @ 11, 2 GET cB CAPTION "&B"
   SetKey( K_F10, {|| nRet := MenuModal( oTop, 1, , , , , GetList ) } )
   AEval( { K_F10, K_DOWN, K_ALT_B, Asc( "y" ), K_ENTER }, {| k | hb_KeyPut( k ) } )
   READ
   SetPos( 13, 0 )
   ? nRet, cA, cB
   ?
RETURN
