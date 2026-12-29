// Classes: calling the class function with arguments passes them to the constructor (CONSTRUCTOR) and returns its result.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL o
   o := Pt( 1, 2 )
   ? ValType( o ), o:x, o:y
   o := Pt2( 5 )
   ? ValType( o ), o
   o := Sub( 7, 8 )
   ? ValType( o ), o:x, o:y
   o := Pt()
   ? ValType( o )
   RETURN

CLASS Pt
   DATA x, y
   METHOD Init( a, b ) CONSTRUCTOR
ENDCLASS

METHOD Init( a, b ) CLASS Pt
   ::x := a
   ::y := b
RETURN Self

CLASS Pt2
   DATA x
   METHOD Make( a ) CONSTRUCTOR
ENDCLASS

METHOD Make( a ) CLASS Pt2
   ::x := a
RETURN "str"

CLASS Sub FROM Pt
ENDCLASS

CLASS NoCtor
   DATA x
ENDCLASS
