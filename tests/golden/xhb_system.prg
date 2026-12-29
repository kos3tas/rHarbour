// rharbour-test: exit 1
/* Functions of the library xhb over the system; the same on every system. */
PROCEDURE Main()

   LOCAL aName

   gtSetClipboard( "abc" )
   ? gtGetClipboard(), gtGetClipboardSize()
   ? PrinterExists( "no such printer" ), ValType( GetPrinters() ), ValType( GetDefaultPrinter() )
   ? ValType( hb_VMMode() ), hb_MultiThread(), DisableWaitLocks( .T. )
   ? OS_IsWin2000_Or_Later() == OS_IsWinNT(), ValType( hb_BuildInfo() )
   aName := { XHBEditor():New( "abc", 1, 1, 5, 20, .F. ):ClassName(), xhb_TMemoEditor():New( "abc", 1, 1, 5, 20, .F. ):ClassName() }
   ? aName[ 1 ], aName[ 2 ]
   ErrorBlock( __ErrorBlock() )
   Wrong( 1 )

   RETURN

STATIC PROCEDURE Wrong( x )

   ? x + "a"

   RETURN
