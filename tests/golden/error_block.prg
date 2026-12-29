// rharbour-test: exit 1
// An error inside a codeblock called through AEval().

PROCEDURE Main()

   LOCAL b := {| x | x + "a" }

   ? "start"
   AEval( { 1 }, b )

   RETURN
