// rharbour-test: args -- one two
// rharbour-test: exit 3
// INIT and EXIT PROCEDURE: order, parameters, QUIT and the exit code.

STATIC s_nCount := 10
ANNOUNCE Something
DYNAMIC Later

PROCEDURE Main( c1, c2 )
   LOCAL n
   ? "main", c1, c2, PCount(), s_nCount
   BEGIN SEQUENCE
      n := 1
   ALWAYS
      ? "always", n
   END
   ErrorLevel( 3 )
   Deeper()
   ? "not here"
RETURN

STATIC PROCEDURE Deeper()
   PRIVATE cGone := "x"
   QUIT
RETURN

EXIT PROCEDURE Last1()
   s_nCount++
   ? "exit 1", ProcName(), Type( "cGone" ), s_nCount
RETURN

INIT PROCEDURE First( c1, c2 )
   s_nCount++
   ? "init 1", ProcName(), PCount(), c1, c2
RETURN

EXIT PROCEDURE Last2()
   s_nCount++
   ? "exit 2", s_nCount
   QUIT
RETURN

EXIT PROCEDURE Last3()
   ? "not here: QUIT in an EXIT procedure is the end"
RETURN

INIT PROCEDURE Second()
   s_nCount++
   ? "init 2", s_nCount
RETURN

// A function may have the name of an INIT procedure.
FUNCTION First()
RETURN 1
