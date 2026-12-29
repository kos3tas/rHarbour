// rharbour-test: args --source-codepage CS852
// A source in CP852 (this file is in CP852, not in UTF-8): literals
// keep the bytes of the file. At run time HB_SetCodepage("CS852C"), a page
// of Harbour with the Clipper collation (ntxcz852.obj): Upper/Lower, comparison,
// ASort and the order of keys in a CDX index.

PROCEDURE Main()
   LOCAL a, c

   ? Len( "Ÿ p" ), Asc( "Ÿ" ), Asc( "ü" )
   ? hb_SetCodepage( "CS852C" ), hb_SetCodepage()
   hb_SetDispCP( "UTF8" )
   c := "Pý¡liç §luœouŸkì k…å"
   ? c, Upper( c ), Lower( Upper( c ) )
   ? IsUpper( "¬" ), IsLower( "Ÿ" ), IsAlpha( "ý" ), IsAlpha( "1" )
   ? "c" < "Ÿ", "Ÿ" < "d", "¬" < "Ÿ", "ý" < "s", "chata" < "cz", "Z" < "a"

   a := { "§ena", "Zuzana", "Ÿ p", "cesta", "chata", "d…m", "µbel", "abeceda", "ýeka", "rak", "æimon", "sova" }
   ASort( a )
   ? a[ 1 ], a[ 2 ], a[ 3 ], a[ 4 ], a[ 5 ], a[ 6 ]
   ? a[ 7 ], a[ 8 ], a[ 9 ], a[ 10 ], a[ 11 ], a[ 12 ]

   rddSetDefault( "DBFCDX" )
   dbCreate( "people", { { "NAME", "C", 10, 0 } } )
   USE people
   FOR EACH c IN a
      APPEND BLANK
      REPLACE name WITH c
   NEXT
   INDEX ON name TAG name
   GO TOP
   c := ""
   DO WHILE ! Eof()
      c += AllTrim( name ) + " "
      SKIP
   ENDDO
   ? c
   SEEK "ý"
   ? Found(), AllTrim( name )
   SEEK "æ"
   ? Found(), AllTrim( name )
   CLOSE
   RETURN
