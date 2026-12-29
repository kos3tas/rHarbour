// rharbour-test: args --gt dump
// TBrowse: column Width, wrong property types, scrolling with ColorRect, several moves, new window and colours.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"

PROCEDURE Main()
   LOCAL oB, oCol, aData := {}, nPos := 1, n
   FOR n := 1 TO 25
      AAdd( aData, { n, "Row " + Str( n, 2 ), iif( n % 4 == 0, NIL, n * 3 ) } )
   NEXT
   SnapOpen()
   SetColor( "W/N,N/W,W+/N,GR/N" )
   CLS
   oB := TBrowseNew( 1, 10, 9, 45 )
   oB:SkipBlock := {| k | ASkip( k, @nPos, Len( aData ) ) }
   oB:GoTopBlock := {|| nPos := 1 }
   oB:GoBottomBlock := {|| nPos := Len( aData ) }
   oCol := TBColumnNew( "N", {|| aData[ nPos, 1 ] } )
   oB:AddColumn( oCol )
   oCol := TBColumnNew( "Very long heading", {|| aData[ nPos, 2 ] } )
   oCol:Width := 4
   oB:AddColumn( oCol )
   oCol := TBColumnNew( , {|| aData[ nPos, 3 ] } )
   oB:AddColumn( oCol )
   oCol:Heading := 12
   oCol:Width := "x"
   oCol:ColSep := 5
   oCol:DefColor := { 4 }
   DO WHILE ! oB:Stabilize()
   ENDDO
   Snap( "start " + Str( oB:RowCount ) + ValType( oCol:Heading ) + Str( Len( oCol:DefColor ) ), 0, 10 )
   oB:ColorRect( { oB:RowPos, 1, oB:RowPos, 3 }, { 3, 2 } )
   FOR n := 1 TO 8
      oB:Down()
      oB:ForceStable()
   NEXT
   Snap( "down x8 " + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   oB:ColorRect( { oB:RowPos, 1, oB:RowPos, 3 }, { 3, 2 } )
   oB:Down()
   oB:ForceStable()
   Snap( "scroll with rect " + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   oB:Up():Up()
   oB:Down():Down():Down():Down()
   oB:ForceStable()
   Snap( "multi " + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   oB:Down():Down():Down()
   oB:ForceStable()
   Snap( "down x3 past bottom " + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   oB:nTop := 3
   oB:nLeft := 0
   oB:ColorSpec := "GR+/B,W+/R"
   oB:ColSep := "||"
   oB:ForceStable()
   Snap( "moved " + Str( oB:nTop ) + Str( oB:RowCount ) + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   oB:GoBottom()
   oB:Up()
   oB:ForceStable()
   Snap( "bottom up " + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   oB:RowPos := 1
   oB:ForceStable()
   Snap( "rowpos 1 " + Str( oB:RowPos ) + Str( nPos ), 0, 10 )
   SnapClose()
   RETURN

STATIC FUNCTION ASkip( n, nPos, nLen )
   LOCAL nOld := nPos
   nPos := Max( 1, Min( nLen, nPos + n ) )
   RETURN nPos - nOld
