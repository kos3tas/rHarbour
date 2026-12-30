// The operators and calls of ordinary code with operands of every type:
// the prepared form of the VM (fast.rs) has to give what the general
// instructions give, errors included.

#include "error.ch"

FUNCTION Main()
   LOCAL aValues := { NIL, .T., .F., 0, 1, -7, 2147483647, 9223372036854775807, ;
      2.5, 0.10, 1.00, "", "a", "abc", "ab ", "12", SToD( "20240229" ), SToD( "" ), { 1 }, { "k" => 5 }, ;
      {|| 1 } }
   LOCAL a, b, nRow, nCol, cLine

   FOR nRow := 1 TO Len( aValues )
      a := aValues[ nRow ]
      FOR nCol := 1 TO Len( aValues )
         b := aValues[ nCol ]
         cLine := Str( nRow, 2 ) + Str( nCol, 3 ) + ":"
         cLine += Try1( {|| Sum( a, b ) } )
         cLine += Try1( {|| Minus( a, b ) } )
         cLine += Try1( {|| Times( a, b ) } )
         cLine += Try1( {|| Divide( a, b ) } )
         cLine += Try1( {|| Modulo( a, b ) } )
         cLine += Try1( {|| Less( a, b ) } )
         cLine += Try1( {|| LessEqual( a, b ) } )
         cLine += Try1( {|| Same( a, b ) } )
         cLine += Try1( {|| Exactly( a, b ) } )
         cLine += Try1( {|| Differs( a, b ) } )
         cLine += Try1( {|| Item( a, b ) } )
         ? cLine
      NEXT
      ? Try1( {|| Up( a ) } ), Try1( {|| Down( a ) } ), Try1( {|| Negate( a ) } ), Try1( {|| IfOnly( a ) } )
   NEXT

   Loops()
   Arguments()
   Names()
   Recovers()
RETURN NIL

STATIC FUNCTION Try1( bCode )
   LOCAL xResult, oError

   TRY
      xResult := Eval( bCode )
   CATCH oError
      RETURN " E" + LTrim( Str( oError:SubCode ) ) + "/" + oError:Operation
   END
RETURN " " + Text( xResult )

STATIC FUNCTION Text( x )
   SWITCH ValType( x )
   CASE "A"
      RETURN "A" + LTrim( Str( Len( x ) ) )
   CASE "H"
      RETURN "H" + LTrim( Str( Len( x ) ) )
   CASE "B"
      RETURN "B"
   CASE "D"
      RETURN "D" + DToS( x )
   CASE "C"
      RETURN "'" + x + "'"
   CASE "N"
      RETURN Str( x )
   CASE "L"
      RETURN iif( x, "T", "F" )
   END
RETURN "NIL"

STATIC FUNCTION Sum( a, b )
RETURN a + b

STATIC FUNCTION Minus( a, b )
   LOCAL x := a - b
RETURN x

STATIC FUNCTION Times( a, b )
RETURN a * b

STATIC FUNCTION Divide( a, b )
RETURN a / b

STATIC FUNCTION Modulo( a, b )
RETURN a % b

STATIC FUNCTION Less( a, b )
   IF a < b
      RETURN .T.
   ENDIF
RETURN a > b

STATIC FUNCTION LessEqual( a, b )
RETURN a <= b .AND. .NOT. a >= b

STATIC FUNCTION Same( a, b )
RETURN a = b

STATIC FUNCTION Exactly( a, b )
RETURN a == b

STATIC FUNCTION Differs( a, b )
   DO WHILE a != b
      RETURN .T.
   ENDDO
RETURN .F.

STATIC FUNCTION Item( a, b )
RETURN a[ b ]

STATIC FUNCTION Up( a )
   a++
RETURN a

STATIC FUNCTION Down( a )
   LOCAL x := a--
RETURN { x, a }[ 2 ]

STATIC FUNCTION Negate( a )
RETURN -a

STATIC FUNCTION IfOnly( a )
   IF a
      RETURN "yes"
   ENDIF
RETURN "no"

STATIC PROCEDURE Loops()
   LOCAL n, nCount := 0, nLast := 5, aList := { 10, 20, 30 }, d, c := ""

   // The limit is evaluated each time, the step may be negative or broken.
   FOR n := 1 TO nLast
      nCount++
      IF n == 2
         nLast := 3
      ENDIF
   NEXT
   ? "loops", n, nCount
   FOR n := 5 TO 1 STEP -2
      ?? n
   NEXT
   ?? n
   FOR n := 1 TO 2 STEP 0.25
      ?? n
   NEXT
   ?? n
   FOR d := SToD( "20240227" ) TO SToD( "20240302" )
      c += DToS( d ) + " "
   NEXT
   ? c
   FOR n := 1 TO 3
      aList[ n ] += n
      aList[ n ] *= 2
   NEXT
   ? aList[ 1 ], aList[ 2 ], aList[ 3 ]
   ? Try1( {|| aList[ 4 ] } ), Try1( {|| aList[ 0 ] := 1 } ), Try1( {|| aList[ "x" ] } )
   n := 9223372036854775807
   n++
   ? n
RETURN

STATIC PROCEDURE Arguments()
   LOCAL a := 1, b := "x", c

   ByRef( @a, @b )
   ? a, b
   Count()
   Count( 1 )
   Count( 1, 2, 3, 4 )
   c := ByRef( a, b )
   ? c, a, b
   ? Twice( 3 ) + Twice( Twice( 2 ) )
   Twice( 21 )
RETURN

STATIC FUNCTION ByRef( x, y )
   x := x + 1
   y += "!"
RETURN y

STATIC PROCEDURE Count( x, y )
   ? PCount(), x, y
RETURN

STATIC FUNCTION Twice( n )
RETURN n * 2

// A field, a private variable and a local variable of the same name.
STATIC PROCEDURE Names()
   PRIVATE amount := 5

   ? amount
   dbCreate( "vmoper", { { "AMOUNT", "N", 8, 2 }, { "NAME", "C", 5, 0 } } )
   USE vmoper NEW
   APPEND BLANK
   REPLACE amount WITH 12.5, name WITH "abc"
   ? amount, M->amount, vmoper->amount, name + "|"
   amount := 7
   ? amount, M->amount
   M->amount := 6
   ? amount, M->amount
   CLOSE
   ? amount
   ? Try1( {|| name } )
   FErase( "vmoper.dbf" )
RETURN

STATIC PROCEDURE Recovers()
   LOCAL nPass, nValue, bOld := ErrorBlock( {|e| Break( e ) } ), oError, a := { 1, 2 }

   FOR nPass := 1 TO 4
      nValue := 100
      BEGIN SEQUENCE
         nValue := nPass + iif( nPass == 2, a[ 3 ], 1 )
         IF nPass == 3
            BREAK
         ENDIF
         nValue := nValue + iif( nPass == 4, a, 1 )
      RECOVER USING oError
         ? "recovered", nPass, nValue, ValType( oError ), ProcLine( 0 )
      END SEQUENCE
      ? nPass, nValue
   NEXT
   ErrorBlock( {|e| iif( e:CanSubstitute, 1000, Break( e ) ) } )
   ? nPass + a
   ErrorBlock( bOld )
RETURN
