// BEGIN SEQUENCE, BREAK and RECOVER USING (harbour.sly, hvm.c HB_P_SEQBEGIN).

PROCEDURE Main()

   LOCAL x, n

   BEGIN SEQUENCE
      ? "body"
      BREAK "value"
      ? "never"
   RECOVER USING x
      ? "recover", x
   END SEQUENCE

   // BREAK without a value passes NIL; without RECOVER it goes on after END.
   x := "set"
   BEGIN SEQUENCE
      Break()
   RECOVER USING x
      ? "nil:", x
   END

   BEGIN SEQUENCE
      ? "no recover"
      BREAK 1
   ENDSEQUENCE
   ? "after"

   // BREAK from a called function and through a codeblock of AEval().
   BEGIN SEQUENCE
      Level1()
   RECOVER USING x
      ? "from", x
   END SEQUENCE

   BEGIN SEQUENCE
      AEval( { 1, 2, 3 }, {| n | iif( n == 2, Break( n * 10 ), QOut( "item", n ) ) } )
   RECOVER USING x
      ? "aeval broke with", x
   END SEQUENCE

   // Nested sequences: the inner RECOVER sends the value on.
   BEGIN SEQUENCE
      BEGIN SEQUENCE
         BREAK "inner"
      RECOVER USING x
         ? "inner recover", x
         BREAK x + "+outer"
      END SEQUENCE
   RECOVER USING x
      ? "outer recover", x
   END SEQUENCE

   // BREAK inside a loop ends only one pass.
   ?
   FOR n := 1 TO 5
      BEGIN SEQUENCE
         IF n == 3
            BREAK n
         ENDIF
         ?? " n" + Str( n, 1 )
      RECOVER USING x
         ?? " skip" + Str( x, 1 )
      END SEQUENCE
   NEXT
   ? "PRIVATE released:", Type( "cPriv" )

   BEGIN SEQUENCE
      MakePrivate()
   RECOVER
      ? "in recover:", Type( "cPriv" )
   END SEQUENCE

   RETURN

PROCEDURE Level1()

   Level2()
   ? "never"

   RETURN

PROCEDURE Level2()

   BREAK ProcName()

   RETURN

PROCEDURE MakePrivate()

   PRIVATE cPriv := "x"

   BREAK

   RETURN
