// The compiler at run time: hb_compileFromBuf(), hb_compileBuf(), hb_compile().
// The output is that of a real Harbour.

REQUEST ProcFile, ProcLine, PCount, Break

PROCEDURE Main()

   LOCAL c, p, x, oError, cEol := hb_eol(), bError := ErrorBlock()

   // Names of modules without a file.
   c := hb_compileFromBuf( "PROCEDURE A()" + cEol + "? ProcFile(), ProcLine(), __FILE__" + cEol + "RETURN" + cEol, "harbour", "-n", "-q2" )
   p := hb_hrbLoad( c )
   hb_hrbDo( p )
   p := NIL
   p := hb_hrbLoad( 0x10, c, "script.prg", 1 )
   hb_hrbDo( p )
   p := NIL

   // Errors: NIL, or an error of the program with .T.
   ? ValType( hb_compileFromBuf( "PROCEDURE A(" + cEol + "x + " + cEol, "harbour", "-n", "-q2" ) )
   ErrorBlock( {| o | Break( o ) } )
   BEGIN SEQUENCE
      hb_compileFromBuf( "FUNCTION A()" + cEol + "RETURN )" + cEol, .T., "harbour", "-n", "-q2" )
      ? "no error"
   RECOVER USING oError
      ? oError:subSystem, oError:genCode, oError:operation, oError:severity, oError:canDefault, oError:canSubstitute, oError:canRetry
   END SEQUENCE
   ErrorBlock( bError )
   ? ValType( hb_compileFromBuf( 1 ) )

   // Headers in memory, definitions, bytes of the literals.
   c := hb_compileFromBuf( '#include "my.ch"' + cEol + "FUNCTION B()" + cEol + "RETURN MYC + ADD" + cEol, ;
      { "my.ch" => "#define MYC 40" }, "harbour", { "-n", "-q2" }, "-DADD=2" )
   ? hb_hrbRun( c )
   c := hb_compileFromBuf( "FUNCTION C()" + cEol + "RETURN '" + hb_BChar( 0x8A ) + hb_BChar( 0xFF ) + "'" + cEol, "harbour", "-n", "-q2" )
   ? hb_StrToHex( hb_hrbRun( c ) )

   // Files.
   hb_MemoWrit( "tst1.prg", "FUNCTION T()" + cEol + "RETURN 'from file'" + cEol )
   ? hb_hrbRun( hb_compileBuf( "harbour", "tst1.prg", "-n", "-q2" ) )
   ? hb_compile( "harbour", "tst1.prg", "-n", "-q2", "-gh" ), hb_FileExists( "tst1.hrb" ), hb_hrbRun( "tst1.hrb" )
   ? hb_compile( "harbour", "tst1", "-n", "-q2", "-gh", "-osub1" ), hb_hrbRun( "sub1" )
   ? hb_compile( "harbour", "nofile.prg", "-n", "-q2", "-gh" )
   AEval( { "tst1.prg", "tst1.hrb", "sub1.hrb" }, {| cName | FErase( cName ) } )

   // BREAK leaves the module, too.
   BEGIN SEQUENCE
      hb_hrbRun( hb_compileFromBuf( "PROCEDURE D()" + cEol + "Break( 'brk' )" + cEol + "EXIT PROCEDURE E()" + cEol + "? 'exit'", "harbour", "-n", "-q2" ) )
   RECOVER USING x
      ? x
   END SEQUENCE

   // A codeblock outlives its module.
   p := hb_hrbLoad( hb_compileFromBuf( "FUNCTION X()" + cEol + "RETURN {| x | x + 1 }" + cEol, "harbour", "-n", "-q2" ) )
   x := hb_hrbDo( p )
   p := NIL
   ? hb_IsFunction( "X" ), Eval( x, 1 )

   RETURN
