/* Lists of values, texts, times, arrays and delimited text of the library xhb. */
#include "common.ch"
#include "hblog.ch"
PROCEDURE Main()
   LOCAL a := { 1, 2 }, b := a, lF, lE, nE, nX, cT, nS, cA, dC, nC, dM, nM, h, nQ
   ? "[" + StrDel( "abcdef", " x x" ) + "]", StrDel( "abc", "" ), StrDel( "abc", "xxxx" )
   ? TimeOfDay( 3661 ), TimeOfDay( 0 ), Len( TimeOfDay() )
   ? HMS2D( 12, 30, 15.5 ), HMS2D( 24, 0, 0 )
   ? AtSkipStrings( "b", "'b' b" ), AtSkipStrings( "b", "a[b] b" ), AtSkipStrings( "b", "x := [b] + b" ), AtSkipStrings( "b", "bab", 2 )
   ? hb_Checksum( "The quick brown fox" )
   ? "[" + hb_TabExpand( "a" + Chr( 9 ) + "bc" + Chr( 9 ) + "d", 4 ) + "]"
   cT := "first line" + Chr( 13 ) + Chr( 10 ) + "the second one is long enough" + Chr( 13 ) + Chr( 10 ) + "x"
   nX := 1
   DO WHILE .T.
      nS := nX
      hb_ReadLine( cT, { Chr( 13 ) + Chr( 10 ) }, 12, 4, .T., nS, @lF, @lE, @nE, @nX )
      ? nS, lF, lE, nE, nX, "[" + SubStr( cT, nS, nE - nS + 1 ) + "]"
      IF lE .OR. nX <= nS
         EXIT
      ENDIF
   ENDDO
   hb_MemoWrit( "fs.txt", "12345" )
   ? FileStats( "fs.txt", @cA, @nS, @dC, @nC, @dM, @nM ), nS, dC == Date(), ValType( nC ), dM == Date(), ValType( nM )
   ? FileStats( "none.txt", @cA, @nS )
   FErase( "fs.txt" )
   ? hb_ArrayId( a ) == hb_ArrayId( b ), hb_ArrayId( a ) == hb_ArrayId( { 1, 2 } ), ValType( hb_ArrayId( a ) )
   a := ASizeAlloc( { 1 }, 20 ); ? Len( a ), ALenAlloc( a ) >= 1
   a := { 1, 2, 3 }; xhb_ADel( a, 1, .T. ); ? Len( a ), a[ 1 ]
   xhb_AIns( a, 1, "n", .T. ); ? Len( a ), a[ 1 ]
   ? "[" + xhb_AllTrim( "  a  " ) + "]", "[" + xhb_RTrim( " a  " ) + "]", xhb_BitAnd( 7, 3 ), xhb_BitOr( 4, 1 ), xhb_BitXor( 6, 3 )
   ? I18N( "x" ), IsPointer( 5 ), hb_Exec( hb_FuncPtr( "UPPER" ), NIL, "abc" ), ValType( hb_CmdArgArgV() )
   h := { => }; HDefault( h, 5 )
   FOR EACH nQ IN xhb_ErrorLog( "e.log", .T. ); ?? nQ, ""; NEXT
   ?? xhb_ErrorLog()[ 1 ], xhb_ErrorLog()[ 2 ]
   dbCreate( "a1", { { "N", "N", 4, 1 }, { "C", "C", 5, 0 }, { "D", "D", 8, 0 }, { "L", "L", 1, 0 } } )
   USE a1
   dbAppend(); FieldPut( 1, 1.5 ); FieldPut( 2, "a'b" ); FieldPut( 3, SToD( "20260102" ) ); FieldPut( 4, .T. )
   dbAppend(); FieldPut( 1, 22 ); FieldPut( 2, "cd" )
   GO TOP
   nQ := FCreate( "a1.txt" ); DBF2Text( , , , "'", nQ, ",", -1 ); FClose( nQ ); ? hb_MemoRead( "a1.txt" )
   GO TOP
   nQ := FCreate( "a1.txt" ); DBF2Text( , {|| FIELD->N > 2 }, { "C", "N" }, '"', nQ, ";", -1 ); FClose( nQ ); ? hb_MemoRead( "a1.txt" )
   USE
   dbCreate( "a2", { { "C", "C", 3, 0 }, { "N", "C", 6, 0 }, { "X", "N", 3, 0 } } )
   USE a2 NEW
   dbImport( "a1" ); ? Alias(), LastRec(); GO TOP
   DO WHILE ! Eof(); ? C, N, X; SKIP; ENDDO
   CLOSE ALL
   AEval( { "a1.dbf", "a2.dbf", "a1.txt" }, {| f | FErase( f ) } )
   RETURN
