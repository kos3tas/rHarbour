// A table is read in larger blocks while one program walks it: changes
// made on the way, from both ends and through another alias, have to be
// seen at once.

PROCEDURE Main()
   LOCAL n, nSum, nRecs := 3000

   dbCreate( "dbblocks", { { "ID", "N", 8, 0 }, { "TEXT", "C", 30, 0 } } )
   USE dbblocks EXCLUSIVE
   FOR n := 1 TO nRecs
      APPEND BLANK
      REPLACE id WITH n, text WITH "row " + LTrim( Str( n ) )
   NEXT

   // Each record changes the one after it before that is read.
   GO TOP
   nSum := 0
   DO WHILE ! Eof()
      nSum += id
      n := RecNo()
      IF n < nRecs
         SKIP
         REPLACE id WITH id + 1
      ELSE
         SKIP
      ENDIF
   ENDDO
   ? "forward", nSum, nRecs * ( nRecs + 1 ) / 2 + nRecs - 1

   GO BOTTOM
   nSum := 0
   DO WHILE ! Bof()
      nSum += id
      IF RecNo() % 3 == 0
         DELETE
         REPLACE text WITH "deleted"
      ENDIF
      SKIP -1
   ENDDO
   ? "backward", nSum

   nSum := 0
   dbEval( {|| nSum++ }, {|| Deleted() .AND. text = "deleted" } )
   ? "deleted", nSum
   PACK
   ? "packed", LastRec()
   GO TOP
   ? id, text
   SKIP
   ? id, text
   SKIP
   ? id, text
   ZAP
   ? LastRec(), Eof()
   APPEND BLANK
   ? LastRec(), id, "[" + text + "]"
   CLOSE

   // Two aliases of a shared table.
   USE dbblocks SHARED ALIAS one NEW
   FOR n := 1 TO 500
      APPEND BLANK
      REPLACE id WITH n
   NEXT
   UNLOCK
   USE dbblocks SHARED ALIAS two NEW
   nSum := 0
   DO WHILE ! two->( Eof() )
      n := two->( RecNo() )
      IF n < two->( LastRec() )
         one->( dbGoto( n + 1 ) )
         one->( RLock() )
         one->id := 7
         one->( dbCommit() )
         one->( dbUnlock() )
      ENDIF
      two->( dbSkip() )
      nSum += two->id
   ENDDO
   ? "shared", nSum
   CLOSE ALL

   FErase( "dbblocks.dbf" )
RETURN
