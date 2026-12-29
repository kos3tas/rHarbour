// hb_ValToExp() and hb_CStr() of Harbour.
#include "hbclass.ch"
PROCEDURE Main()
   LOCAL x, o, h, a, p
   SET DATE ANSI
   SET CENTURY ON
   FOR EACH x IN { "", "a", 'a"b', [a"b'c], 'a"' + "b'c]", "x" + Chr(10) + "\", Chr( 0 ) + Chr( 13 ), "č\", 1, -1.50, 1.123456, 12345678901, .T., .F., NIL, hb_SToD( "20261228" ), hb_SToD( "" ), {|| 1 }, {}, { 1, { "a", 2 }, NIL } , hb_SToT( "20261228101112123" ), hb_SToT( "101100" ), hb_SToT( "" ) }
      P( hb_ValToExp( x ) )
      P( hb_CStr( x ) + "|" )
      IF HB_ISSTRING( x )
         P( hb_StrToExp( x, .T. ) )
      ENDIF
   NEXT
   h := { => }
   P( hb_ValToExp( h ) )
   h[ "a" ] := 1 ; h[ "b" ] := { 1, 2 } ; h[ "c" ] := { => }
   P( hb_ValToExp( h ) )
   a := { 1, h, { 2 } }
   a[ 1 ] := a ; h[ "c" ] := a[ 3 ] ; h[ "d" ] := h
   AAdd( a, a[ 3 ] )
   P( hb_ValToExp( a ) )
   o := TPt():New( 5 ) ; o:oNext := TPt():New( 7 ) ; o:aList := { o, o:oNext }
   P( hb_ValToExp( TPt():New( 0 ) ) )
   P( hb_ValToExp( TPt():New( 9 ) ) )
   P( hb_ValToExp( { 1, TPt():New( 9 ), { TPt():New( 8 ) } } ) )
   P( hb_ValToExp( o ) )
   P( hb_CStr( o ) )
   P( hb_ValToExp( o, .T. ) )
   P( hb_ValToExp( { "k" => o } ) )
   p := &( hb_ValToExp( a ) )
   P( hb_ValToExp( p ) )
   p := &( hb_ValToExp( { 1, TPt():New( 9 ), { TPt():New( 8 ) } } ) )
   P( hb_ValToExp( p ) )
   Err( {|| hb_StrToExp( 1 ) } )
   P( hb_ValToStr( 1.5 ) + "|" + hb_ValToStr( .T. ) + "|" + hb_ValToStr( NIL ) + "|" + hb_ValToStr( "x" ) + "|" + hb_ValToStr( hb_SToD( "20261228" ) ) + "|" )
RETURN

CREATE CLASS TPt
   VAR nX INIT 0
   VAR oNext
   VAR aList INIT {}
   VAR cHid INIT "h" HIDDEN
   METHOD New( n )
ENDCLASS
METHOD New( n ) CLASS TPt
   ::nX := n
   IF n > 6
   ::cHid := "z"
   ENDIF
RETURN Self

#include "include/show.inc"
