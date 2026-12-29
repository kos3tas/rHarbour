// Syntax of Harbour and Clipper used by older applications:
// LOCAL a[n], passing an array element by reference, BEGIN SEQUENCE WITH,
// SWITCH with longer strings and OTHERWISE, #require, a comment /* */ after
// a semicolon and over several lines after #define, a header name in another
// letter case with `\` in the path and Ctrl+Z at the end of the file.
#require "hbct"
#include "..\golden\HARBOUR_SYNTAX.CH"
#define LIMIT 3   /* a comment that
                     goes on */

PROCEDURE Main()
   LOCAL a[ 3 ], b[ 2, LIMIT ], c[ 2 ][ 4 ], x, oErr
   PRIVATE p[ 2 ]

   ? Len( a ), Len( b ), Len( b[ 2 ] ), Len( c[ 1 ] ), ValType( a[ 1 ] ), Len( p ), FROM_HEADER

   a := { 1, 2, { 10, 20 } }
   x := 1
   Bump( @a[ 1 ] )
   Bump( @a[ 3, 2 ] )
   Bump( @a[ ++x ] )
   ? a[ 1 ], a[ 2 ], a[ 3, 2 ], x
   ? Eval( {|| Bump( @a[ 1 ] ) } ), a[ 1 ]

   x := Sum3( 1, ;   /* first */
              2, ;   /* second */
              3 )
   ? "sum", x

   BEGIN SEQUENCE WITH __BreakBlock()
      x := 1 + "a"
      ? "not reached"
   RECOVER USING oErr
      ? "recovered", oErr:Description, oErr:Operation
   END
   BEGIN SEQUENCE WITH {| e | Break( "handled " + e:Operation ) }
      x := {} / 2
   RECOVER USING x
      ? x
   END
   x := ErrorBlock()
   BEGIN SEQUENCE WITH {| e | Break( e ) }
      ? "own block", ErrorBlock() == x
   END
   ? "restored", ErrorBlock() == x

   FOR EACH x IN { ".htm", ".html", ".txt", "a", 1, Date(), "" }
      SWITCH x
      CASE ".htm"
      CASE ".html"
         ?? "html "
         EXIT
      CASE "a"
         ?? "a "
         EXIT
      CASE 1
         ?? "one "
         EXIT
      CASE ""
         ?? "empty "
         EXIT
      OTHERWISE
         ?? "other "
      ENDSWITCH
   NEXT
   RETURN

STATIC FUNCTION Bump( n )
   n++
   RETURN n

STATIC FUNCTION Sum3( a, b, c )
   RETURN a + b + c
