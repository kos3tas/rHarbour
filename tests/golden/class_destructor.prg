// Classes: DESTRUCTOR – runs when an object is no longer reachable (HB_GCAll()) and at the end of the program.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL o := Res():New( "a" ), a
   ? "start"
   o := NIL
   HB_GCAll( .T. )
   ? "after nil"
   a := { Res():New( "b" ), Res():New( "c" ) }
   a[ 1 ] := NIL
   HB_GCAll( .T. )
   ? "after b"
   a := NIL
   HB_GCAll( .T. )
   ? "after c"
   o := Res():New( "kept" )
   HB_GCAll( .T. )
   ? "end", o:cName
   RETURN

CLASS Res
   DATA cName
   METHOD New( c ) INLINE ::cName := c, QOut( "new", c ), Self
   DESTRUCTOR Done()
ENDCLASS

PROCEDURE Done() CLASS Res
   ? "done", ::cName, ProcName( 0 )
RETURN
