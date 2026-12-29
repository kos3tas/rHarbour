// Preprocessor: #command, #translate and their markers.

#command SHOW <x> [LABEL <l>] [<upper: UPPER>] => ShowIt( <x>, <l>, <.upper.> )
#xcommand LIST <items,...>   => ListIt( { <items> } )
#xcommand NAMES <items,...>  => ListIt( { <"items"> } )
#xcommand SMART <x,...>      => ListIt( { <(x)> } )
#xcommand DUMP <*rest*>      => QOut( #<rest> )
#xcommand BLOCKS <x,...>     => AEval( { <{x}> }, {| b | Eval( b ) } )
#xtranslate Double( <v> )    => ( <v> + <v> )
#translate Third( <v> )      => ( <v> / 3 )
#command REPEAT <n> TIMES PRINT <x> => FOR _i := 1 TO <n> ; QQOut( <x> ) ; NEXT

PROCEDURE Main()

   LOCAL a := 1, b := 2, c, _i

   SHOW 1
   SHOW "x" LABEL "lbl" UPPER
   show 2 upper label 'l2'
   LIST a, b + 1, "s"
   NAMES a, b + 1, "s"
   SMART a, ( b ), "s"
   DUMP any   text ( 1, 2 ) "q"
   BLOCKS QOut( "b1" ), QOut( "b2" )
   ? Double( 21 ), Double( Double( 1 ) )
   ? Third( 9 )
   STORE 5 TO a, b, c
   ? a, b, c
   ?
   REPEAT 3 TIMES PRINT "*"
   ? "abc" = "ab"
   SET EXACT ON
   ? "abc" = "ab"
   SET EXACT OFF
   ? 1 / 3
   SET DECIMALS TO 4
   ? 1 / 3
   ? Set( _SET_DECIMALS ), Set( _SET_EXACT )

   RETURN

STATIC PROCEDURE ShowIt( x, l, u )

   ? x, l, u

   RETURN

STATIC PROCEDURE ListIt( items )

   LOCAL i

   ? Len( items )
   FOR i := 1 TO Len( items )
      ?? "", items[ i ]
   NEXT

   RETURN
