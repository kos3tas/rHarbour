// hb_jsonEncode() and hb_jsonDecode().
PROCEDURE Main()
   LOCAL h, a, x, n, c
   h := Hash()
   h[ "name" ] := 'Jan "x" \ /' + Chr(9) + Chr(1) + Chr(127)
   h[ "n" ] := 12 ; h[ "d" ] := -12.50 ; h[ "z" ] := 0.1 ; h[ "neg" ] := -5
   h[ "list" ] := { 1, "b", NIL, .T., {}, Hash(), { 1, { 2 } }, { "k" => { 3 } } }
   h[ "date" ] := SToD( "20261228" ) ; h[ "e" ] := SToD( "" )
   h[ "ts" ] := DateTime( 2026, 12, 28, 10, 11, 12, 345 )
   h[ "blk" ] := {|| 1 }
   h[ "sub" ] := { "a" => 1, "b" => Hash() }
   h[ 5 ] := "num key"
   P( hb_jsonEncode( h ) )
   P( hb_jsonEncode( h, .T. ) )
   a := { 1, NIL } ; a[ 2 ] := a
   P( hb_jsonEncode( a ) )
   P( hb_jsonEncode( a, .T. ) )
   h := { "x" => 1 } ; h[ "x" ] := h
   P( hb_jsonEncode( h, .T. ) )
   P( hb_jsonEncode( 1/3 ) )
   P( hb_jsonEncode( 10 ** 3 ) )
   P( hb_jsonEncode( "" ) )
   P( hb_jsonEncode( NIL ) )
   P( hb_jsonEncode( {} ) )
   P( hb_jsonEncode( { {} }, .T. ) )
   P( hb_jsonEncode( {}, .T. ) )
   FOR EACH c IN { ' {"a" : 1, "b":[1,2.50,-3,1e3,1.5e1,1.25e1,2E-2,1.5e+3,12e0, 1.0] , "c":{"d":null,"e":true,"f":false}} rest', ;
         '"a\n\t\"\\\/\u0041\r\b\f"', '[1,]', '[', '[1', '{"a"}', '{a:1}', '"abc', 'nul', '', '   ', 'true', '-', '- 1', '.5', '[1 2]', '{"b":1,"a":2,"b":3}', '{}', '[]', ;
         '"a' + Chr(10) + '"', '"\x"', '"\u12"', '12345678901', '0.1', '1.', '1e400', '{"a":[{"b":[]}]}', '1.123456789012345' }
      x := "keep"
      n := hb_jsonDecode( c, @x )
      P( LTrim( Str( n ) ) + " " + Dump( x ) )
   NEXT
RETURN

#include "include/show.inc"
