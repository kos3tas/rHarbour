// rharbour-test: exit 3
// QUIT ends the program with the code of ErrorLevel(); neither FINALLY nor RECOVER runs.

PROCEDURE Main()

   ? ErrorLevel( 3 ), ErrorLevel()
   BEGIN SEQUENCE
      Stop()
   RECOVER
      ? "never"
   END SEQUENCE

   RETURN

PROCEDURE Stop()

   ? "quitting"
   QUIT

   RETURN
