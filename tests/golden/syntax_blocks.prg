// Codeblocks with statements.

#command SHOW <x> USING <b> => ? Eval( <b>, <x> )
PROCEDURE Main()
   LOCAL n := 1, b := {|x|
      LOCAL z := 5
      STATIC s := 0
      s++
      IF x > 2
         RETURN "big"
      ENDIF
      n += z
      RETURN x + z + s
      }
   LOCAL bFact
   ? Eval( b, 1 ), Eval( b, 1 ), Eval( b, 3 ), n
   AEval( { 1, 2 }, {|e|
      ? "e", e, ProcName()
      } )
   ? Eval( {||
      ? "none"
      } )
   SHOW 4 USING {|x|
      LOCAL i, c := ""
      // A comment and an empty line.

      FOR i := 1 TO x
         IF i == 3
            LOOP
         ENDIF
         c += Str( i, 2 )
      NEXT
#ifdef NOT_DEFINED
      c := "wrong"
#else
      c += "."
#endif
      RETURN c
   }
   bFact := {|x|
      IF x <= 1
         RETURN 1
      ENDIF
      RETURN x * Eval( bFact, x - 1 )
   }
   ? Eval( bFact, 5 )
   ? Eval( {|a, b|
      LOCAL c := {|x|
         LOCAL y := x * 2
         a += y
         RETURN y
      }
      Eval( c, b )
      Eval( c, b )
      RETURN a
   }, 1, 10 )
   ? Eval( {|...|
      LOCAL v, r := 0
      FOR EACH v IN { ... }
         r += v
      NEXT
      RETURN r
   }, 1, 2, 3 )
   ? Eval( {|x|
      BEGIN SEQUENCE
         IF x
            Break( "broken" )
         ENDIF
      RECOVER USING x
      END SEQUENCE
      RETURN x
   }, .T. )
RETURN
