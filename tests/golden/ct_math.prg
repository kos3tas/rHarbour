// Mathematics, conversions and bits of Clipper Tools, checked against xHarbour.
PROCEDURE Main()

   SET DATE TO ANSI
   SET CENTURY ON
   P( AddAscii("0000",1), AddAscii("0000",1,1), AddAscii("0000",-1), AddAscii("0000",300,4,.T.), AddAscii("ABC",2,2,.F.) )
   P( NToC(20), NToC(255,16), NToC(-5,2), NToC(5,2,8,"0"), NToC(35,36), NToC(500,16,2), NToC("1F",16), NToC(1.7,10,5) )
   P( CToN("FF",16), CToN("0101",2), CToN("7FFF",16,.T.), CToN("FFFF",16,.T.), CToN("zz",36), CToN("12x",10), CToN("FFFFFFFF",16) )
   P( NumAnd(12,10), NumOr(12,10,1), NumXor(12,10), NumNot(0), NumNot(-1), NumAnd("F0","1F"), NumRol(32768,1), NumRol(1,-1), NumRol(128,1,.T.), NumMirr(1), NumMirr(1,.T.), NumMirr(256,.T.) )
   P( NumHigh(4660), NumLow(4660), NumCount(), SetBit(0,1,3), ClearBit(255,1,8), IsBit(5,3), IsBit(5), IsBit(5,2), SetBit("10",1), ClearBit("FF",1), NumHigh("1234") )
   P( BitToC(5,"abc"), BitToC(5,"abc",.T.), BitToC(3,"  xy"), CToBit("ac","abc"), CToBit("","abc") )
   P( CToF(FToC(1.5)), FToC(1.5)==CharRem("x","x"+FToC(1.5)), LToC(.T.), LToN(.T.), LToN(.F.), LToN(5) )
   P( CToF("ab"), CToF(Replicate(Chr(0),8)) )
   P( Exponent(1000), Mantissa(1000), Exponent(0), Mantissa(0), Mantissa(-0.1), Exponent(-0.1), Exponent(1), Mantissa(1) )
   P( Infinity(), Infinity(.T.) > 1, Str(Infinity(),30) )
   P( Ceiling(1.1), Ceiling(-1.1), Floor(1.1), Floor(-1.1), Sign(-5), Sign(0), Sign(1.5), Fact(0), Fact(5), Fact(21), Fact(-1), Log10(100), Log10(0), Log10(-1) )
   P( Pi(), Str(Pi(),20,15), Sin(1), Cos(1), Tan(1), Cot(1), Asin(1), Acos(1), Atan(1), Atn2(1,1), Sinh(1), Cosh(1), Tanh(1), RToD(Pi()), DToR(180) )
   P( Str(Sin(1),20,12), Str(Atn2(-1,-1),20,12), Atn2(1,0), Cot(0), Asin(-1), Acos(2) )
   P( Str(PV(100,0.005,24),15,6), Str(FV(150,0.06/12,48),15,6), Str(Payment(2000,0.05/12,24),15,6), Str(Periods(5000,280,0.005),15,6), Str(Rate(2500,86.67,36),15,8) )
   P( PV(100,0,24), FV(100,0,24), Payment(100,0,24), Periods(100,10,0), Rate(100,10,10) )
   P( Celsius(100), Fahrenheit(100), Celsius(32), Fahrenheit(0) )
   P( SetPrec(), GetPrec(), SetPrec(10), GetPrec(), SetPrec(99) )
   P( ColorToN("w+/b"), ColorToN("n/w*"), ColorToN("14/1"), ColorToN("U"), ColorToN("I"), NToColor(31), NToColor(31,.T.), NToColor(240,.T.), NToColor(135,.T.), ColorToN(""), ColorToN("r") )
   P( Complement("abc"), Complement(5), Complement(SToD("20260101")), Complement(.T.), Complement(1.5), Complement(Complement("xyz")) )
   P( InvertAttr( "w/n" ), InvertAttr( 7 ), InvertAttr( 31 ), InvertAttr( "gr+/b*" ), InvertAttr( 200 ) )
   P( ToolVer(), ToolVer( 2 ), NNetwork(), IsAT(), VideoType(), CharPix(), SetFont(), VGAPalette() )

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
