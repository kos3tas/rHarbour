// KEYBOARD Chr( 0 ): the zero key is dropped when the buffer is read and
// Inkey() sets LastKey() to 0 (DbEdit() uses this to clear LastKey()).
// Output of real xHarbour (GTCGI).
PROCEDURE Main()
   KEYBOARD "a"
   ? Inkey(), LastKey()
   KEYBOARD Chr( 0 )
   ? NextKey()
   KEYBOARD Chr( 0 ) + "b"
   ? Inkey(), LastKey(), Inkey(), LastKey()
   KEYBOARD Chr( 0 ) + "c"
   ? NextKey(), NextKey(), Inkey(), LastKey()
   ? HB_IsNil(), HB_IsNil( NIL ), HB_IsNumeric( 1 ), HB_IsLogical( .F. ), HB_IsDate( Date() )
   ? HB_IsBlock( {|| 1 } ), HB_IsString( "x" ), HB_IsChar( "x" ), HB_IsMemo( "x" ), HB_IsArray( {} )
   ? HB_IsObject( ErrorNew() ), HB_IsArray( ErrorNew() ), HB_IsHash( {=>} ), HB_IsNull( "" ), HB_IsNull( { 1 } )
   ? HB_IsDateTime( Date() ), HB_IsTimeStamp( Date() ), HB_IsPointer( @Main() ), HB_IsNumeric( "1" )
   RETURN
