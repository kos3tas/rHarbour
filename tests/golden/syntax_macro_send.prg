// Macros as the name of a message.

#include "hbclass.ch"
PROCEDURE Main
 LOCAL o := T():New(), c := "nVal", n := 1
 PRIVATE m := "nVal", p := "n"
 o:&c := 5
 ? o:&c, o:&("nVal"), o:nVal
 o:&c += 2
 ? o:&m, o:&p.Val
 ? o:&("Sum")( 1, 2 )
 o:&("Ref")( @n )
 ? n
 o:&c = 9
 ? o:nVal
 o:oIn := T():New()
 o:oIn:&c := 3
 WITH OBJECT o
  :&c := 11
  ? :&c, :oIn:&c, :&("Sum")( 4, 5 )
 END
RETURN
CLASS T
 VAR nVal
 VAR oIn
 METHOD New() INLINE Self
 METHOD Sum( a, b ) INLINE a + b
 METHOD Ref( x )
ENDCLASS
METHOD Ref( x ) CLASS T
 x := "changed"
RETURN Self
