// Codeblocks: parameters, shared local variables, nested blocks, recursion.

PROCEDURE Main()

   LOCAL nBase := 10, bAdd, bCounter, aBlocks := {}, i, bFact

   bAdd := {| x, y | x + y + nBase }
   ? Eval( bAdd, 1, 2 )
   nBase := 100
   ? Eval( bAdd, 1, 2 )
   ? ValType( bAdd ), bAdd == bAdd

   bCounter := MakeCounter()
   Eval( bCounter )
   Eval( bCounter )
   ? Eval( bCounter )

   FOR i := 1 TO 3
      AAdd( aBlocks, MakeAdder( i ) )
   NEXT
   ? Eval( aBlocks[ 1 ], 10 ), Eval( aBlocks[ 3 ], 10 )

   ? Eval( {|| } ), Eval( {| a | a } )
   ? Eval( {| a, b | a := 5, b := a * 2, a + b } )
   ? Eval( Eval( {| x | {| y | x * y } }, 6 ), 7 )

   bFact := {| n | iif( n < 2, 1, n * Eval( bFact, n - 1 ) ) }
   ? Eval( bFact, 5 )

   RETURN

FUNCTION MakeCounter()

   LOCAL n := 0

   RETURN {|| ++n }

FUNCTION MakeAdder( nStep )
   RETURN {| x | x + nStep }
