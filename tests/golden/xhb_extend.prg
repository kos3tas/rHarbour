/* OVERRIDE METHOD and EXTEND CLASS: changes of a finished class. */
#include "hbclass.ch"
CLASS Animal
   DATA cName INIT "x"
   METHOD Sound()
   METHOD Twice( n )
ENDCLASS
METHOD Sound() CLASS Animal
   RETURN "?"
METHOD Twice( n ) CLASS Animal
   RETURN n * 2
PROCEDURE Main()
   LOCAL o
   OVERRIDE METHOD Sound IN CLASS Animal WITH NewSound
   EXTEND CLASS Animal WITH DATA nLegs
   EXTEND CLASS Animal WITH METHOD Legs
   EXTEND CLASS Animal WITH MESSAGE Walk METHOD GoOn
   EXTEND CLASS Animal WITH MESSAGE Hello INLINE "hello " + ::cName
   EXTEND CLASS Animal WITH MESSAGE Add( a, b ) INLINE a + b
   o := Animal():New()
   o:nLegs := 4
   ? o:Sound(), o:nLegs, o:Legs(), o:Walk( 3 ), o:Hello(), o:Add( 1, 2 ), o:Twice( 2 )
   RETURN
STATIC FUNCTION NewSound()
   LOCAL Self := QSelf()
   RETURN "new " + ::cName
STATIC FUNCTION Legs()
   RETURN QSelf():nLegs + 1
STATIC FUNCTION GoOn( n )
   LOCAL Self := QSelf()
   RETURN ::nLegs * n
