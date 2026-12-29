// rharbour-test: args --gt dump
// CT windows: WOpen(), WBox(), console output and @ SAY in a window and on the
// screen below the windows, shadow, WSelect(), WMove(), SaveScreen(), WClose(),
// WAClose(). Snapshots of the screen go to stdout; the output is that of real
// xHarbour (GTSTD).
#include "tbsnap.ch"
PROCEDURE Main()
   LOCAL n1, n2, n3, c
   SnapOpen()
   SetColor( "W/B" )
   CLS
   @ 0, 0 SAY Replicate( "abcdefghij", 8 )
   @ 1, 0 SAY Replicate( "0123456789", 8 )
   SetColor( "W/N" )
   ? "before", WSelect(), WNum(), MaxCol(), Row(), Col()
   n1 := WOpen( 2, 5, 10, 40 )
   ? "n1", n1, WSelect(), WNum(), MaxRow(), MaxCol(), Row(), Col(), SetColor()
   WBox()
   ? "box", MaxRow(), MaxCol(), Row(), Col(), WRow(), WCol(), WLastRow(), WLastCol(), WFRow(), WFCol(), WFLastRow(), WFLastCol()
   ? "rel", WFRow(.T.), WFCol(.T.), WFLastRow(.T.), WFLastCol(.T.)
   SetColor( "GR+/R" )
   ? "in window 1"
   @ 3, 2 SAY "say 3,2"
   @ -1, 3 SAY "minus"
   @ 7, 30 SAY "overflow text here"
   WSnap( "w1" )
   WSetShadow( 8 )
   n2 := WOpen( 6, 20, 12, 60, .T. )
   ? "n2", n2, SetColor(), MaxRow(), MaxCol()
   WBox( 1 )
   ? "line1"
   ? "line2"
   ? "line3"
   ? "line4"
   ? "line5"
   ? "line6"
   WSnap( "w2 scrolled" )
   ? "sel1", WSelect( 1 ), SetColor(), Row(), Col()
   WSnap( "w1 top" )
   ? "mv", WMove( 0, 0 ), WRow(), WCol()
   WSnap( "w1 moved" )
   c := SaveScreen( 0, 0, 1, 4 )
   ? Len( c ), Left( c, 10 )
   WSelect( 0 )
   ? "w0", MaxCol(), Row(), Col(), SetColor()
   @ 20, 0 SAY "on base"
   @ 3, 10 SAY "X0"
   WSnap( "w0 write" )
   ? "cl", WClose(), WSelect()
   WSelect( 2 )
   ? "cl", WClose(), WSelect(), WNum()
   WSnap( "w1 closed" )
   n3 := WOpen( 5, 5, 8, 20 )
   ? "n3", n3, WNum()
   WSelect( 0 )
   ? "acl", WAClose(), WNum(), WSelect()
   WSnap( "end" )
   SnapClose()
   RETURN

PROCEDURE WSnap( c )
   LOCAL n := WSelect(), r := Row(), cc := Col()
   WSelect( 0 )
   Snap( c + " " + Str( r ) + Str( cc ), 0, 23 )
   WSelect( n )
   RETURN
