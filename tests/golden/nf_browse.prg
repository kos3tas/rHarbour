// rharbour-test: args --gt dump
// FT_BrwsWhl(): a browse of the records with one key; what it returns and
// where the table stays after some keys.
#include "inkey.ch"
#include "tbsnap.ch"
PROCEDURE Main()
   LOCAL a, n, k, s := ""
   SetMode( 25, 80 )
   SnapOpen()
   dbCreate( "u_x", { { "K", "C", 2, 0 }, { "N", "N", 5, 0 }, { "T", "C", 20, 0 } } )
   USE u_x NEW EXCLUSIVE
   FOR n := 1 TO 60
      dbAppend(); FIELD->K := iif( n < 10, "A", iif( n < 50, "B", "C" ) ); FIELD->N := n; FIELD->T := "text " + hb_ntos( n )
   NEXT
   INDEX ON FIELD->K TO u_x
   a := { { "Key", {|| FIELD->K } }, { "Number", {|| FIELD->N } }, { "Text", {|| FIELD->T } } }
   FOR EACH k IN { {}, { K_DOWN }, { K_DOWN, K_DOWN, K_UP }, { K_PGDN }, { K_PGDN, K_PGDN, K_PGDN, K_PGDN }, { K_CTRL_PGDN }, { K_CTRL_PGDN, K_UP }, { K_CTRL_PGDN, K_CTRL_PGUP }, { K_CTRL_PGDN, K_PGUP }, { K_END }, { K_HOME }, { K_RIGHT }, { K_UP } }
      AEval( k, {| x | hb_keyPut( x ) } )
      hb_keyPut( K_ENTER )
      n := FT_BrwsWhl( a, {|| FIELD->K = "B" }, "B", 1, .F., "N/W, N/BG, B/W, B/BG, B/W, B/BG, R/W, B/R", "W+/B", 5, 5, 18, 60 )
      Snap( "k" + hb_ntos( Len( s ) ) )
      s += hb_ntos( n ) + "/" + hb_ntos( RecNo() ) + " "
   NEXT
   CLS
   ? s
   Snap( "end" )
   USE
   FErase( "u_x.dbf" ); FErase( "u_x" + IndexExt() )
   SnapClose()
   RETURN
