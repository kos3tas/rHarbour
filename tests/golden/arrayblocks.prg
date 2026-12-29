// AEval(), AScan() and ASort() with codeblocks.

PROCEDURE Main()

   LOCAL a := { 3, 1, 2 }, nSum := 0, s := "", b, c, d

   AEval( a, {| x | nSum += x } )
   ? nSum
   AEval( a, {| x, i | s += Str( i, 1 ) + ":" + Str( x, 1 ) + " " } )
   AEval( a, {| x | s += Str( x, 1 ) }, 2, 1 )
   ? s
   ? AEval( a, {|| NIL } ) == a

   ? AScan( a, 2 ), AScan( a, 9 ), AScan( a, {| x | x > 1 } ), AScan( a, 3, 2 )
   ? AScan( { "abc", "ab" }, "ab" ), AScan( { "abc", "ab" }, "ab", , , .T. )
   ? AScan( { 1, NIL, .F. }, NIL ), AScan( { 1, NIL, .F. }, .F. ), AScan( a )

   ASort( a )
   ? a[ 1 ], a[ 2 ], a[ 3 ]
   ASort( a, , , {| x, y | x > y } )
   ? a[ 1 ], a[ 2 ], a[ 3 ]

   b := { "pear", "Apple", "fig", 10, .T., NIL, {} }
   ASort( b )
   ? ValType( b[ 1 ] ), b[ 2 ], b[ 3 ], b[ 4 ], b[ 5 ], b[ 6 ], b[ 7 ]

   c := { { 2, "a" }, { 1, "b" }, { 2, "c" }, { 1, "d" } }
   ASort( c, , , {| x, y | x[ 1 ] < y[ 1 ] } )
   ? c[ 1, 2 ], c[ 2, 2 ], c[ 3, 2 ], c[ 4, 2 ]

   d := { 5, 4, 3, 2, 1 }
   ASort( d, 2, 3 )
   ? d[ 1 ], d[ 2 ], d[ 3 ], d[ 4 ], d[ 5 ]

   RETURN
