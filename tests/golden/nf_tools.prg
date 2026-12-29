// rharbour-test: args --gt dump
// FT_Adder() (the calculator over a GET), FT_ClrSel() and FT_Pegs().
#include "inkey.ch"
STATIC s_n := 0
PROCEDURE K( ... )
   LOCAL x, y
   FOR EACH x IN hb_AParams()
      IF HB_ISNUMERIC( x )
         hb_keyPut( x )
      ELSE
         FOR EACH y IN x
            hb_keyPut( Asc( y ) )
         NEXT
      ENDIF
   NEXT
   RETURN
PROCEDURE S()
   Snap( "s" + hb_ntos( ++s_n ) )
   RETURN
PROCEDURE Main()
   LOCAL n := 0, GetList := {}, a, x
   SetMode( 25, 80 )
   SnapOpen()
   SetKey( K_F9, {|| S() } )
   CLS
   SetKey( K_F2, {|| FT_Adder() } )
   K( K_F2, "t12.5+3-", 13, K_F9, 13, K_F9, "7*3", 13, K_F9, "2/0", 13, K_F9, K_F9, K_DEL, K_DEL, "1234567+", 13, 13, "m", K_F9, K_F10, 13 )
   @ 2, 2 GET n PICTURE "99999999.99"
   READ
   S()
   FWrite( SnapFile(), hb_ValToExp( n ) + Chr( 10 ) )
   CLS
   K( K_F9, 13, K_F9, 13, K_F9, K_DOWN, K_F9, 13, K_ESC, K_DOWN, 13, 13, K_RIGHT, K_F9, 13, K_ESC, K_ESC, 13 )
   a := FT_ClrSel( { { "Desktop", "N/BG", "D", Chr( 178 ) }, { "Title", "N/W", "T" }, { "Menu", "N/BG,N/W,W+/BG,W+/N,GR+/N", "M" }, { "Gets", "N/BG,N/W", "G" }, { "Browse", "W/B", "B" }, { "Win", "N/BG,N/W" , "W" } }, .T. )
   FWrite( SnapFile(), hb_ValToExp( a ) + Chr( 10 ) )
   S()
   K( K_F9, "5", 13, K_F9, 27 )
   FT_Pegs()
   SnapClose()
   RETURN
#include "tbsnap.ch"
