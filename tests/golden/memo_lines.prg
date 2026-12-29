// MemoLine(), MLCount(), MLPos(), MLCToPos(), MPosToLC(), MemoTran(),
// HardCR(): word wrapping, tabs, hard and soft line ends. The line end is
// that of the system (hb_OSNewLine()), so positions are tested on a text
// without it (its length differs between systems). Output of real xHarbour
// (GTCGI).
PROCEDURE Main()
   LOCAL cNL := hb_OSNewLine(), cSoft := Chr( 141 ) + Chr( 10 )
   LOCAL cText, cFlat, n, a, nPos
   cText := Sample( cNL, cSoft )
   cFlat := Sample( "  ", cSoft )
   ? MLCount( cText ), MLCount( cText, 10 ), MLCount( cText, 10, , .F. ), MLCount( cText, 20, 8 )
   FOR n := 0 TO MLCount( cText, 12 ) + 1
      ? n, "[" + MemoLine( cText, 12, n ) + "]", MLPos( cFlat, 12, n )
   NEXT
   FOR n := 1 TO MLCount( cText, 12, 3, .F. )
      ? n, "[" + MemoLine( cText, 12, n, 3, .F. ) + "]", MLPos( cFlat, 12, n, 3, .F. )
   NEXT
   ? "[" + MemoLine( cText ) + "]"
   ? "[" + MemoLine( cText, 20, 2, 8 ) + "]"
   FOR EACH n IN { 1, 2, 5, 10, 44, 45, 46, 47, 50, 60, Len( cFlat ), Len( cFlat ) + 5, 0 }
      a := MPosToLC( cFlat, 12, n )
      ?? " " + LTrim( Str( n ) ) + ":" + LTrim( Str( a[ 1 ] ) ) + "/" + LTrim( Str( a[ 2 ] ) )
   NEXT
   ?
   FOR n := 1 TO 6
      ?? " " + LTrim( Str( MLCToPos( cFlat, 12, n, 0 ) ) ) + "," + LTrim( Str( MLCToPos( cFlat, 12, n, 3 ) ) )
   NEXT
   ? MLCToPos( cFlat, 4, 2, 1 ), MLCToPos( cFlat, 12, 0, 1 ), MLCToPos( cFlat, 12, 2 )
   // MemoLine() with a start position by reference
   nPos := 1
   ? "[" + MemoLine( cFlat, 15, 1, , , , @nPos ) + "]", nPos
   ? "[" + MemoLine( cFlat, 15, 1, , , , @nPos ) + "]", nPos
   ? MemoTran( "a" + Chr( 13 ) + Chr( 10 ) + "b" + cSoft + "c" )
   ? MemoTran( "a" + Chr( 13 ) + Chr( 10 ) + "b" + cSoft + "c", "|", "_" )
   ? MemoTran( "a" + Chr( 13 ) + Chr( 10 ) + "b" + cSoft + "c", "", "" ), MemoTran( 5 ), MemoTran()
   ? Len( HardCR( "x" + cSoft + "y" ) ), Asc( SubStr( HardCR( "x" + cSoft + "y" ), 2 ) ), HardCR( 1 ) == ""
   ? MLCount( "" ), MLCount( 5 ), MemoLine( 5 ) == "", MLPos( "abc", 10, 5 )
   ? MLCount( Replicate( "word ", 30 ), 20 ), MLCount( Replicate( "x", 100 ), 20 )
   RETURN

STATIC FUNCTION Sample( cNL, cSoft )
   RETURN "The quick brown fox jumps over the lazy dog." + cNL + ;
          "Second" + Chr( 9 ) + "line with" + Chr( 9 ) + "tabs" + cNL + cNL + ;
          "Averyveryverylongwordwithoutanyblanksatall end" + cSoft + "soft joined"
