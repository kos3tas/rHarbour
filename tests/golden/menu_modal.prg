// rharbour-test: args --gt dump
// MenuModal() and READ MENU: keys in the top bar and the popups, nested
// popups, accelerators, shortcuts, Esc, the message line and a GET
// accelerator from the menu. Snapshots of the screen (text and colour
// attributes) go to stdout; the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "button.ch"
#include "box.ch"

PROCEDURE Main()
   LOCAL oTop, oFile, oSub, oEdit, GetList := {}, cA := "aaaa", cB := "bbbb", nRet
   SnapOpen()
   SetColor( "W/B,GR+/R,,,BG/B" )
   CLS
   oTop := TopBar( 0, 0, 59 )
   oFile := Popup()
   oFile:AddItem( MenuItem( "&New", {|| Said( "new" ) }, K_F3, "Create a file", 11 ) )
   oFile:AddItem( MenuItem( "&Open...", {|| Said( "open" ) }, , "Open a file", 12 ) )
   oFile:AddItem( MenuItem( MENU_SEPARATOR ) )
   oSub := Popup()
   oSub:AddItem( MenuItem( "&One", {|| Said( "one" ) }, , "First", 31 ) )
   oSub:AddItem( MenuItem( "&Two", {|| Said( "two" ) }, , "Second", 32 ) )
   oFile:AddItem( MenuItem( "&Recent", oSub, , "Recent files", 13 ) )
   oFile:AddItem( MenuItem( "E&xit", {|| Said( "exit" ) }, , "Leave", 14 ) )
   oEdit := Popup()
   oEdit:Border := B_DOUBLE + SEPARATOR_DOUBLE
   oEdit:AddItem( MenuItem( "&Copy", {|| Said( "copy" ) }, , "Copy", 21 ) )
   oEdit:AddItem( MenuItem( "&Paste", {|| Said( "paste" ) }, , "Paste", 22 ) )
   oEdit:AddItem( MenuItem( MENU_SEPARATOR ) )
   oEdit:AddItem( MenuItem( "&Wrap", {|| Said( "wrap" ) }, , "Wrap lines", 23 ) )
   oEdit:GetItem( 2 ):Enabled := .F.
   oEdit:GetItem( 4 ):Checked := .T.
   oTop:AddItem( MenuItem( "&File", oFile ) )
   oTop:AddItem( MenuItem( "&Edit", oEdit ) )
   oTop:AddItem( MenuItem( "&Help", {|| Said( "help" ) }, , "Help", 41 ) )
   oTop:GetItem( 3 ):Enabled := .F.
   oTop:AddItem( MenuItem( "&Quit", {|| Said( "quit" ) }, , "Quit the program", 99 ) )
   SetKey( Asc( "~" ), {|| Snap( "menu", 0, 12 ) } )

   /* Down opens the popup, Down moves, Right goes to the next popup,
      Enter runs the item. */
   KEYBOARD Chr( K_DOWN ) + "~" + Chr( K_DOWN ) + "~" + Chr( K_RIGHT ) + "~" + Chr( K_DOWN ) + "~" + Chr( K_ENTER )
   nRet := MenuModal( oTop, 1, 12, 0, 59, "W+/R" )
   Snap( "after Copy " + Str( nRet, 3 ), 0, 12 )

   /* A nested popup, Left back to the top bar, Esc twice. */
   KEYBOARD Chr( K_DOWN ) + Chr( K_UP ) + "~" + Chr( K_UP ) + "~" + Chr( K_ENTER ) + "~" + Chr( K_DOWN ) + "~" + ;
      Chr( K_LEFT ) + "~" + Chr( K_LEFT ) + "~" + Chr( K_ESC ) + "~" + Chr( K_ESC )
   nRet := MenuModal( oTop, 1, 12, 0, 59 )
   Snap( "after Esc " + Str( nRet, 3 ), 0, 12 )

   /* Letters choose items of the popup; any key starts with the first
      item when nSelection is 0. */
   KEYBOARD "z" + Chr( K_DOWN ) + "r" + "~" + "t"
   nRet := MenuModal( oTop, 0, 12, 0, 59 )
   Snap( "after Two " + Str( nRet, 3 ), 0, 12 )

   /* A shortcut from the top bar. */
   hb_KeyPut( K_F3 )
   nRet := MenuModal( oTop, 0 )
   SetPos( 0, 0 )
   Snap( "after F3 " + Str( nRet, 3 ), 0, 12 )

   /* Alt+letters in READ MENU: the menu, then a GET from the menu. */
   @ 7, 2 GET cA CAPTION "&A"
   @ 9, 2 GET cB CAPTION "&B"
   AEval( { Asc( "x" ), K_ALT_E, Asc( "~" ), K_DOWN, Asc( "~" ), K_ALT_Q, Asc( "~" ), K_ALT_E, K_DOWN, Asc( "~" ), K_ALT_B, Asc( "~" ), K_ESC, Asc( "^" ) }, {| k | hb_KeyPut( k ) } )
   /* The type-ahead buffer holds 15 keys: "^" brings the rest. */
   SetKey( Asc( "^" ), {|| Snap( "menu", 0, 12 ), AEval( { K_ESC, Asc( "~" ), K_ALT_B, Asc( "~" ), Asc( "y" ), K_ENTER }, {| k | hb_KeyPut( k ) } ) } )
   READ MENU oTop MSG AT 12, 0, 59 MSG COLOR "W+/G"
   SetPos( 0, 0 )
   Snap( "after READ " + cA + cB + Str( nRet, 3 ), 0, 12 )
   SnapClose()
RETURN

STATIC FUNCTION Said( c )
   @ 11, 40 SAY PadR( c, 10 )
RETURN NIL
