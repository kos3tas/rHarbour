// Classes: operator overloading (OPERATOR + - * / % ^ == = != < >= [] $ $$ ! ++), it is inherited.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL a := Vec():New( 1, 2 ), b := Vec():New( 10, 20 ), c
   c := a + b
   ? c:x, c:y
   c := b - a
   ? c:x, c:y
   ? ( a * 3 ):x, ( a == b ), ( a == a ), ( a = b ), ( a != b ), a < b, a >= b
   ? a[ 1 ], a[ 2 ]
   a[ 1 ] := 7
   a[ 2 ] := 9
   ? a:x, a:y
   ? "x" $ a, a $ "q", ! a
   a++
   ? a:x
   ? ( a ^ 2 ):x, ( b / 2 ):x, ( b % 3 ):x
   c := Sub():New( 1, 1 ) + a
   ? c:x
   RETURN

CLASS Vec
   DATA x, y
   METHOD New( x, y ) INLINE ::x := x, ::y := y, Self
   METHOD Add( o ) OPERATOR "+"
   METHOD Sub( o ) OPERATOR "-"
   METHOD Mul( n ) OPERATOR "*"
   METHOD Eq( o ) OPERATOR "=="
   METHOD Eq2( o ) OPERATOR "="
   METHOD Ne( o ) OPERATOR "!="
   METHOD Lt( o ) OPERATOR "<"
   METHOD Ge( o ) OPERATOR ">="
   METHOD Idx( i, v ) OPERATOR "[]"
   METHOD In( c ) OPERATOR "$"
   METHOD Has( c ) OPERATOR "$$"
   METHOD Not() OPERATOR "!"
   METHOD Inc() OPERATOR "++"
   METHOD Pow( n ) OPERATOR "^"
   METHOD Div( n ) OPERATOR "/"
   METHOD Mod( n ) OPERATOR "%"
ENDCLASS

METHOD Add( o ) CLASS Vec
RETURN Vec():New( ::x + o:x, ::y + o:y )

METHOD Sub( o ) CLASS Vec
RETURN Vec():New( ::x - o:x, ::y - o:y )

METHOD Idx( i, v ) CLASS Vec
   IF PCount() > 1
      IF i == 1
         ::x := v
      ELSE
         ::y := v
      ENDIF
   ENDIF
RETURN iif( i == 1, ::x, ::y )

METHOD Mul( n ) CLASS Vec
RETURN ( Vec():New( ::x * n, ::y * n ) )

METHOD Eq( o ) CLASS Vec
RETURN ( ::x == o:x .AND. ::y == o:y )

METHOD Eq2( o ) CLASS Vec
RETURN ( "eq" )

METHOD Ne( o ) CLASS Vec
RETURN ( "ne" )

METHOD Lt( o ) CLASS Vec
RETURN ( ::x < o:x )

METHOD Ge( o ) CLASS Vec
RETURN ( "ge" )

METHOD In( c ) CLASS Vec
RETURN ( "in:" + c )

METHOD Has( c ) CLASS Vec
RETURN ( "has:" + c )

METHOD Not() CLASS Vec
RETURN ( "not" )

METHOD Inc() CLASS Vec
   ::x++
RETURN Self

METHOD Pow( n ) CLASS Vec
RETURN ( Vec():New( ::x ^ n, 0 ) )

METHOD Div( n ) CLASS Vec
RETURN ( Vec():New( ::x / n, 0 ) )

METHOD Mod( n ) CLASS Vec
RETURN ( Vec():New( ::x % n, 0 ) )

CLASS Sub FROM Vec
ENDCLASS
