// rharbour-test: exit 1
// A PRIVATE variable ends with the function that created it.

PROCEDURE Main()

   Child()
   ? "after"
   ? child

   RETURN

PROCEDURE Child()

   child := 1

   RETURN
