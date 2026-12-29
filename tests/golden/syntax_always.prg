// BEGIN SEQUENCE ... ALWAYS.

PROCEDURE Main()
 LOCAL i
 BEGIN SEQUENCE
   ? 1
 ALWAYS
   ? "always"
 END
 BEGIN SEQUENCE
   BEGIN SEQUENCE
     Break( 5 )
   ALWAYS
     ? "a2"
   END
   ? "no"
 RECOVER USING i
   ? "rec", i
 END
 BEGIN SEQUENCE WITH {|e| Break( e ) }
   Break( 7 )
 RECOVER USING i
   ? "r3", i
 ALWAYS
   ? "a3"
 END SEQUENCE
 ? "end"
RETURN
