// A custom ErrorBlock(): the Error object, substitution of the result, BREAK(oErr)
// (errorapi.c: hb_errLaunch/hb_errLaunchSubst, errorsys.prg).

PROCEDURE Main()

   LOCAL bOld, oErr, x

   // ErrorBlock() returns the original block and sets the new one.
   bOld := ErrorBlock( {| e | Break( e ) } )
   ? ValType( bOld )

   BEGIN SEQUENCE
      x := 1 + "a"
   RECOVER USING oErr
      ? oErr:ClassName(), ValType( oErr )
      ? oErr:SubSystem, oErr:GenCode, oErr:SubCode
      ? oErr:Description, "|" + oErr:Operation + "|"
      ? Len( oErr:Args ), oErr:Args[ 1 ], oErr:Args[ 2 ]
      ? oErr:CanSubstitute, oErr:CanRetry, oErr:CanDefault
      ? oErr:Severity, oErr:Tries, "|" + oErr:FileName + "|", oErr:OsCode
      ? oErr:ProcName, oErr:ProcLine, oErr:ModuleName
      ? ValType( oErr:Cargo )
   END SEQUENCE

   // An error in a built-in function: the place is that function.
   BEGIN SEQUENCE
      x := SubStr( 5, 1 )
   RECOVER USING oErr
      ? oErr:Operation, oErr:SubCode, oErr:ProcName, oErr:ProcLine, "|" + oErr:ModuleName + "|"
   END SEQUENCE

   // The value of the block replaces the result of the operation.
   ErrorBlock( {| e | e:SubCode } )
   ? "subst:", 1 + "a", "x" - 2
   ? "zero:", 10 / 0

   // Setting properties.
   ErrorBlock( {| e | Break( e ) } )
   oErr := ErrorNew()
   ? oErr:Severity, "|" + oErr:Description + "|", oErr:ProcName
   oErr:Description := "custom"
   oErr:Description := 5
   oErr:GenCode := 2
   oErr:Cargo := { "c" }
   oErr:CanRetry := .T.
   ? oErr:Description, oErr:GenCode, oErr:Cargo[ 1 ], oErr:CanRetry

   // _GENCODE sets the standard description, too.
   ? Eval( {|| oErr:GenCode := 5, oErr:Description } )

   // An unknown message is the error EG_NOMETHOD.
   BEGIN SEQUENCE
      oErr:Foo()
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:Description, x:Operation
   END SEQUENCE
   BEGIN SEQUENCE
      oErr:Foo := 1
   RECOVER USING x
      ? x:GenCode, x:SubCode, x:Description, x:Operation
   END SEQUENCE
   BEGIN SEQUENCE
      x := 5
      x:Bar()
   RECOVER USING x
      ? x:Description, Len( x:Args )
   END SEQUENCE

   // A block knows :Eval().
   ? {| a, b | a + b }:Eval( 1, 2 )

   ErrorBlock( bOld )
   ? "default block again:", ValType( ErrorBlock() )

   RETURN
