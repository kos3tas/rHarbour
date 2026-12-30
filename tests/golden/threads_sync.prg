// SYNC methods and CRITICAL functions of xHarbour: one thread at a time
// runs them.
#include "hbclass.ch"

STATIC s_nInside := 0, s_nMost := 0, s_nCalls := 0

CLASS Counter
   DATA nInside INIT 0
   DATA nMost   INIT 0
   DATA nValue  INIT 0
   METHOD Add() SYNC
   METHOD Twice() SYNC
   METHOD Fail() SYNC
ENDCLASS

METHOD Add() CLASS Counter
   LOCAL n := ::nValue
   ::nInside++
   ::nMost := Max( ::nMost, ::nInside )
   hb_idleSleep( 0.002 )
   ::nValue := n + 1
   ::nInside--
RETURN Self

METHOD Twice() CLASS Counter
   // The thread has the lock already.
   ::Add()
RETURN ::Add()

METHOD Fail() CLASS Counter
   Break( "failed" )
RETURN Self

PROCEDURE Main()
   LOCAL oCounter := Counter():New(), aThreads := {}, i, x
   FOR i := 1 TO 4
      AAdd( aThreads, StartThread( @Work(), oCounter ) )
   NEXT
   AEval( aThreads, {| p | JoinThread( p ) } )
   ? oCounter:nValue, oCounter:nMost
   ? s_nCalls, s_nMost
   // An error gives the lock back.
   BEGIN SEQUENCE
      oCounter:Fail()
   RECOVER USING x
      ? x
   END SEQUENCE
   JoinThread( StartThread( oCounter, "Add" ) )
   ? oCounter:nValue
RETURN

PROCEDURE Work( oCounter )
   LOCAL i
   FOR i := 1 TO 3
      oCounter:Add()
      oCounter:Twice()
      Alone()
   NEXT
RETURN

CRITICAL STATIC PROCEDURE Alone()
   LOCAL n := s_nCalls
   s_nInside++
   s_nMost := Max( s_nMost, s_nInside )
   hb_idleSleep( 0.002 )
   s_nCalls := n + 1
   s_nInside--
RETURN
