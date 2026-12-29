// Regular expressions as xHarbour runs them.
PROCEDURE Main()
   LOCAL a, c, re, n, m
   re := hb_regexComp( "(\w+)@(\w+)\.(cz|com)" )
   Show( { hb_IsRegexString( re ), hb_IsRegexString( "abc" ), ValType( re ) } )
   Show( hb_regex( re, "mail: joe@stock.cz, eva@web.com" ) )
   Show( hb_regexAtX( re, "mail: joe@stock.cz, eva@web.com" ) )
   Show( hb_regexAll( re, "mail: joe@stock.cz, eva@web.com" ) )
   Show( hb_regexAll( re, "mail: joe@stock.cz, eva@web.com",,,1 ) )
   Show( hb_regexAll( re, "mail: joe@stock.cz, eva@web.com",,,, 2 ) )
   Show( hb_regexAll( re, "mail: joe@stock.cz, eva@web.com",,,, 1, .F. ) )
   Show( hb_regexAll( re, "mail: joe@stock.cz, eva@web.com",,,, , .F. ) )
   Show( hb_regexSplit( "[,;] *", "a, b;c,,d" ) )
   Show( hb_regexSplit( "[,;] *", "a, b;c,,d",,,1 ) )
   Show( hb_regexSplit( "[,;] *", "a, b;c,,d",,,2 ) )
   Show( hb_regexSplit( "[,;] *", "a, b;c,,d",,,3 ) )
   Show( hb_regexSplit( "[,;] *", "a," ) )
   Show( hb_regexSplit( ",", "none" ) )
   Show( hb_regexSplit( ",", "" ) )
   Show( hb_regex( "zz", "abc" ) )
   Show( hb_regex( "ABC", "xabc", .F. ) )
   Show( hb_regex( "ABC", "xabc", .T. ) )
   Show( hb_regex( "^b$", "a" + Chr(10) + "b",, .T. ) )
   Show( hb_regex( "^b$", "a" + Chr(10) + "b" ) )
   Show( hb_regex( "(a)|(b)", "b" ) )
   Show( hb_regex( "(b)|(a)|(c)", "b" ) )
   Show( { hb_regexMatch( "b+", "abb" ), hb_regexMatch( "b+", "abb", .T. ), hb_regexMatch( "B+", "abb" ), hb_regexMatch( "B+", "abb", .F. ), hb_regexMatch( "ab+", "abb", .T. ) } )
   Show( { ("abc" HAS "b"), ("abc" LIKE "b"), ("abc" LIKE "a.c"), (.NOT. "abc" HAS "x"), ("x" + "abc" HAS "xa" .AND. .T.) } )
   n := 0 ; m := 0
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := 4 ; m := 0
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := 1 ; m := 3
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := 5 ; m := -1
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := -3 ; m := 0
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := 9 ; m := 0
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := 3 ; m := 20
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   n := 0 ; m := 20
   Show( { hb_AtX( "b+", "abbcbbb", , @n, @m ), n, m } )
   Show( { hb_AtX( "B+", "abbcbbb", .F. ), hb_AtX( "B+", "abbcbbb" ) } )
   Show( { hb_regexReplace( "[0-9]+", "a1b22c333", "#" ), hb_regexReplace( "([0-9]+)", "a1b22c333", "#" ), hb_regexReplace( "[0-9]+", "a1b22c333", "#",,,2 ) } )
   Show( { hb_regexReplace( "[A-Z]+", "a1b22c333", "", .F. ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".\d","QQ" ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".\d","Q$&Q" ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".(\d)","Q$1" ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".\d","$$0" ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".(\d)","Q$3" ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".\d","Q$Q$$" ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz",".(\d)","$12", , 1 ), "[" + hb_regexStrTran( "abc", "b", "x",, 0 ) + "]", hb_regexStrTran( "abc", "b", "x",, -1 ) } )
   Show( { hb_regexStrTran( "xxxA1yyyB2zzz","[Y]","",,, .F. ) } )
   Show( { Wild2RegEx( "a*.t?t" ), Wild2RegEx( "*.txt", .T. ) } )
   Show( { WildMatch( "a*c", "abcd" ), WildMatch( "a*c", "abcd", .T. ), WildMatch( "", "x" ), WildMatch( "?b", "ab", .T. ), hb_FileMatch( "test.prg", "*.prg" ) } )
   Err( {|| hb_regex( "(", "x" ) } )
   Err( {|| hb_regex( "", "x" ) } )
   Err( {|| hb_regex( 5, "x" ) } )
   Err( {|| hb_regexComp( 5 ) } )
   Err( {|| hb_regexComp( "(" ) } )
   Err( {|| "a" HAS "(" } )
RETURN

#include "include/show.inc"
