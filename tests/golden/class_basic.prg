// Classes: DATA, CLASSDATA, METHOD, INLINE, VIRTUAL, ACCESS/ASSIGN, MESSAGE, inheritance and Super.

#include "hbclass.ch"
PROCEDURE Main()
   LOCAL o := Dog():New( "Rex" ), a, o2
   ? o:Name, o:Speak(), o:Legs, o:Kind()
   ? o:ClassName(), o:IsKindOf( "ANIMAL" ), o:IsKindOf( "HBOBJECT" ), o:IsKindOf( "CAT" )
   ? Animal():nCount, Dog():nCount, o:nCount
   o:Age := 5
   ? o:Age, o:nAgeSet
   ? o:Upper, o:Add( 2, 3 ), o:Twice( 4 )
   ? o:Super:Speak(), o:Animal:Speak()
   a := __ClassSel( o:ClassH )
   AEval( a, {| x | QQOut( x, "" ) } )
   ?
   ? __objHasMethod( o, "SPEAK" ), __objHasData( o, "NAME" ), __objHasData( o, "AGE" )
   o2 := o:Copy()
   o2:Name := "Max"
   ? o:Name, o2:Name, Len( o ), o:BasicSize()
   ? ValType( o:Run ), o:Hello
   ? o:IsEqual( o ), o:IsEqual( o2 ), o:AsString()
   ? o:lFlag, o:nNum, o:cStr
   RETURN

CLASS Animal
   DATA Name
   DATA Legs INIT 4
   DATA lFlag AS LOGICAL
   DATA nNum  AS NUMERIC
   DATA cStr  AS CHARACTER
   CLASSDATA nCount INIT 0
   METHOD New( cName ) CONSTRUCTOR
   METHOD Speak()
   METHOD Kind() INLINE "animal"
   METHOD Run() VIRTUAL
ENDCLASS

METHOD New( cName ) CLASS Animal
   ::Name := cName
   ::nCount++
RETURN Self

METHOD Speak() CLASS Animal
RETURN "..."

CLASS Dog FROM Animal
   DATA nAgeSet INIT 0
   DATA nAge
   METHOD Speak()
   METHOD Kind() INLINE "dog/" + ::Super:Kind()
   ACCESS Age INLINE ::nAge
   ASSIGN Age( n ) INLINE ::nAgeSet++, ::nAge := n
   ACCESS Upper
   METHOD Add( a, b ) INLINE a + b
   METHOD Twice( n )
   MESSAGE Hello METHOD Speak
ENDCLASS

METHOD Speak() CLASS Dog
RETURN "Woof " + ::Super:Speak()

ACCESS Upper CLASS Dog
RETURN Upper( ::Name )

METHOD Twice( n ) CLASS Dog
RETURN n * 2
