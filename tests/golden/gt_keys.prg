// The keyboard according to xHarbour (inkey.c, hbgtcore.c, accept.c): KEYBOARD,
// Inkey(), NextKey(), LastKey(), ACCEPT and INPUT without a screen.
#include "inkey.ch"

PROCEDURE Main()
   LOCAL c, n

   KEYBOARD "ab;"
   ? NextKey(), Inkey(), Inkey( 0 ), Inkey( 1 ), LastKey()
   KEYBOARD "x"
   KEYBOARD "y"
   ? Inkey()
   __Keyboard( "1", .T. )
   __Keyboard( "2", .T. )
   ? Inkey(), Inkey()
   __Keyboard( { "pq", K_F1, 0 } )
   ? Inkey(), Inkey(), Inkey()
   __Keyboard( K_ESC )
   ? Inkey()
   hb_KeyPut( K_LBUTTONDOWN )
   hb_KeyPut( "z" )
   ? Inkey( , INKEY_ALL ), Inkey(), LastKey( INKEY_KEYBOARD ), LastKey()
   ? hb_SetLastKey( 99 ), LastKey()
   CLEAR TYPEAHEAD
   ? K_ENTER, K_F10, K_ALT_X, K_CTRL_PGDN

   KEYBOARD "Helloo" + Chr( K_BS ) + Chr( K_LEFT ) + "!;"
   ACCEPT "Name: " TO c
   ? "[" + c + "]", __AcceptStr()
   KEYBOARD "6*7;"
   INPUT "How many: " TO n
   ? n
   KEYBOARD ";"
   n := "unchanged"
   INPUT "Nothing: " TO n
   ? n

   RETURN
