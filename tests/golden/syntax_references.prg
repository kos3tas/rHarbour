// @ before array items, messages and macros. Output of a real xHarbour.

#include "hbclass.ch"

PROCEDURE Main()
   LOCAL n := 1, a, x, o := T():New()
   PRIVATE cName := "nPriv", nPriv := 7

   // An item @name stands for the variable.
   a := { @n, 5 }
   ? n, a[ 1 ], ValType( a[ 1 ] )
   a[ 1 ] := 44
   ? n, a[ 1 ]
   a[ 1 ]++
   a[ 1 ] += 5
   ? n, a[ 1 ], Len( a )
   FOR EACH x IN a
      x := x * 2
   NEXT
   ? n, a[ 1 ], a[ 2 ]
   AEval( a, {| e | Up( @e ) } )
   ? n, a[ 1 ], a[ 2 ]
   x := ATail( { 1, @n } )
   x := 0
   ? n
   hb_ExecFromArray( { @Up(), @n } )
   ? n

   Up( @o:nVal )
   ? o:nVal
   Up( @o:Sub():nVal )
   ? o:Sub():nVal
   o:Test()
   ? o:nVal
   Up( @&cName )
   ? M->nPriv
   Up( @&( "n" + "Priv" ) )
   ? M->nPriv
   RETURN

PROCEDURE Up( x )
   x := x + 1
   RETURN

CLASS T
   VAR nVal INIT 1
   VAR oSub
   METHOD New() INLINE Self
   METHOD Sub() INLINE iif( ::oSub == NIL, ::oSub := T():New(), ), ::oSub
   METHOD Test()
ENDCLASS

METHOD Test() CLASS T
   Up( @::nVal )
   RETURN NIL
