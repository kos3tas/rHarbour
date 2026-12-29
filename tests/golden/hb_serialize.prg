// hb_Serialize() and the conversions of xHarbour (CStr(), ValTo*()).
#include "hbclass.ch"
PROCEDURE Main()
   LOCAL x, o, h, a, c, s
   SET DATE ANSI
   SET CENTURY ON
   FOR EACH x IN { "", "a", 1, -1, 1.5, 3000000000, -2000000000, 99999999999, .T., .F., NIL, StoD( "20261228" ), StoT( "20261228101112.123" ), {}, { 1, { "a", 2 }, NIL }, Hash() }
      c := hb_Serialize( x )
      Show( iif( HB_ISNUMERIC( x ) .AND. x > 9999999999, Left( c, 10 ), c ) )
      Show( hb_Deserialize( c ) )
      Show( { HB_SerialNext( c ), Len( c ) } )
      Show( HB_DeserializeSimple( HB_SerializeSimple( x ) ) )
   NEXT
   h := { "b" => 2, "a" => { 1 }, 5 => "x" }
   a := { h, h, { 3 } } ; AAdd( a, a[ 3 ] )
   c := hb_Serialize( a )
   Show( c )
   a := hb_Deserialize( c )
   Show( a ) ; a[ 3 ][ 1 ] := 4
   Show( a[ 4 ] )
   o := TPt():New( 5 ) ; o:oNext := TPt():New( 7 ) ; o:aList := { o, o:oNext } ; o:nOther := 77
   c := hb_Serialize( o )
   Show( c )
   o := hb_Deserialize( c )
   Show( { o:nX, o:oNext:nX, o:aList[ 1 ]:nX, o:aList[ 2 ]:nX, o:nOther, o:ClassName() } )
   c := HB_DeserialBegin( hb_Serialize( 1 ) + hb_Serialize( "ab" ) + hb_Serialize( { 1, 2 } ) + hb_Serialize( .F. ) )
   Show( Left( c, 12 ) )
   Show( HB_DeserialNext( @c ) )
   Show( HB_DeserialNext( @c ) )
   Show( HB_DeserialNext( @c ) ) 
   Show( HB_DeserialNext( @c ) )
   Show( hb_Deserialize( hb_Serialize( "abcdef" ), 3 ) )
   Show( hb_Deserialize( hb_Serialize( { "abcdef", "ab" } ), 3 ) )
   Show( HB_CreateLen8( 258 ) )
   Show( HB_GetLen8( HB_CreateLen8( 258 ) ) )
   Show( HB_GetLen8( "abc" ) )
   Show( HB_GetLen8( 5 ) )
   s := Replicate( "x", 10 ) ; HB_CreateLen8( @s, 5 )
   Show( s )
   // conversions
   FOR EACH x IN { "", "a", 'a"b', [a"b'c], 'a"' + "b'c]", "x" + Chr(10) + "\", 1, -1.50, .T., NIL, StoD( "20261228" ), StoD( "" ), {}, { 1, { "a", 2 }, NIL }, { "b" => 2, "a" => { 1 } } , TPt():New( 5 ), a }
      Show( CStr( x ) )
      Show( ValToPrg( x ) )
      Show( ValToPrgExp( x ) )
      Show( ValToCharacter( x ) )
      Show( ValToLogical( x ) )
      IF !HB_ISOBJECT( x )
         Show( ValToNumber( x ) )
      ENDIF
      IF ! HB_ISBLOCK( x ) .AND. !( ValType( x ) $ "CT" )
         Show( ValToDate( x ) )
      ENDIF
      Show( Len( ValToArray( x ) ) )
   NEXT
   o := TPt():New( 5 ) ; o:oNext := TPt():New( 7 ) ; o:aList := { o, o:oNext }
   Show( ValToPrg( o ) )
   Show( ValToPrgExp( o ) )
   Show( ValToPrgExp( "a" + Chr( 5 ),,, .T. ) )
   FOR EACH x IN { ".T.", "Y", "n", ".f.", "x", " ", "TT", ".Y.x" } ; Show( ValToLogical( x ) ) ; NEXT
   Show( ValToDate( "20260102" ) )
   Show( ValToDate( "2026.01.02" ) )
   Show( ValToHash( 5 ) )
   Show( { CStrToVal( "20260102", "D" ), CStrToVal( "2026.01.02", "D" ), CStrToVal( ".T.", "L" ), CStrToVal( "F", "L" ), CStrToVal( " 12.5", "N" ), CStrToVal( "x", "C" ), CStrToVal( "FF", "P" ) } )
   Show( PrgExpToVal( "1+2" ) )
   Show( { ValToType( 5, "C" ), ValToType( "5", "N" ), ValToType( 5, "L" ), ValToType( 5, "U" ) } )
   Err( {|| CStrToVal( 5, "C" ) } )
   Err( {|| CStrToVal( "5", "A" ) } )
   Err( {|| ValToType( 5, "?" ) } )
   Err( {|| hb_Deserialize( StrTran( hb_Serialize( TPt():New( 1 ) ), "TPT", "TXX" ) ) } )
RETURN

CREATE CLASS TPt
   VAR nX INIT 0 PERSISTENT
   VAR oNext PROPERTY
   VAR cHid INIT "h" HIDDEN
PUBLISHED:
   VAR aList INIT {}
EXPORTED:
   VAR nOther INIT 1
   METHOD New( n )
ENDCLASS
METHOD New( n ) CLASS TPt
   ::nX := n
   IF n > 6
   ::cHid := "z"
   ENDIF
RETURN Self

#include "include/show.inc"
