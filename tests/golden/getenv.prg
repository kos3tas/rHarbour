// GetEnv()/GetE(): unset variable, default value, empty and wrong names.
// Output of real xHarbour.
PROCEDURE Main()
   ? "[" + GetEnv( "RHARBOUR_TEST_SURELY_UNSET" ) + "]"
   ? "[" + GetEnv( "RHARBOUR_TEST_SURELY_UNSET", "default" ) + "]"
   ? "[" + GetEnv( "" ) + "]", "[" + GetEnv( 12 ) + "]", "[" + GetE( "=X" ) + "]"
   ? Empty( GetEnv( "PATH" ) )
   RETURN
