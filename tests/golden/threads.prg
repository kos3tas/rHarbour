// Threads, mutexes and messages of Harbour (src/vm/thread.c). Compared
// with Harbour 3.2.
#include "hbthread.ch"

STATIC s_nCount := 0
STATIC s_hMutex
STATIC s_xOnce
THREAD STATIC t_nLocal := 10

PROCEDURE Main()
   LOCAL pThread, xResult, aThreads := {}, i, n := 1, hQueue, hReady, nWait, nEvents
   PUBLIC cPublic := "public"
   PRIVATE cPrivate := "private"

   s_hMutex := hb_mutexCreate()
   ? hb_mtvm(), hb_threadID(), hb_threadIsMain(), ValType( hb_threadSelf() )

   ? "-- results and parameters"
   pThread := hb_threadStart( @Sum(), 2, 3 )
   ? hb_threadJoin( pThread, @xResult ), xResult
   ? hb_threadJoin( pThread, @xResult ), xResult
   ? hb_threadID( pThread ), hb_threadIsMain( pThread )
   pThread := hb_threadStart( {| x, y | y := x * 2, y }, 21 )
   ? hb_threadJoin( pThread, @xResult ), xResult
   pThread := hb_threadStart( "SUM", 1, 1 )
   ? hb_threadJoin( pThread, @xResult ), xResult
   pThread := hb_threadStart( @Change(), @n )
   hb_threadJoin( pThread )
   ? n
   pThread := hb_threadStart( @Sum(), 1, 1 )
   ? hb_threadDetach( pThread ), hb_threadJoin( pThread )

   ? "-- a counter of four threads"
   FOR i := 1 TO 4
      AAdd( aThreads, hb_threadStart( @Count(), 500 ) )
   NEXT
   ? hb_threadWait( aThreads,, .T. ), s_nCount
   AEval( aThreads, {| p | hb_threadJoin( p ) } )

   ? "-- memory variables"
   pThread := hb_threadStart( @Memvars() )
   hb_threadJoin( pThread )
   pThread := hb_threadStart( HB_THREAD_INHERIT_PUBLIC, @Memvars() )
   hb_threadJoin( pThread )
   ? cPublic
   pThread := hb_threadStart( hb_bitOr( HB_THREAD_INHERIT_MEMVARS, HB_THREAD_MEMVARS_COPY ), @Memvars() )
   hb_threadJoin( pThread )
   ? cPublic, cPrivate

   ? "-- THREAD STATIC, settings, work areas"
   t_nLocal++
   SET EXACT ON
   pThread := hb_threadStart( @Own() )
   hb_threadJoin( pThread )
   ? t_nLocal, Set( _SET_EXACT )

   ? "-- messages"
   hQueue := hb_mutexCreate()
   hReady := hb_mutexCreate()
   ? hb_mutexSubscribe( hQueue, 0.05, @xResult )
   hb_mutexNotify( hQueue, "first" )
   hb_mutexNotify( hQueue )
   hb_mutexNotifyAll( hQueue, "nobody waits" )
   hb_mutexQueueInfo( hQueue, @nWait, @nEvents )
   ? nWait, nEvents
   ? hb_mutexSubscribe( hQueue,, @xResult ), xResult
   ? hb_mutexSubscribe( hQueue,, @xResult ), xResult
   hb_mutexNotify( hQueue, "old" )
   ? hb_mutexSubscribeNow( hQueue, 0.05, @xResult )
   pThread := hb_threadStart( @Double(), hQueue, hReady )
   FOR i := 1 TO 3
      hb_mutexNotify( hQueue, i )
      hb_mutexSubscribe( hReady,, @xResult )
      ?? xResult
   NEXT
   hb_mutexNotify( hQueue )
   hb_threadJoin( pThread )

   ? "-- locks"
   ? hb_mutexLock( s_hMutex ), hb_mutexLock( s_hMutex )
   pThread := hb_threadStart( {|| hb_mutexLock( s_hMutex, 0.05 ) } )
   hb_threadJoin( pThread, @xResult )
   ? xResult, hb_mutexUnlock( s_hMutex ), hb_mutexUnlock( s_hMutex ), hb_mutexUnlock( s_hMutex )
   pThread := hb_threadStart( {|| hb_mutexLock( s_hMutex, 0.05 ) } )
   hb_threadJoin( pThread, @xResult )
   // The lock of a thread ends with it.
   ? xResult, hb_mutexLock( s_hMutex, 0.05 ), hb_mutexUnlock( s_hMutex )
   ? hb_mutexEval( s_hMutex, {| a, b | a + b }, 5, 6 )

   ? "-- once"
   aThreads := {}
   FOR i := 1 TO 3
      AAdd( aThreads, hb_threadStart( {|| hb_threadOnce( @s_xOnce, {|| hb_idleSleep( 0.02 ), QOut( "once" ) } ) } ) )
   NEXT
   n := 0
   AEval( aThreads, {| p | hb_threadJoin( p, @xResult ), iif( xResult, n++, NIL ) } )
   ? n

   ? "-- errors and the end"
   pThread := hb_threadStart( @Failing() )
   hb_threadJoin( pThread, @xResult )
   ? xResult
   pThread := hb_threadStart( @Endless(), hReady )
   hb_mutexSubscribe( hReady )
   ? hb_threadWait( pThread, 0.02 ), hb_threadQuitRequest( pThread )
   ? hb_threadWait( pThread ), hb_threadJoin( pThread, @xResult ), xResult
   ? hb_threadQuitRequest( pThread )
   hb_threadStart( {|| hb_mutexNotify( hReady ), hb_idleSleep( 1000 ) } )
   hb_mutexSubscribe( hReady )
   hb_threadTerminateAll()
   hb_threadStart( {|| hb_idleSleep( 0.02 ), QOut( "waited for" ) } )
   hb_threadWaitForAll()
   BEGIN SEQUENCE WITH {| e | Break( e ) }
      hb_threadStart( "NoFunction" )
   RECOVER USING xResult
      ? xResult:SubCode, xResult:Operation
   END SEQUENCE
   // The end of the program ends the threads.
   hb_threadStart( @Endless(), hReady )
   hb_mutexSubscribe( hReady )
   ? "end"
