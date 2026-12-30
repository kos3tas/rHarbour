// Classes: OPERATOR ... INLINE and OPERATOR ... FUNCTION, MESSAGE ... INLINE,
// the bit operators sent to an object (xHarbour does not send them), hb_QSelf().

#include "hbclass.ch"

PROCEDURE Main()
   LOCAL o := T():New()

   ? o + 2, o - 1, o * 3
   ? o & 3, o | 4, o ^^ 1, o << 1, o >> 1
   ? o == 5, o != 5, o $ 6
   o++
   ? o:n
   ? o[ 2 ]
   o[ 2 ] := 40
   ? o:n
   ? o:Msg, o:Twice( 4 ), o:Named()
   RETURN

STATIC FUNCTION Mult( x )
   RETURN QSelf():n * x

CREATE CLASS T
   VAR n INIT 5
   METHOD New() INLINE Self
   METHOD Named()
   OPERATOR "+" ARG x INLINE ::n + x
   OPERATOR "-" ARG x INLINE ::n - x
   OPERATOR "*" FUNCTION Mult
   OPERATOR "&" ARG x INLINE ::n & x
   OPERATOR "|" ARG x INLINE ::n | x
   OPERATOR "^^" ARG x INLINE ::n ^^ x
   OPERATOR "<<" ARG x INLINE ::n << x
   OPERATOR ">>" ARG x INLINE ::n >> x
   OPERATOR "==" ARG x INLINE ::n == x
   OPERATOR "!=" ARG x INLINE ::n != x
   OPERATOR "$" ARG x INLINE ::n $ { x - 1 }
   OPERATOR "[]" ARGS i, x INLINE iif( x == NIL, ::n * i, ::n := x + i )
   OPERATOR "++" INLINE ::n += 1, Self
   MESSAGE Msg INLINE "message"
   MESSAGE Twice( x ) INLINE x * 2
ENDCLASS

METHOD Named() CLASS T
   LOCAL b := {|| hb_QSelf():n }

   RETURN { Eval( b ), Level() }[ 1 ] + Level()

STATIC FUNCTION Level()
   RETURN hb_QSelf( 1 ):n
