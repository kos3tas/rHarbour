// Modules loaded at run time: hb_hrb*() with modules of hb_compileFromBuf().
// The output is that of a real Harbour. Harbour uses the tables of a module
// unloaded before again and then leaves out its INIT procedures, so each
// module here has a function of its own name.
#include "hbhrb.ch"
#include "error.ch"

REQUEST PCount, ProcName, Val, hb_ntos, Asc

STATIC s_pLast

PROCEDURE Main()

   LOCAL cHrb, cExt, pHrb, pTwo, bBlock, xSym, nMode, cFile := "module1.hrb"
   LOCAL aModes := { HB_HRB_BIND_DEFAULT, HB_HRB_BIND_LOCAL, HB_HRB_BIND_FORCELOCAL, HB_HRB_BIND_OVERLOAD }

   cHrb := hb_compileFromBuf( Source1( "One" ), "harbour", "-n", "-q2" )
   ? ValType( cHrb ), Left( cHrb, 4 ) == hb_hrbSignature(), Len( hb_hrbSignature() )

   ? "--- run"
   ? hb_hrbRun( cHrb, "a", 2 )
   ? "public after run:", hb_IsFunction( "Pub1" )

   ? "--- load and do"
   cHrb := hb_compileFromBuf( Source1( "Two" ), "harbour", "-n", "-q2" )
   pHrb := hb_hrbLoad( cHrb, "init arg", 7 )
   ? ValType( pHrb ), hb_IsFunction( "Pub1" ), hb_IsFunction( "Stat1" )
   ? hb_hrbDo( pHrb, "x" )
   ? hb_hrbDo( pHrb, "y", 5 )
   ? &( "Pub1( 3 )" ), Do( "Pub1", 4 )
   ? "statics", &( "Counter()" ), &( "Counter()" )

   ? "--- lists"
   ShowList( "all", hb_hrbGetFunList( pHrb ) )
   ShowList( "public", hb_hrbGetFunList( pHrb, HB_HRB_FUNC_PUBLIC ) )
   ShowList( "static", hb_hrbGetFunList( pHrb, HB_HRB_FUNC_STATIC ) )
   ShowList( "local", hb_hrbGetFunList( pHrb, HB_HRB_FUNC_LOCAL ) )
   ShowList( "extern", hb_hrbGetFunList( pHrb, HB_HRB_FUNC_EXTERN ) )

   ? "--- symbols"
   xSym := hb_hrbGetFunSym( pHrb, "pub1" )
   ? hb_IsSymbol( xSym ), xSym:exec( 10 ), Do( xSym, 11 ), Eval( xSym, 12 )
   xSym := hb_hrbGetFunSym( pHrb, "Stat1" )
   ? hb_IsSymbol( xSym ), xSym:name, xSym:exec( 10 ), Do( xSym, 11 ), hb_ExecFromArray( xSym, { 12 } )
   ? ValType( hb_hrbGetFunSym( pHrb, "Nothing" ) ), ValType( hb_hrbGetFunSym( pHrb, "Begin2nd" ) )
   ? hb_IsSymbol( hb_hrbGetFunSym( pHrb, "Val" ) )

   ? "--- unload"
   bBlock := &( "MakeBlock( 5 )" )
   ? Eval( bBlock, 2 )
   hb_hrbUnload( pHrb )
   ? hb_IsFunction( "Pub1" ), Empty( pHrb )
   hb_hrbUnload( pHrb )
   Try( {|| hb_hrbDo( pHrb ) } )
   Try( {|| &( "Pub1( 1 )" ) } )

   ? "--- file"
   cHrb := hb_compileFromBuf( Source1( "Three" ), "harbour", "-n", "-q2" )
   hb_MemoWrit( cFile, cHrb )
   pHrb := hb_hrbLoad( cFile )
   ? &( "Counter()" ), &( "Counter()" ), hb_hrbDo( pHrb )
   pHrb := NIL
   ? "let go", hb_IsFunction( "Pub1" )
   hb_MemoWrit( cFile, hb_compileFromBuf( Source1( "Four" ), "harbour", "-n", "-q2" ) )
   ? hb_hrbRun( "module1", "by name" )
   FErase( cFile )

   ? "--- binding"
   cExt := hb_compileFromBuf( Source2(), "harbour", "-n", "-q2" )
   FOR EACH nMode IN aModes
      ? "mode", hb_ntos( nMode )
      pTwo := hb_hrbLoad( nMode, cExt )
      ?? "", Shared(), hb_IsFunction( "Msg2" )
      IF hb_IsFunction( "Msg2" )
         ?? "", &( "Msg2()" )
      ENDIF
      ?? "", hb_hrbDo( pTwo )
      ShowList( "public", hb_hrbGetFunList( pTwo, HB_HRB_FUNC_PUBLIC ) )
      ShowList( "static", hb_hrbGetFunList( pTwo, HB_HRB_FUNC_STATIC ) )
      hb_hrbUnload( pTwo )
      // Harbour loses the function that a module overloaded.
      IF nMode != HB_HRB_BIND_OVERLOAD
         Try( {|| QOut( Shared() ) } )
      ENDIF
      ? hb_IsFunction( "Msg2" )
   NEXT

   ? "--- lazy"
   cExt := hb_compileFromBuf( "FUNCTION Lazy1()" + hb_eol() + "RETURN Lazy2( 1 )" + hb_eol(), "harbour", "-n", "-q2" )
   Try( {|| hb_hrbLoad( cExt ) } )
   pHrb := hb_hrbLoad( HB_HRB_BIND_LAZY, cExt )
   Try( {|| hb_hrbDo( pHrb ) } )
   pTwo := hb_hrbLoad( hb_compileFromBuf( "FUNCTION Lazy2( n )" + hb_eol() + "RETURN n + 41" + hb_eol(), "harbour", "-n", "-q2" ) )
   ? hb_hrbDo( pHrb )
   pTwo := NIL

   ? "--- errors"
   Try( {|| hb_hrbLoad() } )
   Try( {|| hb_hrbRun() } )
   Try( {|| hb_hrbDo( 1 ) } )
   Try( {|| hb_hrbUnload( NIL ) } )
   Try( {|| hb_hrbGetFunSym( "x", "y" ) } )
   Try( {|| hb_hrbGetFunList( {} ) } )
   Try( {|| hb_hrbLoad( "missing.hrb" ) } )
   Try( {|| hb_hrbRun( "missing" ) } )
   hb_MemoWrit( "bad.hrb", "this is no module" )
   Try( {|| hb_hrbLoad( "bad.hrb" ) } )
   FErase( "bad.hrb" )
   Try( {|| hb_hrbLoad( hb_hrbSignature() + Chr( 0 ) + Chr( 0 ) + "xxxxxxxxxxxx" ) } )
   Try( {|| hb_hrbLoad( Left( cHrb, 40 ) ) } )

   ? "--- program end"
   pHrb := hb_hrbLoad( hb_compileFromBuf( Source1( "Five" ), "harbour", "-n", "-q2" ) )
   ? "loaded"
   s_pLast := pHrb

   RETURN

