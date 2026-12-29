// rharbour-test: args --gt dump
// FieldNum(), DbfSize(), SaveSetKey(), Enhanced(), ScreenMark()... of Clipper Tools;
// the output is that of xHarbour (GTCGI).
#include "inkey.ch"
STATIC nCount := 0
PROCEDURE Main()
   LOCAL aKeys, x
   Default( @x, 5 ); OutStd( x )
   dbCreate( "cti", { { "NAME", "C", 10, 0 }, { "PRICE", "N", 8, 2 } } )
   USE cti
   APPEND BLANK
   APPEND BLANK
   OutStd( FieldNum( "price" ), FieldNum( "none" ), FieldSize( 1 ), FieldSize( "PRICE" ), FieldDeci( 2 ), FieldDeci( 9 ), DbfSize(), Chr( 10 ) )
   USE
   OutStd( FieldNum( "price" ), FieldSize( 1 ), DbfSize(), Chr( 10 ) )
   FErase( "cti.dbf" )
   SetKey( K_F2, {|| nCount++ } )
   aKeys := SaveSetKey()
   SetKey( K_F2, NIL )
   OutStd( ValType( SetKey( K_F2 ) ) )
   RestSetKey( aKeys )
   OutStd( ValType( SetKey( K_F2 ) ), Chr( 10 ) )
   SetColor( "W/N,N/W,,,GR/B" )
   CLS
   Enhanced(); @ 0, 0 SAY "e"; Unselected(); @ 0, 1 SAY "u"; Standard(); @ 0, 2 SAY "s"
   OutStd( ScreenAttr( 0, 0 ), ScreenAttr( 0, 1 ), ScreenAttr( 0, 2 ), Chr( 10 ) )
   CLS
   @ 3, 3 SAY "xx abc yy abc"
   OutStd( ScreenMark( "abc", "R/W", .F., .F. ), ScreenAttr( 3, 6 ), ScreenAttr( 3, 13 ), ScreenAttr( 3, 3 ), Chr( 10 ) )
   OutStd( ScreenMark( "abc", "B/W", .F., .T. ), ScreenAttr( 3, 6 ), ScreenAttr( 3, 13 ), ScreenAttr( 3, 3 ), Chr( 10 ) )
   OutStd( ScreenMark( "ABC", "G/W", .T., .T. ), ScreenAttr( 3, 6 ), ScreenAttr( 3, 13 ), Chr( 10 ) )
   OutStd( ScreenMark( "ABC", "G/W", .F., .T. ), ScreenAttr( 3, 6 ), ScreenAttr( 3, 13 ), Chr( 10 ) )
RETURN
