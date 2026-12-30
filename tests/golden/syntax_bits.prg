// The operators & | ^^ << >> of xHarbour: numbers, strings, dates, order of evaluation, errors.
// Output of a real xHarbour.

PROCEDURE Main()
   LOCAL a := 6, b := 3, c := 12, d := 5, s := "Hello", cKey := "key"

   ? a & b, a | b, a ^^ b, a << b, c >> 1, -a >> 1, 6.7 & 3.9
   // What stands before the operator is its left operand; the right one is
   // only the next value.
   ? a & b = 2, a & b + 1, a + b & c, a | b & c, a ^^ b | c & d
   ? a << b + 1, a + 1 << b, a * b >> 1, a | b << 1, c >> 1 << 1
   ? a & ( b + 1 ), -a & c, a & b * 2 + 1, a ** 2 & 7, a & 2 ^ 2
   ? !( a & b = 2 ), a & b = 2 .AND. a | b = 7, 3 > ( a & b )
   // Strings
   ? ( s ^^ cKey ) ^^ cKey, s | 32, s & "", "" & "a", Asc( "a" & 95 )
   ? 5 ^^ "AB", 5 | "A", 255 & "", "A" << 1, 1 << "A"
   ? SToD( "20240101" ) | 1
   // Macros keep their meaning
   ? &( "6 ^^ 3" ), &( "6 | 1 << 2" )
   Fails( {|| {} & 1 } )
   Fails( {|| NIL ^^ 1 } )
   Fails( {|| 1 | .T. } )
   Fails( {|| "ab" << 1 } )
   Fails( {|| 1 >> NIL } )
   RETURN

PROCEDURE Fails( b )
   LOCAL e, bError := ErrorBlock( {| e | Break( e ) } )

   BEGIN SEQUENCE
      Eval( b )
   RECOVER USING e
      ? e:GenCode, e:SubCode, e:Operation, e:Description, Len( e:Args )
   END
   ErrorBlock( bError )
   RETURN
