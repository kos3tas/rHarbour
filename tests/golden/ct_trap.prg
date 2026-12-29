// rharbour-test: args --gt dump
// TrapInput() and InkeyTrap(): the function sees each key and may replace it
// (in xHarbour the trap loses the keys).
PROCEDURE Main()
   KEYBOARD "abc"
   TrapInput( "TI", .T. )
   OutStd( InkeyTrap( 0 ) ); OutStd( InkeyTrap( 0 ) ); OutStd( InkeyTrap( 0 ), Chr( 10 ) )
   TrapInput()
   KEYBOARD "d"
   OutStd( InkeyTrap( 0 ), Chr( 10 ) )
RETURN
FUNCTION TI( cName )
   OutStd( "[" + cName + "]" )
RETURN iif( LastKey() == 98, 88, NIL )
