// Bad arguments of Clipper Tools with CSetArgErr(): the results without errors
// and the error objects (codes of cterror.ch, checked against xHarbour).
#include "ct.ch"
PROCEDURE Main()

   LOCAL aTests := { ;
      {|| P( CharEven(5) ) }, ;
      {|| P( CharEven("") ) }, ;
      {|| P( CharOdd("") ) }, ;
      {|| P( AddAscii("AA",1,1,.F.) ) }, ;
      {|| P( AddAscii(5) ) }, ;
      {|| P( CharSort("ba",1,1,1,1,1,7) ) }, ;
      {|| P( CharSort("ba",-1) ) }, ;
      {|| P( CharOr("AA",5) ) }, ;
      {|| P( TokenLower(5) ) }, ;
      {|| P( CharMix("AA","") ) }, ;
      {|| P( CharMix(5,"") ) }, ;
      {|| P( PosIns("AA",5) ) }, ;
      {|| P( WordSwap(5) ) }, ;
      {|| P( AtNum(5,"a") ) }, ;
      {|| P( AtRepl(5,"a","b") ) }, ;
      {|| P( NumToken(5) ) }, ;
      {|| P( CSetRef(5) ) }, ;
      {|| P( CSetAtMupa(5) ) }, ;
      {|| P( WordRepl("ab",5,"a") ) }, ;
      {|| P( WordToChar("abc","a","b") ) }, ;
      {|| P( CharOnly(5,"a") ) }, ;
      {|| P( CharRem("a",5) ) }, ;
      {|| P( PosDiff(5,"a") ) }, ;
      {|| P( PosEqual("a",5) ) }, ;
      {|| P( RemAll(5) ) }, ;
      {|| P( StrSwap("a",5) ) }, ;
      {|| P( ValPos("a",5) ) }, ;
      {|| P( AsciiSum(5) ) }, ;
      {|| P( PadLeft(5,"a") ) }, ;
      {|| P( PadRight("a",-1) ) }, ;
      {|| P( TabExpand(5) ) }, ;
      {|| P( TabPack(5) ) }, ;
      {|| P( Token(5) ) }, ;
      {|| P( AtToken(5) ) }, ;
      {|| P( Floor("a") ) }, ;
      {|| P( Ceiling("a") ) }, ;
      {|| P( Sign("a") ) }, ;
      {|| P( Log10("a") ) }, ;
      {|| P( Fact("a"), Fact(22) ) }, ;
      {|| P( Sin("a") ) }, ;
      {|| P( Atn2("a",1) ) }, ;
      {|| P( Atn2(0,0) ) }, ;
      {|| P( Asin(2) ) }, ;
      {|| P( FV("a",1,1) ) }, ;
      {|| P( PV(1,"a",1) ) }, ;
      {|| P( Payment(1,1,"a") ) }, ;
      {|| P( Periods(1,1,"a") ) }, ;
      {|| P( Rate(1,1,"a") ) }, ;
      {|| P( CharRepl(5,"a","b") ) }, ;
      {|| P( PosRepl(5,"a",1) ) }, ;
      {|| P( PosChar("abc",5,"a") ) }, ;
      {|| P( PosAlpha(5) ) }, ;
      {|| P( PosLower(5) ) }, ;
      {|| P( RangeRem(5,6) ) }, ;
      {|| P( RangeRepl("a","b",5,"c") ) }, ;
      {|| P( JustLeft(5) ) }, ;
      {|| P( NumAt(5,"a") ) }, ;
      {|| P( AfterAtNum("a",5) ) }, ;
      {|| P( BeforAtNum("a",5) ) }, ;
      {|| P( CharSpread(5,3) ) }, ;
      {|| P( Expand(5) ) }, ;
      {|| P( CharSwap(5) ) }, ;
      {|| P( Celsius("a") ) }, ;
      {|| P( BitToC("a") ) }, ;
      {|| P( CToBit(5) ) }, ;
      {|| P( NToC("zz",99) ) }, ;
      {|| P( CToN(5) ) }, ;
      {|| P( NumAnd("a",1) ) }, ;
      {|| P( NumRol(1,"a") ) }, ;
      {|| P( NumMirr("a",1) ) }, ;
      {|| P( SetBit("a",1) ) }, ;
      {|| P( IsBit("a",1) ) }, ;
      {|| P( Mantissa("a"), Exponent("a") ) }, ;
      {|| P( Cot("a"), Sinh("a"), Tanh("a"), DToR("a"), RToD("a") ) }, ;
      {|| P( WordOne(5), WordOnly(5,"a"), WordRem("a",5) ) }, ;
      {|| P( CharRela("a",5), CharRelRep(5) ) } }

   ErrorBlock( {| e | OutStd( e:subsystem, e:subcode, e:operation, iif( e:canDefault, "default", "" ), iif( e:canSubstitute, "substitute", "" ), e:severity, Len( e:args ), "| " ), .F. } )
   AEval( aTests, {| b | CSetArgErr( CT_ARGERR_IGNORE ), Eval( b ), CSetArgErr( CT_ARGERR_ERROR ), Eval( b ) } )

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
