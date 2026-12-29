// rharbour-test: exit 1
// Calling a function that does not exist ends with the error EG_NOFUNC (1001).

PROCEDURE Main()

   ? Missing(1, .T.)

   RETURN
