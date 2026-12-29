// Navigation, scopes, SET DELETED, SET FILTER, LOCATE, PACK and ZAP

PROCEDURE Main()
   LOCAL n, nSum, nAvg, aRec := {}, i

   DbCreate( "items", { { "ID", "N", 3, 0 }, { "QTY", "N", 5, 1 }, { "TAG", "C", 3, 0 } } )
   USE items
   FOR i := 1 TO 6
      APPEND BLANK
      REPLACE ID WITH i, QTY WITH i * 1.5, TAG WITH IIf( i % 2 == 0, "EVN", "ODD" )
   NEXT
   ? RecCount(), RecNo()

   // Skipping past the ends
   GO TOP
   SKIP -1
   ? RecNo(), Bof(), Eof()
   SKIP 0
   ? RecNo(), Bof(), Eof()
   GO BOTTOM
   SKIP
   ? RecNo(), Bof(), Eof()
   SKIP
   ? RecNo(), Bof(), Eof()
   SKIP -2
   ? RecNo(), Bof(), Eof()
   GO 100
   ? RecNo(), Bof(), Eof(), ID
   GO 3
   SKIP 10
   ? RecNo(), Eof()
   SKIP -10
   ? RecNo(), Bof()
   DbGoto( 0 )
   ? RecNo(), Eof()

   // Scopes of DbEval()
   DbEval( {|| AAdd( aRec, ID ) } )
   ? Len( aRec ), aRec[ 1 ], aRec[ 6 ]
   GO 2
   aRec := {}
   DbEval( {|| AAdd( aRec, ID ) }, {|| TAG == "EVN" }, , 3 )
   ? Len( aRec ), RecNo()
   aRec := {}
   GO 2
   DbEval( {|| AAdd( aRec, ID ) }, , {|| QTY < 6 } )
   ? Len( aRec ), aRec[ 1 ], ATail( aRec ), RecNo()
   aRec := {}
   GO 5
   DbEval( {|| AAdd( aRec, ID ) }, , , , , .T. )
   ? Len( aRec ), RecNo()
   aRec := {}
   DbEval( {|| AAdd( aRec, ID ) }, , , , 4 )
   ? Len( aRec ), aRec[ 1 ], RecNo()

   // COUNT, SUM, AVERAGE
   COUNT TO n FOR TAG = "ODD"
   SUM QTY, ID TO nSum, i
   AVERAGE QTY TO nAvg FOR ID > 3
   ? n, nSum, i, nAvg

   // LOCATE and CONTINUE
   LOCATE FOR QTY > 4
   ? Found(), RecNo()
   CONTINUE
   ? Found(), RecNo()
   LOCATE FOR ID == 99
   ? Found(), RecNo(), Eof()
   GO 1
   LOCATE WHILE ID < 3 FOR ID == 4
   ? Found(), RecNo()
   GO 1
   LOCATE NEXT 2 FOR ID == 3
   ? Found(), RecNo()
   LOCATE RECORD 5 FOR TAG == "ODD"
   ? Found(), RecNo()

   // DELETE, RECALL and SET DELETED
   DELETE FOR TAG == "EVN"
   GO 2
   ? Deleted(), RecNo()
   RECALL
   ? Deleted()
   DELETE
   COUNT TO n FOR Deleted()
   ? n
   SET DELETED ON
   GO TOP
   ? RecNo()
   GO BOTTOM
   ? RecNo()
   COUNT TO n
   ? n
   GO 2
   ? RecNo(), Deleted()
   SKIP
   ? RecNo()
   SKIP -1
   ? RecNo()
   SET DELETED OFF

   // SET FILTER
   SET FILTER TO QTY > 3 .AND. ! Deleted()
   ? DbFilter()
   GO TOP
   aRec := {}
   DO WHILE ! Eof()
      AAdd( aRec, ID )
      SKIP
   ENDDO
   ? Len( aRec ), aRec[ 1 ], ATail( aRec )
   GO BOTTOM
   ? RecNo()
   SKIP -1
   ? RecNo()
   SET FILTER TO ID > 100
   GO TOP
   ? RecNo(), Eof(), Bof()
   GO BOTTOM
   ? RecNo(), Eof(), Bof()
   SET FILTER TO
   ? "[" + DbFilter() + "]"

   // PACK and ZAP
   PACK
   ? RecCount(), RecNo()
   aRec := {}
   DbEval( {|| AAdd( aRec, ID ) } )
   ? Len( aRec ), aRec[ 1 ], aRec[ 2 ], aRec[ 3 ]
   n := 0
   GO 2
   DELETE
   __dbPack( {|| n++ }, 2 )
   ? RecCount(), n
   ZAP
   ? RecCount(), RecNo(), Eof(), Bof()
   CLOSE
RETURN
