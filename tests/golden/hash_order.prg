// Hashes keep the order of insertion as in Harbour; hb_HKeepOrder( h, .F. )
// sorts them as in xHarbour.

PROCEDURE Main()

   LOCAL h := { "z" => 1, "a" => 2 }, x

   h[ "m" ] := 3
   h[ 5 ] := 4
   h[ "a" ] := 9
   Show( h )
   ? hb_jsonEncode( { "z" => 1, "b" => { "y" => 2, "x" => 3 } } )
   ? hb_HPos( h, "m" ), hb_HKeyAt( h, 2 ), hb_HValueAt( h, 1 )
   hb_HDel( h, "z" )
   h[ "z" ] := 0
   Show( h )
   Show( hb_jsonDecode( '{"q":1,"c":2}' ) )
   ? hb_HKeepOrder( h ), hb_HKeepOrder( h, .F. ), hb_HKeepOrder( h )
   Show( h )
   h[ "b" ] := 7
   Show( h )
   h := { => }
   hb_HKeepOrder( h, .F. )
   FOR EACH x IN { "c", "a", "b" }
      h[ x ] := x:__enumIndex
   NEXT
   Show( h )
   Show( hb_HSort( { "c" => 1, "b" => 2 } ) )

   // h + h is only in xHarbour, the rest is the output of a real Harbour.
   Show( { "z" => 1, "a" => 2 } + { "b" => 1, "a" => 1 } )

   RETURN

PROCEDURE Show( h )

   LOCAL nPos

   ?
   FOR nPos := 1 TO Len( h )
      ?? hb_CStr( hb_HKeyAt( h, nPos ) ) + "=" + hb_ntos( hb_HValueAt( h, nPos ) ) + " "
   NEXT

   RETURN
