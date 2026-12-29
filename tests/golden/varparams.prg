// A variable number of parameters: FUNCTION f( ... ), HB_AParams(), PValue().

PROCEDURE Main()
   LOCAL x := 1
   ? Count( 1, "a", .T. ), Count()
   Show( 1, , 3 )
   ? Sum( 1, 2, 3, 4 )
   SetIt( @x )
   ? x
   ? Outer( 5, 6 )
   ? Len( Mixed( 1, 2, 3 ) ), Mixed( 1, 2, 3 )[ 2 ]
RETURN

FUNCTION Count( ... )
RETURN PCount()

PROCEDURE Show( ... )
   LOCAL a := HB_AParams(), x
   ? Len( a )
   FOR EACH x IN a
      ?? " ", ValType( x )
   NEXT
RETURN

FUNCTION Sum( ... )
   LOCAL n := 0, i
   FOR i := 1 TO PCount()
      n += PValue( i )
   NEXT
RETURN n

PROCEDURE SetIt( ... )
   PValue( 1, 42 )
RETURN

FUNCTION Outer( ... )
RETURN Inner()

FUNCTION Inner()
RETURN Len( HB_AParams( 1 ) ) + HB_AParams( 1 )[ 2 ]

FUNCTION Mixed( a, b )
RETURN HB_AParams()
