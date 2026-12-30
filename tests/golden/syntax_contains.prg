// $ and IN with an array or a hash on the right (xHarbour), TAssociativeArray().
// Output of a real xHarbour.

PROCEDURE Main()
   LOCAL x := { 1 }, h := { "one" => 1, 2 => "two" }, a, k, e

   ? "b" $ { "a", "b" }, "A" $ { "a" }, "a" $ { "abc" }, ( "a" IN { "a" } )
   ? 2 $ { 1, 2.0 }, 3 $ {}, NIL $ { 1, NIL }, .T. $ { .F. }
   ? SToD( "20240101" ) $ { SToD( "20240101" ) }, 2 $ { { 2 } }
   // An array is found when it is the same one.
   ? x $ { 5, x }, { 1 } $ { x }, {| n | n == 3 } $ { 1, 3 }
   ? "one" $ h, ( 2 IN h ), 1 $ h
   IF !( "c" IN { "a", "b" } )
      ? "not there"
   ENDIF
   ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      ? 1 $ 2
   RECOVER USING e
      ? e:SubCode, e:Operation
   END

   a := TAssociativeArray()
   a:Zeta := 1
   a:Alpha := "x"
   a[ "Third" ] := 3
   ? a:ZETA, a[ "ZETA" ], a[ 2 ], Len( a ), ValType( a )
   FOR EACH k IN a:Keys
      ? k
   NEXT
   ? ( "ZETA" IN a ), ( "Zeta" IN a )
   RETURN
