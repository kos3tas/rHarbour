// User functions, parameters, recursion and return values.

PROCEDURE Main()

   ? Fact(10)
   ? Fib(15)
   ? Greet("world")
   ? NoReturn()

   RETURN

FUNCTION Fact(n)
   IF n <= 1
      RETURN 1
   ENDIF
   RETURN n * Fact(n - 1)

FUNCTION Fib(n)
   RETURN IIF(n < 2, n, Fib(n - 1) + Fib(n - 2))

FUNCTION Greet(cName)
   LOCAL cText := "Hello, " + cName
   RETURN cText + "!"

PROCEDURE NoReturn()
   RETURN
