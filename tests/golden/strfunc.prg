// Str(), ValType(), Len() and ?? (QQOut).

PROCEDURE Main()

   ? Str(42)
   ? Str(3.14159, 6, 2)
   ? Str(123.456, 8, 2)
   ? Str(42, 5)
   ? Str(123456, 3)
   ? Str(-0.5, 6, 2)
   ? Str(2.675, 6, 2)
   ? ValType(1), ValType("a"), ValType(.T.), ValType(NIL), ValType(1.5)
   ? Len("rHarbour")
   ?? "A"
   ?? "B", "C"
   ? NIL, .T., .F.

   RETURN
