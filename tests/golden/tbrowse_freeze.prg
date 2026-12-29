// rharbour-test: args --gt dump
// TBrowse: frozen column with separator lines, multi-line footing, Stabilize() with a key waiting.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"

PROCEDURE Main()
   LOCAL oB, oCol, aData := {}, nPos := 1, n
   FOR n := 1 TO 12
      AAdd( aData, { n, Replicate( "abcdefghij", 2 ), n * 1000.25, SToD( "20261217" ) + n, n > 6 } )
   NEXT
   SnapOpen()
   SetColor( "W/N,N/W" )
   CLS
   oB := TBrowseNew( 0, 0, 10, 39 )
   oB:SkipBlock := {| k | ASkip( k, @nPos, Len( aData ) ) }
   oB:GoTopBlock := {|| nPos := 1 }
   oB:GoBottomBlock := {|| nPos := Len( aData ) }
   oB:HeadSep := "-+-"
   oB:FootSep := "=*"
   oB:ColSep := " | "
   oB:AddColumn( TBColumnNew( "No", {|| aData[ nPos, 1 ] } ) )
   oB:AddColumn( TBColumnNew( "Text", {|| aData[ nPos, 2 ] } ) )
   oCol := TBColumnNew( "Amount", {|| aData[ nPos, 3 ] } )
   oCol:Footing := "a;b;c"
   oB:AddColumn( oCol )
   oB:AddColumn( TBColumnNew( "When", {|| aData[ nPos, 4 ] } ) )
   oB:AddColumn( TBColumnNew( "Big", {|| aData[ nPos, 5 ] } ) )
   oB:Freeze := 1
   oB:ForceStable()
   Snap( "start " + Str( oB:RowCount ) + Str( oB:LeftVisible ) + Str( oB:RightVisible ), 0, 11 )
   oB:Right():Right():Right()
   oB:ForceStable()
   Snap( "right x3 " + Str( oB:ColPos ) + Str( oB:LeftVisible ) + Str( oB:RightVisible ), 0, 11 )
   oB:Left():Left():Left():Left()
   oB:ForceStable()
   Snap( "left x4 " + Str( oB:ColPos ) + Str( oB:LeftVisible ) + Str( oB:RightVisible ), 0, 11 )
   oB:Freeze := 0
   oB:PanEnd()
   oB:ForceStable()
   Snap( "unfreeze panend " + Str( oB:ColPos ) + Str( oB:LeftVisible ) + Str( oB:RightVisible ), 0, 11 )
   oB:ColPos := 2
   Snap( "colpos 2 " + Str( oB:ColPos ) + Str( oB:LeftVisible ) + Str( oB:RightVisible ), 0, 11 )
   KEYBOARD "x"
   oB:Down()
   n := 0
   DO WHILE ! oB:Stabilize()
      n++
   ENDDO
   Snap( "stabilize with key " + Str( n ) + Str( oB:RowPos ), 0, 11 )
   Inkey()
   aData := {}
   AAdd( aData, { 1, "only", 1, SToD( "20240229" ), .T. } )
   nPos := 1
   oB:GoTop()
   oB:RefreshAll()
   oB:ForceStable()
   Snap( "one row " + Str( oB:RowPos ), 0, 11 )
   SnapClose()
   RETURN

STATIC FUNCTION ASkip( n, nPos, nLen )
   LOCAL nOld := nPos
   nPos := Max( 1, Min( nLen, nPos + n ) )
   RETURN nPos - nOld
