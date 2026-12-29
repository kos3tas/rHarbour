// rharbour-test: args --gt dump
// @ GET ... TBROWSE and @ GET ... LISTBOX in READ: keys, focus and the
// values after READ. Snapshots of the screen (text and colour attributes)
// go to stdout; the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"

PROCEDURE Main()
   LOCAL GetList := {}, cName := "abc", xDummy := NIL, oTB, nRow := 1, nList := 2, aG
   LOCAL aData := { { "One", 1 }, { "Two", 2 }, { "Three", 3 }, { "Four", 4 }, { "Five", 5 }, { "Six", 6 }, { "Seven", 7 } }
   SnapOpen()
   SetColor( "W/B,GR+/R,,,BG/B" )
   CLS
   oTB := TBrowseNew( 0, 0, 0, 0 )
   oTB:GoTopBlock := {|| nRow := 1 }
   oTB:GoBottomBlock := {|| nRow := Len( aData ) }
   oTB:SkipBlock := {| n | Skipper( n, @nRow, Len( aData ) ) }
   oTB:AddColumn( TBColumnNew( "Name", {|| aData[ nRow, 1 ] } ) )
   oTB:AddColumn( TBColumnNew( "Num", {|| aData[ nRow, 2 ] } ) )
   @ 1, 2 GET cName
   @ 3, 2, 8, 30 GET xDummy TBROWSE oTB
   @ 3, 40, 9, 55 GET nList LISTBOX { "Apple", "Pear", "Plum", "Cherry", "Banana", "Grape", "Peach", "Lemon" } SCROLLBAR CAPTION "&Fruit"
   SetKey( Asc( "~" ), {|| Snap( "inside", 0, 12 ) } )
   KEYBOARD Chr( K_TAB ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_RIGHT ) + "~" + Chr( K_TAB ) + ;
      Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_DOWN ) + "~" + "p" + "~" + ;
      Chr( K_SH_TAB ) + Chr( K_END ) + "~" + Chr( K_ENTER ) + Chr( K_ENTER )
   aG := AClone( GetList )
   READ
   SetKey( Asc( "~" ), NIL )
   SetPos( 0, 0 )
   Snap( "after", 0, 12 )
   @ 14, 0 SAY Str( nRow ) + Str( oTB:ColPos ) + Str( nList ) + " " + cName
   @ 15, 0 SAY Str( aG[ 3 ]:Control:TopItem ) + Str( aG[ 3 ]:Control:vScroll:ThumbPos )
   Snap( "values", 14, 15 )
   SnapClose()
RETURN

STATIC FUNCTION Skipper( n, nRow, nLen )
   LOCAL nOld := nRow
   nRow := Max( 1, Min( nLen, nRow + n ) )
RETURN nRow - nOld
