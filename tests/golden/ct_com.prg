// CT serial ports (COM_*) without a port: closed ports, checksums,
// XModem blocks and HDLC bit stuffing.
#include "ctcom.ch"

PROCEDURE Main()
   LOCAL cBlock, cData, cOld

   ? "closed", COM_COUNT( 250 ), COM_SCOUNT( 250 ), COM_SEND( 250, "abc" ), COM_SEND( 250, 65 ), COM_SEND( 250, "" )
   ? "lines", COM_MCR( 250 ), COM_MSR( 250 ), COM_LSR( 250 ), COM_RTS( 250, .T. ), COM_DTR( 250 ), COM_CTS( 250 ), COM_DSR( 250 )
   ? "read", "[" + COM_READ( 250 ) + "]", COM_FLUSH( 250 ), COM_SFLUSH( 250 ), COM_CLOSE( 250 ), COM_INIT( 250, 9600, "N", 8, 1 )
   ? "flow", COM_HARD( 250, .T. ), COM_SOFT( 250, .T. ), COM_SOFT_R( 250 ), COM_SOFT_S( 250 ), COM_SMODE( 250 ), COM_BREAK( 250 )
   ? "other", COM_EVENT( 250, 1 ), COM_KEY( 250 ), COM_SKEY(), COM_REMOTE( 250 ), COM_ERRCHR( 250 ), COM_GETIO( 1 ), COM_GETIRQ( 1 )
   cOld := COM_DEVNAME( 250, "mydevice" )
   ? "devname", COM_DEVNAME( 250 ) == "mydevice", COM_DEVNAME( 250, "" ) == "mydevice", COM_DEVNAME( 250 ) == cOld, COM_DEVNAME( 0 ) == ""
   ? "open", COM_OPEN( 0 ), COM_OPEN( 999 ), ValType( COM_NUM() )

   ? "crc", COM_CRC( "123456789" ), COM_CRC( "123456789", 0, 0x18005 ), COM_CRC( "" ), COM_CRC( 5, 7 ), COM_CRC( "A", 0, 0x107 )
   cBlock := XMOBLOCK( "Hello", 1 )
   ? "xmodem", Len( cBlock ), Asc( cBlock ), Asc( SubStr( cBlock, 2 ) ), Asc( SubStr( cBlock, 3 ) ), Asc( Right( cBlock, 1 ) ), XMOCHECK( cBlock )
   cBlock := XMOBLOCK( Replicate( "x", 2000 ), 300, .T., 2 )
   ? "xmodem crc", Len( cBlock ), Asc( cBlock ), Asc( SubStr( cBlock, 2 ) ), XMOCHECK( cBlock, .T. ), XMOCHECK( cBlock ), XMOCHECK( "short" )
   cBlock := Stuff( cBlock, 10, 1, "y" )
   ? "xmodem bad", XMOCHECK( cBlock, .T. )
   cData := Chr( 255 ) + Chr( 126 ) + Chr( 0 ) + Chr( 248 )
   ? "zero", ZEROINSERT( "AB" ), Len( ZEROINSERT( cData ) ), ZEROREMOVE( ZEROINSERT( cData ) ) == cData, Len( ZEROREMOVE( Chr( 252 ) ) )
   ? "ch", MCR_RTS, MSR_DSR, LSR_TRANS_EMPTY, SMODE_HARD, COM_CRC( "123456789", 0, CRC_16_X25 )
   ? "doscon", "[" + COM_DOSCON( "" ) + "]"
   RETURN
