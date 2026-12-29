// rharbour-test: args modules/friend_class.prg
// FRIEND FUNCTION, FRIEND CLASS and METHOD PROCEDURE.

PROCEDURE Main()
 LOCAL o := A():New()
 Fr( o )
 B():New():Look( o )
 o:Pr( 3 )
 BEGIN SEQUENCE WITH {|e| Break( e ) }
  ? o:nP
 RECOVER
  ? "denied"
 END
RETURN
FUNCTION Fr( o )
 ? "fr", o:nP
RETURN NIL
#include "hbclass.ch"
CLASS B
 METHOD New() INLINE Self
 METHOD Look( o ) INLINE QOut( "look", o:nP )
ENDCLASS
