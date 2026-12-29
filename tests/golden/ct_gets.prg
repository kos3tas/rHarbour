// rharbour-test: args --gt dump
// SaveGets(), CountGets(), GetFldRow()..., GetInput(), GetSecret() and saved
// tokens; the values are the same as in xHarbour.
#include "inkey.ch"
MEMVAR GetList
MEMVAR c,d
PROCEDURE P(p1,p2,p3,p4,p5,p6,p7,p8,p9,p10,p11)
   LOCAL i, a := {p1,p2,p3,p4,p5,p6,p7,p8,p9,p10,p11}
   FOR i := 1 TO PCount()
      OutStd( iif(a[i]==NIL,"NIL",AllTrim(CStrX(a[i])))+" " )
   NEXT
   OutStd(Chr(10))
RETURN
FUNCTION CStrX(x)
   IF ValType(x)=="L"; RETURN iif(x,"T","F"); ELSEIF ValType(x)=="N"; RETURN Str(x); ELSEIF ValType(x)=="D"; RETURN DToS(x); ELSEIF ValType(x)=="A"; RETURN "A"+Str(Len(x),2); ELSEIF ValType(x)=="O"; RETURN "O"; ELSEIF ValType(x)=="B"; RETURN "B"; ENDIF
RETURN x
FUNCTION W(n)
   P("when", n, CurrentGet(), CountGets(), GetFldRow(), GetFldCol(), GetFldVar(), GetFldRow(2), GetFldCol(3), GetFldVar(1), GetFldRow(9))
RETURN .T.
PROCEDURE Main()
   LOCAL c1:="abc", c2:="def", n3:=5, t1, t2, a, x
   PRIVATE c := "x y z", d
   TokenInit(@c," ",1); P(TokenNum(), TokenNext(@c)); t1 := SaveToken()
   d := "1,2,3,4"; TokenInit(@d,","); P(TokenNum(),TokenNext(@d),TokenNext(@d)); t2 := SaveToken()
   RestToken(t1); P(TokenNum(),TokenNext(@c),TokenEnd()); RestToken(t2); P(TokenNext(@d),TokenAt(),TokenAt(.T.),TokenAt(.F.,1)); TokenInit(); P(TokenNext(@d))
   P(Len(t1)>0, TokenExit(), TokenNum())
   TokenInit(d,",",1,@x); P(ValType(x),TokenNum(x),TokenNext(d,,@x),TokenNext(d,3,@x),TokenAt(.F.,2,@x),TokenEnd(@x))
   @ 1,2 GET c1 WHEN W(1)
   @ 2,3 GET c2 WHEN W(2)
   @ 3,4 GET n3 WHEN W(3)
   P(CountGets(),CurrentGet(),GetFldRow(1))
   a := SaveGets(); P(Len(a), CountGets()); RestGets(a); P(CountGets())
   KEYBOARD Chr(K_ENTER)+Chr(K_ENTER)+"77"+Chr(K_ENTER)
   READ
   P(c1,c2,n3,CountGets())
   KEYBOARD "hello"+Chr(K_ENTER)
   P(GetInput("     ",5,5,.F.,"In:")); P(Row(),Col())
   KEYBOARD "12"+Chr(K_ENTER)
   P(GetInput(0,6,5)); P(Row(),Col())
   KEYBOARD "ab"+Chr(K_ESC)
   P(GetInput("xx",6,5,.T.,"P")); P(Row(),Col())
   KEYBOARD "secret"+Chr(K_ENTER)
   P(GetSecret("      ",7,5,.F.,"Pw")); P(Row(),Col())
   P(Occurs("a","banana"),Occurs("an","banana",.T.),NumButton2())
   
RETURN
FUNCTION NumButton2; RETURN 1
