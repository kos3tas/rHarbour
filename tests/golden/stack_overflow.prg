// Endless recursion is an ordinary error BASE/1900: ErrorBlock() receives it and
// it can be caught. It also applies to blocks that call built-in functions and
// nest on the stack of the runtime.

PROCEDURE Main()

   LOCAL bOld := ErrorBlock( {| e | Break( e ) } )

   Try( "function", {|| Direct( 1 ) } )
   Try( "AEval", {|| Nested( 1 ) } )
   Try( "macro", {|| Macro( 1 ) } )
   Try( "again", {|| Direct( 1 ) } )

   // A handler that itself calls functions and reads the whole call stack.
   ErrorBlock( {| e | Report( e ) } )
   BEGIN SEQUENCE
      Direct( 1 )
   END SEQUENCE
   ErrorBlock( bOld )

   // Deep but finite nesting passes.
   ? "depth", Depth( 3000 )

   RETURN

STATIC PROCEDURE Try( cName, bCode )

   LOCAL e

   BEGIN SEQUENCE
      Eval( bCode )
   RECOVER USING e
      ? cName, e:SubSystem, e:SubCode, e:GenCode, e:Description
   END SEQUENCE

   RETURN

STATIC PROCEDURE Report( e )

   LOCAL n := 0

   DO WHILE ! Empty( ProcName( n ) )
      n++
   ENDDO
   ? "handler", e:Description, ProcName( 2 ), n > 9000, ProcName( n - 1 )
   Break( e )

   RETURN

PROCEDURE Direct( n )
   Direct( n + 1 )
   RETURN

PROCEDURE Nested( n )
   AEval( { 1 }, {|| Nested( n + 1 ) } )
   RETURN

FUNCTION Macro( n )
   PRIVATE pnLevel := n + 1
   RETURN &( "Macro( pnLevel )" )

STATIC FUNCTION Depth( n )

   LOCAL nDepth := 1

   IF n > 1
      AEval( { n - 1 }, {| x | nDepth += Depth( x ) } )
   ENDIF

   RETURN nDepth