RETURN

EXIT PROCEDURE AtEnd()
   ? "EXIT procedure", hb_threadID()
RETURN

FUNCTION Sum( a, b )
RETURN a + b

PROCEDURE Change( n )
   n := "changed"
RETURN

PROCEDURE Count( nTimes )
   LOCAL n
   DO WHILE nTimes-- > 0
      hb_mutexLock( s_hMutex )
      n := s_nCount
      s_nCount := n + 1
      hb_mutexUnlock( s_hMutex )
   ENDDO
RETURN

PROCEDURE Memvars()
   ? Type( "cPublic" ), Type( "cPrivate" )
   IF Type( "cPublic" ) == "C"
      M->cPublic += "+"
   ENDIF
   IF Type( "cPrivate" ) == "C"
      M->cPrivate += "+"
   ENDIF
RETURN

PROCEDURE Own()
   ? t_nLocal, Set( _SET_EXACT ), Select()
   t_nLocal := 0
   SET EXACT OFF
RETURN

PROCEDURE Double( hQueue, hReady )
   LOCAL x
   DO WHILE hb_mutexSubscribe( hQueue,, @x ) .AND. x != NIL
      hb_mutexNotify( hReady, x * 2 )
   ENDDO
RETURN

FUNCTION Failing()
   LOCAL oError
   BEGIN SEQUENCE WITH {| e | Break( e ) }
      oError := 1 + { }
   RECOVER USING oError
      RETURN oError:SubCode
   END SEQUENCE
RETURN 0

PROCEDURE Endless( hReady )
   hb_mutexNotify( hReady )
   DO WHILE .T.
   ENDDO
RETURN
