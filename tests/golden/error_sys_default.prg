// The built-in ErrorSys(): it returns the default error block.

PROCEDURE Main()

   LOCAL nZero := 0

   ErrorBlock( {|| 99 } )
   ? 5 / nZero
   ErrorSys()
   ? 5 / nZero

   RETURN
