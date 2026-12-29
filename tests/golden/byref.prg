// Passing by reference (@): local and static variables and parameters.

STATIC s_nValue := 5

PROCEDURE Main()

   LOCAL n := 1, c := "x", arr := { 1 }, b

   Swap( @n, @c )
   ? n, c
   Twice( @c )
   ? c
   ByValue( n )
   ? n
   ChangeArr( arr )
   ? arr[ 1 ]
   ? Nested( @c ), c
   Twice( @s_nValue )
   ? s_nValue

   b := MakeSetter( @n )
   Eval( b, "set" )
   ? n

   RETURN

PROCEDURE Swap( a, b )

   LOCAL t := a

   a := b
   b := t

   RETURN

PROCEDURE Twice( v )

   v := v * 2

   RETURN

PROCEDURE ByValue( v )

   v := "changed"

   RETURN

PROCEDURE ChangeArr( a )

   a[ 1 ] := 99

   RETURN

FUNCTION Nested( x )

   Twice( @x )

   RETURN x

FUNCTION MakeSetter( v )
   RETURN {| x | v := x }
