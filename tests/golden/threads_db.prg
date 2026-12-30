// Work areas in threads: every thread has its own, hb_dbDetach() and
// hb_dbRequest() hand them over (src/rdd/wafunc.c and workarea of
// Harbour). Compared with Harbour 3.2.
PROCEDURE Main()
   LOCAL pThread, xResult, xCargo, i
   dbCreate( "thrdb", { { "NUM", "N", 5, 0 }, { "NAME", "C", 5, 0 } } )
   USE thrdb NEW SHARED
   FOR i := 1 TO 20
      dbAppend()
      FIELD->NUM := i
      FIELD->NAME := Str( i, 5 )
      dbUnlock()
   NEXT
   dbGoto( 7 )
   pThread := hb_threadStart( {|| Alias() + "|" + hb_ntos( Select() ) } )
   hb_threadJoin( pThread, @xResult )
   ? "[" + xResult + "]"

   // Two threads add up different records of one table.
   pThread := { hb_threadStart( @Total(), 1, 10 ), hb_threadStart( @Total(), 11, 20 ) }
   FOR i := 1 TO 2
      hb_threadJoin( pThread[ i ], @xResult )
      ? xResult
   NEXT
   ? Alias(), RecNo()

   // Locks of threads exclude each other.
   ? dbRLock( 7 )
   pThread := hb_threadStart( @TryLock(), 7 )
   hb_threadJoin( pThread, @xResult )
   ? xResult
   dbUnlock()
   pThread := hb_threadStart( @TryLock(), 7 )
   hb_threadJoin( pThread, @xResult )
   ? xResult

   ? hb_dbDetach( "thrdb", { "cargo", 5 } ), Alias() == ""
   pThread := hb_threadStart( @Take() )
   hb_threadJoin( pThread, @xResult )
   ? xResult
   ? hb_dbRequest( "thrdb", .T., @xCargo, .T. ), Alias(), RecNo(), xCargo
   ? hb_dbRequest( "thrdb",, , 0.02 )
   dbCloseArea()

   // An area that is detached later.
   pThread := hb_threadStart( @Give() )
   ? hb_dbRequest( "later", .T.,, .T. ), Alias(), FIELD->NUM
   hb_threadJoin( pThread )
   dbCloseAll()
   dbDrop( "thrdb" )
RETURN

FUNCTION Total( nFrom, nTo )
   LOCAL n := 0
   USE thrdb NEW SHARED
   dbGoto( nFrom )
   DO WHILE ! Eof() .AND. RecNo() <= nTo
      n += FIELD->NUM
      dbSkip()
   ENDDO
RETURN n

FUNCTION TryLock( nRecord )
   USE thrdb NEW SHARED
   dbGoto( nRecord )
RETURN dbRLock( nRecord )

FUNCTION Take()
   LOCAL c, xCargo
   hb_dbRequest( "thrdb",, @xCargo )
   c := Alias() + hb_ntos( RecNo() ) + xCargo[ 1 ]
   dbGoto( 12 )
   hb_dbDetach( "thrdb", "back" )
RETURN c

PROCEDURE Give()
   hb_idleSleep( 0.02 )
   USE thrdb NEW SHARED ALIAS later
   dbGoto( 3 )
   hb_dbDetach()
RETURN
