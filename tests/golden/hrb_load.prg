// Loaded modules where rHarbour goes its own way or Harbour has no answer.

#include "hbhrb.ch"

GLOBAL g_cName := "global"

PROCEDURE Main()

   LOCAL cHrb, pOne, pTwo, a, i, nSum := 0, cEol := hb_eol()

   // Every load starts with new STATIC variables, INIT and EXIT.
   cHrb := hb_compileFromBuf( "STATIC n := 0" + cEol + "FUNCTION Next()" + cEol + "RETURN ++n" + cEol + ;
      "INIT PROCEDURE I()" + cEol + "?? 'init '" + cEol + "EXIT PROCEDURE E()" + cEol + "?? 'exit '" + cEol )
   ? "again:", hb_hrbRun( cHrb ), hb_hrbRun( cHrb )

   // The function of the program is back after OVERLOAD.
   pOne := hb_hrbLoad( HB_HRB_BIND_OVERLOAD, hb_compileFromBuf( "FUNCTION Mine()" + cEol + "RETURN 'module'" ) )
   pTwo := hb_hrbLoad( HB_HRB_BIND_OVERLOAD, hb_compileFromBuf( "FUNCTION Mine()" + cEol + "RETURN 'second'" ) )
   ? "overload:", Mine()
   hb_hrbUnload( pOne )
   ?? "", Mine()
   hb_hrbUnload( pTwo )
   ?? "", Mine()

   // The second module of the same functions takes the place of the first.
   pOne := hb_hrbLoad( cHrb )
   pTwo := hb_hrbLoad( cHrb )
   ? "two:", hb_hrbDo( pOne ), hb_hrbDo( pOne ), hb_hrbDo( pTwo )
   hb_hrbUnload( pOne )
   ? "one:", hb_hrbDo( pTwo ), &( "Next()" )
   hb_hrbUnload( pTwo )
   ?? hb_IsFunction( "Next" )

   // A function of the library stays for the program, the module has its own.
   pOne := hb_hrbLoad( hb_compileFromBuf( "FUNCTION Go()" + cEol + "RETURN Center()" + cEol + "FUNCTION Center()" + cEol + "RETURN 'own'" ) )
   ? "library:", hb_hrbDo( pOne ), "[" + Center( "x", 3 ) + "]", hb_hrbGetFunList( pOne, HB_HRB_FUNC_STATIC )[ 1 ]
   pOne := NIL

   // Classes, threads, GLOBAL and memory variables, FOR EACH, macros.
   cHrb := hb_compileFromBuf( Source() )
   FOR i := 1 TO 2
      PRIVATE pv := "private " + hb_ntos( i )
      a := hb_hrbRun( cHrb, i )
      ? a[ 1 ]:Val(), a[ 1 ]:className(), a[ 2 ], Eval( a[ 3 ] ), a[ 4 ], a[ 5 ], a[ 6 ]:exec( "!" ), a[ 7 ]
   NEXT

   // A script that runs again and again.
   cHrb := hb_compileFromBuf( "STATIC a := { 1, 2 }" + cEol + "FUNCTION Q( x )" + cEol + "AAdd( a, x )" + cEol + "RETURN Len( a )" )
   FOR i := 1 TO 2000
      nSum += hb_hrbRun( cHrb, i )
   NEXT
   ? "sum:", nSum

   // Names of xHarbour.
   ? "xHarbour:", __hrbRun( cHrb, 1 )
   pOne := __hrbLoad( cHrb )
   ?? __hrbDo( pOne, 5 ), __hrbDoFu( __hrbGetFu( pOne, "q" ), 6 )
   __hrbUnload( pOne )

   // A module of Harbour itself.
   BEGIN SEQUENCE WITH {| o | Break( o ) }
      hb_hrbLoad( hb_hrbSignature() + Chr( 2 ) + Chr( 0 ) + "anything" )
   RECOVER USING a
      ? a:genCode, a:subCode, a:description
   END SEQUENCE

   // Without a file and after its error: a pointer to nothing.
   BEGIN SEQUENCE WITH {|| .F. }
      pOne := hb_hrbLoad( "missing.hrb" )
   END SEQUENCE
   hb_hrbUnload( pOne )
   ? ValType( pOne )

   // A local variable holds this one until the program ends.
   pTwo := hb_hrbLoad( hb_compileFromBuf( "PROCEDURE P()" + cEol + "EXIT PROCEDURE X()" + cEol + "? 'exit once'" ) )

   RETURN

FUNCTION Mine()
   RETURN "program"

STATIC FUNCTION Source()

#pragma __cstream | RETURN %s
#include "hbclass.ch"
GLOBAL EXTERNAL g_cName
THREAD STATIC t_n := 5
FUNCTION Go( n )
   LOCAL o := TThing():New( n )
   LOCAL pThread, x, s := 0
   FOR EACH x IN { 1, 2, 3 }
      s += x
   NEXT
   pThread := hb_threadStart( {|| ++t_n } )
   hb_threadJoin( pThread, @x )
   RETURN { o, &( "pv" ), {|| o:Val() + s }, x, t_n++, @Helper(), g_cName }
STATIC FUNCTION Helper( a )
   RETURN "helper" + a
CLASS TThing
   VAR n INIT 0
   METHOD New( n ) INLINE ::n := n, Self
   METHOD Val()
ENDCLASS
METHOD Val() CLASS TThing
   RETURN ::n * 10
#pragma __endtext
