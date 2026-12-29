// DO CASE: the first true branch, OTHERWISE, END instead of ENDCASE, nesting,
// EXIT/LOOP inside CASE, an empty DO CASE.

PROCEDURE Main()

   LOCAL i, n := 0

   FOR i := 1 TO 5
      DO CASE
      CASE i == 1
         ?? "one "
      CASE i < 4
         ?? "few "
         IF i == 3
            ?? "(three) "
         ENDIF
      CASE i == 4
         LOOP
      OTHERWISE
         ?? "many "
      ENDCASE
      ?? "| "
   NEXT

   // Only the first true CASE runs.
   DO CASE
   CASE Mark( 1, .F. )
      ? "never"
   CASE Mark( 2, .T. )
      ? "second"
   CASE Mark( 3, .T. )
      ? "never"
   END

   // Nested DO CASE and no OTHERWISE.
   FOR i := 1 TO 3
      DO CASE
      CASE i % 2 == 1
         DO CASE
         CASE i == 1
            ? "odd one"
         OTHERWISE
            ? "odd other"
         ENDCASE
      ENDCASE
   NEXT

   // Only OTHERWISE, and an empty DO CASE.
   DO CASE
   OTHERWISE
      ? "otherwise only"
   ENDCASE
   DO CASE
   ENDCASE

   // EXIT inside CASE leaves the loop.
   DO WHILE .T.
      n++
      DO CASE
      CASE n == 3
         EXIT
      ENDCASE
   ENDDO
   ? "n", n

   ? Kind( 1 ), Kind( "a" ), Kind( Date() ), Kind( NIL )

   RETURN

STATIC FUNCTION Mark( n, lResult )
   ? "test", n
   RETURN lResult

STATIC FUNCTION Kind( x )
   DO CASE
   CASE ValType( x ) == "N"
      RETURN "number"
   CASE ValType( x ) == "C"
      RETURN "string"
   CASE ValType( x ) == "D"
      RETURN "date"
   ENDCASE
   RETURN "other"
