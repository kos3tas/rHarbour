// IF/ELSEIF/ELSE, DO WHILE with EXIT/LOOP, FOR with a negative STEP.

PROCEDURE Main()

   LOCAL i, n := 0

   FOR i := 1 TO 4
      IF i == 1
         ?? "one "
      ELSEIF i == 2
         ?? "two "
      ELSE
         ?? "many "
      ENDIF
   NEXT

   FOR i := 10 TO 1 STEP -3
      ? i
   NEXT
   ? "after", i

   DO WHILE .T.
      n++
      IF n % 2 == 0
         LOOP
      ENDIF
      IF n > 7
         EXIT
      ENDIF
      ?? n
   ENDDO

   n := 0
   WHILE n < 3
      n += 1
   END
   ? "n =", n

   RETURN
