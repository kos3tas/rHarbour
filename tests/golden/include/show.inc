/* Helpers of the golden tests: Show() writes a value on one line, Err() the
   error of a block. Every line ends with Chr( 10 ), on every system. */

PROCEDURE Err( b )
 LOCAL o
 TRY
 P( "no error " + Dump( Eval( b ) ) )
 CATCH o
  P( o:SubSystem + " " + LTrim( Str( o:SubCode ) ) + " " + o:Description + " / " + o:Operation + " / " + ValType( o:Args ) + iif( ValType( o:Args ) == "A", Dump( o:Args ), "" ) + iif( o:CanSubstitute, "S", "-" ) + iif( o:CanDefault, "D", "-" ) )
 END
RETURN

PROCEDURE Show( x )
 P( Dump( x ) )
RETURN

FUNCTION Dump( x )
 LOCAL c, e, i
 DO CASE
 CASE ValType( x ) == "A"
  c := "{"
  FOR EACH e IN x
   c += Dump( e ) + " "
  NEXT
  RETURN c + "}"
 CASE ValType( x ) == "H"
  c := "H{"
  FOR i := 1 TO Len( x )
   c += Dump( HKA( x, i ) ) + "=>" + Dump( HVA( x, i ) ) + " "
  NEXT
  RETURN c + "}"
 CASE x == NIL ; RETURN "NIL"
 CASE ValType( x ) == "N" ; RETURN "N" + Str( x )
 CASE ValType( x ) == "L" ; RETURN iif( x, ".T.", ".F." )
 CASE ValType( x ) == "D" ; RETURN "D" + DToS( x )
 CASE ValType( x ) == "T" ; RETURN "T" + TTS( x )
 CASE ValType( x ) $ "CM" ; RETURN "'" + Esc( x ) + "'"
 ENDCASE
RETURN "?" + ValType( x )

FUNCTION Esc( c )
 LOCAL r := "", i, n
 FOR i := 1 TO Len( c )
  n := Asc( SubStr( c, i, 1 ) )
  r += iif( n < 32 .OR. n > 126, "<" + LTrim( Str( n ) ) + ">", SubStr( c, i, 1 ) )
 NEXT
RETURN r

FUNCTION HKA( x, i ) ; RETURN hb_HKeyAt( x, i )
FUNCTION HVA( x, i ) ; RETURN hb_HValueAt( x, i )
FUNCTION TTS( x ) ; RETURN hb_TToS( x )

PROCEDURE P( c )
 OutStd( c + Chr( 10 ) )
RETURN
