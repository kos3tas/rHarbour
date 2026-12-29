// @ GET ... LISTBOX in READ (list, scroll bar, drop-down), HBListBox methods.
// The output is that of real xHarbour (GTCGI) with the drop-down button
// Chr( 31 ) as xHarbour shows it on Windows (on Linux it shows Chr( 240 )).
#include "inkey.ch"
PROCEDURE Main()
   LOCAL GetList := {}, nList := 2, cList := "Pear", cDrop := "b", aG, o, i
   LOCAL aItems := { "Apple", "Pear", "Plum", "Cherry", "Banana", "Grape", "Peach", "Lemon" }
   CLS
   @ 1, 10, 6, 25 GET nList LISTBOX aItems CAPTION "&Fruit"
   @ 1, 30, 7, 45 GET cList LISTBOX aItems SCROLLBAR
   @ 1, 50, 6, 65 GET cDrop LISTBOX { { "Alpha", "a" }, { "Beta", "b" }, { "Gamma", "g" } } DROPDOWN CAPTION "&Drop"
   KEYBOARD Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_TAB ) + "p" + "p" + Chr( K_UP ) + Chr( K_TAB ) + " " + Chr( K_DOWN ) + Chr( K_ENTER )
   aG := AClone( GetList )
   READ
   ? nList, cList, cDrop
   o := aG[ 1 ]:Control
   ? o:ClassName(), o:ItemCount, o:Value, o:TopItem, o:TextValue, o:Buffer, o:CapCol, o:CapRow
   ? o:FindText( "p" ), o:FindText( "p", 3 ), o:FindText( "P", 3, .F. ), o:FindText( "pear", 1, .F., .T. ), o:FindData( "Plum" )
   ? o:HitTest( 1, 10 ), o:HitTest( 2, 12 ), o:HitTest( 6, 25 ), o:HitTest( 3, 10 ), o:HitTest( 1, 4 ), o:HitTest( 9, 9 )
   o := aG[ 2 ]:Control
   ? o:Value, o:TopItem, o:vScroll:Total, o:vScroll:Current, o:HitTest( 2, 45 ), o:HitTest( 6, 45 )
   o := aG[ 3 ]:Control
   ? o:Value, o:Buffer, o:IsOpen, o:DropDown, o:HitTest( 1, 65 ), o:HitTest( 1, 55 ), o:HitTest( 3, 55 )
   o := ListBox( 10, 10, 15, 30 )
   FOR i := 1 TO 10
      o:AddItem( "Item " + LTrim( Str( i ) ) )
   NEXT
   o:Select( 8 )
   ? o:Value, o:TopItem
   o:Select( 2 )
   ? o:Value, o:TopItem
   ? o:ItemCount, o:Value, o:GetText( 2 ), o:GetData( 2 )
   o:SetData( 2, "x" )
   ? o:GetData( 2 ), o:GetItem( 2 )[ 2 ], o:TypeOut
RETURN
