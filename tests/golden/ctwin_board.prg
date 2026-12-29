// rharbour-test: args --gt dump
// CT windows: CtwInit() cursor rules, WBoard(), WMode(), WFormat(), WSetShadow(),
// SetClearA/B(), WBox() frames, Scroll() and DispBox() in a window, WCenter(),
// WList(), RestScreen() in a window. The output is that of real xHarbour (GTSTD);
// WCenter() is followed by WMove() as xHarbour shows the new place only at the
// next change of the windows.
#include "tbsnap.ch"
PROCEDURE Main()
   LOCAL n1, n2, n3, c, i
   SnapOpen()
   SetColor( "W/B" )
   CLS
   FOR i := 0 TO 23
      @ i, 0 SAY Replicate( Chr( 65 + i ), 80 )
   NEXT
   SetColor( "W/N" )
   SetPos( 5, 5 )
   ? "pos", Row(), Col()
   ? "init", CtwInit(), Row(), Col(), WSetMove(), WSetMove( .F. ), WSetMove(), WStep( 3, 6 ), WStep( 30, 6 ), WStep( 1 )
   SetPos( 3, -1 )
   ? "neg", Row(), Col()
   SetPos( 3, -85 )
   ?? Row(), Col()
   SetPos( 3, 200 )
   ?? Row(), Col()
   SetPos( -4, 2 )
   ?? Row(), Col()
   SetPos( 6, 0 )
   ? "board", WBoard( 2, 2, 20, 70 ), WBoard( 5, 5, 4, 8 ), WBoard( -1, 0, 10, 10 )
   ? "clear", GetClearA(), GetClearB(), SetClearA( "R/G" ), GetClearA(), SetClearB( "." ), GetClearB(), SetClearB( 250 ), GetClearB()
   ? "shadow", WSetShadow(), WSetShadow( "N+/N" ), WSetShadow()
   n1 := WOpen( 0, 0, 5, 30 )
   ? "n1", n1, WRow(), WCol(), WLastRow(), WLastCol(), MaxRow(), MaxCol()
   WBox( "12345678" )
   ? "fmt", WFormat( 1, 2, 0, 3 ), MaxRow(), MaxCol(), WFRow(), WFCol(), WFLastRow(), WFLastCol(), Row(), Col()
   WSnap( "n1 board 2,2 shadow", 0, 23 )
   ? WFormat(), MaxRow(), MaxCol(), WFRow( .T. )
   WSetShadow( -1 )
   SetClearB( 32 )
   SetClearA( 7 )
   n2 := WOpen( 15, 60, 30, 100, .T., "GR+/B" )
   ? "n2", n2, WRow(), WCol(), WLastRow(), WLastCol(), MaxRow(), MaxCol(), SetColor()
   WBox( 9 )
   ? "x"
   SetColor( "W+/G" )
   Scroll( 0, 0, 1, 3, 1 )
   @ 1, 1 SAY "abc"
   DispBox( 2, 0, 4, 5, 2 )
   SetCursor( 3 )
   ? "cursor", SetCursor(), SetCursor( 9 ), SetCursor()
   WSnap( "n2", 0, 23 )
   ? "center", WCenter( .T. ), WRow(), WCol(), WRow( .T. ), WCol( .T. )
   WMove( WRow(), WCol() )
   WSnap( "n2 centered", 0, 23 )
   ? "mvbad", WMove( 18, 60 ), WMove( 1, 1 ), WRow(), WCol()
   ? "mode", WMode( .T., .T., .T., .T. ), WMove( -3, -5 ), WRow(), WCol()
   WSnap( "n2 outside", 0, 23 )
   ? "list", Len( WList() ), Asc( WList() ), Asc( SubStr( WList(), 2 ) ), Asc( SubStr( WList(), 3 ) )
   ? "alias", WAlias( 300 ), WAlias( 2 ), WSelect()
   WSelect( 1 )
   c := SaveScreen( 0, 0, 2, 3 )
   ? "save", Len( c ), MaxRow(), MaxCol(), SetCursor()
   RestScreen( 1, 1, 3, 4, c )
   WSnap( "w1 rest", 0, 23 )
   WSelect( 0 )
   ? "w0list", Len( WList() ), Asc( WList() ), Asc( SubStr( WList(), 3 ) )
   n3 := WOpen( 10, 10, 12, 12 )
   ? "n3", n3, WNum()
   WClose()
   WSelect( 0 )
   WAClose()
   WSnap( "end", 0, 23 )
   SnapClose()
   RETURN

PROCEDURE WSnap( c, t, b )
   LOCAL n := WSelect(), r := Row(), cc := Col()
   WSelect( 0 )
   Snap( c + " " + Str( r ) + Str( cc ), t, b )
   WSelect( n )
   RETURN
