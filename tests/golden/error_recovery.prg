// rharbour-test: exit 1
// A block that returns a value other than .T./.F. for an error without EF_CANSUBSTITUTE
// is an "Error recovery failure" (hb_errLaunch, error 9001 on stderr).

PROCEDURE Main()

   LOCAL a := { 1 }

   ErrorBlock( {| e | QOut( "handler", e:SubCode ), 0 } )
   ? "subst ok:", 1 + "a"
   ? a[ 5 ]
   ? "never"

   RETURN
