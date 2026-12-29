// rharbour-test: args --gt dump
// Colors and texts on the screen (ScreenAttr(), InvertWin(), CharWin(),
// ClearSlow(), SaySpread()...): characters and colors of the screen after each
// call, the same as in xHarbour (GTCGI).
PROCEDURE Dump( cT )
   LOCAL c := SaveScreen(0,0,7,29), i, j, s, a
   OutStd( Chr(10)+"--"+cT+Str(Row(),4)+Str(Col(),4)+Chr(10) )
   FOR i := 0 TO 7
         s := ""; a := ""
         FOR j := 0 TO 29
               s += SubStr(c,(i*30+j)*2+1,1)
               a += Right("0"+NToC(Asc(SubStr(c,(i*30+j)*2+2,1)),16),2)
         NEXT
         OutStd( s+"|"+a+Chr(10) )
   NEXT
RETURN
PROCEDURE Main()
   LOCAL n, c
   SetColor("W/N")
   CLS
   FOR n := 0 TO 7
         @ n,0 SAY Replicate(Chr(65+n),30) COLOR iif(n%2==0,"W/N","GR+/B")
   NEXT
   SetPos(2,3); Dump("base")
   ? 1; SetPos(0,0)
   InvertWin(0,0,1,5); Dump("invert")
   UnTextWin(1,1,2,5,"B","x"); Dump("untext")
   UnTextWin(3,1,4,5,"A","y","C"); Dump("untext2")
   ColorWin(3,3,4,10,"R/W"); Dump("colorwin")
   ColorWin(0,0,7,10,"N/BG",7); Dump("colorwin2")
   ColorRepl("R/N","N/BG"); Dump("colorrepl")
   CharWin(5,5,6,9,"#"); Dump("charwin")
   CharWin(5,5,6,9,"*","#"); Dump("charwin2")
   ClearWin(1,20,2,25,"R/B","."); Dump("clearwin")
   ClearWin(6,25); Dump("clearwin2")
   SetPos(5,28); ClearEol(); Dump("cleareol")
   ClEol(4,28); ClWin(7,28); Dump("cl")
   SayScreen("Hello",0,2); Dump("sayscreen")
   ScreenMix("abcd","1234",1,2); Dump("mix")
   ScreenAttr(3,3); SetPos(3,3); OutStd(ScreenAttr(),ScreenAttr(0,20))
   c := ScreenStr(0,0,30); OutStd(Len(c)); StrScreen(c,4,0); Dump("strscreen")
   OutStd(ScreenText(0,2,3,8,"|"),ScreenText(0,0,1,1),"!")
   SaySpread("SPREAD",0,2); Dump("spread")
   ClearSlow(0,1,1,6,10,"~"); Dump("slow")
   SayDown("down",0,1,2); Dump("down")
   SayMoveIn("move",0,3,3); Dump("movein")
   SetPos(2,2); n := SaveCursor(); SetPos(5,5); RestCursor(n); OutStd(Row(),Col())
   Enhanced(); OutStd(SetColor()); Unselected(); OutStd(ColorSelect()); Standard()
   Scroll(0,0,3,3,1); Dump("scr")
RETURN
