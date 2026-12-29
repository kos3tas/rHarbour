// `...`: arguments, arrays and codeblocks of any length.

PROCEDURE Main()
 LOCAL v := 1, w
 F( 1, 2, 3 )
 F( 1 )
 G( @v, 5 )
 ? v
 ? Len( H( 1,2,3 ) )
 w := {|a, ...| F( a, ... ), PCount() }
 ? Eval( w, 7, 8, 9 )
 w := {|...| Len( { ... } ) }
 ? Eval( w, 7, 8, 9 )
RETURN
PROCEDURE F( a, ... )
 LOCAL c := { ... }, d := {| ... | F2( ... ) }
 ? "F", a, PCount(), Len( c ), PValue( 2 ), HB_PValue( 2 )
 F2( "x", ..., "y" )
 F2( ... )
 Eval( d, "in", "block" )
RETURN
PROCEDURE F2( a, b, c, d )
 ? "F2", PCount(), a, b, c, d
RETURN
PROCEDURE G( ... )
 Set2( ... )
RETURN
PROCEDURE Set2( x )
 x := 99
RETURN
FUNCTION H( ... )
RETURN { 0, ..., 9 }
