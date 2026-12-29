// String functions of Clipper Tools. Checked against xHarbour and Harbour,
// except CharRela() and CharRelRep(), which work as CT documents them, and
// WordRepl() with a short replacement (docs/rtl.md).
PROCEDURE Main()

   P( CharMix("ABC","12") )
   P( CharMix("ABC","1234567") )
   P( CharMirr("abc"), CharMirr("ab  ",.T.), CharMirr("abc ") )
   P( AsciiSum("ABC"), AscPos("ABC",2), AscPos("ABC"), AscPos("ABC",9) )
   P( AfterAtNum("BC","ABCDBCE"), AfterAtNum("BC","ABCDBCE",1), AfterAtNum("BC","ABCDBCE",1,3) )
   P( BeforAtNum("BC","ABCDBCE"), BeforAtNum("BC","ABCDBCE",1), BeforAtNum("BC","ABCDBCE",2,1) )
   P( AtNum("BC","ABCDBCE",1), AtNum("BC","ABCDBCE",2), AtNum("BC","ABCDBCE",2,3), NumAt("BC","ABCDBCE",3) )
   P( AtAdjust("//","xExt // Comment",20," ") )
   P( AtAdjust("//","xExt // C // D",20,2,"."), AtAdjust("//","xExt      // C",7) )
   P( CharSpread("a  b c"," ",10) )
   P( CharSort("qwert"), CharSort("qwert",1,1,0,3), CharSort("b1a2c3",2), CharSort("b3a2c1",2,1,1), CharSort("ABCD",1,1,0,4,0,.T.) )
   P( CharSwap("0123456789"), WordSwap("0123456789"), WordSwap("0123456789",.T.), CharSwap("abc") )
   P( CharOdd("abcde"), CharEven("abcde") )
   P( CharUnpack(CharPack("aaaaaaaabbbbbbbbccccccc",0),0)==("aaaaaaaabbbbbbbbccccccc"), Len(CharPack(Replicate("a",600),0)), Len(CharPack(Replicate("ab",600),1)) )
   P( JustLeft("  abc"), JustRight("abc  "), JustLeft("00a","0"), JustRight("a00","0")+"|" )
   P( CountLeft("  ab"), CountRight("ab  "), CountLeft("00a","0"), CountRight("a00","0") )
   P( PadLeft("123",5), PadLeft("123",2)+"|", PadRight("123",5)+"|", PadRight("123",2), PadLeft("12",5,"0"), PadLeft("12",5,Asc("x")) )
   P( PosAlpha("12ab"), PosAlpha("1a2b",.T.), PosAlpha("12ab",.F.,3), PosLower("ABc"), PosUpper("abC"), PosLower("aBc",.T.), PosRange("0","9","ab5"), PosRange("0","9","15b",.T.) )
   P( PosDiff("abc","abd"), PosDiff("abc","abc"), PosDiff("ab","abc"), PosDiff("xbc","ybc",1), PosEqual("ABxDE","BCxDE",3), PosEqual("ABxDE","BCxDE"), PosEqual("ABC","xBC",2,1) )
   P( PosChar("ABC","x",2), PosChar("ABC",65), PosChar("ABC","") )
   P( PosIns("abc","xx",2), PosIns("abc","xx",0), PosIns("abc","xx") )
   P( PosRepl("ABCDEF","xy",3), PosRepl("ABCDEF","xy"), PosRepl("ABC","wxyz",2) )
   P( PosDel("ABCDEF",2,3), PosDel("ABCDEF",,2), PosDel("ABCDEF",0,2), PosDel("ABCDEF") )
   P( RemAll(" abc "), RemLeft("  abc"), RemRight("abc  ")+"|", RemAll("xabcx","x") )
   P( ReplAll("  1 ","-"), ReplLeft("  1 ","-"), ReplRight("  1 ","-"), ReplAll("0010","x","0") )
   P( RangeRem("0","9","a1b2"), RangeRepl("0","9","a1b2","x"), RangeRem("z","a","am{") )
   P( StrDiff("ABC","ADC"), StrDiff("ABC","AXBC"), StrDiff("ABC","CBA"), StrDiff("ABC","AD",1,2,3), StrDiff("ABC","A*") )
   P( SetAtLike(), SetAtLike(1,"?"), StrDiff("ABC","A?C"), AtNum("A?","ABAC",2) )
   P( TabExpand("a"+Chr(9)+"b"), TabExpand("a"+Chr(9)+"b",4,"-"), TabExpand("abcd"+Chr(9)+"b",4), Len(TabPack("a       b")), Len(TabPack("a---b",4,"-")) )
   P( ValPos("1234",2), ValPos("1a",2), ValPos("12") )
   P( WordOne("ABABCD"), WordOne("AB","ABABCDCD"), WordOnly("AB","ABCDAB"), WordRem("AB","ABCDAB"), WordRepl("AB","ABCDAB","xy"), WordRepl("ABCD","ABCDEF","xyz") )
   P( WordToChar("aa","Xaaaa","bc"), WordToChar("aa","Xaaa","bc") )
   P( CharList("hello"), CharNoList("abc")==CharNoList("cba"), Len(CharNoList("abc")), CharSList("hello"), CharHist("hello")[Asc("l")+1] )
   P( CharOne("122333"), CharOne("a","aaab"), CharOnly("abc","xaybzc"), CharRem("abc","xaybzc"), CharRepl("1234","1x2y3z","abcd"), CharRepl("abc","abcabc","1"), CharRepl("1234","1234","234A",.T.) )
   P( CharRela("b","b b b b","1","1.1..1."), CharRela("b","bbb","1","011"), CharRelRep("a","aaa","1","111","x") )
   P( NumToken("a b,c"), NumToken("a  b"," ",1), Token("a b,c",,2), Token("Hello, World!",","), Token("a.b.c",".",-1), AtToken("Hello, World!"), AtToken("a b c",,3), TokenSep()=="", TokenLower("Hello World"), TokenUpper("hello world",,1) )
   P( RangeRepl("a","c","xabc",""), CharAdd("AB",""), CharSub("AB",""), CharNot("A"), CharAnd("AB",Chr(66)), CharXor("AB","A"), CharOr("AB"," "), CharShl("A",9), CharRlr("A",9), CharRll("A",1) )
   P( Expand("abc"), Expand("abc",2), Expand("abc",2,"-"), Expand("abc","-"), Expand("abc",1,45), Expand("") )
   P( Lton(NIL), MaxLine("a"+Chr(13)+Chr(10)+"bcd"), MaxLine(""), CheckSum("abc"), CheckSum("") )
   P( NumLine("a"+Chr(13)+Chr(10)+"bcd"), NumLine("abcdef",3), NumLine("")==0 )
   P( Crypt("hello","key")==CharAnd(Crypt("hello","key"),Chr(255)), Crypt(Crypt("hello","key"),"key"), StrToHex(Crypt("hello world","secret")), StrToHex(Crypt("aaaa","x")) )

