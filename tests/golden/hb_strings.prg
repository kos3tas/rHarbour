// String functions of Harbour and xHarbour.
PROCEDURE Main()
   LOCAL c, n, a, l
   FOR EACH a IN { { "abcdef", "XY" }, { "abc", 5 }, { "abc", "" }, { "", "x" } }
      c := hb_StrXor( a[ 1 ], a[ 2 ] )
      Show( { hb_StrToHex( c ), hb_StrXor( c, a[ 2 ] ) == a[ 1 ] } )
   NEXT
   Err( {|| hb_StrXor( 1, "a" ) } )
   Err( {|| hb_StrXor( "a" ) } )
   Show( { hb_StrReplace( "abcabc", "ab", "XY" ), hb_StrReplace( "abcabc", "abc", "X" ), hb_StrReplace( "abcabc", { "ab", "c" }, { "1", "22" } ), hb_StrReplace( "abcabc", { "ab" => "zz", "c" => "" } ), hb_StrReplace( "abc", "b" ), hb_StrReplace( "abc", { "a", "ab" }, "12" ), hb_StrReplace( "abc", "ab", { "11", "22" } ), hb_StrReplace( "", "ab", "x" ), hb_StrReplace( "abc", "", "x" ), hb_StrReplace( "a1c", { 1, "" , "c" }, { "x", "y", 5 } ) } )
   Err( {|| hb_StrReplace( 1, "a", "b" ) } )
   Err( {|| hb_StrReplace( "a", 5 ) } )
   Err( {|| hb_StrReplace( "a" ) } )
   Show( { hb_StrShrink( "abc" ), hb_StrShrink( "abc", 2 ), hb_StrShrink( "abc", 5 ), hb_StrShrink( "abc", 0 ), hb_StrShrink( "abc", -1 ), hb_StrShrink( 5 ) } )
   c := "taj" + Chr( 65 + Len( "abc" ) ) ; l := hb_StrClear( @c )
   Show( { l, hb_StrToHex( c ), hb_StrClear( "x" ) } )
   FOR EACH a IN { { "%s-%s", "a", "b" }, { "%2$s %1$s", "a", "b" }, { "%5s|%-5s|", "ab", "cd" }, { "%.2s|%5.1s", "abc", "def" }, { "%d %5d %-5d| %05d %+d % d", 1, 2, 3, 4, 5, 6 }, ;
         { "%d %d %05d", -1, 2.7, -42 }, { "%x %X %08x", 255, 255, 4096 }, { "%f %.2f %8.3f %-8.1f| %08.2f", 1.5, 2.345, 3.14159, 2, -1.5 }, { "%c%c%3c|%-3c|", 65, 66, 67, 68 }, { "100%% %z %", 1 }, { "%s %d" }, { "%s", 5 }, { "%d", "a" }, { "%f", 3 }, { "%+f % f", 1.25, 1.25 }, { "%.3d|%6.3d", 5, 6 }, { "%d %d", .T., .F. }, { "%1$s%1$s %s", "x", "y" }, { "%x", -1 }, { "%.0f %.1f", 2.5, 0.25 } }
      Show( hb_ExecFromArray( "hb_StrFormat", a ) )
   NEXT
   Err( {|| hb_StrFormat( 5 ) } )
   Show( { hb_StrDecodEscape( "a\n\t\\\q\x41\101\0z" ), hb_StrDecodEscape( "x\" ), hb_StrDecodEscape( "" ) } )
   Err( {|| hb_StrDecodEscape( 1 ) } )
   FOR EACH c IN { '"abc"', '"a" "b\n"', 'abc', '"abc', '', ' "a"  ', '"a" b', '"a\"b"' }
      l := NIL
      Show( { hb_StrCDecode( c ), hb_StrCDecode( c, @l ), l } )
      l := .T.
      Show( { hb_StrCDecode( c, @l ), l, hb_StrCDecode( c, .T. ) } )
   NEXT
   Show( { hb_AtI( "B", "abcabc" ), hb_AtI( "B", "abcabc", 3 ), hb_AtI( "b", "aBc", 1, 1 ), hb_AtI( "", "abc" ), hb_AtI( "x", "abc" ), hb_AtI( "b", "abcabc", 3, 5 ), hb_AtI( "b", "abc", 0 ), hb_AtI( "b", "abc", 9 ), hb_AtI( "b", "abc", -1, -1 ) } )
   Err( {|| hb_AtI( 1, "a" ) } )
   Show( { hb_RAt( "b", "abcabc" ), hb_RAt( "b", "abcabc", 1, 4 ), hb_RAt( "b", "abcabc", 6 ), hb_RAt( "", "abc" ), hb_RAt( "bc", "abcabc", 2, 5 ), hb_RAt( "abc", "abc" ), hb_RAt( 1, 2 ) } )
   FOR EACH c IN { "12", " 12", "12.50", "  -3.1", "abc", "", "1e5", "0012.3400", "-", "12345678901234567890", "5abc" }
      Show( { hb_Val( c ), Str( hb_Val( c ) ), Str( hb_Val( c, 3 ) ), Str( hb_Val( c, 10 ) ) } )
   NEXT
   Err( {|| hb_Val( 5 ) } )
   FOR EACH n IN { 0, 1, -1, 1.5, -2.50, 0.1, 1/3, 2/3, 10 ^ 10, 10 ^ 20, 123456789.123456, 0.00001, 100, 99.99, -0.004, 5.0 }
      Show( { hb_ntoc( n ), hb_ntoc( n, 2 ), hb_ntoc( n, 0 ) } )
   NEXT
   Show( { hb_ntoc( "a" ), hb_ntoc() } )
   Show( { hb_asciiUpper( "aZ9" + Chr( 160 ) ), hb_asciiLower( "aZ9" ), hb_asciiIsAlpha( "a1" ), hb_asciiIsAlpha( "1" ), hb_asciiIsDigit( "1" ), hb_asciiIsUpper( "A" ), hb_asciiIsLower( "A" ), hb_asciiIsLower( "" ), hb_asciiIsDigit( 5 ) } )
   Err( {|| hb_asciiUpper( 5 ) } )
   Err( {|| hb_asciiLower() } )
   Show( { hb_ByteSwapI( 1 ), hb_ByteSwapI( 0x80 ), hb_ByteSwapW( 0x80 ), hb_ByteSwapL( 0x80 ), hb_ByteSwapU( 0x80 ), hb_ByteSwapLL( 1 ), hb_ByteSwapL( 0x12345678 ) } )
   Err( {|| hb_ByteSwapL( "a" ) } )
   Show( { AtI( "B", "abcabc" ), AtI( "B", "abcabc", 3 ), AtI( "b", "aBc", 1, 1 ), AtI( "", "abc" ), AtI( "x", "abc" ), AtI( "b", "abcabc", 3, 5 ), AtI( "b", "abc", 0 ), AtI( "b", "abc", 9 ), AtI( "b", "abcabc", -3 ), AtI( "b", "abcabc", 1, -3 ), AtI( "b", "abc", -9 ) } )
   Err( {|| AtI( 1, "a" ) } )
   Show( { IsNull( "" ), IsNull( " " ), IsNull( 5 ), IsNull(), IsNull( NIL ) } )
   FOR EACH c IN { "", " ", "a", "Z", "5", ".", Chr( 0 ), Chr( 9 ), Chr( 127 ), Chr( 200 ), "~", 65 }
      Show( { IsAscii( c ), IsCntrl( c ), IsGraph( c ), IsPrint( c ), IsPunct( c ), IsXDigit( c ) } )
   NEXT
   Show( { StrToHex( "aZ" + Chr( 200 ) ), StrToHex( "abc", "-" ), StrToHex( "" ), HexToStr( "61625A" ), HexToStr( "61 62-5a" ), HexToStr( "616" ), HexToStr( "" ) } )
   Err( {|| StrToHex( 5 ) } )
   Err( {|| HexToStr() } )
RETURN

#include "include/show.inc"
