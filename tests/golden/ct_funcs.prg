// CT functions of strings, numbers, dates, bits and tokens (L3).
PROCEDURE Main()
   LOCAL d := SToD( "20240215" ), c, cPre, cPost, cEnv, i

   SET DATE FORMAT TO "dd.mm.yyyy"
   SET CENTURY ON

   ? "Center:", "[" + Center( "  ab  ", 10 ) + "]", "[" + Center( "ab", 9, "*" ) + "]", ;
     "[" + Center( "ab", 8, , .T. ) + "]", "[" + Center( "abcdef", 3 ) + "]"

   ? "Dates:", BoM( d ), EoM( d ), BoQ( d ), EoQ( d ), BoY( d ), EoY( d )
   ? EoM( SToD( "20231231" ) ), EoQ( SToD( "20231115" ) ), BoM( CToD( "" ) ), EoM( "x" )
   ? "WoM:", WoM( d ), WoM( SToD( "20240101" ) ), WoM( SToD( "20240331" ) )
   ? "Dmy:", Dmy( d ), Dmy( SToD( "20241109" ), .T. ), Mdy( d )
   SET CENTURY OFF
   ? Dmy( d ), Mdy( SToD( "20241109" ) )
   SET CENTURY ON
   ? "AddMonth:", AddMonth( SToD( "20240131" ), 1 ), AddMonth( SToD( "20240331" ), -13 ), ;
     AddMonth( SToD( "20231130" ), 3 ), AddMonth( SToD( "20240229" ), 12 )
   ? "Doy:", Doy( d ), Doy( SToD( "20241231" ) ), IsLeap( d ), IsLeap( SToD( "21000101" ) )
   ? "Days:", DaysToMonth( 3 ), DaysToMonth( 3, .T. ), DaysToMonth( 13 ), DaysInMonth( 2 ), ;
     DaysInMonth( 2, .T. ), DaysInMonth( 4 ), DaysInMonth( 0 )
   ? "Quarter:", Quarter( d ), Quarter( SToD( "20241001" ) ), Quarter( CToD( "" ) )
   ? "LastDayOM:", LastDayOM( d ), LastDayOM( SToD( "20230201" ) ), LastDayOM( 2 ), ;
     LastDayOM( 11 ), LastDayOM( 13 ), LastDayOM( "x" )
   ? "Names:", NToCDoW( 1 ), NToCDoW( 7 ), NToCMonth( 12 ), ;
     CToDoW( T( "mon" ) ), CToDoW( T( "FRIDAY" ) ), CToDoW( T( "xy" ) ), ;
     CToMonth( T( "dec" ) ), CToMonth( T( "" ) )
   ? "Week:", Week( d ), Week( SToD( "20240101" ) ), Week( SToD( "20241230" ) ), ;
     Week( SToD( "20210103" ) ), Week( d, .T. ), Week( CToD( "" ) )
   SET DATE FORMAT TO "mm/dd/yyyy"
   ? Week( SToD( "20210103" ) ), Week( SToD( "20240106" ) )
   SET DATE FORMAT TO "dd.mm.yyyy"
   ? "TimeValid:", TimeValid( "12" ), TimeValid( "23:59" ), TimeValid( "24:00" ), ;
     TimeValid( "12:30:45" ), TimeValid( "12:60:00" ), TimeValid( "12:30:45:99" ), ;
     TimeValid( "12:30:45:999" ), TimeValid( "1:30" ), TimeValid( 12 )
   ? "TimeToSec:", TimeToSec( "01" ), TimeToSec( "01:02" ), TimeToSec( "01:02:03" ), ;
     TimeToSec( "01:02:03:45" ), TimeToSec( "01:02:03:456" ), TimeToSec( "25:00" )
   ? "SecToTime:", SecToTime( 3723 ), SecToTime( 3723.5, .T. ), SecToTime( 90000 ), ;
     SecToTime( 3723.25, , .T. )

   ? "CharOnly:", CharOnly( "0123456789", "a1b2c3" ), CharRem( " ", " a b c " ), ;
     "[" + CharOnly( "", "abc" ) + "]", CharRem( "", "abc" ), WordOnly( "ab", "abxabyab" ), ;
     WordRem( "ab", "abxaby1" ), WordOnly( "bx", "abxb" )
   ? "CharMirr:", CharMirr( "abc  " ), "[" + CharMirr( "abc  ", .T. ) + "]", CharMix( "abc", "12" ), ;
     CharMix( "abc" ), CharMix( "abc", "" )
   ? "CharRepl:", CharRepl( "abc", "aabbcc", "bcd" ), CharRepl( "abc", "aabbcc", "bcd", .T. ), ;
     CharRepl( "ab", "abc", "x" )
   ? "AtRepl:", AtRepl( "ab", "abcabcab", "X" ), AtRepl( "ab", "abcabcab", "X", 2 ), ;
     AtRepl( "ab", "abcabcab", "X", 2, .T. ), AtRepl( "ab", "abcabcab", "X", 0, .T. ), ;
     AtRepl( "ab", "abcabcab", "XYZ", , , 1 ), AtRepl( "aa", "aaaa", "b" ), AtRepl( "x", "abc", "y" )
   CSetAtMuPa( .T. )
   ? AtRepl( "aa", "aaaa", "b" ), AtRepl( "aa", "aaaaa", "aab" )
   CSetAtMuPa( .F. )
   SetAtLike( 1, "?" )
   ? AtRepl( "a?c", "abcaxcadc", "#" ), AtRepl( "c?", "abcd", "#" )
   SetAtLike( 0 )
   ? "Count:", CountLeft( "   abc" ), CountRight( "abc**", "*" ), CountLeft( "xxab", 120 ), CountLeft( "" )
   ? "Pos:", PosDel( "abcdef", 2, 3 ), PosDel( "abcdef" ), "[" + PosDel( "ab", 1, 5 ) + "]", ;
     PosIns( "abcdef", "XY", 3 ), PosIns( "abc", "X" ), PosIns( "abc", "X", 4 ), PosIns( "abc", "X", 9 )
   ? PosRepl( "abcdef", "XY", 3 ), PosRepl( "abcdef", "XY" ), PosRepl( "ab", "XYZ" ), PosRepl( "abc", "XY", 3 )
   ? "AscPos:", AscPos( "abc" ), AscPos( "abc", 1 ), AscPos( "abc", 9 ), ValPos( "a7" ), ValPos( "a7", 1 )

   ? "Token:", Token( "one two three" ), Token( "one two three", , 2 ), Token( "a,b,,c", ",", 3 ), ;
     Token( "a,b,,c", ",", 3, 1 ), "[" + Token( "a b ", , 3 ) + "]"
   c := Token( "x;y.z", ";.", 2, , @cPre, @cPost )
   ? c, cPre, cPost, TokenSep(), TokenSep( .T. )
   ? "NumToken:", NumToken( "one two three" ), NumToken( "a,,b", "," ), NumToken( "a,,b", ",", 1 ), ;
     NumToken( "" ), NumToken( "  a  " ), NumToken( "a b," )
   ? "AtToken:", AtToken( "one two three" ), AtToken( "one two three", , 2 ), AtToken( "a b", , 5 )
   ? "TokenUpper:", TokenUpper( "hello big world" ), TokenLower( "HELLO BIG-WORLD" ), ;
     TokenUpper( "a,b", "," )
   TokenInit( "alpha beta  gamma" )
   ? "TokenInit:", TokenNum(), TokenEnd()
   DO WHILE ! TokenEnd()
      ?? " [" + TokenNext( "alpha beta  gamma" ) + "]", TokenAt(), TokenAt( .T. )
   ENDDO
   ? TokenNext( "alpha beta  gamma", 2 ), TokenEnd(), TokenInit(), TokenEnd(), ;
     TokenNext( "alpha beta  gamma" )
   TokenInit( "a-b", "-", , @cEnv )
   ? TokenNum( @cEnv ), TokenNext( "a-b", , @cEnv ), TokenNext( "a-b", , @cEnv ), TokenEnd( @cEnv )
   ? TokenExit(), TokenExit()

   ? "NToC:", NToC( 255 ), NToC( 255, 16 ), NToC( 255, 2, 10, "0" ), NToC( 255, 16, 1 ), ;
     NToC( -1, 16 ), NToC( "FF", 2 ), NToC( 0 ), "[" + NToC( 10, 37 ) + "]", NToC( 5, 10, 4 )
   ? "CToN:", CToN( "255" ), CToN( "FF", 16 ), CToN( "ff", 16 ), CToN( "FFFF", 16, .T. ), ;
     CToN( "101", 2 ), CToN( "12X3" ), CToN( "z", 36 ), CToN( 5 )
   ? "Floor:", Floor( 2.7 ), Floor( -2.2 ), Ceiling( 2.1 ), Ceiling( -2.7 ), Ceiling( 3 ), ;
     Sign( -5 ), Sign( 0 ), Sign( 0.1 ), Fact( 5 ), Fact( 30 ), Log10( 1000 )
   ? "Trig:", Pi(), Sin( 0 ), Cos( 0 ), Tan( 0 ), Atan( 1 ), RToD( Pi() ), DToR( 180 )
   ? "Bits:", IsBit( 5, 1 ), IsBit( 5, 2 ), IsBit( 5 ), IsBit( "F0", 5 ), IsBit( 5, "x" ), ;
     SetBit( 0, 1, 3 ), SetBit( "10", 1 ), SetBit( 1, 33 ), ClearBit( 7, 2 ), ClearBit( "FF", 1, 8 )
   ? NumAnd( 12, 10 ), NumOr( 12, 3 ), NumXor( 12, 10 ), NumAnd( 12, 3 ), NumAnd( 1 ), ;
     NumNot( 0 ), NumNot( 255 ), NumAnd( "FF", "0F", 6 )
   c := Crypt( "Hello", "key" )
   ? "Crypt:", Len( c ), Crypt( c, "key" ), "[" + Crypt( "abc", "k" ) + "]"
   FOR i := 1 TO Len( c )
      ?? " " + Str( Asc( c[ i ] ), 3 )
   NEXT
   ? "Color:", NToColor( 31 ), NToColor( 31, .T. ), NToColor( 7, .T. ), NToColor( 240, .T. ), ;
     "[" + NToColor( 300 ) + "]", ColorToN( "W+/B" ), ColorToN( "GR*/N" ), ColorToN( "15/1" ), ;
     ColorToN( "N/W,W/N" ), ColorToN( 5 )
   ? "Random:", Random() >= 0 .AND. Random() <= 65535, Random( .F. ) >= -32768, ;
     hb_RandomInt( 5, 5 ), hb_Random( 2, 2 )
   RETURN

// A string in memory of its own: xHarbour changes the argument of
// CToDoW() and CToMonth() to upper case.
STATIC FUNCTION T( c )
   RETURN RTrim( c + " " )
