// TRY / CATCH / FINALLY and THROW() (xHarbour harbour.sly, hvm.c, throw.c).

PROCEDURE Main()

   LOCAL oErr, x

   TRY
      ? "try"
      x := 1 + "a"
      ? "never"
   CATCH oErr
      ? "catch", oErr:Description, oErr:Operation
   END

   // FINALLY runs after a normal end as well as after CATCH.
   TRY
      ? "body"
   CATCH
      ? "never"
   FINALLY
      ? "finally 1"
   END

   TRY
      x := Undefined_Function()
   CATCH oErr
      ? "catch", oErr:SubCode, oErr:Operation
   FINALLY
      ? "finally 2"
   END

   // The value of BREAK reaches CATCH unchanged.
   TRY
      BREAK "plain value"
   CATCH x
      ? "caught", x
   END

   // THROW() with an object of our own.
   TRY
      oErr := ErrorNew( "APP", 0, 77, "MyOp", "my description" )
      Throw( oErr )
   CATCH x
      ? x:SubSystem, x:SubCode, x:Operation, x:Description, x:ProcName
   END

   // Without CATCH the error goes on only after FINALLY.
   BEGIN SEQUENCE
      Inner()
   RECOVER USING x
      ? "outer got", x
   END SEQUENCE

   // RETURN from CATCH takes place only after FINALLY.
   ? "Ret:", Ret()

   // Inside TRY, ErrorBlock() is a breaking block; after END the original one is back.
   TRY
      x := ErrorBlock()
      Eval( x, "via block" )
   CATCH oErr
      ? "eval of try block:", oErr
   END
   ? ValType( ErrorBlock() ), Eval( ErrorBlock(), ErrorNew( , 5 ) )

   // A nested TRY in FINALLY.
   TRY
      TRY
         BREAK "deep"
      FINALLY
         ? "inner finally"
      END
   CATCH x
      ? "outer catch", x
   FINALLY
      ? "outer finally"
   END

   RETURN

PROCEDURE Inner()

   TRY
      BREAK "rethrown"
   FINALLY
      ? "inner finally"
   END
   ? "never"

   RETURN

FUNCTION Ret()

   TRY
      BREAK 1
   CATCH
      RETURN "from catch"
   FINALLY
      ? "finally before return"
   END

   RETURN "never"
