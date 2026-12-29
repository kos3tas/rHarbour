// Array functions, calls of names and blocks, work areas and the system.
PROCEDURE Main()
   LOCAL a, b, h, i, l, n, x
   FOR EACH x IN { { }, { 2 }, { 2, 2 }, { 4, 9 }, { 1, 1, "n" }, { 2, 2, "n" }, { 2, 1, "n", "m", "o" }, { 2, 0, "n" }, { 5, 0, "n" }, { NIL, NIL, "n" }, { 5, NIL, "n", "m" }, { NIL, 2 }, { NIL, 1, "n", "m" }, { 1, 4, "n" }, { 4, 3, "n","m" }, { 3, NIL, "n" } }
      a := { "a", "b", "c", "d" }
      h := { a } ; FOR i := 1 TO Len( x ) ; AAdd( h, x[ i ] ) ; NEXT
      Show( { x, HB_ExecFromArray( "ASplice", h ), a } )
   NEXT
   Show( { ASplice( {} ), ASplice( 5 ), ARemove( { 1, 2 }, 1 ) } )
   Err( {|| ASplice( { 1, 2 }, 5 ) } )
   Err( {|| ASplice( { 1, 2 }, 0 ) } )
   Err( {|| ASplice( { 1, 2 }, 3 ) } )
   Err( {|| ARemove( { 1, 2 }, 5 ) } )
   a := { 1, 2 } ; b := { "x", "y" }
   Show( { AMerge( a, b ), a } )
   Show( AMerge( { 1, 2 }, b, 1 ) )
   Show( AMerge( { 1, 2 }, b, 2 ) )
   Show( AMerge( { 1, 2 }, b, 3 ) )
   Show( AMerge( {}, b ) )
   Err( {|| AMerge( { 1 }, b, 4 ) } )
   Err( {|| AMerge( 5, b ) } )
   a := { "a", "b", "c", "b" , 5, NIL, .T., Date() }
   Show( { RAScan( a, "b" ), RAScan( a, "b", 3 ), RAScan( a, "b", 4, 1 ), RAScan( a, "b", 3, 1 ), RAScan( a, 5 ), RAScan( a, NIL ), RAScan( a, .T. ), RAScan( a, .F. ), RAScan( a, Date() ), RAScan( a, {| x, i | ValType( x ) == "C" .AND. i < 4 } ), RAScan( a, "" ), RAScan( a, "", , , .T. ), RAScan( { a }, a, , , .T. ), RAScan( { a }, a ), RAScan( a, "b", 0 ), RAScan( {}, 1 ), RAScan(), RAScan( a, "b", 4, 0 ), RAScan( a, "b", 20 ), RAScan( a, "b", 8, 99 ) } )
   a := { 1, 2, 3 }
   HB_AIns( a, 2, "x" )
   Show( a )
   HB_AIns( a, 1, "y", .T. )
   Show( a )
   HB_AIns( a, 4, , .T. )
   Show( a )
   HB_AIns( a, , 9, .T. )
   Show( a )
   a := { 1, 2, 3 }
   HB_AIns( a )
   Show( a )
   HB_AIns( a, 0, 7 )
   Show( a )
   HB_AIns( a, -1, 8 )
   Show( a )
   Show( { HB_ExecFromArray( "Upper", { "abc" } ), HB_ExecFromArray( @Plus(), { 1, 2 } ), HB_ExecFromArray( {| a, b | a * b }, { 3, 4 } ), HB_ExecFromArray( { "Plus", 5, 6 } ), HB_ExecFromArray( { @Plus(), 5, 6 } ), HB_ExecFromArray( { {| a | a + 1 }, 5 } ), ValType( HB_ExecFromArray( "Date" ) ), HB_ExecFromArray( {|| 7 } ), HB_ExecFromArray( { {|| 8 } } ) } )
   x := ErrorNew() ; x:Description := "text"
   Show( { HB_ExecFromArray( x, "Description" ), HB_ExecFromArray( { x, "Description" } ), HB_ExecFromArray( x, "_Description", { "other" } ), x:description } )
   Err( {|| HB_ExecFromArray() } )
   Err( {|| HB_ExecFromArray( {} ) } )
   Err( {|| HB_ExecFromArray( "Upper", 5 ) } )
   Err( {|| HB_ExecFromArray( 5 ) } )
   Err( {|| HB_ExecFromArray( "NotHere" ) } )
   Err( {|| HB_ExecFromArray( "NotHere", { 1 } ) } )
   Err( {|| HB_ExecFromArray( { "NotHere", 1 } ) } )
   Show( { hb_IsFunction( "Upper" ), hb_IsFunction( "plus" ), hb_IsFunction( "NotHere" ), hb_IsFunction( @Plus() ), hb_IsFunction( 5 ), hb_IsFunction() } )
   a := {} ; hb_ForNext( 1, 5, {| n | AAdd( a, n ) }, 2 ) ; hb_ForNext( 1, {|| 9 - Len( a ) }, {| n | AAdd( a, n ) } ) ; hb_ForNext( 3, 1, {| n | AAdd( a, n ) } )
   Show( a )
   Show( { hb_SetEnv( "RHB_X", "value" ), GetEnv( "RHB_X" ), hb_SetEnv( "RHB_X" ), GetEnv( "RHB_X" ), hb_SetEnv( "" ), hb_SetEnv( 5 ) } )
   l := .T. ; FOR i := 1 TO 500 ; n := hb_RandInt( 3 ) ; l := l .AND. n >= 1 .AND. n <= 3 ; n := hb_RandInt( 5, -2 ) ; l := l .AND. n >= -2 .AND. n <= 5 ; n := hb_RandNum( 2, 3 ) ; l := l .AND. n >= 2 .AND. n < 3 ; n := hb_RandInt() ; l := l .AND. ( n == 0 .OR. n == 1 ) ; NEXT
   Show( l )
   Show( { hb_IsHashKey( 1 ), hb_IsHashKey( "a" ), hb_IsHashKey( Date() ), hb_IsHashKey( NIL ), hb_IsHashKey( {} ), hb_IsHashKey( .T. ), hb_IsSymbol( @Plus() ), hb_IsSymbol( "a" ), hb_ANSIToOEM( "abc" ), hb_OEMToANSI( 5 ) } )
   dbCreate( "t", { { "A", "C", 5, 0 }, { "N", "N", 5, 1 } } ) ; USE t ALIAS one SHARED ; dbAppend() ; RLock()
   Show( { hb_FieldPut( "n", 4.5 ), hb_FieldPut( 1, "xy" ), hb_FieldGet( "N" ), hb_FieldGet( 1 ), hb_FieldGet( "none" ), hb_FieldPut( "none", 1 ), hb_FieldGet( 7 ) } )
   USE t ALIAS two NEW SHARED
   a := {} ; hb_WAEval( {|| AAdd( a, Alias() ) } )
   Show( { a, Alias() } )
   Err( {|| hb_WAEval() } )
RETURN

FUNCTION Plus( a, b ) ; RETURN a + b

#include "include/show.inc"
