// Static variables: at the level of a file and of a function, initialised once
// before Main() starts.

STATIC s_nCount := 10
STATIC s_aList := { 1, 2 }

PROCEDURE Main()

   ? s_nCount, Len( s_aList )
   ? Counter(), Counter(), Counter()
   s_nCount += 5
   ? Peek(), Other()

   RETURN

FUNCTION Counter()

   STATIC n := 0

   n++

   RETURN n

FUNCTION Peek()
   RETURN s_nCount

STATIC FUNCTION Other()

   STATIC s_nCount := "own"

   RETURN s_nCount