RETURN

/* Writes the values on one line; control and non-ASCII characters as <hex>. */
PROCEDURE P( ... )

   LOCAL i, x, c, n, cLine := ""

   FOR i := 1 TO PCount()
      x := PValue( i )
      IF ValType( x ) == "C"
         c := ""
         FOR n := 1 TO Len( x )
            IF Asc( SubStr( x, n, 1 ) ) >= 32 .AND. Asc( SubStr( x, n, 1 ) ) < 127
               c += SubStr( x, n, 1 )
            ELSE
               c += "<" + NToC( Asc( SubStr( x, n, 1 ) ), 16, 2, "0" ) + ">"
            ENDIF
         NEXT
         c := "[" + c + "]"
      ELSEIF ValType( x ) == "N"
         c := AllTrim( Str( x ) )
      ELSEIF ValType( x ) == "D"
         c := "d" + DToS( x )
      ELSEIF ValType( x ) == "L"
         c := iif( x, ".T.", ".F." )
      ELSEIF ValType( x ) == "A"
         c := "{" + AllTrim( Str( Len( x ) ) ) + "}"
      ELSE
         c := "NIL"
      ENDIF
      cLine += iif( i == 1, "", " " ) + c
   NEXT
   OutStd( cLine )
   OutStd( hb_eol() )

RETURN
