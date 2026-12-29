// hb_key*(), ciphers and hb_MLEval(); the output is that of Harbour 3.2.
#include "inkey.ch"
PROCEDURE Main()
   LOCAL nBase, nMod, nKey, c, i, k, t, cLine, nR, nC, aW, cKey, x
   FOR EACH nBase IN { 0x41000000, 0x42000000, 0x43000000, 0x44000000, 0x45000000, 0x46000000 }
      FOR nMod := 0 TO 15
         c := ""
         FOR nKey := 0 TO 130
            k := nBase + nMod * 65536 + nKey
            c += hb_ntos( hb_keyStd( k ) ) + "," + hb_ntos( hb_keyMod( k ) ) + "," + hb_ntos( hb_keyVal( k ) ) + "," + hb_ntos( hb_keyExt( k ) ) + "," + hb_StrToHex( hb_keyChar( k ) ) + ";"
         NEXT
         ? hb_numToHex( nBase ), nMod, hb_md5( c )
      NEXT
   NEXT
   ? hb_keyStd( 65 ), hb_keyStd( 1002 ), hb_keyVal( 65 ), hb_keyCode( "A" ), hb_keyCode( "" ), hb_keyCode( 5 ), hb_keyChar( 65 ), hb_keyChar( 13 ) == "", hb_keyStd()
   // ciphers
   k := ""
   FOR i := 0 TO 140 STEP 9
      t := Replicate( "Ab1 ", 40 )
      t := Left( t, i )
      ? i, hb_SHA224( t ), Left( hb_HMAC_SHA224( t, "key" ), 8 )
   NEXT
   ? hb_HMAC_SHA224( "text", Replicate( "k", 100 ) )
   ? hb_md5( hb_blowfishKey( "phrase" ) ), Len( hb_blowfishKey( "phrase" ) ), hb_blowfishKey( "" )
   cKey := hb_blowfishKey( "phrase" )
   FOR i := 0 TO 20
      t := Left( "Some text for the test", i )
      ? hb_StrToHex( hb_blowfishEncrypt( cKey, t ) ), hb_StrToHex( hb_blowfishEncrypt( cKey, t, .T. ) )
      ? hb_StrToHex( hb_blowfishEncrypt_CFB( cKey, t ) ), hb_StrToHex( hb_blowfishEncrypt_CFB( cKey, t, "salt" ) ), ;
        hb_StrToHex( hb_MD5Encrypt( t, "abc" ) )
      ? hb_blowfishDecrypt( cKey, hb_blowfishEncrypt( cKey, t ) ) == t, hb_blowfishDecrypt_CFB( cKey, hb_blowfishEncrypt_CFB( cKey, t, "s" ), "s" ) == t, hb_MD5Decrypt( hb_MD5Encrypt( t, "abc" ), "abc" ) == t
   NEXT
   ? hb_blowfishDecrypt( cKey, "12345678" ), hb_blowfishDecrypt( cKey, "123" ), hb_blowfishDecrypt( "x", "12345678" ), hb_blowfishEncrypt( cKey ), hb_MD5Encrypt( "a", "" )
   // MLEval
   FOR EACH t IN { "", "a", "First line" + Chr( 13 ) + Chr( 10 ) + "second  line is longer than the first", "words" + Chr( 9 ) + "tab", "ended" + Chr( 10 ), "abcdefghijklmnopqrstuvwxyz", "x " + Chr( 141 ) + Chr( 10 ) + "soft end", "a b c d e f g h i j k l m   n o p     q" }
      FOR EACH aW IN { { 10 }, { 10, 4, .F. }, { 5, 8 }, { 79 }, { , 3 }, { 1 }, { 0 }, { 12, 0 } }
         FOR EACH x IN { , 5, 40 }
            cLine := ""
            nR := nC := NIL
            k := hb_MLEval( t, {| c, l | cLine += "[" + StrTran( c, Chr( 9 ), "~" ) + iif( l, "+", "]" ) }, aW[ 1 ], iif( Len( aW ) > 1, aW[ 2 ], NIL ), iif( Len( aW ) > 2, aW[ 3 ], NIL ), x, @nR, @nC )
            ? k, nR, nC, cLine
         NEXT
      NEXT
   NEXT
   RETURN
