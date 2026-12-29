// A relation that comes back to an area of the chain leaves that area where
// it is; xHarbour recurses without end here.
#include "dbinfo.ch"

PROCEDURE Main()

   LOCAL i

   dbCreate( "one", { { "ID", "N", 3, 0 }, { "NEXT", "N", 3, 0 } } )
   dbCreate( "two", { { "ID", "N", 3, 0 }, { "BACK", "N", 3, 0 } } )
   USE one NEW EXCLUSIVE
   FOR i := 1 TO 4
      APPEND BLANK
      REPLACE id WITH i, next WITH 5 - i
   NEXT
   USE two NEW EXCLUSIVE
   FOR i := 1 TO 4
      APPEND BLANK
      REPLACE id WITH i * 10, back WITH i
   NEXT
   SELECT one
   SET RELATION TO next INTO two
   two->( dbSetRelation( "one", {|| two->back }, "two->back" ) )
   GO TOP
   DO WHILE ! Eof()
      ? one->id, two->id
      SKIP
   ENDDO
   two->( dbGoto( 3 ) )
   ? one->id, two->id
   SET RELATION TO RecNo() INTO one
   GO 2
   ? one->id, two->id, DbInfo( DBI_CHILDCOUNT )

   // An index on a field of the child: every record is read with the
   // child moved, as xHarbour does with SET STRICTREAD ON.
   two->( dbClearRelation() )
   SET RELATION TO next INTO two
   INDEX ON two->id TO one
   GO TOP
   dbEval( {|| QOut( one->id, two->id ) } )
   dbCloseAll()
   ? Select()

   RETURN
