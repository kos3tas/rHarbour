// INI files of Harbour and xHarbour, FParse() and its family.
PROCEDURE Main()
   Harbour()
   XHarbour()
RETURN

PROCEDURE Harbour()
   LOCAL c, h, e := Chr( 10 ), s
   hb_MemoWrit( "inc.ini", "x=inc" + e + "[Inc]" + e + "y=2" )
   c := "; comment" + e + "a = 1" + e + " b=2 # rest" + e + "c: 3" + e + "d=x=y" + e + e + "long = one ||" + e + "   two ||" + Chr( 13 ) + e + "three" + Chr( 13 ) + e + "nokey" + e + ;
                  "[ First ]" + Chr( 13 ) + e + "Key=Value" + e + "key=other" + e + "=empty" + e + "e=" + e + "[]" + e + "z=9" + e + "include" + e + "include inc.ini" + e + "after=1" + e + "[Main]" + e + "q=[w] r" + e + "v=1 ;x" + e + "last= ||"
   Show( hb_iniReadStr( c ) )
   Show( hb_iniReadStr( c, .F. ) )
   Show( hb_iniReadStr( c, .T., "=|:" ) )
   Show( hb_iniReadStr( c, .F., , .F. ) )
   Show( { hb_iniReadStr( "" ), hb_iniReadStr(), hb_iniReadStr( "", , , .F. ), hb_iniNew(), hb_iniNew( .F. ), hb_iniRead( "none" ), hb_iniRead() } )
   hb_MemoWrit( "t.ini", c )
   Show( hb_iniRead( "none" + hb_osPathListSeparator() + "t.ini" + hb_osPathListSeparator() + "inc.ini" ) )
   h := hb_iniRead( "t.ini" )
   Show( Lf( hb_iniWriteStr( h, "; start", "; end" ) ) )
   h[ "MAIN" ][ "n" ] := 5 ; h[ "MAIN" ][ "l" ] := .T. ; h[ "MAIN" ][ "d" ] := hb_SToD( "20240229" ) ; h[ "MAIN" ][ "nil" ] := NIL
   Show( { hb_iniWrite( "o.ini", h ), Lf( hb_MemoRead( "o.ini" ) ) } )
   h := { => } ; h[ "top" ] := 1.5 ; h[ "s" ] := { "k" => "v" }
   Show( { Lf( hb_iniWriteStr( h ) ), Lf( hb_iniWriteStr( h, , , .F. ) ), hb_iniWriteStr( { => } ), hb_iniWriteStr(), hb_iniWrite( "o.ini" ), hb_iniWrite( "no/o.ini", h ), hb_iniWrite( , h ), hb_iniWrite( "o.ini", { => } ) } )
   hb_iniSetComment( "//", "~" )
   Show( hb_iniReadStr( "//x" + e + "a=1 ; #~x" ) )
   hb_iniSetComment( ";", "#" )
RETURN

PROCEDURE XHarbour()
   LOCAL c, h, e := Chr( 10 ), n, a, i
   hb_MemoWrit( "inc.ini", "x=inc" + e + "[Inc]" + e + "y=2" )
   c := "; comment" + e + "a = 1" + e + " b=2 # rest" + e + "c: 3" + e + "d=x=y" + e + e + "long = one ||" + e + "   two ||" + Chr( 13 ) + e + "three" + Chr( 13 ) + e + "nokey" + e + ;
                  "[ First ]" + Chr( 13 ) + e + "Key=Value" + e + "key=other" + e + "e=" + e + "[]" + e + "z=9" + e + "include inc.ini" + e + "after=1" + e + "[Main]" + e + "q=[w] r" + e + "v=1 ;x" + e + "last= ||"
   hb_MemoWrit( "t.ini", c )
   Show( HB_ReadIni( "t.ini" ) )
   Show( HB_ReadIni( "none;t.ini", .F. ) )
   Show( HB_ReadIni( "t.ini", .T., "=" ) )
   Show( HB_ReadIni( "t.ini", .F., , .F. ) )
   Show( HB_ReadIni( "none" ) )
   h := HB_ReadIni( "t.ini" )
   h[ "MAIN" ][ "n" ] := 5 ; h[ "MAIN" ][ "l" ] := .T. ; h[ "MAIN" ][ "dt" ] := SToD( "20240229" ) ; h[ "MAIN" ][ "nil" ] := NIL
   Show( { HB_WriteIni( "o.ini", h, "; b", "; e" ), Lf( hb_MemoRead( "o.ini" ) ) } )
   h := { => } ; h[ "top" ] := 1.5 ; h[ "s" ] := { "k" => "v" }
   Show( { HB_WriteIni( "o.ini", h, , , .F. ), Lf( hb_MemoRead( "o.ini" ) ) } )
   hb_MemoWrit( "p.txt", 'a,"b,c",,d' + Chr( 13 ) + e + e + ',,x y,' + e + '"q" ,r,ab"cd"e,"",z' + e + 'last one' )
   Show( FParse( "p.txt" ) )
   Show( FParse( "p.txt", " " ) )
   Show( FParse( "none" ) )
   Show( FParse() )
   Show( FParseEx( "p.txt" ) )
   Show( FParseEx( "p.txt", " " ) )
   FOR EACH c IN { "", "a", ",", ",,", "a,b", '"a","b"', '"a""b",c', 'ab""c', "a;b", 'x"', '1,"2" ,3 , "4"' }
      Show( { FParseLine( c, , @n ), n, FParseLine( c, ";", @n ), n } )
   NEXT
   Show( { FWordCount( "p.txt" ), FLineCount( "p.txt" ), FCharCount( "p.txt" ), FWordCount( "none" ), FLineCount(), FCharCount( "" ) } )
   n := FOpen( "p.txt" )
   FOR i := 1 TO 4 ; Show( { HB_FReadLine( n, @c, Chr( 10 ), 10 ), c, FSeek( n, 0, 1 ) } ) ; NEXT
   Show( { HB_FReadLine( n, @c, { "one", "t " } ), c, FSeek( n, 0, 1 ) } )
   Show( { HB_FReadLine( n, @c ), c, HB_FReadLine( n, @c ), c, FSeek( n, 0, 1 ) } )
   FSeek( n, 0 )
   Show( { HB_FReadLine( n, @c ), c, HB_FReadLine( n, @c, "zz" ), c } )
   FClose( n )
   Err( {|| HB_FReadLine( "x", @c ) } )
   Err( {|| HB_FReadLine( 1, "x" ) } )
   Err( {|| HB_FReadLine( 1, @c, {} ) } )
RETURN

/* The text with Chr( 10 ) as the end of a line. */
FUNCTION Lf( cText ) ; RETURN StrTran( cText, hb_eol(), Chr( 10 ) )

#include "include/show.inc"
