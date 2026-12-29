// rharbour-test: args --gt dump
// WHide(), WShow(), WLevel() and WShadow(), the same as in Harbour (GTSTD).
PROCEDURE Dump( cT )
   LOCAL c := __S(), i, s, a, j
   OutStd( Chr(10)+"--"+cT+Str(Row(),4)+Str(Col(),4)+Chr(10) )
   FOR i := 0 TO 9
         s := ""; a := ""
         FOR j := 0 TO 29
               s += SubStr(c,(i*30+j)*2+1,1)
               a += Right("0"+NToC(Asc(SubStr(c,(i*30+j)*2+2,1)),16),2)
         NEXT
         OutStd( s+"|"+a+Chr(10) )
   NEXT
RETURN
FUNCTION __S()
   LOCAL n := WSelect(0), c := SaveScreen(0,0,9,29)
   WSelect(n)
RETURN c
PROCEDURE Main()
   LOCAL n, a, b
   SetColor("W/N")
   CLS
   FOR n := 0 TO 9
         @ n,0 SAY Replicate(Chr(65+n),30)
   NEXT
   SetColor("W/B")
   a := WOpen(1,2,4,8,.T.)
   SetColor("W/R")
   b := WOpen(3,5,6,12,.T.); Dump("two")
   OutStd(WHide(a),WSelect()); Dump("hide a")
   OutStd(WHide(),WSelect()); Dump("hide")
   OutStd(WShow(a),WSelect()); Dump("show a")
   OutStd(WShow(b),WSelect()); Dump("show b")
   OutStd(WLevel(),WLevel(0),WLevel()); Dump("level 0")
   OutStd(WLevel(2),WLevel(9),WLevel()); Dump("level 2")
   WSelect(a); Dump("sel a")
   OutStd(WShadow(),WShadow(8),WShadow()); Dump("shadow")
   OutStd(WShadow(-3)); Dump("shadow -3")
   OutStd(WShadow(-4)); Dump("shadow -4")
   OutStd(WShadow(-1)); Dump("shadow -1")
   WClose(); Dump("close")
RETURN
