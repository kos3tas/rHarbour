PROCEDURE Main()
   LOCAL a := {}
   ? P1(), P2(), P3(), F4(), P5(), P6(a), P7()
   RETURN
FUNCTION Q()
   RETURN 5
PROCEDURE P1()
   Q()
   RETURN
PROCEDURE P2()
   LOCAL x := 1
   RETURN
PROCEDURE P3()
   LOCAL x
   Q()
   x := Len( "abc" )
   RETURN
FUNCTION F4()
   Q()
   RETURN
PROCEDURE P5()
   Q()
PROCEDURE P6( a )
   AAdd( a, 1 )
   RETURN
PROCEDURE P7()
   LOCAL b := {|| Q() }
   Eval( b )
   RETURN
