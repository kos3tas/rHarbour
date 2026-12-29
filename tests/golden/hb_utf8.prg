// Functions of UTF-8, bytes and characters of the code page.
PROCEDURE Main()
   LOCAL c, d, i, j, t := "Příliš žluťoučký €😀", b := "aé" + Chr( 0xE2 ) + Chr( 0x82 ) + "x" + Chr( 0x80 ) + Chr( 0xC0 ) + Chr( 0x80 ) + "b" + Chr( 0xF0 )
   FOR EACH c IN { t, b, "", "abc", Chr( 0xE1 ), "č" }
      Show( hb_StrIsUTF8( c ) )
      Show( hb_UTF8Len( c ) )
      Show( hb_UTF8Asc( c ) )
      FOR i := -3 TO 12 STEP 3
         Show( { hb_UTF8Left( c, i ), hb_UTF8Right( c, i ), hb_UTF8SubStr( c, i ), hb_UTF8Peek( c, i ) } )
         FOR j := -1 TO 8 STEP 3
            Show( { hb_UTF8SubStr( c, i, j ), hb_BSubStr( c, i, j ), hb_USubStr( c, i, j ), hb_BStuff( c, i, j, "XY" ), hb_UTF8Stuff( c, i, j, "ŽŽ" ) } )
            Show( { hb_UTF8At( "č", c, i, j ), hb_UTF8RAt( "l", c, i, j ), hb_BAt( "b", c, i, j ), hb_BRAt( "l", c, i, j ), hb_UAt( "b", c, i, j ) } )
         NEXT
         d := c
         Show( { hb_UTF8Poke( @d, i, 0x20AC ), d, hb_BPoke( @d, i, 321 ), d } )
         Show( { hb_BLeft( c, i ), hb_BRight( c, i ), hb_ULeft( c, i ), hb_URight( c, i ), hb_BPeek( c, i ) } )
      NEXT
      Show( { hb_UTF8SubStr( c ), hb_BLen( c ), hb_BCode( c ), hb_UTF8At( "l", c ), hb_UTF8RAt( "l", c ), hb_UTF8At( "", c ), hb_BAt( "", c ), hb_BRAt( "", c ), hb_UTF8StrTran( c, "l", "€" ), hb_UTF8At( "ž", c ) } )
   NEXT
   Show( { hb_UTF8Chr( 65 ), hb_UTF8Chr( 0x17E ), hb_UTF8Chr( 0x20AC ), hb_UTF8Chr( 0x1F600 ), hb_UTF8Chr( 0 ), hb_BChar( 300 ), hb_BCode( "" ) } )
   Show( { hb_BPadL( "ab", 5 ), hb_BPadR( 12, 5, "*" ), hb_UPadC( "ab", 5, "-" ), hb_BPadL( "abcdef", 3 ) } )
   hb_cdpSelect( "CS852C" )
   Show( { hb_UChar( 0x17E ), hb_UCode( Chr( 167 ) ), hb_UPeek( "a" + Chr( 167 ), 2 ), hb_UPeek( "a", 5 ), hb_ULen( Chr( 167 ) + "a" ), hb_UChar( 0x20AC ), hb_UPoke( "abc", 2, 0x17E ) } )
   Show( { hb_cdpIsUTF8(), hb_cdpIsUTF8( "UTF8" ), hb_cdpCharMax(), hb_cdpCharMax( "UTF8" ), hb_cdpIsCharIdx() } )
   Err( {|| hb_UTF8Chr( "a" ) } )
   Err( {|| hb_UTF8Asc( 1 ) } )
   Err( {|| hb_UTF8At( 1, "a" ) } )
   Err( {|| hb_UTF8SubStr( "a", "b" ) } )
   Err( {|| hb_UTF8Left( "a", "b" ) } )
   Err( {|| hb_UTF8Right( 1, 1 ) } )
   Err( {|| hb_UTF8Peek( 1, 1 ) } )
   Err( {|| hb_UTF8Poke( 1, 1, 1 ) } )
   Err( {|| hb_UTF8Stuff( 1, 1, 1, 1 ) } )
   Err( {|| hb_UTF8Len( 1 ) } )
   Err( {|| hb_BSubStr( 1, 1 ) } )
   Err( {|| hb_BLeft( 1, 1 ) } )
   Err( {|| hb_BAt( 1, 1 ) } )
   Err( {|| hb_BLen( 1 ) } )
   Err( {|| hb_BPoke( 1, 1, 1 ) } )
RETURN

#include "include/show.inc"
