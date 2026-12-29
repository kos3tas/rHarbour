// TopBarMenu, PopUpMenu and MenuItem: items, navigation, accelerators,
// shortcuts, HitTest() and the coordinates of the popups.
// The output is that of real xHarbour (GTCGI).
#include "inkey.ch"
#include "button.ch"

PROCEDURE Main()
   LOCAL oTop, oFile, oSub, oEdit, oItem, nID, n
   oItem := MenuItem( "&Save", {|| "saved" }, K_F2, "Save it", 7 )
   ? oItem:ClassName(), oItem:Caption, oItem:Enabled, oItem:Checked, oItem:ID, oItem:Message, oItem:Shortcut, oItem:IsPopUp()
   ? Asc( oItem:Style ), Asc( SubStr( oItem:Style, 2 ) ), oItem:Row, oItem:Column
   oItem := MenuItem( MENU_SEPARATOR, {|| NIL } )
   ? oItem:Enabled, oItem:Data, oItem:ID, oItem:Shortcut, Len( oItem:Message )
   oItem := MenuItem()
   ? oItem:Caption == "", oItem:Enabled, oItem:Data

   oFile := Popup()
   ? oFile:ClassName(), oFile:Top, oFile:Left, oFile:Bottom, oFile:Right, oFile:Width, oFile:ItemCount, oFile:Current, oFile:IsOpen()
   ? oFile:ColorSpec, Len( oFile:Border )
   oFile:AddItem( MenuItem( "&New", {|| Feed( "new" ) }, K_F3, "Create", 11 ) )
   oFile:AddItem( MenuItem( "&Open...", {|| Feed( "open" ) }, "o", "Open", 12 ) )
   oFile:AddItem( MenuItem( MENU_SEPARATOR ) )
   oSub := Popup()
   oSub:AddItem( MenuItem( "&One", {|| Feed( "one" ) }, K_F5, "first", 31 ) )
   oSub:AddItem( MenuItem( "&Two", {|| Feed( "two" ) }, , "second", 32 ) )
   oFile:AddItem( MenuItem( "&Recent files", oSub, , "Recent", 13 ) )
   oFile:AddItem( MenuItem( "E&xit", {|| Feed( "exit" ) }, K_ALT_X, "Leave", 14 ) )
   ? oFile:Width, oFile:ItemCount, oFile:GetFirst(), oFile:GetLast(), oFile:GetNext(), oFile:GetPrev()
   oFile:Select( 2 )
   ? oFile:Current, oFile:GetNext(), oFile:GetPrev()
   oFile:Select( 3 )
   ? oFile:Current
   oFile:Select( 4 )
   ? oFile:Current, oFile:GetNext(), oFile:GetPrev()
   oFile:Select( 0 )
   ? oFile:Current
   ? oFile:GetAccel( Asc( "x" ) ), oFile:GetAccel( Asc( "R" ) ), oFile:GetAccel( Asc( "q" ) ), oFile:GetAccel( K_ALT_X )
   ? oFile:GetShortct( K_F3 ), oFile:GetShortct( Asc( "o" ) ), oFile:GetItem( 2 ):Shortcut, oFile:GetShortct( K_F5 )
   ? oFile:GetItem( 0 ), oFile:GetItem( 6 ), oFile:GetItem( 5 ):Caption

   oEdit := Popup( 3, 40 )
   oEdit:AddItem( MenuItem( "&Copy", {|| Feed( "copy" ) }, , "Copy", 21 ) )
   oEdit:AddItem( MenuItem( "&Paste", {|| Feed( "paste" ) }, , "Paste", 22 ) )
   oEdit:InsItem( 1, MenuItem( "Cu&t", {|| Feed( "cut" ) }, , "Cut", 20 ) )
   ? oEdit:ItemCount, oEdit:GetItem( 1 ):Caption, oEdit:Width
   oEdit:InsItem( 4, MenuItem( "X" ) )
   ? oEdit:ItemCount
   oEdit:AddItem( MenuItem( "Select &all text here", {|| NIL }, , "All", 23 ) )
   oEdit:DelItem( 4 )
   ? oEdit:ItemCount, oEdit:Width, oEdit:GetItem( 4 )
   oEdit:SetItem( 2, MenuItem( "C&opy", {|| Feed( "copy" ) }, , "Copy", 21 ) )
   ? oEdit:GetItem( 2 ):Caption, oEdit:Width

   oTop := TopBar( 0, 2, 70 )
   ? TopBar(), TopBar( 1, 2 ), oTop:ClassName(), oTop:Row, oTop:Left, oTop:Right, oTop:ItemCount, oTop:Current
   oTop:AddItem( MenuItem( "&File", oFile ) )
   oTop:AddItem( MenuItem( "&Edit", oEdit ) )
   oTop:AddItem( MenuItem( "&Help", {|| Feed( "help" ) }, K_F1, "Help", 41 ) )
   oTop:AddItem( MenuItem( "&Quit", {|| Feed( "quit" ) }, , "Quit", 99 ) )
   FOR n := 1 TO oTop:ItemCount
      ?? oTop:GetItem( n ):Column
   NEXT
   oTop:GetItem( 3 ):Enabled := .F.
   ? oTop:GetFirst(), oTop:GetLast(), oTop:GetNext(), oTop:GetPrev()
   oTop:Select( 2 )
   ? oTop:Current, oTop:GetNext(), oTop:GetPrev()
   oTop:Select( 2 )
   ? oTop:Current
   oTop:Select( 3 )
   ? oTop:Current
   ? oTop:GetAccel( K_ALT_E ), oTop:GetAccel( K_ALT_Q ), oTop:GetAccel( K_ALT_H ), oTop:GetAccel( Asc( "e" ) ), oTop:GetAccel( K_ALT_Z )
   ? oTop:GetShortct( K_F1 ), oTop:GetShortct( K_F3 )
   ? oTop:HitTest( 0, 2 ), oTop:HitTest( 0, 7 ), oTop:HitTest( 0, 8 ), oTop:HitTest( 0, 13 ), oTop:HitTest( 0, 14 ), oTop:HitTest( 0, 20 ), oTop:HitTest( 0, 26 ), oTop:HitTest( 1, 8 )
   oTop:InsItem( 2, MenuItem( "&View", {|| Feed( "view" ) }, , "View", 50 ) )
   FOR n := 1 TO oTop:ItemCount
      ?? oTop:GetItem( n ):Column
   NEXT
   oTop:DelItem( 2 )
   FOR n := 1 TO oTop:ItemCount
      ?? oTop:GetItem( n ):Column
   NEXT

   /* Display() places the popups without coordinates. */
   SetPos( 10, 0 )
   oTop:Display()
   ? Row(), Col(), oFile:Top, oFile:Left, oFile:Bottom, oFile:Right, oSub:Top, oSub:Left, oSub:Bottom, oSub:Right
   ? oEdit:Top, oEdit:Left, oEdit:Bottom, oEdit:Right
   oEdit:Open()
   ? oEdit:IsOpen(), oEdit:Bottom, oEdit:Right
   ? oEdit:HitTest( 3, 40 ), oEdit:HitTest( 3, 45 ), oEdit:HitTest( 3, oEdit:Right ), oEdit:HitTest( 4, 40 ), oEdit:HitTest( 4, 41 ), oEdit:HitTest( 5, 45 )
   ? oEdit:HitTest( 6, 40 ), oEdit:HitTest( 6, oEdit:Right ), oEdit:HitTest( 7, 41 ), oEdit:HitTest( 2, 45 )
   oEdit:GetItem( 2 ):Enabled := .F.
   ? oEdit:HitTest( 5, 45 )
   oEdit:Close()
   ? oEdit:IsOpen(), oEdit:Current

   /* Shortcuts run the block of the item. */
   nID := 0
   ? oTop:IsShortcut( K_F5, @nID ), nID, oSub:Current
   ? oTop:IsShortcut( Asc( "o" ), @nID ), nID, oFile:Current
   ? oTop:IsShortcut( K_F1, @nID ), nID
   ? oTop:IsShortcut( K_F9, @nID ), nID
   ? oFile:IsShortcut( K_ALT_X, @nID ), nID, oFile:Current
   oFile:Select( 1 )
   ? oFile:IsShortcut( K_F5, @nID ), nID
   ? oFile:IsQuick( K_F3, @nID ), nID
   ?
RETURN

STATIC FUNCTION Feed( c )
   ?? " [" + c + "]"
RETURN NIL
