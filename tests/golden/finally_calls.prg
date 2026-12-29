// Functions of the program called inside FINALLY: the action that waits
// for the end of the section (go on or an error) must survive them.
PROCEDURE Main()

   LOCAL oError, n

   ? "go on"
   TRY
      ? "body"
   FINALLY
      ? Plain( 1 )
      ? Guarded( 2 )
   END
   ? "after"

   ? "error"
   TRY
      Fails()
   CATCH oError
      ? "caught", oError:Description
   END

   ? "a loop"
   FOR n := 1 TO 3
      TRY
         ? "n", n
      FINALLY
         ? Plain( n )
      END
   NEXT
   ? "end"
   RETURN

STATIC FUNCTION Plain( n )

   RETURN n * 10

STATIC FUNCTION Guarded( n )

   LOCAL nResult

   TRY
      nResult := Plain( n ) + 1
   FINALLY
      ? "guarded", Plain( n )
   END

   RETURN nResult

STATIC PROCEDURE Fails()

   LOCAL x := "text"

   TRY
      x := x * 2
   FINALLY
      ? "finally", Plain( 5 ), Guarded( 6 )
   END
   ? "wrong"
   RETURN
