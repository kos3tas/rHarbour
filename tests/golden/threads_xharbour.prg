// Threads under the names of xHarbour (source/vm/thread.c).
PROCEDURE Main()
   LOCAL pThread, hMutex := hb_MutexCreate(), hReady := hb_MutexCreate(), xValue, lDone

   ? hb_MultiThread(), GetThreadId(), ThreadGetCurrentInternal()
   ? ThreadGetCurrent() == GetSystemThreadId(), IsSameThread( GetCurrentThread() )

   pThread := StartThread( "WORKER", hMutex, hReady )
   Subscribe( hReady )
   ? IsValidThread( pThread ), IsSameThread( pThread ), GetThreadId( pThread ), hb_ThreadCountStacks()
   Notify( hMutex, "one" )
   ? Subscribe( hReady, 5000, @lDone ), lDone
   Notify( hMutex, 2 )
   ? Subscribe( hReady, 5000, @lDone ), lDone
   Notify( hMutex )
   JoinThread( pThread )
   ? IsValidThread( pThread ), IsValidThread( 5 ), hb_ThreadCountStacks()

   // The timeout is in milliseconds.
   xValue := "old"
   xValue := Subscribe( hMutex, 20, @lDone )
   ? xValue, lDone
   Notify( hMutex, "sent before" )
   ? SubscribeNow( hMutex, 20, @lDone ), lDone
   ? hb_MutexTryLock( hMutex ), hb_MutexUnlock( hMutex ), hb_MutexTimeOutLock( hMutex, 10 )
   pThread := StartThread( {|| QOut( hb_MutexTryLock( hMutex ), hb_MutexTimeOutLock( hMutex, 10 ) ) } )
   JoinThread( pThread )
   hb_MutexUnlock( hMutex )

   pThread := StartThread( @Endless(), hReady )
   Subscribe( hReady )
   StopThread( pThread )
   ? IsValidThread( pThread )
   pThread := StartThread( @Endless(), hReady )
   Subscribe( hReady )
   KillThread( pThread )
   WaitForThreads()
   StartThread( @Endless(), hReady )
   Subscribe( hReady )
   KillAllThreads()
   ? hb_ThreadCountStacks()

   ThreadInspect()
   ? ThreadIsInspector()
   ThreadInspectEnd()
   ? ThreadIdleFence( .T. ), ThreadIdleFence()
   DestroyMutex( hMutex )

   TRY
      JoinThread( 5 )
   CATCH xValue
      ? xValue:SubCode, xValue:Operation
   END
RETURN

PROCEDURE Worker( hMutex, hReady )
   LOCAL x
   Notify( hReady )
   DO WHILE ( x := Subscribe( hMutex ) ) != NIL
      Notify( hReady, { "got", ValType( x ) }[ 1 ] + " " + hb_CStr( x ) )
   ENDDO
RETURN

PROCEDURE Endless( hReady )
   Notify( hReady )
   DO WHILE .T.
   ENDDO
RETURN
