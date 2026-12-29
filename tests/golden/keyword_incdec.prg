// IF, WHILE … followed by ++/-- start the statement; only `if--` alone
// is the variable IF (as in xHarbour). Output of real xHarbour.
PROCEDURE Main
   LOCAL n := 3, if := 5
   IF --n == 2
      ? "a", n
   ENDIF
   if--
   ? if
   WHILE --n > 0
     ? n
   ENDDO
RETURN
