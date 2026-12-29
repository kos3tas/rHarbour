// rharbour-test: exit 1
// The program's own ErrorSys(): the runtime calls it after initialising
// STATIC and before Main(), like ClipInit() in xHarbour.

STATIC s_cStart := "static"

PROCEDURE Main()

   LOCAL bOwn := ErrorBlock()

   ? "main", s_cStart
   ? "division", 5 / Zero()

   // Exchanging the block and going back through ErrorSys().
   ErrorBlock( {|| "other block" } )
   ? "block", Eval( ErrorBlock() )
   ErrorSys()
   ? "the same", Eval( ErrorBlock(), ErrorNew( "TEST", 5 ) ), ValType( bOwn )

   Outer( { 1, 2 } )
   ? "the program does not get here"

   RETURN

PROCEDURE ErrorSys()

   ? "ErrorSys", s_cStart, ProcName( 1 ) == ""
   s_cStart := "after ErrorSys"
   ErrorBlock( {| e | DefError( e ) } )

   RETURN

STATIC FUNCTION DefError( e )

   LOCAL i := 2, h

   IF e:GenCode == 5
      RETURN 0
   ENDIF

   ? "error", e:SubSystem, e:SubCode, e:Description
   DO WHILE ! Empty( ProcName( i ) )
      ? "from", ProcName( i ), ProcLine( i )
      i++
   ENDDO

   // The program writes the log itself and reads it back at once.
   h := FCreate( "errors.log", 0 )
   FWrite( h, "log: " + e:Operation )
   FClose( h )
   ? hb_MemoRead( "errors.log" )
   ? "error.log", File( "error.log" )

   ErrorLevel( 1 )
   QUIT

   RETURN .F.

STATIC FUNCTION Zero()
   RETURN 0

STATIC PROCEDURE Outer( a )
   AEval( { 7 }, {| n | Inner( a, n ) } )
   RETURN

STATIC PROCEDURE Inner( a, n )
   ? a[ n ]
   RETURN
