// PRIVATE, PUBLIC, PARAMETERS and undeclared variables (memvars).

PROCEDURE Main()

   PUBLIC gPub, harbour
   PRIVATE p := "main"

   ? gPub, harbour, p
   Show()
   Shadow()
   ? p
   undeclared := 42
   ? undeclared, M->undeclared
   SetPub()
   ? gPub
   Params( 1, "two" )
   PRIVATE p := p + "!"
   ? p
   Show()

   RETURN

PROCEDURE Show()

   ? "Show:", p

   RETURN

PROCEDURE Shadow()

   PRIVATE p := "shadow"

   Show()

   RETURN

PROCEDURE SetPub()

   gPub := "changed"

   RETURN

PROCEDURE Params

   PARAMETERS a, b

   ? a, b, PCount()

   RETURN
