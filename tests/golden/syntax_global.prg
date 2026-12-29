// rharbour-test: args modules/global_other.prg
// GLOBAL and GLOBAL EXTERNAL variables, shared by the source files of a program (xHarbour).

GLOBAL gA := 5, gB
GLOBAL gC := { 1, 2 }

PROCEDURE Main()
   ? gA, gB, Len( gC )
   gB := "set"
   Other()
   ? gA, Eval( {|| gA } )
   Change( @gA )
   ? gA
   Other()
RETURN

INIT PROCEDURE StartMain()
   ? "init main"
RETURN

EXIT PROCEDURE EndMain()
   ? "exit main"
RETURN

PROCEDURE Change( x )
   x := 100
RETURN
