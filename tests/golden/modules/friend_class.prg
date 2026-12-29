// The class of class_friend.prg.

#include "hbclass.ch"
CLASS A
 FRIEND FUNCTION Fr
 FRIEND CLASS B
 METHOD New() INLINE Self
 METHOD Pr( x )
PROTECTED:
 VAR nP INIT 7
ENDCLASS
METHOD PROCEDURE Pr( x ) CLASS A
 ? "pr", x, ::nP
RETURN
