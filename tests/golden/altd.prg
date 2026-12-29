// AltD() without a debugger does nothing but switch SET DEBUG.
PROCEDURE Main()
   ? Set( _SET_DEBUG )
   ? ValType( AltD() )
   AltD( 1 )
   ? Set( _SET_DEBUG )
   AltD( 0 )
   ? Set( _SET_DEBUG )
   AltD( 7 )
   AltD( "x" )
   ? Set( _SET_DEBUG )
   RETURN