FUNCTION Shared()
   RETURN "program's"

// The compilers find the functions of one line in another order.
STATIC PROCEDURE ShowList( cName, aList )

   LOCAL cItem
   ? PadR( cName, 7 )
   FOR EACH cItem IN ASort( aList )
      ?? "", cItem
   NEXT
   RETURN

STATIC PROCEDURE Try( bCode )

   LOCAL oError
   BEGIN SEQUENCE WITH {| o | Break( o ) }
      Eval( bCode )
      ? "no error"
   RECOVER USING oError
      ? oError:subSystem, hb_ntos( oError:genCode ), hb_ntos( oError:subCode ), "[" + oError:description + "]", ;
         "[" + oError:operation + "]", "[" + oError:fileName + "]", ValType( oError:args ), ;
         oError:canRetry, oError:canDefault, oError:canSubstitute
   END SEQUENCE
   RETURN

STATIC FUNCTION Source1( cName )

#pragma __cstream | RETURN StrTran( %s, "NAMED", cName )
STATIC s_nCount := 100
STATIC s_aList := { 1, 2 }

FUNCTION Start( x, y )
   ? "Start", PCount(), x, y, ProcName(), ProcName( 1 ), ProcName( 2 ), s_nCount, Len( s_aList )
   RETURN "result"

INIT PROCEDURE Begin( x )
   ? "INIT 1", PCount(), x
   RETURN

FUNCTION Pub1( n )
   RETURN Stat1( n ) + Val( hb_ntos( n ) ) - n + 1

STATIC FUNCTION Stat1( n )
   RETURN n * 100

INIT PROCEDURE Begin2nd( x, y )
   ? "INIT 2", PCount(), x, y
   RETURN

FUNCTION Counter()
   RETURN ++s_nCount

FUNCTION MakeBlock( n )
   RETURN {| x | x * n + Stat1( 1 ) + s_nCount }

FUNCTION NAMED()
   RETURN NIL

EXIT PROCEDURE Finish()
   ? "EXIT 1", PCount(), s_nCount
   RETURN

EXIT PROCEDURE Finish2()
   ? "EXIT 2"
   RETURN
#pragma __endtext

STATIC FUNCTION Source2()

#pragma __cstream | RETURN %s
FUNCTION Msg2()
   RETURN Shared()

FUNCTION Shared()
   RETURN "module's"
#pragma __endtext
