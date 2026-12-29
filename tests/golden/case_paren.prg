PROCEDURE Main()
   LOCAL x := 2
   DO CASE
   CASE (x == 1)
      ? "one"
   CASE (x == 2) .AND. .T.
      ? "two"
   OTHERWISE
      ? "other"
   ENDCASE
   IF (x == 1)
      ? "a"
   ELSEIF (x == 2)
      ? "b"
   ENDIF
   DO WHILE (x > 0)
      x--
   ENDDO
   ? x
   RETURN
