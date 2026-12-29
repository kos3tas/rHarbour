// rharbour-test: args --gt dump
// The screen functions of Clipper Tools inside of windows; the whole screen
// after each call, the same as in xHarbour (GTCGI).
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
   LOCAL n, a, b, c
   SetColor("W/N")
   CLS
   FOR n := 0 TO 9
         @ n,0 SAY Replicate(Chr(65+n),30)
   NEXT
   SetColor("W/B")
   a := WOpen(1,2,5,12,.T.); Dump("open "+Str(a))
   WBox("+-+|+-+|"); Dump("box")
   @ 0,0 SAY "abc"; ? "line"; Dump("say")
   ClearWin(0,0,1,3,"R/W","."); Dump("clearwin")
   ? ScreenAttr(0,0); InvertWin(0,0,0,4); SayScreen("ZZZ",1,1); Dump("invert")
   c := ScreenStr(0,0,4); StrScreen(c,2,2); Dump("str")
   b := WOpen(3,8,8,20,.T.); WBox(1); Dump("open2 "+Str(b))
   CharWin(0,0,9,9,"q"); Dump("charwin")
   SaveCursor(); WSelect(a); Dump("sel a")
   WMove(2,4); Dump("move")
   WSelect(0); @ 9,0 SAY "base"; Dump("base")
   WSelect(b); SetPos(1,1); ClEol(); Dump("cleol")
   ColorWin(0,0,1,1,"N/W"); UnTextWin(0,2,1,4,"q","k"); SaySpread("AB",0,3); Dump("mix")
   ClearSlow(0,0,0,2,5,"%"); Dump("slow")
   WClose(); Dump("close")
   WAClose(); Dump("aclose")
RETURN
