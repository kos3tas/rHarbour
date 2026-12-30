// DECLARE of functions and classes, binary numbers, constants of SWITCH,
// PRIVATE with macros and names, o:&c++ and headers of Harbour.

#include "assocarr.ch"
#include "hb.ch"
#include "hbcomprs.ch"
#include "hbeol.ch"
#include "hbextcdp.ch"
#include "hbextern.ch"
#include "hbextlng.ch"
#include "hblang.ch"
#include "hbmemory.ch"
#include "hbsetup.ch"
#include "hbsix.ch"
#include "hbzlib.ch"
#include "rddsys.ch"

DECLARE Twice( n AS NUMERIC, OPTIONAL c AS STRING ) AS NUMERIC
DECLARE Item New( @x ) AS CLASS Item ;
             nCount AS NUMERIC

PROCEDURE Main()
   LOCAL o := ErrorNew(), c := "tries", k, v
   MEMVAR cName, cOther, one, two, three
   DECLARE cName := "one", cOther

   PRIVATE &cName := 1, two := 2, &( "three" ), four[ 2 ]
   ? m->one, m->two, m->three, Len( m->four )
   cOther := "five"
   PUBLIC &cOther := 5, six
   ? m->five, m->six

   ? 0b1010, 0B11 + 1, -0b1, &( "0b110" ), Str( 0b11111111111111111111111111111111 )

   FOR EACH k IN { 43, 65, 6, 3 }
      SWITCH k
      CASE hb_keyCode( "+" )
         ? "plus"
         EXIT
      CASE Asc( "A" )
         ? "letter"
         EXIT
      CASE 0b10 | 4
         ? "bits"
         EXIT
      OTHERWISE
         ? "other"
      END
   NEXT

   o:tries := 1
   o:&c++
   ? o:tries
   v := o:&c++
   ? v, o:tries
   v := --o:&( "tri" + "es" )
   ? v, o:tries
   WITH OBJECT o
      Up( @:tries )
   END
   ? o:tries

   // A list in parentheses is the condition of IF, its last value counts.
   IF ( v := 5, v == 5 )
      ? "last value"
   ENDIF
   ? Twice( 4 ), ValType( TAssociativeArray() )
   ? hb_langMessage( HB_LANG_ITEM_BASE_MONTH ), Memory( HB_MEM_USED ), hb_Version( HB_VERSION_MAX_ )
   ? HB_HMERGE_REMOVE, HB_Z_BUF_ERROR, HB_ZLIB_RES_BUF_ERROR, Len( EOL_DOS_LINUX ), RDT_FULL
   RETURN

PROCEDURE Up( x )
   x := x + 1
   RETURN

FUNCTION Twice( n )
   RETURN n * 2
