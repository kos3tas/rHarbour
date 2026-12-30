// Sockets in threads: a server with a thread for each client. Waiting for
// the network does not hold up the other threads.
STATIC s_nPort

PROCEDURE Main()
   LOCAL pServer, pThread, aClients := {}, i, cResult, cBig, pSocket, nStart
   hb_inetInit()
   pServer := hb_inetServer( 0 )
   s_nPort := hb_inetPort( pServer )
   pThread := hb_threadStart( @Server(), pServer, 3 )
   FOR i := 1 TO 3
      AAdd( aClients, hb_threadStart( @Client(), i ) )
   NEXT
   FOR i := 1 TO 3
      hb_threadJoin( aClients[ i ], @cResult )
      ? cResult
   NEXT
   hb_threadJoin( pThread )

   // More than the buffers of the system hold, both ends in one program.
   pThread := hb_threadStart( {|| hb_inetSendAll( hb_inetAccept( pServer ), Replicate( "x", 3000000 ) ) } )
   pSocket := hb_inetConnect( "127.0.0.1", s_nPort )
   cBig := Space( 3000000 )
   ? hb_inetRecvAll( pSocket, @cBig ), cBig == Replicate( "x", 3000000 )
   hb_threadJoin( pThread, @i )
   ? i

   // A timeout and the end of a thread that waits.
   hb_inetTimeout( pServer, 50 )
   nStart := hb_MilliSeconds()
   ? hb_inetAccept( pServer ) == NIL, hb_inetErrorCode( pServer ), hb_MilliSeconds() - nStart >= 50
   hb_inetTimeout( pServer, -1 )
   pThread := hb_threadStart( {|| hb_inetAccept( pServer ) } )
   hb_idleSleep( 0.02 )
   hb_threadQuitRequest( pThread )
   ? hb_threadJoin( pThread )
   hb_inetClose( pServer )
RETURN

PROCEDURE Server( pServer, nClients )
   DO WHILE nClients-- > 0
      hb_threadDetach( hb_threadStart( @Serve(), hb_inetAccept( pServer ) ) )
   ENDDO
RETURN

PROCEDURE Serve( pSocket )
   LOCAL cLine
   DO WHILE ! Empty( cLine := hb_inetRecvLine( pSocket ) )
      hb_inetSend( pSocket, Upper( cLine ) + hb_inetCRLF() )
   ENDDO
   hb_inetClose( pSocket )
RETURN

FUNCTION Client( nClient )
   LOCAL pSocket := hb_inetConnect( "127.0.0.1", s_nPort ), cResult := "", i
   FOR i := 1 TO 3
      hb_inetSend( pSocket, "client " + hb_ntos( nClient ) + hb_inetCRLF() )
      cResult += hb_inetRecvLine( pSocket ) + ";"
      hb_idleSleep( 0.005 )
   NEXT
   hb_inetSend( pSocket, hb_inetCRLF() )
   hb_inetClose( pSocket )
RETURN cResult
