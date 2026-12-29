// The second file of syntax_global.prg.

GLOBAL EXTERNAL gA, gB
STATIC gC := "own"

INIT PROCEDURE StartOther()
   ? "init other", gA
RETURN

EXIT PROCEDURE EndOther()
   ? "exit other", gA
RETURN

PROCEDURE Other()
   ? "other", gA, gB, gC
   gA++
RETURN
