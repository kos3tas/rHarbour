PROCEDURE Main()
   LOCAL nSrv, nCli, nCon, cBuf, nRet := 0, nLen
   ? hb_inetInit()
   nSrv := hb_inetServer( 0 )
   ? hb_inetIsSocket( nSrv ), hb_inetIsSocket( 12345 ), hb_inetIsSocket( "x" )
   ? hb_inetErrorCode( nSrv )
   nCli := hb_inetConnect( "127.0.0.1", hb_inetPort( nSrv ) )
   ? "connect", hb_inetErrorCode( nCli ), hb_inetAddress( nCli )
   hb_inetTimeout( nSrv, 2000 )
   nCon := hb_inetAccept( nSrv )
   ? "accept", hb_inetIsSocket( nCon ), hb_inetAddress( nCon )
   ? hb_inetSendAll( nCli, "HELO one" + hb_inetCRLF() + "line two" + hb_inetCRLF() + "block###rest" )
   hb_inetTimeout( nCon, 2000 )
   ? hb_inetRecvLine( nCon, @nRet ), nRet
   ? hb_inetRecvLine( nCon, @nRet ), nRet
   ? hb_inetRecvEndBlock( nCon, "###", @nRet ), nRet
   cBuf := Space( 10 )
   nLen := hb_inetRecv( nCon, @cBuf )
   ? nLen, Left( cBuf, nLen ), hb_inetCount( nCon )
   ? hb_inetDataReady( nCon, 10 )
   ? hb_inetClose( nCli )
   cBuf := Space( 4 )
   ? hb_inetRecv( nCon, @cBuf ), hb_inetErrorCode( nCon )
   ? hb_inetClose( nCon ), hb_inetClose( nCon ), hb_inetStatus( nCon )
   ? hb_inetClose( nSrv )
   nCli := hb_inetConnect( "nonexistent.invalid", 80 )
   ? "bad", hb_inetErrorCode( nCli )
   ? ValType( hb_inetGetHosts( "localhost" ) )
RETURN
