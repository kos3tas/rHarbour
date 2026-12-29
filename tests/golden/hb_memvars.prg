// hb_mvSave(), hb_SetKey(), Do(): as Harbour 3.2 but for names in errors.
#include "hbmemvar.ch"
MEMVAR a, b, cc, pub1, z9, fresh
PROCEDURE Main()
   LOCAL c, o, h, i, x, y
   PRIVATE a := 1, b := "text", cc := { 1, { 2 }, NIL }
   PUBLIC pub1 := StoD( "20240102" )
   ? E( {|| hb_mvSave( "f1" ) } ), hb_vfDummy()
   ? E( {|| hb_mvSave( "f2", "a*" ) } )
   ? E( {|| hb_mvSave( "f3", "*1", .F. ) } )
   a := 5; b := 6; cc := 7; pub1 := 8
   ? E( {|| hb_mvRestore( "f1", .T. ) } ), a, b, ValType( cc ), cc, pub1
   a := 9; b := 10
   ? E( {|| hb_mvRestore( "f1", .T., "a*", .T. ) } ), a, b
   a := 9
   ? E( {|| hb_mvRestore( "f1", .T., "a*", .F. ) } ), a, b
   ? E( {|| hb_mvRestore( "none", .T. ) } )
   ? E( {|| hb_mvRestore() } )
   ? E( {|| hb_mvSave() } )
   ? FillVars(), Type( "fresh" )
   Second()
   ? Type( "z9" ), Type( "a" ), __mvGetDef( "a", "no" )
   ? hb_mvRestore( "f1", .F. ), a, b, Type( "a" )
   ? __mvGetDef( "a", 3 ), __mvGetDef( "missing", 3 ), __mvGetDef( "missing" ), E( {|| __mvGetDef() } )
   Test2()
   ? "shadow", E( {|| hb_setKeyGet( 5 ) } ), hb_setKeyCheck( 5 )
   x := y := 0
   ? hb_setKey( 300, {|| x++ } ), ValType( hb_setKeyGet( 300 ) ), hb_setKeyCheck( 300 ), x
   ? ValType( hb_setKey( 300, {|| x += 10 }, {|| y == 1 } ) ), hb_setKeyCheck( 300 ), x
   y := 1
   ? hb_setKeyCheck( 300 ), x, hb_setKeyGet( 300, @c ) != NIL, ValType( c ), ValType( SetKey( 300 ) )
   hb_setKeyArray( { 301, 302 }, {| k, l | x += k, l } )
   ? hb_setKeyCheck( 302, 1000, 2, 3 ), x
   ? Len( hb_setKeySave() ), ValType( hb_setKeySave()[ 1 ][ 1 ] ), Len( hb_setKeySave()[ 1 ] )
   c := hb_setKeySave( {} )
   ? ValType( c ), Len( hb_setKeySave() ), hb_setKeyCheck( 300 )
   hb_setKeySave( c ); ? Len( hb_setKeySave() ), hb_setKeyCheck( 300 ), x
   ? hb_setKey( 300, NIL ) == NIL, SetKey( 300, NIL ) == NIL, SetKey( 300 ) == NIL
   ? E( {|| hb_setKey() } ), E( {|| hb_setKey( "a" ) } )
   ? Do( "AddUp", 1, 2 ), Do( {| a, b | a * b }, 3, 4 ), Do( @AddUp(), 5, 6 )
   x := 4; Do( "Change", @x ); ? x
   ? E( {|| Do( "no_such_name" ) } ), E( {|| Do( 5 ) } ), E( {|| Do() } )
   RETURN
FUNCTION AddUp( a, b )
   RETURN a + b
PROCEDURE Change( x )
   x := "changed"
   RETURN
FUNCTION hb_vfDummy()
   RETURN "-"
FUNCTION FillVars()
   hb_mvRestore( "f1", .T. )
   RETURN a
PROCEDURE Second()
   PRIVATE z9 := 3
   hb_mvSave( "f4", "z*" )
   ? Type( "z9" )
   hb_mvRestore( "f1", .F. )
   ? Type( "z9" ), Type( "a" ), Type( "b" )
   RETURN
PROCEDURE Test2()
   LOCAL c := "?"
   PRIVATE q1 := 1, q2 := 2
   ? __mvDbgInfo( HB_MV_PRIVATE ) >= 2, __mvDbgInfo( HB_MV_PUBLIC ) >= 1, __mvDbgInfo( HB_MV_PRIVATE_LOCAL )
   ? __mvDbgInfo( HB_MV_PRIVATE_LOCAL, 1, @c ), c
   ? __mvDbgInfo( HB_MV_PRIVATE_LOCAL, 9, @c ), c
   ? __mvDbgInfo( HB_MV_PUBLIC, 1, @c ), c
   ? E( {|| __mvDbgInfo( 77 ) } ), E( {|| __mvDbgInfo() } )
   RETURN
FUNCTION E( b )
   LOCAL e, r := "", bOld := ErrorBlock( {| o | Break( o ) } )
   BEGIN SEQUENCE
      r := Eval( b )
   RECOVER USING e
      r := "ERR " + e:SubSystem + "/" + LTrim( Str( e:SubCode ) ) + " " + e:Description + " " + e:Operation + " " + LTrim( Str( e:GenCode ) ) + iif( e:CanRetry, "R", "" ) + iif( e:CanDefault, "D", "" ) + iif( e:CanSubstitute, "S", "" )
      IF ValType( e:Args ) == "A"
         AEval( e:Args, {| a | r += " " + ValType( a ) } )
      ENDIF
   END SEQUENCE
   ErrorBlock( bOld )
   RETURN r
