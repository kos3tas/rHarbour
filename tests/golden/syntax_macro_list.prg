// Macros that hold a list of expressions as arguments, array items and indexes.

PROCEDURE Main()
 LOCAL a := { { 1, 2 }, { 3, 4 } }
 ? Ix( a, 2, 1 )
 PRIVATE c := "2,2", i := "1,2,3"
 ? a[ &c ]
 ? Len( { &i } ), Len( { 0, &i, 9 } )
 Sh( &i )
 Sh( "a", &i, "b" )
 Sh( &( "1,2" ) )
RETURN
FUNCTION Ix( a, ... )
RETURN a[ ... ]
PROCEDURE Sh( a, b, c, d, e )
 ? PCount(), a, b, c, d, e
RETURN
