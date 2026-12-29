// REINDEX creates the tags of a CDX file again: scopes and a changed
// direction are lost, DBFNTX keeps them. Expected output from xHarbour.
REQUEST DBFCDX
PROCEDURE Main()
   LOCAL cRdd, i
   FOR EACH cRdd IN { "DBFNTX", "DBFCDX" }
      ? cRdd
      rddSetDefault( cRdd )
      dbCreate( "tab", { { "K", "N", 3, 0 } } )
      USE tab EXCLUSIVE
      FOR i := 1 TO 9
         APPEND BLANK
         tab->k := i % 5
      NEXT
      INDEX ON k TAG t TO tab
      ordScope( 0, 1 )
      ordScope( 1, 3 )
      ordDescend( ,, .T. )
      dbOrderInfo( 8,,, .T. )
      GO TOP
      ? k, ordDescend(), ordKeyCount(), ordScope( 0 ), ordScope( 1 ), ordIsUnique()
      REINDEX
      ? k, ordDescend(), ordKeyCount(), ordScope( 0 ), ordScope( 1 ), ordIsUnique()
      INDEX ON k TAG d TO tab DESCENDING ADDITIVE
      ordSetFocus( "d" )
      GO TOP
      ? k, RecNo(), ordDescend()
      REINDEX
      ? k, RecNo(), ordDescend()
      ordDescend( ,, .F. )
      GO TOP
      ? k, RecNo(), ordDescend()
      REINDEX
      ? k, RecNo(), ordDescend()
      INDEX ON k TAG u TO tab UNIQUE ADDITIVE
      ordSetFocus( "u" )
      dbEval( {|| QQOut( k ) } )
      REINDEX
      dbEval( {|| QQOut( k ) } )
      USE
   NEXT
   RETURN
