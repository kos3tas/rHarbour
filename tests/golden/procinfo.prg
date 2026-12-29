// ProcName(), ProcLine() and PCount().

PROCEDURE Main()

   ? ProcName(), ProcLine()
   Level1()
   Eval( {|| QOut( ProcName(), ProcName( 1 ), ProcName( 2 ) ) } )
   AEval( { 1 }, {|| QOut( ProcName( 1 ), ProcLine( 1 ), ProcLine() ) } )
   ? ProcName( 5 ) == ""

   RETURN

FUNCTION Level1()

   ? ProcName(), ProcName( 1 ), ProcLine( 1 )
   Count( 1, 2, 3 )
   Count()

   RETURN NIL

FUNCTION Count( a )

   ? PCount()

   RETURN a
