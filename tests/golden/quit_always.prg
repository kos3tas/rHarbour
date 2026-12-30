// rharbour-test: exit 3
// QUIT runs the ALWAYS sections on its way out, as in Harbour
// (hb_xvmSeqAlways), but no FINALLY (xHarbour, see quit.prg).
PROCEDURE Main()
   ErrorLevel( 3 )
   BEGIN SEQUENCE
      ? "in"
      Inner()
   ALWAYS
      ? "always"
   END
   ? "never"
RETURN

PROCEDURE Inner()
   BEGIN SEQUENCE
      QUIT
   ALWAYS
      ? "always of the function"
   END
RETURN

EXIT PROCEDURE AtEnd()
   ? "exit"
RETURN
