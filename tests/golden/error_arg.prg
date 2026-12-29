// rharbour-test: exit 1
// An unhandled error: the output of DefError() in errorsys.prg of xHarbour.

PROCEDURE Main()

   ? "start"
   Inner(1)
   ? "never"

   RETURN

PROCEDURE Inner(n)

   ? n + "x"

   RETURN
