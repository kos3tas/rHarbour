// SWITCH (xHarbour): integer and one-character constants, fall-through
// until EXIT, DEFAULT, nesting, EXIT and LOOP inside loops, constant
// expressions, error 1604 for other values. Output of real xHarbour (GTCGI).
#define FIVE 5

PROCEDURE Main()
   LOCAL n, c, a := {}, x
   FOR n := 0 TO 11
      ? n, Classify( n )
   NEXT
   FOR EACH c IN { "a", "B", "z" }
      ? "[" + c + "]", Letter( c )
   NEXT
   ? Try( {|| Letter( "" ) } )
   ? Try( {|| Letter( "ab" ) } )
   // fall-through until EXIT, into DEFAULT
   FOR n := 1 TO 4
      x := ""
      SWITCH n
      CASE 1
         x += "one "
      CASE 2
         x += "two "
         EXIT
      CASE 3
         x += "three "
      DEFAULT
         x += "default"
      END
      ? n, x
   NEXT
   // LOOP inside SWITCH continues the loop, EXIT leaves only the SWITCH
   FOR n := 1 TO 5
      SWITCH { 1, 2, 0, 1, 2 }[ n ]
      CASE 0
         LOOP
      CASE 1
         AAdd( a, n )
         EXIT
      CASE 2
         AAdd( a, -n )
      ENDSWITCH
      AAdd( a, 0 )
   NEXT
   ? Len( a )
   AEval( a, {| v | QQOut( " " + LTrim( Str( v ) ) ) } )
   // EXIT inside a loop inside SWITCH leaves the loop
   SWITCH 2
   CASE 2
      FOR n := 1 TO 10
         IF n == 3
            EXIT
         ENDIF
      NEXT
      ? "loop left at", n
   END
   // nested SWITCH
   FOR n := 1 TO 2
      FOR x := 1 TO 2
         SWITCH n
         CASE 1
            SWITCH x
            CASE 1
               ?? " 1-1"
               EXIT
            DEFAULT
               ?? " 1-d"
            END
            EXIT
         CASE 2
            ?? " 2-" + LTrim( Str( x ) )
         END
      NEXT
   NEXT
   // the value is evaluated once
   n := 0
   SWITCH ++n
   CASE 2
      ? "two"
   CASE 1
      ? "one", n
   END
   // a non-integer value
   ? Try( {|| Sw( 1.5 ) } )
   ? Try( {|| Sw( "xy" ) } )
   ? Try( {|| Sw( NIL ) } )
   n := 10
   ? Try( {|| Sw( n / 2 ) } )
   ? Try( {|| Sw( n % 3 ) } )
   ? Sw( 65 ), Sw( "A" ), Sw( -3 ), Sw( 0x10 )
   // constant expressions bind to the right: 7 - 1 + 1 is 7 - ( 1 + 1 )
   ?
   FOR n := -12 TO 20
      SWITCH n
      CASE 7 - 1 + 1
         ?? " A" + LTrim( Str( n ) )
      END
      SWITCH n
      CASE ( 7 - 1 ) + 1
         ?? " B" + LTrim( Str( n ) )
      END
      SWITCH n
      CASE 1 - ( 2 - 3 ) - 4
         ?? " C" + LTrim( Str( n ) )
      END
      SWITCH n
      CASE -2 - 3
         ?? " D" + LTrim( Str( n ) )
      END
      SWITCH n
      CASE FIVE - 1 + 1
         ?? " E" + LTrim( Str( n ) )
      END
   NEXT
   ?
   RETURN

STATIC FUNCTION Classify( n )
   LOCAL cResult := "?"
   SWITCH n
   CASE 0
      cResult := "zero"
      EXIT
   CASE 1
   CASE 2
      cResult := "small"
      EXIT
   CASE FIVE
   CASE FIVE + 1
      cResult := "five or six"
      EXIT
   CASE 10 - 2 - 1
      cResult := "nine"
      EXIT
   CASE ( 3 + 4 )
      cResult := "seven"
      EXIT
   DEFAULT
      cResult := "other"
   END
   RETURN cResult

STATIC FUNCTION Letter( c )
   SWITCH c
   CASE "a"
      RETURN "small a"
   CASE 66
      RETURN "B by code"
   END
   RETURN "none"

STATIC FUNCTION Sw( x )
   SWITCH x
   CASE 65
      RETURN "A"
   CASE -3
      RETURN "minus three"
   CASE 16
      RETURN "sixteen"
   END
   RETURN "no match"

STATIC FUNCTION Try( b )
   LOCAL oErr, xResult, bOld := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      xResult := Eval( b )
   RECOVER USING oErr
      xResult := oErr:Description + " " + oErr:Operation + " " + LTrim( Str( oErr:SubCode ) ) + " " + ValType( oErr:Args[ 1 ] )
   END
   ErrorBlock( bOld )
   RETURN xResult
