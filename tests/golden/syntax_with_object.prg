// WITH OBJECT.

#include "hbclass.ch"
PROCEDURE Main()
 LOCAL o := T():New(), i, b
 WITH OBJECT o
   :a := 5
   ? :a, :Get( :a )
   :a++
   :a += 2
   ? :a
   WITH OBJECT T():New()
     :a := "inner"
     ? :a
   END
   ? :a
   ? HB_QWith() == o
   FOR i := 1 TO 3
     WITH OBJECT T():New()
       IF i == 2
         EXIT
       ENDIF
       :a := i
       ? :a
     ENDWITH
   NEXT
   ? :a
   :inner := T():New()
   :inner:a := 77
   ? :inner:a
   b := {|| :a }
   ? Eval( b )
 END WITH
 ? HB_QWith()
RETURN
CLASS T
 VAR a
 VAR inner
 METHOD New() INLINE Self
 METHOD Get( x ) INLINE x
ENDCLASS
